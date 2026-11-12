// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! `captions_add`, read and placed. Each caption is timed in timeline
//! seconds, or in source seconds of the call's media item - a transcript's
//! or an SRT's own times - and then lands where the active timeline plays
//! that moment of the footage.
//!
//! Two steps, neither of which touches a backend; the tool asks
//! `timeline.mapSourceTime` between them. [`read`] checks the whole call
//! and tells the two kinds of time apart; [`Captions::place`] turns the
//! hits the API reports into each caption's start and length. The batch
//! of titles that follows ([`Captions::batch`]) is the one `captions_add`
//! has always sent.

use concat_api::{ApiError, ErrorCode, SourceHit, SourceTimes};
use serde_json::{Map, Value, json};

/// The shortest caption placed from source times, in seconds: the GUI's
/// transcription floor, so a caption that starts in a clip's last instant
/// is still seen.
const SHORTEST: f64 = 0.2;

/// Where captions sit when the call does not say, as a fraction of frame
/// height from the centre: near the bottom.
const OFFSET_Y: f64 = 0.35;

/// The keys a caption may carry.
const KEYS: [&str; 5] = ["start", "end", "sourceStart", "sourceEnd", "text"];

/// When one caption shows, as asked.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum When {
    /// From `start` to `end`, in seconds on the timeline.
    Timeline { start: f64, end: f64 },
    /// From `start` to `end`, in seconds into the call's media item.
    Source { start: f64, end: f64 },
}

impl When {
    /// Seconds of the media item, rather than of the timeline.
    fn is_source(self) -> bool {
        matches!(self, When::Source { .. })
    }
}

/// One caption as asked.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Caption {
    /// When it shows.
    pub(crate) when: When,
    /// The words.
    pub(crate) text: String,
}

/// A `captions_add` call, checked.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Captions {
    /// The project folder, as given.
    pub(crate) path: Value,
    /// The bin item the source seconds are in: set exactly when some
    /// caption uses them.
    pub(crate) media_id: Option<String>,
    /// The captions, in the order given.
    pub(crate) captions: Vec<Caption>,
    /// The look every caption shares.
    pub(crate) style: Value,
    /// Where they sit, as a fraction of frame height from the centre.
    pub(crate) offset_y: f64,
}

/// How much later a caption's start is looked for when nothing plays it:
/// a split off the microsecond grid can leave that much of the footage
/// in neither half.
const SEAM: f64 = 1e-6;

/// Where one caption lands on the timeline, in seconds.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Span {
    pub(crate) start: f64,
    pub(crate) duration: f64,
}

fn invalid(why: &str) -> ApiError {
    ApiError::invalid(format!("invalid arguments: {why}"))
}

/// Reads and checks a whole `captions_add` call, before anything is
/// asked or applied. A key whose value is null counts as left out, at the
/// top and in each caption alike.
pub(crate) fn read(mut arguments: Value) -> Result<Captions, ApiError> {
    let fields = arguments
        .as_object_mut()
        .ok_or_else(|| invalid("the arguments are an object"))?;
    fields.retain(|_, value| !value.is_null());
    let path = fields
        .remove("path")
        .ok_or_else(|| invalid("missing field `path`"))?;
    let entries = match fields.remove("captions") {
        Some(Value::Array(entries)) if !entries.is_empty() => entries,
        _ => {
            return Err(invalid(
                "`captions` is a list of {start, end, text} or {sourceStart, sourceEnd, text}",
            ));
        }
    };
    let offset_y = match fields.remove("offsetY") {
        None => OFFSET_Y,
        Some(value) => value
            .as_f64()
            .ok_or_else(|| invalid("`offsetY` is a number"))?,
    };
    let style = match fields.remove("style") {
        None => json!({
            "fontFamily": "Hanken Grotesk",
            "fontSize": 0.04,
            "fontWeight": 600,
        }),
        // Some words' looks are about one title's words, not every
        // caption's, so a style's runs do not carry over.
        Some(Value::Object(mut style)) => {
            style.remove("runs");
            Value::Object(style)
        }
        Some(_) => return Err(invalid("`style` is an object")),
    };
    let media_id = match fields.remove("mediaId") {
        None => None,
        Some(Value::String(id)) => Some(id),
        Some(_) => return Err(invalid("`mediaId` is a media item's id, a string")),
    };
    if let Some(unknown) = fields.keys().next() {
        return Err(invalid(&format!("unknown field `{unknown}`")));
    }
    let mut captions = Vec::with_capacity(entries.len());
    for (index, entry) in entries.into_iter().enumerate() {
        let caption = caption(index, entry)?;
        if caption.when.is_source() && media_id.is_none() {
            return Err(invalid(&format!(
                "caption {index} is in source seconds, which are seconds of the media item `mediaId` names: give it"
            )));
        }
        captions.push(caption);
    }
    let sourced = captions.iter().any(|caption| caption.when.is_source());
    if media_id.is_some() && !sourced {
        return Err(invalid(
            "`mediaId` is given, but no caption is in source seconds: leave it out, or time the captions with sourceStart and sourceEnd",
        ));
    }
    Ok(Captions {
        path,
        media_id,
        captions,
        style,
        offset_y,
    })
}

