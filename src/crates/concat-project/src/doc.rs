// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah

//! The document: `concat.json` in and out.
//!
//! Reading is three steps, each with one job:
//!
//! 1. **Migrate.** The JSON is walked through [`MIGRATIONS`], oldest shape
//!    first, until it has the shape this build writes. A document from a
//!    later build than this one is refused whole rather than read in part
//!    and then saved over.
//! 2. **Parse.** The model's own `serde` derives read it. Every struct
//!    defaults a missing field, every list keeps the entries that parse and
//!    drops the rest, and every field this build does not know lands in the
//!    struct's `extra` map, so it is written back out untouched. See
//!    `model::wire` for the tolerant readers.
//! 3. **Settle.** What no derive can decide: a clip whose track or media is
//!    gone has nowhere to live and is dropped, a timeline with no lanes is
//!    no timeline, every number is pulled into the range a command holds it
//!    to ([`Clip::tidy`]), and the active timeline is one that exists.
//!
//! The standing rule through all three: a hand-edited or older file
//! degrades to something openable. Nothing short of a document that is not
//! an object, or that has no timeline in it, fails the load.
//!
//! Writing is the derives again, plus a mirror of the active timeline in
//! the flat `tracks` / `clips` / `video` fields that builds from before
//! multiple timelines read, so a file saved here still opens there.

use std::collections::HashSet;
use std::sync::Arc;

use serde_json::{Map, Value, json};

use crate::model::{Clip, ColorSpace, MediaItem, Project, Timeline, VideoSettings};
use crate::notes;

/// Bumped only when a change cannot be absorbed by defaulting. Read back
/// on load: a document from a later version is refused whole rather than
/// read in part and then saved over. Every bump adds a step to
/// [`MIGRATIONS`].
///
/// 2: a project's background colour and transparent frame, styled ranges
/// in a title, sound fades, linkage and transition clips. Every one of
/// them defaults, so a version 1 document reads unchanged. But 0.2.8 and
/// older, which read version 1, open a version 2 document and drop what
/// they do not know, and their next autosave deletes it. They refuse a
/// version 2 document whole ("saved by a newer Concat"), which keeps it
/// intact.
pub const DOCUMENT_VERSION: u64 = 2;

/// The version a document says it is. Documents from before the field
/// existed are version 1: that is the version their shape was given.
pub fn document_version(document: &Value) -> u64 {
    document.get("version").and_then(Value::as_u64).unwrap_or(1)
}

/// One step of the reader's migration table: a name for the log, and the
/// rewrite. Each step is idempotent - a document already in the shape it
/// produces passes through unchanged - so the table is simply applied in
/// order, and a document at any age comes out at the current shape.
struct Migration {
    #[allow(dead_code)]
    name: &'static str,
    apply: fn(&mut Map<String, Value>),
}

/// The migration table, oldest shape first. Add to the end; never reorder
/// or remove, because a document written at any point in the project's
/// history has to walk the whole way up.
const MIGRATIONS: &[Migration] = &[
    Migration {
        name: "timelines from the flat fields",
        apply: lift_flat_timeline,
    },
    Migration {
        name: "every timeline carries its frame",
        apply: give_timelines_their_frame,
    },
    Migration {
        name: "version 2: fields older builds would drop",
        apply: fields_older_builds_would_drop,
    },
];

/// Version 2 changes no shape: everything it added defaults when absent,
/// so a version 1 document already is a version 2 one. The bump is there
/// so that builds which cannot keep those fields refuse the document
/// rather than lose them (see [`DOCUMENT_VERSION`]).
fn fields_older_builds_would_drop(_document: &mut Map<String, Value>) {}

/// A document from before multiple timelines holds one, as the top-level
/// `tracks`, `clips` and `video`. Lifted into `timelines` as the one
/// timeline it always was, leaving the flat fields in place: they are
/// written back as the mirror every save writes.
fn lift_flat_timeline(document: &mut Map<String, Value>) {
    let has_timelines = document
        .get("timelines")
        .and_then(Value::as_array)
        .is_some_and(|entries| !entries.is_empty());
    if has_timelines {
        return;
    }
    let tracks = document.get("tracks").cloned().unwrap_or(Value::Null);
    if tracks.as_array().is_none_or(|tracks| tracks.is_empty()) {
        return;
    }
    let clips = document.get("clips").cloned().unwrap_or(json!([]));
    let mut timeline = json!({
        "id": "TL1",
        "name": "Timeline 1",
        "tracks": tracks,
        "clips": clips,
    });
    if let Some(video) = document.get("video").cloned()
        && let Some(timeline) = timeline.as_object_mut()
    {
        timeline.insert("video".to_owned(), video);
    }
    document.insert("timelines".to_owned(), json!([timeline]));
}

