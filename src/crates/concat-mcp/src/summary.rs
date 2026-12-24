// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah

//! A project as an agent reads it: the active timeline's lanes and clips
//! in time order, the bin, and what the last edit made - a page of JSON
//! where the editor's view is the whole document.
//!
//! Read from the view's JSON, not its Rust types, so it reads a view from
//! the window's server exactly as one from this process. It decides
//! nothing about the edit; it only leaves out what an agent rarely needs:
//! a field at its default, a title's whole style, which `project_get`
//! still returns in full.

use serde_json::{Map, Value, json};

/// The summary of an editor view (`project.get`'s reply, and every
/// edit's).
pub fn view(view: &Value) -> Value {
    let project = &view["project"];
    let settings = &view["settings"];
    let active = project["activeTimelineId"].as_str().unwrap_or_default();
    let timelines = project["timelines"].as_array().cloned().unwrap_or_default();
    let timeline = timelines
        .iter()
        .find(|timeline| timeline["id"].as_str() == Some(active))
        .or_else(|| timelines.first())
        .cloned()
        .unwrap_or(Value::Null);

    let mut clips: Vec<&Value> = timeline["clips"]
        .as_array()
        .map(|clips| clips.iter().collect())
        .unwrap_or_default();
    clips.sort_by(|left, right| {
        let start = |clip: &Value| clip["start"].as_f64().unwrap_or(0.0);
        start(left).total_cmp(&start(right))
    });
    let length = clips
        .iter()
        .map(|clip| {
            clip["start"].as_f64().unwrap_or(0.0) + clip["duration"].as_f64().unwrap_or(0.0)
        })
        .fold(0.0_f64, f64::max);

    let rate_num = settings["rateNum"].as_f64().unwrap_or(0.0);
    let rate_den = settings["rateDen"].as_f64().unwrap_or(1.0).max(1.0);
    let mut summary = json!({
        "project": {
            "name": settings["name"],
            "width": settings["width"],
            "height": settings["height"],
            "fps": round(rate_num / rate_den, 3),
        },
        "canUndo": view["canUndo"],
        "canRedo": view["canRedo"],
        "timeline": {
            "id": timeline["id"],
            "name": timeline["name"],
            "duration": round(length, 3),
            // Whether the other lanes follow an edit to the main lane: on
            // while the document leaves it out.
            "linkage": timeline["linkage"].as_bool().unwrap_or(true),
            "tracks": timeline["tracks"]
                .as_array()
                .map(|tracks| tracks.iter().enumerate().map(|(index, track)| track_of(index, track)).collect::<Vec<_>>())
                .unwrap_or_default(),
            "clips": clips.into_iter().map(clip_of).collect::<Vec<_>>(),
        },
        "media": project["media"]
            .as_array()
            .map(|media| media.iter().map(media_of).collect::<Vec<_>>())
            .unwrap_or_default(),
    });
    let mut markers: Vec<&Value> = timeline["markers"]
        .as_array()
        .map(|markers| markers.iter().collect())
        .unwrap_or_default();
    if !markers.is_empty() {
        markers.sort_by(|left, right| {
            let time = |marker: &Value| marker["time"].as_f64().unwrap_or(0.0);
            time(left).total_cmp(&time(right))
        });
        summary["timeline"]["markers"] = markers.into_iter().map(marker_of).collect();
    }
    if timelines.len() > 1 {
        summary["timelines"] = timelines
            .iter()
            .map(|timeline| json!({ "id": timeline["id"], "name": timeline["name"] }))
            .collect();
    }
    if let Some(created) = view.get("createdId").filter(|id| !id.is_null()) {
        summary["createdId"] = created.clone();
    }
    if let Some(notes) = view.get("notes").filter(|notes| !notes.is_null()) {
        summary["notes"] = notes.clone();
    }
    summary
}

fn track_of(index: usize, track: &Value) -> Value {
    let mut out = json!({ "id": track["id"], "index": index });
    if track["visible"] == json!(false) {
        out["hidden"] = json!(true);
    }
    if track["muted"] == json!(true) {
        out["muted"] = json!(true);
    }
    out
}