/// One caption, the `index`th: exactly one complete pair of times and a
/// text, and no other key.
fn caption(index: usize, entry: Value) -> Result<Caption, ApiError> {
    let Value::Object(fields) = entry else {
        return Err(invalid(&format!(
            "caption {index} is an object: {{start, end, text}} or {{sourceStart, sourceEnd, text}}"
        )));
    };
    let fields: Map<String, Value> = fields
        .into_iter()
        .filter(|(_, value)| !value.is_null())
        .collect();
    if let Some(unknown) = fields.keys().find(|key| !KEYS.contains(&key.as_str())) {
        return Err(invalid(&format!(
            "caption {index} has an unknown field `{unknown}`: a caption is {{start, end, text}} or {{sourceStart, sourceEnd, text}}"
        )));
    }
    let Some(text) = fields.get("text").and_then(Value::as_str) else {
        return Err(invalid(&format!("caption {index} needs a text, a string")));
    };
    let has = |key: &str| fields.contains_key(key);
    let source = match (
        has("start") || has("end"),
        has("sourceStart") || has("sourceEnd"),
    ) {
        (true, false) => false,
        (false, true) => true,
        (true, true) => {
            return Err(invalid(&format!(
                "caption {index} has both timeline seconds (start, end) and source seconds (sourceStart, sourceEnd): give one pair"
            )));
        }
        (false, false) => {
            return Err(invalid(&format!(
                "caption {index} needs a start and an end: start and end in timeline seconds, or sourceStart and sourceEnd in source seconds"
            )));
        }
    };
    let (start_key, end_key) = if source {
        ("sourceStart", "sourceEnd")
    } else {
        ("start", "end")
    };
    let seconds = |key: &str, other: &str| match fields.get(key) {
        None => Err(invalid(&format!(
            "caption {index} has `{other}` without `{key}`"
        ))),
        Some(value) => value
            .as_f64()
            .ok_or_else(|| invalid(&format!("caption {index}'s `{key}` is a number of seconds"))),
    };
    let start = seconds(start_key, end_key)?;
    let end = seconds(end_key, start_key)?;
    if start < 0.0 {
        return Err(invalid(&format!(
            "caption {index}'s `{start_key}` is {start} s: a time is 0 or more"
        )));
    }
    if end <= start {
        return Err(invalid(&format!(
            "caption {index} ends at {end} s, not after its start at {start} s"
        )));
    }
    let when = if source {
        When::Source { start, end }
    } else {
        When::Timeline { start, end }
    };
    Ok(Caption {
        when,
        text: text.to_owned(),
    })
}

impl Captions {
    /// The source times to map: for each caption in source seconds, in
    /// order, its start, its end, its start a microsecond later and its end
    /// a microsecond earlier - where each is looked for when it falls in
    /// the seam a split off the microsecond grid can leave between two
    /// clips that continue each other. [`Captions::place`] takes their hits
    /// in the same order.
    pub(crate) fn source_times(&self) -> Vec<f64> {
        self.captions
            .iter()
            .filter_map(|caption| match caption.when {
                When::Source { start, end } => Some([start, end, start + SEAM, end - SEAM]),
                When::Timeline { .. } => None,
            })
            .flatten()
            .collect()
    }