/// Timelines from before each carried its own frame take the document's
/// top-level `video` block, a field at a time: a timeline naming a zero
/// dimension or rate gets the shared value for that field rather than the
/// zero, and one naming nothing gets the block whole.
fn give_timelines_their_frame(document: &mut Map<String, Value>) {
    let shared = document
        .get("video")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let Some(timelines) = document.get_mut("timelines").and_then(Value::as_array_mut) else {
        return;
    };
    for timeline in timelines.iter_mut().filter_map(Value::as_object_mut) {
        let mut video = timeline
            .get("video")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        for key in ["width", "height", "rateNum", "rateDen"] {
            let usable = video
                .get(key)
                .and_then(Value::as_i64)
                .is_some_and(|n| n > 0);
            if !usable && let Some(value) = shared.get(key) {
                video.insert(key.to_owned(), value.clone());
            }
        }
        if !video.is_empty() {
            timeline.insert("video".to_owned(), Value::Object(video));
        }
    }
}

/// The document at this build's shape, or `None` for one from a later
/// build.
fn migrate(document: &Value) -> Option<Map<String, Value>> {
    let mut document = document.as_object()?.clone();
    if document_version(&Value::Object(document.clone())) > DOCUMENT_VERSION {
        return None;
    }
    for migration in MIGRATIONS {
        (migration.apply)(&mut document);
    }
    Some(document)
}

/// The top-level keys the writer owns. Read, they would land in the
/// project's `extra` map and be written twice; they are the writer's to
/// produce afresh.
const WRITER_OWNED: &[&str] = &[
    "concat",
    "version",
    "name",
    "video",
    "tracks",
    "clips",
    "media",
    "fonts",
    "timelines",
    "activeTimelineId",
];

/// Rebuilds a project from a document. Returns None only when there is
/// nothing to open: a value that is not an object, a document from a later
/// build, or one with no timeline that has a lane.
pub fn from_document(document: &Value) -> Option<Project> {
    let document = migrate(document)?;
    let parsed: Project = serde_json::from_value(Value::Object(document.clone())).ok()?;
    let mut project = settle(parsed.clone())?;
    keep_unread(&document, &parsed, &mut project);
    Some(project)
}

/// Raw records this build could not read, kept in the project's `extra`
/// map and merged back into the document on write. Nothing is dropped
/// without a named note.
const UNREAD_KEY: &str = "concatUnread";

/// Raw entries the reader understood but settle dropped: matched by `id`
/// against what parsed and what survived. Entries serde never parsed are
/// left to the existing settle rules and are not re-inserted.
fn settle_dropped(raw: &[Value], parsed: &[&str], settled: &[&str]) -> Vec<Value> {
    let mut parsed_left: Vec<Option<&str>> = parsed.iter().copied().map(Some).collect();
    let mut settled_left: Vec<Option<&str>> = settled.iter().copied().map(Some).collect();
    let mut kept = Vec::new();
    for entry in raw {
        let id = entry.get("id").and_then(Value::as_str);
        let Some(position) =
            id.and_then(|id| parsed_left.iter().position(|slot| *slot == Some(id)))
        else {
            continue;
        };
        parsed_left[position] = None;
        if let Some(position) =
            id.and_then(|id| settled_left.iter().position(|slot| *slot == Some(id)))
        {
            settled_left[position] = None;
        } else {
            kept.push(entry.clone());
        }
    }
    kept
}

/// Whether a dropped clip was understood: its raw kind is the kind the
/// reader kept. An unknown kind falls back to video and is left to the old
/// settle rule instead of being written back under a wrong kind.
fn kind_known(entry: &Value, parsed: &Timeline) -> bool {
    let Some(id) = entry.get("id").and_then(Value::as_str) else {
        return false;
    };
    let Some(clip) = parsed.clips.iter().find(|clip| clip.id == id) else {
        return false;
    };
    let raw = entry.get("kind").and_then(Value::as_str).unwrap_or("video");
    serde_json::to_value(clip.kind)
        .ok()
        .and_then(|kind| kind.as_str().map(str::to_owned))
        .is_some_and(|kind| kind == raw)
}