/// One clip: where it is, what it is, and whatever about it is not the
/// default.
fn clip_of(clip: &Value) -> Value {
    let start = clip["start"].as_f64().unwrap_or(0.0);
    let duration = clip["duration"].as_f64().unwrap_or(0.0);
    let mut out = Map::new();
    out.insert("id".into(), clip["id"].clone());
    out.insert("kind".into(), clip["kind"].clone());
    // The engine's view names a clip's lane `trackId`; the window's reply
    // names it `track`. Either is the lane the clip sits on.
    let track = clip
        .get("trackId")
        .or_else(|| clip.get("track"))
        .cloned()
        .unwrap_or(Value::Null);
    out.insert("track".into(), track);
    out.insert("start".into(), json!(round(start, 4)));
    out.insert("duration".into(), json!(round(duration, 4)));
    out.insert("end".into(), json!(round(start + duration, 4)));
    if let Some(name) = clip["name"].as_str().filter(|name| !name.is_empty()) {
        out.insert("name".into(), json!(name));
    }
    if let Some(media) = clip["mediaId"].as_str().filter(|media| !media.is_empty()) {
        out.insert("media".into(), json!(media));
        out.insert(
            "sourceStart".into(),
            json!(round(clip["sourceStart"].as_f64().unwrap_or(0.0), 4)),
        );
    }
    if let Some(text) = clip.pointer("/text/content") {
        out.insert("text".into(), text.clone());
    }
    // Words in a look of their own, as the document has them: characters
    // into the text, and only the fields each overrides.
    if let Some(runs) = clip
        .pointer("/text/runs")
        .filter(|runs| runs.as_array().is_some_and(|runs| !runs.is_empty()))
    {
        out.insert("textRuns".into(), runs.clone());
    }
    if let Some(shape) = clip.pointer("/shape/kind") {
        out.insert("shape".into(), shape.clone());
    }
    for (key, default) in [
        ("speed", 1.0),
        ("volume", 1.0),
        ("opacity", 1.0),
        ("scale", 1.0),
        ("offsetX", 0.0),
        ("offsetY", 0.0),
        ("rotation", 0.0),
        ("fadeIn", 0.0),
        ("fadeOut", 0.0),
    ] {
        if let Some(value) = clip[key].as_f64()
            && (value - default).abs() > 1e-9
        {
            out.insert(key.into(), json!(round(value, 4)));
        }
    }
    if clip["muted"] == json!(true) {
        out.insert("muted".into(), json!(true));
    }
    if let Some(blend) = clip["blend"].as_str().filter(|blend| !blend.is_empty()) {
        out.insert("blend".into(), json!(blend));
    }
    for (key, name) in [("videoEffects", "effects"), ("filters", "audioFilters")] {
        let ids: Vec<Value> = clip[key]
            .as_array()
            .map(|chain| chain.iter().map(|link| link["id"].clone()).collect())
            .unwrap_or_default();
        if !ids.is_empty() {
            out.insert(name.into(), Value::Array(ids));
        }
    }
    if let Some(transition) = clip.get("transitionIn").filter(|value| !value.is_null()) {
        out.insert("transitionIn".into(), transition.clone());
    }
    if let Some(keys) = clip["keys"].as_array().filter(|keys| !keys.is_empty()) {
        let mut properties: Vec<Value> = Vec::new();
        for key in keys {
            if !properties.contains(&key["property"]) {
                properties.push(key["property"].clone());
            }
        }
        out.insert("keyframed".into(), Value::Array(properties));
    }
    if clip.get("cutout").is_some_and(|cutout| !cutout.is_null()) {
        out.insert("cutout".into(), json!(true));
    }
    // A curve sets the clip's timing where `speed` is only its mean, and a
    // mask what of the picture shows: whole, so an agent can read back
    // what it set without the full document (concat-egy.3.3).
    if let Some(curve) = clip["speedCurve"]
        .as_array()
        .filter(|curve| !curve.is_empty())
    {
        out.insert("speedCurve".into(), Value::Array(curve.clone()));
    }
    if let Some(mask) = clip.get("mask").filter(|mask| !mask.is_null()) {
        out.insert("mask".into(), mask.clone());
    }
    Value::Object(out)
}

/// One marker: where it is, what it is called and what it marks.
fn marker_of(marker: &Value) -> Value {
    json!({
        "id": marker["id"],
        "time": round(marker["time"].as_f64().unwrap_or(0.0), 4),
        "label": marker["label"],
        "kind": marker["kind"],
    })
}

fn media_of(item: &Value) -> Value {
    let mut out = json!({
        "id": item["id"],
        "name": item["name"],
        "kind": item["kind"],
        "path": item["path"],
    });
    if let Some(duration) = item["duration"].as_f64() {
        out["duration"] = json!(round(duration, 3));
    }
    if item["width"].is_number() {
        out["width"] = item["width"].clone();
        out["height"] = item["height"].clone();
    }
    if item["hasAudio"] == json!(true) {
        out["hasAudio"] = json!(true);
    }
    if item["placeholder"] == json!(true) {
        out["placeholder"] = json!(true);
    }
    out
}

