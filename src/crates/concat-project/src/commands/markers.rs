// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Markers: points on a timeline's time, chapters and notes. Edited by
//! their own commands, and moved by linkage as the clips on the other
//! lanes are, so a chapter stays on the frames it was put at.

use super::*;
use crate::model::Marker;

/// Applies one of this module's commands. Any other is a routing error.
pub(super) fn apply(
    project: &mut Project,
    mint: &mut IdMint,
    command: Command,
) -> Result<Outcome, CommandError> {
    match command {
        Command::AddMarker {
            timeline_id,
            time,
            label,
            kind,
        } => {
            let timeline_id = timeline_id.unwrap_or_else(|| project.active_timeline_id.clone());
            let Some(timeline) = project
                .timelines
                .iter_mut()
                .find(|timeline| timeline.id == timeline_id)
            else {
                return Ok(Outcome::default());
            };
            let id = mint.next("mk");
            Arc::make_mut(timeline).markers.push(Marker {
                id: id.clone(),
                time: time.max(0.0),
                label,
                kind: kind.unwrap_or(MarkerKind::Chapter),
                extra: Default::default(),
            });
            Ok(Outcome {
                created_id: Some(id),
                applied: true,
            })
        }

        Command::UpdateMarker {
            marker_id,
            time,
            label,
            kind,
        } => {
            let Some((timeline, index)) = project.timelines.iter_mut().find_map(|timeline| {
                let index = timeline
                    .markers
                    .iter()
                    .position(|marker| marker.id == marker_id)?;
                Some((timeline, index))
            }) else {
                return Ok(Outcome::default());
            };
            let mut marker = timeline.markers[index].clone();
            let mut applied = false;
            if let Some(time) = time {
                applied |= assign(&mut marker.time, time.max(0.0));
            }
            if let Some(label) = label {
                applied |= assign(&mut marker.label, label);
            }
            if let Some(kind) = kind {
                applied |= assign(&mut marker.kind, kind);
            }
            if applied {
                Arc::make_mut(timeline).markers[index] = marker;
            }
            Ok(Outcome {
                created_id: None,
                applied,
            })
        }

        Command::RemoveMarkers { marker_ids } => {
            let mut applied = false;
            for timeline in &mut project.timelines {
                if timeline
                    .markers
                    .iter()
                    .any(|marker| marker_ids.contains(&marker.id))
                {
                    Arc::make_mut(timeline)
                        .markers
                        .retain(|marker| !marker_ids.contains(&marker.id));
                    applied = true;
                }
            }
            Ok(Outcome {
                created_id: None,
                applied,
            })
        }

        _ => unreachable!("commands::apply routes only this module's commands here"),
    }
}

/// Linkage for markers: called by `clips::follow_main` once it has decided
/// the main lane leads, so a marker moves as a clip on another lane that
/// starts at its time would - after an insertion, along by its length;
/// after a removal, back by what went before it, landing on the cut when it
/// was inside what went. A marker is never deleted with what it was over:
/// the chapter it starts is still there, only shorter.
pub(super) fn follow(timeline: &mut Timeline, ripple: &clips::Ripple) {
    match ripple {
        clips::Ripple::Inserted { at, length } => {
            if *length <= 0.0 {
                return;
            }
            for marker in &mut timeline.markers {
                if marker.time >= at - clips::JOIN_EPSILON {
                    marker.time += length;
                }
            }
        }
        clips::Ripple::Removed(spans) => {
            let spans: Vec<(f64, f64)> = spans.iter().copied().filter(|(s, e)| e > s).collect();
            for marker in &mut timeline.markers {
                if spans.iter().any(|&(start, _)| start < marker.time) {
                    marker.time =
                        (marker.time - clips::removed_before(&spans, marker.time)).max(0.0);
                }
            }
        }
    }
}

/// Linkage over a retimed main-lane clip, for markers: called by
/// `linked_retime::carry` once it has decided the main lane leads. A
/// marker over the clip's old span is carried with the footage it was put
/// at, as a caption there is.
pub(super) fn carry(timeline: &mut Timeline, retime: &linked_retime::Retime) {
    for marker in &mut timeline.markers {
        if let Some(time) = retime.carried_time(marker.time) {
            marker.time = time;
        }
    }
}