/// Says what was kept, once per record, and returns the same entries.
fn noted(kind: &str, entries: Vec<Value>) -> Vec<Value> {
    for entry in &entries {
        let id = entry
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or("without an id");
        notes::note(&format!(
            "kept an unreadable {kind} from the project file: {id}"
        ));
    }
    entries
}

/// Keeps every raw record the settled project no longer holds, per list,
/// so a later save cannot silently shorten the project.
fn keep_unread(document: &Map<String, Value>, parsed: &Project, project: &mut Project) {
    let mut unread = Map::new();
    let mut tracks = Map::new();
    let mut clips = Map::new();

    let raw_timelines = document
        .get("timelines")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if raw_timelines.is_empty() {
        // Documents before multiple timelines kept the lanes at the top.
        if let Some(active) = project
            .timelines
            .iter()
            .find(|timeline| timeline.id == project.active_timeline_id)
        {
            let id = active.id.clone();
            let Some(parsed_active) = parsed.timelines.iter().find(|timeline| timeline.id == id)
            else {
                return;
            };
            for (key, parsed_ids, settled_ids) in [
                (
                    "tracks",
                    parsed_active
                        .tracks
                        .iter()
                        .map(|track| track.id.as_str())
                        .collect::<Vec<_>>(),
                    active
                        .tracks
                        .iter()
                        .map(|track| track.id.as_str())
                        .collect::<Vec<_>>(),
                ),
                (
                    "clips",
                    parsed_active
                        .clips
                        .iter()
                        .map(|clip| clip.id.as_str())
                        .collect::<Vec<_>>(),
                    active
                        .clips
                        .iter()
                        .map(|clip| clip.id.as_str())
                        .collect::<Vec<_>>(),
                ),
            ] {
                let raw = document
                    .get(key)
                    .and_then(Value::as_array)
                    .map(Vec::as_slice)
                    .unwrap_or(&[]);
                let mut dropped = settle_dropped(raw, &parsed_ids, &settled_ids);
                if key == "clips" {
                    dropped.retain(|entry| kind_known(entry, parsed_active));
                }
                let kept = noted(key.trim_end_matches('s'), dropped);
                if kept.is_empty() {
                    continue;
                }
                let map = if key == "tracks" {
                    &mut tracks
                } else {
                    &mut clips
                };
                map.insert(id.clone(), Value::Array(kept));
            }
        }
    } else {
        for raw in &raw_timelines {
            let Some(id) = raw.get("id").and_then(Value::as_str) else {
                continue;
            };
            let Some(kept) = project.timelines.iter().find(|timeline| timeline.id == id) else {
                continue;
            };
            let Some(parsed_timeline) = parsed.timelines.iter().find(|timeline| timeline.id == id)
            else {
                continue;
            };
            for (key, parsed_ids, kept_ids) in [
                (
                    "tracks",
                    parsed_timeline
                        .tracks
                        .iter()
                        .map(|track| track.id.as_str())
                        .collect::<Vec<_>>(),
                    kept.tracks
                        .iter()
                        .map(|track| track.id.as_str())
                        .collect::<Vec<_>>(),
                ),
                (
                    "clips",
                    parsed_timeline
                        .clips
                        .iter()
                        .map(|clip| clip.id.as_str())
                        .collect::<Vec<_>>(),
                    kept.clips
                        .iter()
                        .map(|clip| clip.id.as_str())
                        .collect::<Vec<_>>(),
                ),
            ] {
                let raw = raw
                    .get(key)
                    .and_then(Value::as_array)
                    .map(Vec::as_slice)
                    .unwrap_or(&[]);
                let mut dropped = settle_dropped(raw, &parsed_ids, &kept_ids);
                if key == "clips" {
                    dropped.retain(|entry| kind_known(entry, parsed_timeline));
                }
                let kept = noted(key.trim_end_matches('s'), dropped);
                if kept.is_empty() {
                    continue;
                }
                let map = if key == "tracks" {
                    &mut tracks
                } else {
                    &mut clips
                };
                map.insert(id.to_owned(), Value::Array(kept));
            }
        }
    }

    let parsed_media: Vec<&str> = parsed.media.iter().map(|item| item.id.as_str()).collect();
    let settled_media: Vec<&str> = project.media.iter().map(|item| item.id.as_str()).collect();
    let raw = document
        .get("media")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let media = noted(
        "media item",
        settle_dropped(raw, &parsed_media, &settled_media),
    );
    if !media.is_empty() {
        unread.insert("media".into(), Value::Array(media));
    }
    if !tracks.is_empty() {
        unread.insert("tracks".into(), Value::Object(tracks));
    }
    if !clips.is_empty() {
        unread.insert("clips".into(), Value::Object(clips));
    }
    if !unread.is_empty() {
        project
            .extra
            .insert(UNREAD_KEY.to_owned(), Value::Object(unread));
    }
}