fn round(value: f64, places: i32) -> f64 {
    let scale = 10f64.powi(places);
    (value * scale).round() / scale
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_view_reads_as_the_active_timeline_in_time_order() {
        let view = json!({
            "project": {
                "media": [{ "id": "m1", "name": "a.mp4", "kind": "video", "path": "/a.mp4",
                            "duration": 12.5, "width": 1920, "height": 1080, "hasAudio": true }],
                "activeTimelineId": "tl2",
                "timelines": [
                    { "id": "tl1", "name": "One", "tracks": [], "clips": [] },
                    { "id": "tl2", "name": "Two",
                      "tracks": [{ "id": "t1", "visible": true, "muted": false },
                                 { "id": "t2", "visible": false, "muted": true }],
                      "clips": [
                        { "id": "c2", "kind": "text", "trackId": "t1", "start": 4.0, "duration": 2.0,
                          "name": "Hi", "mediaId": "", "volume": 1.0, "opacity": 0.5, "speed": 1.0,
                          "text": { "content": "Hi" } },
                        { "id": "c1", "kind": "video", "trackId": "t2", "start": 0.0, "duration": 5.0,
                          "mediaId": "m1", "sourceStart": 1.0, "volume": 1.0, "opacity": 1.0, "speed": 2.0,
                          "videoEffects": [{ "id": "concat.warm" }],
                          "keys": [{ "property": "scale" }, { "property": "scale" }],
                          "speedCurve": [{ "at": 0.0, "speed": 1.0 }, { "at": 1.0, "speed": 3.0 }],
                          "mask": { "shape": "rectangle", "x": 0.1, "y": 0.0, "width": 0.5,
                                    "height": 0.3, "rotation": 0.0, "roundness": 0.0, "feather": 0.1 } }
                      ] }
                ]
            },
            "canUndo": true, "canRedo": false,
            "settings": { "name": "P", "width": 1920, "height": 1080, "rateNum": 30000, "rateDen": 1001 },
            "createdId": "c2"
        });
        let summary = super::view(&view);
        assert_eq!(summary["project"]["fps"], 29.97);
        assert_eq!(summary["timeline"]["id"], "tl2");
        assert_eq!(summary["timeline"]["duration"], 6.0);
        assert_eq!(summary["createdId"], "c2");
        assert_eq!(summary["timelines"].as_array().map(Vec::len), Some(2));
        let clips = summary["timeline"]["clips"].as_array().expect("clips");
        assert_eq!(clips[0]["id"], "c1", "time order");
        assert_eq!(clips[0]["speed"], 2.0);
        assert_eq!(clips[0]["effects"], json!(["concat.warm"]));
        assert_eq!(clips[0]["keyframed"], json!(["scale"]));
        assert!(clips[0].get("volume").is_none(), "a default is left out");
        assert_eq!(
            clips[0]["speedCurve"][1]["speed"], 3.0,
            "the curve, not only its mean"
        );
        assert_eq!(clips[0]["mask"]["shape"], "rectangle");
        assert_eq!(clips[0]["mask"]["width"], 0.5);
        assert!(clips[1].get("speedCurve").is_none(), "no curve, no field");
        assert!(clips[1].get("mask").is_none(), "no mask, no field");
        assert_eq!(clips[1]["text"], "Hi");
        assert_eq!(clips[1]["opacity"], 0.5);
        assert!(clips[1].get("media").is_none());
        let tracks = summary["timeline"]["tracks"].as_array().expect("tracks");
        assert_eq!(
            tracks[0],
            json!({ "id": "t1", "index": 0 }),
            "in stored order, the bottom lane first"
        );
        assert_eq!(
            tracks[1],
            json!({ "id": "t2", "index": 1, "hidden": true, "muted": true })
        );
        assert_eq!(summary["media"][0]["hasAudio"], true);
    }

    /// A clip's lane is named `trackId` by the engine and `track` by the
    /// window's reply; either reads, so no clip is listed with a null lane.
    #[test]
    fn a_clip_reads_its_lane_from_track_id_or_track() {
        let view = json!({
            "project": {
                "media": [],
                "activeTimelineId": "tl1",
                "timelines": [{ "id": "tl1", "name": "One",
                    "tracks": [{ "id": "T1" }, { "id": "T2" }],
                    "clips": [
                        { "id": "c1", "kind": "video", "trackId": "T1", "start": 0.0, "duration": 2.0 },
                        { "id": "c2", "kind": "video", "track": "T2", "start": 2.0, "duration": 2.0 }
                    ] }]
            },
            "settings": { "name": "P", "width": 1920, "height": 1080, "rateNum": 30, "rateDen": 1 }
        });
        let summary = super::view(&view);
        let clips = summary["timeline"]["clips"].as_array().expect("clips");
        assert_eq!(clips[0]["track"], "T1");
        assert_eq!(clips[1]["track"], "T2", "the window's `track` is read too");
    }

    /// A field an edit set that changes the picture is in the summary, not
    /// left to `project_get`.
    #[test]
    fn a_clip_summary_carries_its_blend() {
        let view = json!({
            "project": {
                "media": [],
                "activeTimelineId": "tl1",
                "timelines": [{ "id": "tl1", "name": "One",
                    "tracks": [{ "id": "T1" }],
                    "clips": [
                        { "id": "c1", "kind": "video", "trackId": "T1", "start": 0.0,
                          "duration": 2.0, "blend": "multiply" },
                        { "id": "c2", "kind": "video", "trackId": "T1", "start": 2.0,
                          "duration": 2.0, "blend": "" }
                    ] }]
            },
            "settings": { "name": "P", "width": 1920, "height": 1080, "rateNum": 30, "rateDen": 1 }
        });
        let summary = super::view(&view);
        let clips = summary["timeline"]["clips"].as_array().expect("clips");
        assert_eq!(clips[0]["blend"], "multiply");
        assert!(clips[1].get("blend").is_none(), "a default is left out");
    }

    /// Before an edit to the main lane an agent can see whether the other
    /// lanes will follow it: on while the document leaves it out.
    #[test]
    fn the_summary_says_whether_the_lanes_follow_the_main_lane() {
        let view = |linkage: Option<bool>| {
            let mut timeline = json!({ "id": "tl1", "name": "One", "tracks": [], "clips": [] });
            if let Some(on) = linkage {
                timeline["linkage"] = json!(on);
            }
            json!({
                "project": { "media": [], "activeTimelineId": "tl1", "timelines": [timeline] },
                "settings": { "name": "P", "width": 1920, "height": 1080, "rateNum": 30, "rateDen": 1 }
            })
        };
        assert_eq!(super::view(&view(None))["timeline"]["linkage"], true);
        assert_eq!(
            super::view(&view(Some(false)))["timeline"]["linkage"],
            false
        );
    }

    #[test]
    fn markers_are_listed_in_time_order_and_left_out_when_there_are_none() {
        let view = |markers: Value| {
            json!({
                "project": {
                    "media": [],
                    "activeTimelineId": "tl1",
                    "timelines": [{ "id": "tl1", "name": "One", "tracks": [], "clips": [], "markers": markers }],
                },
                "settings": { "name": "P", "width": 1920, "height": 1080, "rateNum": 30, "rateDen": 1 },
                "canUndo": true,
                "canRedo": false,
            })
        };
        let summary = super::view(&view(json!([
            { "id": "mk2", "time": 65.40000001, "label": "法則 01", "kind": "chapter" },
            { "id": "mk1", "time": 0.0, "label": "Intro", "kind": "chapter", "color": "#fff" },
            { "id": "mk3", "time": 30.0, "label": "check", "kind": "note" },
        ])));
        assert_eq!(
            summary["timeline"]["markers"],
            json!([
                { "id": "mk1", "time": 0.0, "label": "Intro", "kind": "chapter" },
                { "id": "mk3", "time": 30.0, "label": "check", "kind": "note" },
                { "id": "mk2", "time": 65.4, "label": "法則 01", "kind": "chapter" },
            ])
        );
        let summary = super::view(&view(Value::Null));
        assert!(summary["timeline"].get("markers").is_none(), "{summary}");
    }

    /// An edit's notes (a mask box widened, say) reach the agent; with
    /// none, the summary leaves the field out.
    #[test]
    fn the_summary_carries_the_notes() {
        let view = json!({
            "project": { "media": [], "activeTimelineId": "tl1",
                         "timelines": [{ "id": "tl1", "name": "T", "tracks": [], "clips": [] }] },
            "canUndo": true, "canRedo": false,
            "settings": { "name": "P", "width": 1920, "height": 1080, "rateNum": 30, "rateDen": 1 },
            "notes": ["The box was widened."]
        });
        assert_eq!(super::view(&view)["notes"], json!(["The box was widened."]));
        let mut quiet = view.clone();
        quiet.as_object_mut().expect("an object").remove("notes");
        assert!(super::view(&quiet).get("notes").is_none());
    }
}