/// A timeline's chapters as YouTube reads them from a video's description:
/// `text` to paste, one `<stamp> <label>` line a chapter, and the same
/// chapters one by one.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Chapters {
    /// The lines, joined by newlines, with none after the last.
    pub text: String,
    /// Each chapter, in order.
    pub chapters: Vec<Chapter>,
}

/// One chapter of [`Chapters`].
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Chapter {
    /// The chapter marker.
    pub marker_id: String,
    /// Where it is, in seconds on the timeline.
    pub time: f64,
    /// `time` in whole seconds as the line writes it: `M:SS`, or `H:MM:SS`
    /// from an hour.
    pub stamp: String,
    /// Its label on one line.
    pub label: String,
}

/// Why a timeline has no chapter text.
#[derive(Clone, PartialEq, Eq, Debug, thiserror::Error)]
pub enum ChaptersError {
    /// No marker on it is a chapter.
    #[error(
        "this timeline has no chapter marker: add one at 0 s, and one where each chapter begins"
    )]
    NoChapters,
    /// YouTube reads chapters only when the first starts at 0:00.
    #[error(
        "the first chapter, {label:?}, starts at {stamp}: YouTube reads chapters only when the first starts at 0:00, so add a chapter marker at 0 s or move this one there"
    )]
    NotAtStart {
        /// The first chapter's stamp.
        stamp: String,
        /// Its label.
        label: String,
    },
}

/// The chapter markers of `timeline` in time order, as [`Chapters`]. Each
/// starts on the whole second at or before its time - a chapter that
/// started later than its words would cut them off - and notes are left
/// out.
pub fn chapters(timeline: &Timeline) -> Result<Chapters, ChaptersError> {
    let mut marks: Vec<&Marker> = timeline
        .markers
        .iter()
        .filter(|marker| marker.kind == MarkerKind::Chapter)
        .collect();
    marks.sort_by(|a, b| a.time.total_cmp(&b.time));
    let chapters: Vec<Chapter> = marks
        .into_iter()
        .map(|marker| Chapter {
            marker_id: marker.id.clone(),
            time: marker.time,
            stamp: stamp(marker.time),
            label: marker
                .label
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" "),
        })
        .collect();
    let first = chapters.first().ok_or(ChaptersError::NoChapters)?;
    if first.stamp != "0:00" {
        return Err(ChaptersError::NotAtStart {
            stamp: first.stamp.clone(),
            label: first.label.clone(),
        });
    }
    let text = chapters
        .iter()
        .map(|chapter| format!("{} {}", chapter.stamp, chapter.label))
        .collect::<Vec<_>>()
        .join("\n");
    Ok(Chapters { text, chapters })
}