/// Appends the unread records kept for one document list.
fn append_unread(target: &mut Value, extra: Option<&Value>) {
    if let (Some(list), Some(extra)) = (target.as_array_mut(), extra.and_then(Value::as_array)) {
        list.extend(extra.iter().cloned());
    }
}

/// Everything the derives cannot decide about a freshly parsed project;
/// see the module doc. `None` when no timeline survives.
fn settle(mut project: Project) -> Option<Project> {
    for key in WRITER_OWNED {
        project.extra.remove(*key);
    }
    project.media = project
        .media
        .into_iter()
        // An empty path is a template's placeholder, not a broken entry.
        .filter(|item| !item.id.is_empty())
        .map(MediaItem::tidy)
        .collect();
    let media: Vec<MediaItem> = project.media.clone();
    project
        .fonts
        .retain(|font| !font.family.is_empty() && !font.path.is_empty());

    let mut seen: HashSet<String> = HashSet::new();
    project.timelines = project
        .timelines
        .into_iter()
        .filter_map(|timeline| {
            let timeline = Arc::try_unwrap(timeline).unwrap_or_else(|shared| (*shared).clone());
            settle_timeline(timeline, &media)
        })
        .filter(|timeline| seen.insert(timeline.id.clone()))
        .map(Arc::new)
        .collect();
    if project.timelines.is_empty() {
        return None;
    }
    if !project
        .timelines
        .iter()
        .any(|timeline| timeline.id == project.active_timeline_id)
    {
        project.active_timeline_id = project.timelines[0].id.clone();
    }
    Some(project)
}

/// One timeline settled: lanes and clips with ids, clips on lanes that
/// exist and media that is in the bin, every number in range. `None` for
/// a timeline with no id or no lane.
fn settle_timeline(mut timeline: Timeline, media: &[MediaItem]) -> Option<Timeline> {
    if timeline.id.is_empty() {
        return None;
    }
    if timeline.name.trim().is_empty() {
        timeline.name = "Timeline".to_owned();
    }
    timeline.video = timeline.video.or(VideoSettings::default());
    let mut seen: HashSet<String> = HashSet::new();
    timeline
        .tracks
        .retain(|track| !track.id.is_empty() && seen.insert(track.id.clone()));
    if timeline.tracks.is_empty() {
        return None;
    }
    let tracks = timeline.tracks.clone();
    timeline.clips = timeline
        .clips
        .into_iter()
        .filter_map(|clip| {
            let clip = Arc::try_unwrap(clip).unwrap_or_else(|shared| (*shared).clone());
            settle_clip(clip, &tracks, media)
        })
        .map(Arc::new)
        .collect();
    Some(timeline)
}

/// One clip settled, or `None` for one with nowhere to live: no id, a
/// track that vanished, or - for the kinds that come from the bin - media
/// that is gone. Titles and layers have no media and need none.
fn settle_clip(
    mut clip: Clip,
    tracks: &[crate::model::Track],
    media: &[MediaItem],
) -> Option<Clip> {
    use crate::model::ClipKind;
    if clip.id.is_empty() {
        return None;
    }
    if !tracks.iter().any(|track| track.id == clip.track_id) {
        return None;
    }
    match clip.kind {
        ClipKind::Text
        | ClipKind::Layer
        | ClipKind::SoundLayer
        | ClipKind::Shape
        | ClipKind::Transition
        | ClipKind::ChapterOverlay => clip.media_id.clear(),
        ClipKind::Video | ClipKind::Audio | ClipKind::Image => {
            if !media.iter().any(|item| item.id == clip.media_id) {
                return None;
            }
        }
    }
    if clip.kind != ClipKind::Text {
        clip.text = None;
    }
    if clip.kind != ClipKind::Shape {
        clip.shape = None;
    }
    if clip.kind != ClipKind::ChapterOverlay {
        clip.chapter_overlay = None;
    }
    Some(clip.tidy())
}