    /// Where each caption lands, in order. One in timeline seconds lands
    /// where it says. One in source seconds starts at the first hit of its
    /// start whose lane is not hidden - or at its first hit, when every
    /// hit is on a hidden lane, and a microsecond later when there is none
    /// - and ends where its end plays in that same clip or later in the
    /// clip's run (the clips carrying it on without a visible cut), or a
    /// microsecond earlier when that is in the seam between two of them,
    /// or where the run ends when the footage runs past it; it lasts at
    /// least [`SHORTEST`]. A start a microsecond off can also land in
    /// another clip that begins just there: only a cut that close to the
    /// footage asked for. `hits` holds the hits of each of
    /// [`Captions::source_times`], in that order. A start that plays
    /// nowhere is `NotFound`, naming the caption and the time.
    pub(crate) fn place(&self, hits: &[Vec<SourceHit>]) -> Result<Vec<Span>, ApiError> {
        let uneven = || ApiError::failed("the source map did not answer one list of hits per time");
        let mut hits = hits.iter();
        let mut spans = Vec::with_capacity(self.captions.len());
        for (index, caption) in self.captions.iter().enumerate() {
            let span = match caption.when {
                When::Timeline { start, end } => Span {
                    start,
                    duration: end - start,
                },
                When::Source { start, .. } => {
                    let (Some(starts), Some(ends), Some(later), Some(earlier)) =
                        (hits.next(), hits.next(), hits.next(), hits.next())
                    else {
                        return Err(uneven());
                    };
                    let starts = if starts.is_empty() { later } else { starts };
                    let first = starts
                        .iter()
                        .find(|hit| !hit.hidden)
                        .or_else(|| starts.first())
                        .ok_or_else(|| {
                            ApiError::new(
                                ErrorCode::NotFound,
                                format!(
                                    "caption {index}: source time {start} s of media {:?} plays nowhere on the active timeline - cut out, or never placed there",
                                    self.media_id.as_deref().unwrap_or_default()
                                ),
                            )
                        })?;
                    // Where the end plays in the caption's clip or later in
                    // its run.
                    let along = |hit: &&SourceHit| {
                        hit.clip_id == first.clip_id
                            || (first.run.is_some()
                                && hit.run == first.run
                                && hit.timeline_time >= first.timeline_time)
                    };
                    let until = ends
                        .iter()
                        .find(along)
                        .or_else(|| earlier.iter().find(along))
                        .map_or(first.run_end.unwrap_or(first.clip_end), |hit| {
                            hit.timeline_time
                        });
                    Span {
                        start: first.timeline_time,
                        duration: (until - first.timeline_time).max(SHORTEST),
                    }
                }
            };
            spans.push(span);
        }
        if hits.next().is_some() {
            return Err(uneven());
        }
        Ok(spans)
    }

    /// `edit.apply`'s params: every caption as a title, at its span, in one
    /// batch - one undoable step - on a lane above the picture.
    pub(crate) fn batch(&self, spans: &[Span]) -> Value {
        let commands: Vec<Value> = self
            .captions
            .iter()
            .zip(spans)
            .map(|(caption, span)| {
                let mut style = self.style.clone();
                style["content"] = json!(caption.text);
                json!({
                    "op": "addTextClip",
                    "trackId": null,
                    "above": true,
                    "start": span.start,
                    "duration": span.duration,
                    "style": style,
                    "offsetY": self.offset_y,
                })
            })
            .collect();
        json!({ "path": self.path, "command": { "op": "batch", "commands": commands } })
    }
}