/// `time` floored to whole seconds, `M:SS` below an hour and `H:MM:SS`
/// from one. The microsecond added first keeps a time a ripple left a
/// hair short of a second, 5.9999999999, on that second.
fn stamp(time: f64) -> String {
    let seconds = (time.max(0.0) + 1e-6).floor() as u64;
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours == 0 {
        format!("{minutes}:{seconds:02}")
    } else {
        format!("{hours}:{minutes:02}:{seconds:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::Editor;
    use crate::model::MarkerKind;
    use serde_json::json;

    /// An editor whose main lane holds `count` 4 s clips of one file, end
    /// to end from 0 s. Returns the clip ids too.
    fn cut(count: usize) -> (Editor, String, Vec<String>) {
        let mut editor = Editor::new();
        let media_id = editor
            .apply(Command::AddMedia {
                item: crate::commands::NewMedia {
                    path: "/talk.mp4".into(),
                    name: "talk.mp4".into(),
                    duration: Some(4.0),
                    kind: MediaKind::Video,
                    width: Some(1920),
                    height: Some(1080),
                    frame_rate: Some(30.0),
                    frame_rate_fraction: Some("30/1".into()),
                    video_codec: Some("h264".into()),
                    audio_codec: Some("aac".into()),
                    has_audio: true,
                    audio_tracks: Vec::new(),
                    origin: None,
                    color_space: Default::default(),
                },
            })
            .expect("adds")
            .created_id
            .expect("id");
        let track_id = editor.project().active().tracks[0].id.clone();
        let clips = (0..count)
            .map(|index| {
                editor
                    .apply(Command::AddClip {
                        media_id: media_id.clone(),
                        track_id: track_id.clone(),
                        start: 4.0 * index as f64,
                        ripple: false,
                    })
                    .expect("adds")
                    .created_id
                    .expect("id")
            })
            .collect();
        (editor, media_id, clips)
    }

    fn add(editor: &mut Editor, time: f64, label: &str) -> String {
        editor
            .apply(Command::AddMarker {
                timeline_id: None,
                time,
                label: label.to_owned(),
                kind: None,
            })
            .expect("adds")
            .created_id
            .expect("a marker id")
    }

    fn markers(editor: &Editor) -> Vec<(String, f64, String, MarkerKind)> {
        editor
            .project()
            .active()
            .markers
            .iter()
            .map(|marker| {
                (
                    marker.id.clone(),
                    marker.time,
                    marker.label.clone(),
                    marker.kind,
                )
            })
            .collect()
    }

    fn times(editor: &Editor) -> Vec<f64> {
        let mut times: Vec<f64> = editor
            .project()
            .active()
            .markers
            .iter()
            .map(|marker| marker.time)
            .collect();
        times.sort_by(f64::total_cmp);
        times
    }

    fn assert_times(editor: &Editor, expected: &[f64]) {
        let got = times(editor);
        assert_eq!(got.len(), expected.len(), "{got:?} vs {expected:?}");
        for (got, want) in got.iter().zip(expected) {
            assert!(
                (got - want).abs() < 1e-6,
                "{:?} vs {expected:?}",
                times(editor)
            );
        }
    }

    // Reading and writing documents.

    fn document(markers: serde_json::Value) -> serde_json::Value {
        let mut timeline = json!({
            "id": "TL1", "name": "Cut",
            "tracks": [{ "id": "T1", "visible": true, "muted": false }],
            "clips": [],
        });
        if !markers.is_null() {
            timeline["markers"] = markers;
        }
        json!({
            "name": "Old", "version": 1,
            "video": { "width": 1920, "height": 1080, "rateNum": 30, "rateDen": 1 },
            "media": [],
            "timelines": [timeline],
            "activeTimelineId": "TL1",
        })
    }

    fn settings() -> crate::doc::DocumentSettings {
        crate::doc::DocumentSettings {
            name: "Old".to_owned(),
            width: 1920,
            height: 1080,
            rate_num: 30,
            rate_den: 1,
            canvas: [0, 0, 0, 255],
        }
    }

    #[test]
    fn a_document_without_markers_opens_and_saves_without_them() {
        let editor = Editor::from_document(&document(serde_json::Value::Null)).expect("opens");
        assert!(editor.project().active().markers.is_empty());
        let saved = editor.to_document(&settings());
        let timeline = &saved["timelines"][0];
        assert!(timeline.get("markers").is_none(), "{timeline}");
        assert!(saved.get("markers").is_none(), "{saved}");
    }

    #[test]
    fn a_bad_marker_is_dropped_alone() {
        let editor = Editor::from_document(&document(json!([
            { "id": "mk1", "time": 5, "label": "Intro", "kind": "chapter" },
            { "id": "mk2", "time": "later", "label": "x" },
            { "id": "mk3", "time": -1, "label": "y" },
            { "time": 2, "label": "no id" },
        ])))
        .expect("the document still opens");
        assert_eq!(
            markers(&editor),
            vec![(
                "mk1".to_owned(),
                5.0,
                "Intro".to_owned(),
                MarkerKind::Chapter
            )]
        );
        assert_eq!(editor.project().active().tracks.len(), 1);
    }

    #[test]
    fn markers_that_are_not_a_list_read_as_none() {
        let editor = Editor::from_document(&document(json!({ "mk1": 5 }))).expect("opens");
        assert!(editor.project().active().markers.is_empty());
    }

    #[test]
    fn an_unknown_kind_reads_as_a_note_and_unknown_fields_round_trip() {
        let editor = Editor::from_document(&document(json!([
            { "id": "mk1", "time": 5, "label": "Later", "kind": "todo", "color": "#ff0000" },
        ])))
        .expect("opens");
        assert_eq!(editor.project().active().markers[0].kind, MarkerKind::Note);
        let mut doc = document(serde_json::Value::Null);
        doc["timelines"][0]["chapterStyle"] = json!("bar");
        doc["timelines"][0]["markers"] =
            json!([{ "id": "mk1", "time": 5, "label": "Later", "color": "#ff0000" }]);
        let saved = Editor::from_document(&doc)
            .expect("opens")
            .to_document(&settings());
        let timeline = &saved["timelines"][0];
        assert_eq!(
            timeline["markers"][0]["color"],
            json!("#ff0000"),
            "{timeline}"
        );
        assert_eq!(timeline["markers"][0]["time"], json!(5.0), "{timeline}");
        assert_eq!(timeline["chapterStyle"], json!("bar"), "{timeline}");
    }

    #[test]
    // spectra-scenario: timeline-markers / Save and cross-surface reopening
    fn markers_survive_a_save_and_reopen_as_a_version_two_document() {
        let mut editor = Editor::new();
        let intro = add(&mut editor, 0.0, "Intro");
        let note = editor
            .apply(Command::AddMarker {
                timeline_id: None,
                time: 4.25,
                label: "check this".to_owned(),
                kind: Some(MarkerKind::Note),
            })
            .expect("adds")
            .created_id
            .expect("a marker id");
        let before = markers(&editor);

        let written = serde_json::to_string(&editor.to_document(&settings())).expect("writes");
        let on_disk: serde_json::Value = serde_json::from_str(&written).expect("parses");
        assert_eq!(crate::document_version(&on_disk), 2, "{on_disk}");

        let reopened = Editor::from_document(&on_disk).expect("a version 2 document opens");
        assert_eq!(markers(&reopened), before);
        let ids: Vec<&str> = before.iter().map(|(id, ..)| id.as_str()).collect();
        assert!(ids.contains(&intro.as_str()) && ids.contains(&note.as_str()));
    }

    #[test]
    fn a_documents_marker_ids_are_never_minted_again() {
        let mut editor = Editor::from_document(&document(json!([
            { "id": "mk9", "time": 5, "label": "Intro", "kind": "chapter" },
        ])))
        .expect("opens");
        let id = add(&mut editor, 1.0, "New");
        assert_ne!(id, "mk9");
        assert!(id.starts_with("mk"), "{id}");
    }

    #[test]
    fn a_new_timeline_starts_without_markers() {
        let mut editor = Editor::new();
        add(&mut editor, 1.0, "Intro");
        editor.apply(Command::AddTimeline).expect("adds");
        assert!(editor.project().active().markers.is_empty());
        assert_eq!(editor.project().timelines[0].markers.len(), 1);
    }

    // Editing.

    #[test]
    fn adding_moving_and_removing_undo_and_redo() {
        let mut editor = Editor::new();
        let id = add(&mut editor, 12.0, "Part 2");
        let added = vec![(id.clone(), 12.0, "Part 2".to_owned(), MarkerKind::Chapter)];
        assert_eq!(markers(&editor), added);
        let moved = editor
            .apply(Command::UpdateMarker {
                marker_id: id.clone(),
                time: Some(20.0),
                label: None,
                kind: None,
            })
            .expect("moves");
        assert!(moved.applied);
        let after_move = vec![(id.clone(), 20.0, "Part 2".to_owned(), MarkerKind::Chapter)];
        assert_eq!(markers(&editor), after_move);
        let removed = editor
            .apply(Command::RemoveMarkers {
                marker_ids: vec![id.clone()],
            })
            .expect("removes");
        assert!(removed.applied);
        assert!(markers(&editor).is_empty());

        assert!(editor.undo());
        assert_eq!(markers(&editor), after_move, "undo of the removal");
        assert!(editor.undo());
        assert_eq!(markers(&editor), added, "undo of the move");
        assert!(editor.undo());
        assert!(markers(&editor).is_empty(), "undo of the addition");
        assert!(editor.redo());
        assert_eq!(markers(&editor), added, "redo of the addition");
        assert!(editor.redo());
        assert_eq!(markers(&editor), after_move, "redo of the move");
        assert!(editor.redo());
        assert!(markers(&editor).is_empty(), "redo of the removal");
    }

    #[test]
    fn an_update_changes_only_what_it_names() {
        let mut editor = Editor::new();
        let id = add(&mut editor, 3.0, "Intro");
        editor
            .apply(Command::UpdateMarker {
                marker_id: id.clone(),
                time: None,
                label: Some("Opening".into()),
                kind: Some(MarkerKind::Note),
            })
            .expect("updates");
        assert_eq!(
            markers(&editor),
            vec![(id, 3.0, "Opening".to_owned(), MarkerKind::Note)]
        );
    }

    #[test]
    fn a_no_op_records_no_step() {
        let mut editor = Editor::new();
        let id = add(&mut editor, 3.0, "Intro");
        assert!(editor.undo());
        assert!(editor.redo());
        let steps = |editor: &Editor| editor.can_undo();
        let before = steps(&editor);
        let same = editor
            .apply(Command::UpdateMarker {
                marker_id: id.clone(),
                time: Some(3.0),
                label: Some("Intro".into()),
                kind: Some(MarkerKind::Chapter),
            })
            .expect("tolerated");
        assert!(!same.applied);
        let unknown = editor
            .apply(Command::UpdateMarker {
                marker_id: "mk404".into(),
                time: Some(1.0),
                label: None,
                kind: None,
            })
            .expect("tolerated");
        assert!(!unknown.applied);
        let none = editor
            .apply(Command::RemoveMarkers {
                marker_ids: vec!["mk404".into()],
            })
            .expect("tolerated");
        assert!(!none.applied);
        let elsewhere = editor
            .apply(Command::AddMarker {
                timeline_id: Some("tl404".into()),
                time: 1.0,
                label: "Nowhere".into(),
                kind: None,
            })
            .expect("tolerated");
        assert!(!elsewhere.applied);
        assert!(elsewhere.created_id.is_none());
        assert_eq!(steps(&editor), before);
        assert_eq!(markers(&editor).len(), 1);
        // One undo takes off the marker: none of the no-ops left a step.
        assert!(editor.undo());
        assert!(markers(&editor).is_empty());
    }

    #[test]
    fn a_negative_time_lands_on_zero_and_a_nan_is_refused() {
        let mut editor = Editor::new();
        add(&mut editor, -3.0, "Before");
        assert_times(&editor, &[0.0]);
        let refused = editor.apply(Command::AddMarker {
            timeline_id: None,
            time: f64::NAN,
            label: "Never".into(),
            kind: None,
        });
        assert_eq!(refused, Err(CommandError::NotANumber));
        let refused = editor.apply(Command::UpdateMarker {
            marker_id: editor.project().active().markers[0].id.clone(),
            time: Some(f64::INFINITY),
            label: None,
            kind: None,
        });
        assert_eq!(refused, Err(CommandError::NotANumber));
    }

    #[test]
    fn a_marker_goes_on_the_timeline_named() {
        let mut editor = Editor::new();
        let first = editor.project().active().id.clone();
        editor.apply(Command::AddTimeline).expect("adds");
        let outcome = editor
            .apply(Command::AddMarker {
                timeline_id: Some(first.clone()),
                time: 2.0,
                label: "On the first".into(),
                kind: Some(MarkerKind::Note),
            })
            .expect("adds");
        let id = outcome.created_id.expect("id");
        assert!(editor.project().active().markers.is_empty());
        let on_first = &editor
            .project()
            .timelines
            .iter()
            .find(|timeline| timeline.id == first)
            .expect("there")
            .markers;
        assert_eq!(on_first[0].id, id);
        assert_eq!(on_first[0].kind, MarkerKind::Note);
        // Found by id wherever it is.
        let removed = editor
            .apply(Command::RemoveMarkers {
                marker_ids: vec![id],
            })
            .expect("removes");
        assert!(removed.applied);
    }

    #[test]
    fn a_marker_command_reads_from_json() {
        let command: Command = serde_json::from_value(json!({
            "op": "addMarker", "time": 1.5, "label": "Intro", "kind": "chapter", "timelineId": "TL1"
        }))
        .expect("reads");
        assert!(matches!(
            command,
            Command::AddMarker {
                kind: Some(MarkerKind::Chapter),
                ..
            }
        ));
        let command: Command = serde_json::from_value(json!({
            "op": "updateMarker", "markerId": "mk1", "time": 2
        }))
        .expect("reads");
        assert!(matches!(
            command,
            Command::UpdateMarker {
                time: Some(_),
                label: None,
                ..
            }
        ));
        let command: Command =
            serde_json::from_value(json!({ "op": "removeMarkers", "markerIds": ["mk1"] }))
                .expect("reads");
        assert!(matches!(command, Command::RemoveMarkers { .. }));
    }

    // Following the main lane.

    fn remove(editor: &mut Editor, clip_id: &str, ripple: bool) {
        let outcome = editor
            .apply(Command::RemoveClips {
                clip_ids: vec![clip_id.to_owned()],
                ripple,
            })
            .expect("removes");
        assert!(outcome.applied);
    }

    fn caption(editor: &mut Editor, start: f64, end: f64) -> String {
        editor
            .apply(Command::AddTextClip {
                track_id: None,
                above: true,
                start,
                style: None,
                duration: Some(end - start),
                offset_y: None,
            })
            .expect("adds")
            .created_id
            .expect("id")
    }

    #[test]
    fn markers_follow_a_ripple_delete_on_the_main_lane() {
        let (mut editor, _, clips) = cut(3);
        for (time, label) in [(2.0, "One"), (6.0, "Two"), (10.0, "Three")] {
            add(&mut editor, time, label);
        }
        remove(&mut editor, &clips[1], true);
        // 2 s was before the cut; 6 s was inside what went and lands on
        // the cut; 10 s was after it and moves back by 4.
        assert_times(&editor, &[2.0, 4.0, 6.0]);
        assert_eq!(markers(&editor).len(), 3, "none deleted");
        assert!(editor.undo());
        assert_times(&editor, &[2.0, 6.0, 10.0]);
    }

    #[test]
    fn a_marker_inside_a_removed_span_lands_on_the_cut_whatever_its_kind() {
        let (mut editor, _, clips) = cut(3);
        for time in [4.0, 5.0, 7.999] {
            editor
                .apply(Command::AddMarker {
                    timeline_id: None,
                    time,
                    label: "Inside".into(),
                    kind: Some(MarkerKind::Note),
                })
                .expect("adds");
        }
        remove(&mut editor, &clips[1], true);
        assert_times(&editor, &[4.0, 4.0, 4.0]);
    }

    #[test]
    fn markers_follow_an_insertion_on_the_main_lane() {
        let (mut editor, media_id, clips) = cut(2);
        add(&mut editor, 2.0, "Before");
        add(&mut editor, 6.0, "After");
        let track_id = editor
            .project()
            .active()
            .clip(&clips[0])
            .expect("there")
            .track_id
            .clone();
        editor
            .apply(Command::AddClip {
                media_id,
                track_id,
                start: 4.0,
                ripple: true,
            })
            .expect("adds");
        assert_times(&editor, &[2.0, 10.0]);
    }

    #[test]
    fn markers_follow_a_rippled_trim_and_a_freeze() {
        let (mut editor, _, clips) = cut(2);
        for time in [2.0, 3.5, 6.0] {
            add(&mut editor, time, "Mark");
        }
        editor
            .apply(Command::TrimClip {
                clip_id: clips[0].clone(),
                edge: TrimEdge::End,
                delta: -1.0,
                ripple: true,
            })
            .expect("trims");
        // 3–4 s went: 3.5 s lands on the cut at 3, 6 s moves back to 5.
        assert_times(&editor, &[2.0, 3.0, 5.0]);
        assert!(editor.undo());
        editor
            .apply(Command::FreezeFrame {
                clip_id: clips[0].clone(),
                time: 2.0,
                duration: Some(1.0),
                still: Some(crate::commands::NewMedia {
                    path: "/still.jpg".into(),
                    name: "still.jpg".into(),
                    duration: None,
                    kind: MediaKind::Image,
                    width: Some(1920),
                    height: Some(1080),
                    frame_rate: None,
                    frame_rate_fraction: None,
                    video_codec: None,
                    audio_codec: None,
                    has_audio: false,
                    audio_tracks: Vec::new(),
                    origin: None,
                    color_space: Default::default(),
                }),
            })
            .expect("freezes");
        // A second went in at 2 s: what was at or after it moves along.
        assert_times(&editor, &[3.0, 4.5, 7.0]);
    }

    #[test]
    fn a_ripple_on_another_lane_moves_no_marker() {
        let (mut editor, _, _) = cut(3);
        let first = caption(&mut editor, 0.0, 2.0);
        caption(&mut editor, 2.0, 4.0);
        add(&mut editor, 3.0, "Mark");
        add(&mut editor, 10.0, "Later");
        remove(&mut editor, &first, true);
        assert_times(&editor, &[3.0, 10.0]);
    }

    #[test]
    fn with_linkage_off_a_main_lane_ripple_moves_no_marker() {
        let (mut editor, _, clips) = cut(3);
        let timeline_id = editor.project().active().id.clone();
        editor
            .apply(Command::SetTimelineLinkage {
                timeline_id,
                on: false,
            })
            .expect("turns off");
        add(&mut editor, 6.0, "Two");
        add(&mut editor, 10.0, "Three");
        remove(&mut editor, &clips[1], true);
        assert_times(&editor, &[6.0, 10.0]);
    }

    #[test]
    fn edits_that_move_no_lane_move_no_marker() {
        let (mut editor, _, clips) = cut(3);
        add(&mut editor, 6.0, "Two");
        add(&mut editor, 10.0, "Three");
        let track_id = editor
            .project()
            .active()
            .clip(&clips[2])
            .expect("there")
            .track_id
            .clone();
        editor
            .apply(Command::MoveClips {
                moves: vec![ClipMove {
                    clip_id: clips[2].clone(),
                    start: 20.0,
                    track_id,
                }],
            })
            .expect("moves");
        remove(&mut editor, &clips[1], false);
        assert_times(&editor, &[6.0, 10.0]);
    }

    // Following a retimed main-lane clip.

    fn speed(editor: &mut Editor, clip_id: &str, speed: f64, ripple: bool) {
        editor
            .apply(Command::SetClipSpeed {
                clip_id: clip_id.to_owned(),
                speed,
                ripple,
            })
            .expect("retimes");
    }

    #[test]
    fn a_speed_up_carries_the_markers_over_the_clip() {
        let (mut editor, _, clips) = cut(2);
        add(&mut editor, 2.0, "Over");
        add(&mut editor, 6.0, "After");
        speed(&mut editor, &clips[0], 2.0, true);
        assert_times(&editor, &[1.0, 4.0]);
    }

    #[test]
    fn a_slow_down_carries_the_markers_over_the_clip() {
        let (mut editor, _, clips) = cut(2);
        add(&mut editor, 2.0, "Over");
        add(&mut editor, 6.0, "After");
        speed(&mut editor, &clips[0], 0.5, true);
        assert_times(&editor, &[4.0, 10.0]);
    }

    #[test]
    fn a_marker_on_the_old_end_ends_on_the_new_one() {
        let (mut editor, _, clips) = cut(2);
        add(&mut editor, 4.0, "Seam");
        speed(&mut editor, &clips[0], 2.0, true);
        assert_times(&editor, &[2.0]);
        assert!(editor.undo());
        speed(&mut editor, &clips[0], 0.5, true);
        assert_times(&editor, &[8.0]);
    }

    #[test]
    fn a_speed_up_that_moves_no_lane_moves_no_marker() {
        let (mut editor, _, clips) = cut(2);
        add(&mut editor, 2.0, "Over");
        add(&mut editor, 6.0, "After");
        speed(&mut editor, &clips[0], 2.0, false);
        assert_times(&editor, &[2.0, 6.0]);
    }

    #[test]
    fn a_curve_carries_the_markers_through_the_engine_map() {
        let (mut editor, _, clips) = cut(2);
        add(&mut editor, 1.0, "Early");
        add(&mut editor, 3.0, "Late");
        let before = editor
            .project()
            .active()
            .clip(&clips[0])
            .expect("there")
            .clone();
        editor
            .apply(Command::SetClipSpeedCurve {
                clip_id: clips[0].clone(),
                curve: Some(vec![
                    SpeedPoint {
                        at: 0.0,
                        speed: 1.0,
                        slope: None,
                    },
                    SpeedPoint {
                        at: 1.0,
                        speed: 3.0,
                        slope: None,
                    },
                ]),
                ripple: true,
            })
            .expect("curves");
        let after = editor
            .project()
            .active()
            .clip(&clips[0])
            .expect("there")
            .clone();
        let (old, new) = (
            crate::source_map::engine_clip(&before),
            crate::source_map::engine_clip(&after),
        );
        let expected: Vec<f64> = [1.0, 3.0]
            .into_iter()
            .map(|t| {
                let source = old
                    .source_time_at(concat_core::Rational::approximate(t).expect("a time"))
                    .expect("plays");
                new.timeline_time_of(source).expect("plays").as_f64()
            })
            .collect();
        let got = times(&editor);
        for (got, want) in got.iter().zip(&expected) {
            assert!((got - want).abs() < 1e-5, "{got} vs {want}");
        }
        assert!(got[1] < 3.0, "the curve sped the clip up: {got:?}");
    }

    // Chapter text.

    fn timeline_with(marks: &[(f64, &str, MarkerKind)]) -> Timeline {
        let mut timeline = Timeline::default();
        for (index, (time, label, kind)) in marks.iter().enumerate() {
            timeline.markers.push(Marker {
                id: format!("mk{}", index + 1),
                time: *time,
                label: (*label).to_owned(),
                kind: *kind,
                extra: Default::default(),
            });
        }
        timeline
    }

    #[test]
    fn chapters_are_the_chapter_markers_in_time_order() {
        let timeline = timeline_with(&[
            (3725.0, "Outro", MarkerKind::Chapter),
            (0.0, "Intro", MarkerKind::Chapter),
            (30.0, "Remember this", MarkerKind::Note),
            (65.4, "法則 01", MarkerKind::Chapter),
        ]);
        let chapters = chapters(&timeline).expect("chapters");
        assert_eq!(chapters.text, "0:00 Intro\n1:05 法則 01\n1:02:05 Outro");
        let ids: Vec<&str> = chapters
            .chapters
            .iter()
            .map(|c| c.marker_id.as_str())
            .collect();
        assert_eq!(ids, ["mk2", "mk4", "mk1"]);
        assert_eq!(chapters.chapters[1].time, 65.4);
        assert_eq!(chapters.chapters[1].stamp, "1:05");
    }

    #[test]
    fn stamps_floor_to_the_second() {
        for (time, expected) in [
            (0.0, "0:00"),
            (59.9999999, "1:00"),
            (605.7, "10:05"),
            (3599.4, "59:59"),
            (3600.0, "1:00:00"),
            (36000.0, "10:00:00"),
        ] {
            assert_eq!(stamp(time), expected, "{time}");
        }
    }

    #[test]
    fn chapters_at_one_time_keep_the_order_they_were_added_in() {
        let timeline = timeline_with(&[
            (0.0, "First", MarkerKind::Chapter),
            (10.0, "B", MarkerKind::Chapter),
            (10.0, "A", MarkerKind::Chapter),
        ]);
        assert_eq!(
            chapters(&timeline).expect("chapters").text,
            "0:00 First\n0:10 B\n0:10 A"
        );
    }

    #[test]
    fn a_label_is_one_line() {
        let timeline = timeline_with(&[(0.0, "  Intro\nand   hello \t", MarkerKind::Chapter)]);
        assert_eq!(
            chapters(&timeline).expect("chapters").text,
            "0:00 Intro and hello"
        );
    }

    #[test]
    fn no_chapter_at_the_start_or_none_at_all_is_refused() {
        let late = timeline_with(&[
            (4.0, "Intro", MarkerKind::Chapter),
            (0.0, "Note", MarkerKind::Note),
        ]);
        let refused = chapters(&late).expect_err("refused");
        assert_eq!(
            refused,
            ChaptersError::NotAtStart {
                stamp: "0:04".into(),
                label: "Intro".into()
            }
        );
        assert!(refused.to_string().contains("0:04"), "{refused}");
        let notes = timeline_with(&[(0.0, "Note", MarkerKind::Note)]);
        assert_eq!(chapters(&notes), Err(ChaptersError::NoChapters));
        assert_eq!(
            chapters(&Timeline::default()),
            Err(ChaptersError::NoChapters)
        );
    }

    #[test]
    fn a_chapter_a_hair_past_zero_still_starts_the_list() {
        let timeline = timeline_with(&[
            (0.4, "Intro", MarkerKind::Chapter),
            (12.0, "Next", MarkerKind::Chapter),
        ]);
        assert_eq!(
            chapters(&timeline).expect("chapters").text,
            "0:00 Intro\n0:12 Next"
        );
    }
}