/// Settings the host manages around the edit: the manifest's identity fields.
///
/// The frame and rate here are what a project *starts* as - the launch
/// screen's pickers, handed to the first timeline of a project that has no
/// document yet. Once there is a document, every timeline carries its own
/// (`Timeline::video`), and the ones here are not consulted again: the
/// document is the edit, and the manifest is the same file.
#[derive(Clone, Debug)]
pub struct DocumentSettings {
    /// The project's display name, written as the document's `name` field.
    pub name: String,
    /// Output frame width in pixels.
    pub width: u32,
    /// Output frame height in pixels.
    pub height: u32,
    /// Numerator of the output frame rate, e.g. 30000 for 29.97fps.
    pub rate_num: i64,
    /// Denominator of the output frame rate, e.g. 1001 for 29.97fps.
    pub rate_den: i64,
    /// What shows where no picture covers the frame; see
    /// `VideoSettings::canvas`.
    pub canvas: [u8; 4],
}

impl DocumentSettings {
    /// The frame and rate, as the first timeline of a fresh project gets
    /// them.
    pub fn video(&self) -> VideoSettings {
        VideoSettings {
            width: self.width,
            height: self.height,
            rate_num: self.rate_num,
            rate_den: self.rate_den,
            color_space: ColorSpace::Sdr,
            canvas: self.canvas,
        }
    }
}

/// Builds the full `concat.json` document.
pub fn to_document(settings: &DocumentSettings, project: &Project) -> Value {
    let active = project.active();
    let mut document = Map::new();
    document.insert("concat".into(), json!("0.1.0"));
    document.insert("version".into(), json!(DOCUMENT_VERSION));
    document.insert("name".into(), json!(settings.name));
    // The active timeline's frame, at the top level where every build has
    // read it - the same mirror `tracks` and `clips` are, and for the same
    // reader.
    document.insert(
        "video".into(),
        json!({
            "width": active.video.width,
            "height": active.video.height,
            "rateNum": active.video.rate_num,
            "rateDen": active.video.rate_den,
        }),
    );
    let unread = project
        .extra
        .get(UNREAD_KEY)
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let active_unread = |key: &str| unread.get(key).and_then(|list| list.get(&active.id));
    let mut media = serde_json::to_value(&project.media).expect("serialises");
    append_unread(&mut media, unread.get("media"));
    document.insert("media".into(), media);
    // The flat mirror of the active timeline, for builds that predate
    // multiple timelines.
    let mut tracks = serde_json::to_value(&active.tracks).expect("serialises");
    append_unread(&mut tracks, active_unread("tracks"));
    document.insert("tracks".into(), tracks);
    let mut clips = serde_json::to_value(&active.clips).expect("serialises");
    append_unread(&mut clips, active_unread("clips"));
    document.insert("clips".into(), clips);
    document.insert(
        "fonts".into(),
        serde_json::to_value(&project.fonts).expect("serialises"),
    );
    let mut timelines = serde_json::to_value(&project.timelines).expect("serialises");
    if let Some(list) = timelines.as_array_mut() {
        for timeline in list {
            let id = timeline
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            for key in ["tracks", "clips"] {
                let extra = unread.get(key).and_then(|list| list.get(&id));
                if let Some(slot) = timeline.get_mut(key) {
                    append_unread(slot, extra);
                }
            }
        }
    }
    document.insert("timelines".into(), timelines);
    document.insert("activeTimelineId".into(), json!(project.active_timeline_id));
    // Whatever a newer or a different build put at the top level, back
    // where it was; never over a field this writer owns.
    for (key, value) in &project.extra {
        if key == UNREAD_KEY {
            continue;
        }
        document.entry(key.clone()).or_insert_with(|| value.clone());
    }
    Value::Object(document)
}

#[cfg(test)]
mod key_precision_tests {
    use super::*;
    use crate::editor::Editor;
    use crate::model::{ClipKey, KeyEase, KeyProperty, ParamKey};

    #[test]
    fn documented_key_past_end_is_dropped_on_read() {
        let input = json!({
            "version": DOCUMENT_VERSION, "activeTimelineId": "TL1",
            "timelines": [{"id": "TL1", "tracks": [{"id": "T1"}], "clips": [{
                "id": "c1", "trackId": "T1", "kind": "text", "duration": 10.0,
                "text": {"content": "Out of range"},
                "keys": [{"property": "opacity", "at": 1.2, "value": 0.5}]
            }]}]
        });
        let project = from_document(&input).unwrap();
        assert!(project.active().clips[0].keys.is_empty());
    }