/// The hits in a `timeline.mapSourceTime` reply, one list per time asked.
pub(crate) fn hits_of(reply: Value) -> Result<Vec<Vec<SourceHit>>, ApiError> {
    let times: SourceTimes = serde_json::from_value(reply).map_err(|error| {
        ApiError::failed(format!("the source map's reply did not read: {error}"))
    })?;
    Ok(times.times.into_iter().map(|time| time.hits).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A hit of clip `clip`, which ends at `clip_end` s, at `time` s.
    fn hit(clip: &str, time: f64, clip_end: f64, hidden: bool) -> SourceHit {
        SourceHit {
            clip_id: clip.to_owned(),
            track_id: "t1".to_owned(),
            timeline_time: time,
            clip_start: 0.0,
            clip_end,
            hidden,
            run: None,
            run_end: None,
        }
    }

    /// The source map's example timeline: media M plays source 10..20 in
    /// clip A at 0..10, and 15..25 in B at 30..40 on the lane above. The
    /// hits of source time `source`, earliest first.
    fn a_and_b(source: f64, hidden_a: bool) -> Vec<SourceHit> {
        let mut hits = Vec::new();
        if (10.0..20.0).contains(&source) {
            hits.push(hit("A", source - 10.0, 10.0, hidden_a));
        }
        if (15.0..25.0).contains(&source) {
            hits.push(hit("B", source + 15.0, 40.0, false));
        }
        hits
    }

    fn sourced(entries: Value) -> Captions {
        read(json!({ "path": "/p", "mediaId": "M", "captions": entries })).expect("reads")
    }

    fn placed(call: &Captions, hidden_a: bool) -> Result<Vec<(f64, f64)>, ApiError> {
        let hits: Vec<Vec<SourceHit>> = call
            .source_times()
            .into_iter()
            .map(|source| a_and_b(source, hidden_a))
            .collect();
        Ok(call
            .place(&hits)?
            .into_iter()
            .map(|span| (span.start, span.start + span.duration))
            .collect())
    }

    fn refusal(arguments: Value) -> String {
        let refused = read(arguments).expect_err("refused");
        assert_eq!(refused.code, ErrorCode::Invalid, "{}", refused.message);
        assert!(
            refused.message.starts_with("invalid arguments: "),
            "{}",
            refused.message
        );
        refused.message
    }

    #[test]
    fn captions_from_source_times() {
        let call = sourced(json!([
            { "sourceStart": 17, "sourceEnd": 19, "text": "one" },
            { "sourceStart": 18, "sourceEnd": 22, "text": "two" },
        ]));
        assert_eq!(
            call.source_times(),
            [
                17.0, 19.0, 17.000_001, 18.999_999, 18.0, 22.0, 18.000_001, 21.999_999
            ]
        );
        // The second ends where A does: 22 s is only in B.
        assert_eq!(
            placed(&call, false).expect("placed"),
            [(7.0, 9.0), (8.0, 10.0)]
        );

        let spans = call.place(&[
            a_and_b(17.0, false),
            a_and_b(19.0, false),
            a_and_b(17.000_001, false),
            a_and_b(18.999_999, false),
            a_and_b(18.0, false),
            a_and_b(22.0, false),
            a_and_b(18.000_001, false),
            a_and_b(21.999_999, false),
        ]);
        let batch = call.batch(&spans.expect("placed"));
        let commands = batch["command"]["commands"].as_array().expect("commands");
        assert_eq!(batch["command"]["op"], "batch", "one undo step");
        assert_eq!(commands.len(), 2);
        assert_eq!(
            (&commands[1]["start"], &commands[1]["duration"]),
            (&json!(8.0), &json!(2.0))
        );
        assert_eq!(commands[1]["style"]["content"], "two");
    }

    #[test]
    fn a_source_time_that_was_cut_out() {
        let call = sourced(json!([
            { "sourceStart": 17, "sourceEnd": 19, "text": "kept" },
            { "sourceStart": 30, "sourceEnd": 31, "text": "cut" },
        ]));
        let refused = placed(&call, false).expect_err("nowhere");
        assert_eq!(refused.code, ErrorCode::NotFound);
        assert!(
            refused.message.contains("caption 1") && refused.message.contains("30 s"),
            "{}",
            refused.message
        );
    }

    #[test]
    fn footage_also_on_a_hidden_lane() {
        let call = sourced(json!([{ "sourceStart": 17, "sourceEnd": 19, "text": "Hi" }]));
        assert_eq!(placed(&call, true).expect("placed"), [(32.0, 34.0)]);
        // Every hit hidden: the first one, hidden or not.
        let hidden =
            |time: f64, end: f64| vec![hit("A", time, 10.0, true), hit("B", end, 40.0, true)];
        let spans = call
            .place(&[
                hidden(7.0, 32.0),
                hidden(9.0, 34.0),
                hidden(7.0, 32.0),
                hidden(9.0, 34.0),
            ])
            .expect("placed");
        assert_eq!(spans[0].start, 7.0);
    }

    /// A hit in `clip` of the run A1, A2 - a clip split at timeline 5 s,
    /// playing source 10..20 at 0 - which ends at 10 s.
    fn in_run(clip: &str, time: f64) -> SourceHit {
        SourceHit {
            run: Some("A1".to_owned()),
            run_end: Some(10.0),
            ..hit(clip, time, if clip == "A1" { 5.0 } else { 10.0 }, false)
        }
    }

    #[test]
    fn a_sentence_across_a_split() {
        let call = sourced(json!([
            { "sourceStart": 13, "sourceEnd": 17, "text": "Hi" },
            { "sourceStart": 13, "sourceEnd": 25, "text": "on" },
        ]));
        let spans = call
            .place(&[
                vec![in_run("A1", 3.0)],
                vec![in_run("A2", 7.0)],
                vec![in_run("A1", 3.000_001)],
                vec![in_run("A2", 6.999_999)],
                vec![in_run("A1", 3.0)],
                vec![],
                vec![in_run("A1", 3.000_001)],
                vec![],
            ])
            .expect("placed");
        assert_eq!(
            spans,
            [
                Span {
                    start: 3.0,
                    duration: 4.0
                },
                Span {
                    start: 3.0,
                    duration: 7.0
                }
            ],
            "it carries on into A2, and past the run's footage to its end"
        );
    }

    /// A split off the microsecond grid can leave a microsecond of the
    /// footage in neither half: a start there is looked for a microsecond
    /// later, and an end there a microsecond earlier, rather than refused
    /// or run on to the end of the run.
    #[test]
    fn a_start_or_an_end_in_the_seam_is_found_a_microsecond_off() {
        let call = sourced(json!([
            { "sourceStart": 15, "sourceEnd": 17, "text": "starts in it" },
            { "sourceStart": 13, "sourceEnd": 15, "text": "ends in it" },
        ]));
        let spans = call
            .place(&[
                vec![],
                vec![in_run("A2", 7.0)],
                vec![in_run("A2", 5.000_001)],
                vec![in_run("A2", 6.999_999)],
                vec![in_run("A1", 3.0)],
                vec![],
                vec![in_run("A1", 3.000_001)],
                vec![in_run("A1", 4.999_999)],
            ])
            .expect("placed");
        assert_eq!(spans[0].start, 5.000_001);
        assert!((spans[0].duration - 1.999_999).abs() < 1e-9, "{spans:?}");
        assert_eq!(spans[1].start, 3.0);
        assert!((spans[1].duration - 1.999_999).abs() < 1e-9, "{spans:?}");
    }

    #[test]
    fn a_caption_starting_in_a_clips_last_microsecond_still_shows() {
        let call = sourced(json!([{ "sourceStart": 19.999999, "sourceEnd": 21, "text": "Hi" }]));
        let spans = call
            .place(&[
                vec![hit("A", 9.999_999, 10.0, false)],
                vec![hit("B", 36.0, 40.0, false)],
                vec![],
                vec![hit("B", 35.999_999, 40.0, false)],
            ])
            .expect("placed");
        assert_eq!(spans[0].start, 9.999_999);
        assert_eq!(spans[0].duration, SHORTEST);
    }

    #[test]
    fn keys_left_null_count_as_left_out() {
        let call = read(json!({
            "path": "/p",
            "mediaId": null,
            "style": null,
            "offsetY": null,
            "lane": null,
            "captions": [{ "start": 1, "end": 2, "sourceStart": null, "sourceEnd": null, "text": "Hi" }],
        }))
        .expect("reads");
        assert_eq!(call.media_id, None);
        assert!(call.source_times().is_empty());
        assert_eq!(
            call.place(&[]).expect("placed"),
            [Span {
                start: 1.0,
                duration: 1.0
            }]
        );
        let refused = refusal(json!({
            "path": null,
            "captions": [{ "start": 1, "end": 2, "text": "Hi" }],
        }));
        assert!(refused.contains("missing field `path`"), "{refused}");
    }

    /// A call in timeline seconds only makes the batch it always made.
    #[test]
    fn timeline_seconds_make_the_batch_they_always_made() {
        let call = read(json!({
            "path": "/p",
            "captions": [{ "start": 0.5, "end": 2, "text": "Hi" }],
        }))
        .expect("reads");
        let spans = call.place(&[]).expect("placed");
        assert_eq!(
            call.batch(&spans),
            json!({ "path": "/p", "command": { "op": "batch", "commands": [{
                "op": "addTextClip", "trackId": null, "above": true,
                "start": 0.5, "duration": 1.5, "offsetY": 0.35,
                "style": { "fontFamily": "Hanken Grotesk", "fontSize": 0.04, "fontWeight": 600, "content": "Hi" },
            }] } })
        );
    }

    /// Some words' looks belong to one title's characters, so a style's
    /// `runs` do not carry over to every caption; the rest of it does.
    #[test]
    fn a_styles_runs_do_not_carry_over() {
        let call = read(json!({
            "path": "/p",
            "captions": [
                { "start": 0, "end": 1, "text": "Hi" },
                { "start": 1, "end": 2, "text": "there" },
            ],
            "style": {
                "color": "#ffff00",
                "runs": [{ "start": 0, "end": 2, "color": "#ff0000" }],
            },
        }))
        .expect("reads");
        let spans = call.place(&[]).expect("placed");
        let batch = call.batch(&spans);
        let commands = batch["command"]["commands"].as_array().expect("commands");
        assert_eq!(commands.len(), 2, "{batch}");
        for (command, text) in commands.iter().zip(["Hi", "there"]) {
            assert_eq!(
                command["style"],
                json!({ "color": "#ffff00", "content": text }),
                "{batch}"
            );
        }
    }

    #[test]
    fn invalid_caption_range() {
        for (entry, says) in [
            (json!({ "start": 2, "end": 1, "text": "x" }), "ends at 1 s"),
            (json!({ "start": 1, "end": 1, "text": "x" }), "ends at 1 s"),
            (json!({ "start": -1, "end": 1, "text": "x" }), "0 or more"),
            (
                json!({ "sourceStart": 5, "sourceEnd": 4, "text": "x" }),
                "ends at 4 s",
            ),
            (
                json!({ "sourceStart": -0.5, "sourceEnd": 4, "text": "x" }),
                "0 or more",
            ),
        ] {
            let message = refusal(json!({
                "path": "/p", "mediaId": "M",
                "captions": [{ "sourceStart": 1, "sourceEnd": 2, "text": "fine" }, entry],
            }));
            assert!(
                message.contains("caption 1") && message.contains(says),
                "{message}"
            );
        }
    }

    #[test]
    fn both_time_pairs_on_one_entry() {
        let message = refusal(json!({
            "path": "/p", "mediaId": "M",
            "captions": [{ "start": 1, "end": 2, "sourceStart": 3, "sourceEnd": 4, "text": "x" }],
        }));
        assert!(message.contains("caption 0"), "{message}");
        let message = refusal(json!({
            "path": "/p", "mediaId": "M",
            "captions": [{ "start": 1, "sourceEnd": 4, "text": "x" }],
        }));
        assert!(message.contains("caption 0"), "{message}");
    }

    #[test]
    fn an_unknown_key_in_an_entry() {
        let message = refusal(json!({
            "path": "/p",
            "captions": [
                { "start": 0, "end": 1, "text": "fine" },
                { "start": 1, "end": 2, "sourceTime": 5, "text": "Hi" },
            ],
        }));
        assert!(
            message.contains("`sourceTime`") && message.contains("caption 1"),
            "{message}"
        );
    }

    #[test]
    fn half_a_pair_or_none_is_refused() {
        for (entry, says) in [
            (json!({ "start": 1, "text": "x" }), "`start` without `end`"),
            (
                json!({ "sourceEnd": 2, "text": "x" }),
                "`sourceEnd` without `sourceStart`",
            ),
            (json!({ "text": "x" }), "needs a start and an end"),
            (
                json!({ "start": "1", "end": 2, "text": "x" }),
                "`start` is a number",
            ),
            (json!({ "start": 1, "end": 2 }), "needs a text"),
            (json!({ "start": 1, "end": 2, "text": 7 }), "needs a text"),
            (json!("just words"), "is an object"),
        ] {
            let message = refusal(json!({ "path": "/p", "mediaId": "M", "captions": [
                { "sourceStart": 1, "sourceEnd": 2, "text": "fine" }, entry,
            ] }));
            assert!(
                message.contains("caption 1") && message.contains(says),
                "{message}"
            );
        }
    }

    #[test]
    fn media_id_goes_with_source_seconds_and_only_with_them() {
        let message = refusal(json!({
            "path": "/p",
            "captions": [
                { "start": 0, "end": 1, "text": "fine" },
                { "sourceStart": 1, "sourceEnd": 2, "text": "x" },
            ],
        }));
        assert!(
            message.contains("caption 1") && message.contains("`mediaId`"),
            "{message}"
        );
        let message = refusal(json!({
            "path": "/p", "mediaId": "M",
            "captions": [{ "start": 0, "end": 1, "text": "x" }],
        }));
        assert!(message.contains("`mediaId`"), "{message}");
        let message = refusal(json!({
            "path": "/p", "mediaId": 7,
            "captions": [{ "sourceStart": 0, "sourceEnd": 1, "text": "x" }],
        }));
        assert!(message.contains("`mediaId`"), "{message}");
    }

    #[test]
    fn the_call_itself_is_checked() {
        assert!(
            refusal(json!({ "captions": [{ "start": 0, "end": 1, "text": "x" }] }))
                .contains("`path`")
        );
        assert!(refusal(json!({ "path": "/p", "captions": [] })).contains("`captions`"));
        assert!(
            refusal(json!({ "path": "/p", "captions": [{ "start": 0, "end": 1, "text": "x" }], "lane": 2 }))
                .contains("unknown field `lane`")
        );
        assert!(
            refusal(json!({ "path": "/p", "captions": [{ "start": 0, "end": 1, "text": "x" }], "style": "bold" }))
                .contains("`style`")
        );
        assert!(refusal(json!([1, 2])).contains("object"));
    }

    #[test]
    fn hits_answered_short_or_long_are_a_failure_not_a_misplacement() {
        let call = sourced(json!([{ "sourceStart": 17, "sourceEnd": 19, "text": "Hi" }]));
        let short = call.place(&[a_and_b(17.0, false)]).expect_err("short");
        assert_eq!(short.code, ErrorCode::Failed);
        let long = call
            .place(&[
                a_and_b(17.0, false),
                a_and_b(19.0, false),
                a_and_b(17.000_001, false),
                a_and_b(18.999_999, false),
                Vec::new(),
            ])
            .expect_err("long");
        assert_eq!(long.code, ErrorCode::Failed);
    }

    #[test]
    fn a_reply_reads_as_hits_per_time() {
        let hits = hits_of(json!({ "times": [
            { "sourceTime": 17.0, "hits": [{ "clipId": "A", "trackId": "t1", "timelineTime": 7.0,
              "clipStart": 0.0, "clipEnd": 10.0, "hidden": false }] },
            { "sourceTime": 30.0, "hits": [] },
        ] }))
        .expect("reads");
        assert_eq!(hits, [vec![hit("A", 7.0, 10.0, false)], Vec::new()]);
        assert_eq!(
            hits_of(json!({ "job": "j1" })).expect_err("not hits").code,
            ErrorCode::Failed
        );
    }
}