    #[test]
    fn current_document_dense_keys_survive_editor_save_and_reopen() {
        let keys: Vec<ClipKey> = [
            (0.5, 0.2, KeyEase::IN),
            (0.5005, 0.4, KeyEase::OUT),
            (0.501, 0.8, KeyEase::IN_OUT),
        ]
        .into_iter()
        .map(|(at, value, ease)| ClipKey {
            property: KeyProperty::Opacity,
            at,
            value,
            ease,
        })
        .collect();
        let run: Vec<ParamKey> = keys
            .iter()
            .map(|key| ParamKey {
                at: key.at,
                value: key.value,
                ease: key.ease,
            })
            .collect();
        let input = json!({
            "version": DOCUMENT_VERSION,
            "activeTimelineId": "TL1",
            "timelines": [{"id": "TL1", "tracks": [{"id": "T1"}], "clips": [{
                "id": "c1", "trackId": "T1", "kind": "text",
                "text": {"content": "Dense keys"}, "duration": 60.0,
                "keys": keys,
                "videoEffects": [{"id": "concat.mono", "keys": {"amount": run}}]
            }]}]
        });
        let check = |project: &Project| {
            let clip = &project.active().clips[0];
            assert_eq!(clip.keys, keys, "count, position, value and easing survive");
            assert_eq!(clip.video_effects[0].keys_on("amount"), run.as_slice());
        };
        check(&from_document(&input).expect("current document opens"));
        let editor = Editor::from_document(&input).expect("editor opens");
        check(editor.project());
        let settings = DocumentSettings {
            name: "Dense keys".into(),
            width: 1920,
            height: 1080,
            rate_num: 30,
            rate_den: 1,
            canvas: [0, 0, 0, 255],
        };
        let saved = editor.to_document(&settings);
        assert_eq!(saved["version"], json!(DOCUMENT_VERSION));
        check(&from_document(&saved).expect("saved document opens"));
        check(
            Editor::from_document(&saved)
                .expect("editor reopens")
                .project(),
        );
    }
}

#[cfg(test)]
mod caption_confidence_tests {
    use super::*;

    fn document() -> Value {
        json!({"version": 1, "tracks": [{"id": "T1"}], "clips": [{
            "id": "c1", "trackId": "T1", "kind": "text",
            "text": {"content": "Hello"}
        }]})
    }

    fn settings() -> DocumentSettings {
        DocumentSettings {
            name: "Captions".into(),
            width: 1920,
            height: 1080,
            rate_num: 30,
            rate_den: 1,
            canvas: [0, 0, 0, 255],
        }
    }

    #[test]
    fn caption_confidence_round_trips_and_old_documents_omit_it() {
        let old = from_document(&document()).unwrap();
        assert!(old.active().clips[0].caption_confidence.is_none());
        let saved = to_document(&settings(), &old);
        assert!(saved["clips"][0].get("captionConfidence").is_none());
        assert!(
            saved["timelines"][0]["clips"][0]
                .get("captionConfidence")
                .is_none()
        );

        let mut input = document();
        input["clips"][0]["captionConfidence"] = json!({
            "text": "Hello", "minTokenP": 0.25, "noSpeechP": 1.0
        });
        let project = from_document(&input).unwrap();
        assert!(project.active().clips[0].needs_caption_review());
        assert!(
            !project.active().clips[0]
                .extra
                .contains_key("captionConfidence")
        );
        let saved = to_document(&settings(), &project);
        assert_eq!(
            saved["clips"][0]["captionConfidence"],
            input["clips"][0]["captionConfidence"]
        );
        assert_eq!(from_document(&saved).unwrap(), project);
    }

    #[test]
    fn caption_confidence_bad_metadata_never_drops_a_valid_clip() {
        for metadata in [
            json!(null),
            json!("bad"),
            json!([]),
            json!({}),
            json!({"text":"Hello", "minTokenP":"bad", "noSpeechP":0}),
            json!({"text":"Hello", "minTokenP":0.1}),
            json!({"text":42, "minTokenP":0.1, "noSpeechP":0}),
            json!({"text":"Hello", "minTokenP":-0.1, "noSpeechP":0}),
            json!({"text":"Hello", "minTokenP":1.1, "noSpeechP":0}),
            json!({"text":"Hello", "minTokenP":0.1, "noSpeechP":-0.1}),
            json!({"text":"Hello", "minTokenP":0.1, "noSpeechP":1.1}),
            json!({"text":"Hello", "minTokenP":1e100, "noSpeechP":0}),
            json!({"text":"Hello", "minTokenP":1.00000001, "noSpeechP":0}),
            json!({"text":"Hello", "minTokenP":-1e-50, "noSpeechP":0}),
            json!({"text":"Hello", "minTokenP":0.1, "noSpeechP":1.00000001}),
            json!({"text":"Hello", "minTokenP":0.1, "noSpeechP":-1e-50}),
        ] {
            let mut input = document();
            input["clips"][0]["captionConfidence"] = metadata;
            let project = from_document(&input).expect("document survives");
            assert_eq!(project.active().clips.len(), 1);
            let clip = &project.active().clips[0];
            assert_eq!(clip.id, "c1");
            assert_eq!(clip.text.as_ref().unwrap().content, "Hello");
            assert!(clip.caption_confidence.is_none());
            assert!(!clip.needs_caption_review());
            assert!(
                to_document(&settings(), &project)["clips"][0]
                    .get("captionConfidence")
                    .is_none()
            );
        }
    }

    #[cfg(test)]
    mod durability_tests {
        use super::*;
        use serde_json::json;

        fn settings() -> DocumentSettings {
            DocumentSettings {
                name: "Durable".into(),
                width: 1920,
                height: 1080,
                rate_num: 30,
                rate_den: 1,
                canvas: [0, 0, 0, 255],
            }
        }

        fn document() -> Value {
            json!({
                "version": DOCUMENT_VERSION,
                "activeTimelineId": "TL1",
                "timelines": [{
                    "id": "TL1",
                    "tracks": [{"id": "T1"}],
                    "clips": [
                        {
                            "id": "C1", "trackId": "T1", "kind": "text",
                            "duration": 2.0, "text": {"content": "one"},
                            "futureField": 7
                        },
                        {
                            "id": "ORPHAN", "trackId": "GONE", "kind": "text",
                            "duration": 2.0, "text": {"content": "two"},
                            "futureField": 9
                        }
                    ]
                }]
            })
        }

        // spectra-scenario: project-durability / Opening keeps what this build cannot read
        // spectra-scenario: project-durability / Opening keeps what this build cannot read / Unknown fields survive a save
        // spectra-scenario: project-durability / Opening keeps what this build cannot read / A settle drop is recorded, not silent
        pub(super) fn unknown_fields_and_orphans_survive_a_save_with_a_note() {
            let project = from_document(&document()).expect("opens");
            let said = crate::notes::take();
            assert!(said.iter().any(|note| note.contains("ORPHAN")), "{said:?}");
            let saved = to_document(&settings(), &project);
            let clips = saved["timelines"][0]["clips"].as_array().expect("clips");
            assert!(
                clips
                    .iter()
                    .any(|clip| clip["id"] == "C1" && clip["futureField"] == 7)
            );
            assert!(
                clips
                    .iter()
                    .any(|clip| clip["id"] == "ORPHAN" && clip["futureField"] == 9)
            );
            let again = from_document(&saved).expect("reopens");
            let _ = crate::notes::take();
            let saved_again = to_document(&settings(), &again);
            assert!(
                saved_again["timelines"][0]["clips"]
                    .as_array()
                    .expect("clips")
                    .iter()
                    .any(|clip| clip["id"] == "ORPHAN")
            );
        }

        // spectra-scenario: project-durability / Opening keeps what this build cannot read / A newer version is refused whole
        pub(super) fn a_newer_document_version_is_refused_whole() {
            let mut newer = document();
            newer["version"] = serde_json::json!(3);
            let before = newer.clone();
            assert!(from_document(&newer).is_none());
            assert_eq!(newer, before, "the document is not changed");
        }
    }

    // spectra-scenario: project-durability / Unknown fields survive a save
    // spectra-scenario: project-durability / A settle drop is recorded, not silent
    #[test]
    fn unknown_fields_and_settle_drops_are_covered() {
        durability_tests::unknown_fields_and_orphans_survive_a_save_with_a_note();
    }

    // spectra-scenario: project-durability / A newer version is refused whole
    #[test]
    fn a_newer_version_is_refused_whole() {
        durability_tests::a_newer_document_version_is_refused_whole();
    }
}
