// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The chapter overlay: a clip that draws the timeline's chapters as a bar
//! along the bottom of the frame and a "N / total" badge at the top right
//! (concat-egy.5.4, D-10 (c)).
//!
//! Nothing here is stored but the look. The chapters are the timeline's
//! chapter markers, read afresh whenever the timeline is drawn, so a
//! marker moved or a cut rippled is drawn right with nothing regenerated.

use serde::{Deserialize, Serialize};

use crate::model::{Clip, ClipKind, MarkerKind, Timeline};

/// How a chapter overlay looks. Colours are `#rrggbb` or `#rrggbbaa`.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ChapterOverlayStyle {
    /// Each segment's ground.
    pub bar_color: String,
    /// Laid over the current chapter's segment.
    pub current_color: String,
    /// Fills the chapters already played and the played part of the current one.
    pub fill_color: String,
    /// The labels and the badge's words.
    pub text_color: String,
    /// The badge's plate.
    pub badge_color: String,
    /// The bar's height as a fraction of the frame's, 0.02-0.2.
    pub height: f64,
    /// Whether the badge is drawn.
    pub badge: bool,
    /// Put before the badge's numbers as written, e.g. "Chapter ".
    pub badge_prefix: String,
}

impl Default for ChapterOverlayStyle {
    fn default() -> Self {
        ChapterOverlayStyle {
            bar_color: "#00000099".to_owned(),
            current_color: "#ffffff40".to_owned(),
            fill_color: "#3b82f6".to_owned(),
            text_color: "#ffffff".to_owned(),
            badge_color: "#000000a6".to_owned(),
            height: 0.05,
            badge: true,
            badge_prefix: String::new(),
        }
    }
}

impl ChapterOverlayStyle {
    /// The thinnest bar a frame shows legibly.
    pub const MIN_HEIGHT: f64 = 0.02;
    /// The thickest: past a fifth of the frame it is no longer a bar.
    pub const MAX_HEIGHT: f64 = 0.2;

    /// The style with its numbers held to their ranges.
    pub fn tidy(mut self) -> ChapterOverlayStyle {
        self.height = if self.height.is_finite() {
            self.height.clamp(Self::MIN_HEIGHT, Self::MAX_HEIGHT)
        } else {
            ChapterOverlayStyle::default().height
        };
        self
    }
}

/// One chapter: from its marker to the next, or to the overlay's end.
#[derive(Clone, PartialEq, Debug)]
pub struct ChapterSpan {
    /// The marker's label, its white space collapsed.
    pub label: String,
    /// `timelineTime` where it starts.
    pub start: f64,
    /// `timelineTime` where the next starts, exclusive.
    pub end: f64,
}

/// Where the playhead is in the chapters.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct ChapterState {
    /// The current chapter, from 0.
    pub index: usize,
    /// How many chapters there are.
    pub total: usize,
    /// How far through the current chapter, 0..1.
    pub progress: f64,
}

/// The chapters one overlay clip draws, and the span it draws them over.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Chapters {
    /// In time order, none empty.
    pub spans: Vec<ChapterSpan>,
    /// The clip's own `[start, end)`: no frame outside it draws anything.
    pub window: (f64, f64),
}

impl Chapters {
    /// The chapters `clip` draws on `timeline`: its chapter markers in time
    /// order, the last running to the earlier of the clip's end and the
    /// latest end of the timeline's other clips. A chapter overlay that
    /// spans the cut is not moved by a ripple; the footage's end is.
    pub fn of(timeline: &Timeline, clip: &Clip) -> Chapters {
        let clip_end = clip.start + clip.duration;
        let content_end = timeline
            .clips
            .iter()
            .filter(|other| other.kind != ClipKind::ChapterOverlay)
            .map(|other| other.start + other.duration)
            .reduce(f64::max)
            .unwrap_or(clip_end);
        let end = clip_end.min(content_end);
        let mut marks: Vec<(f64, String)> = timeline
            .markers
            .iter()
            .filter(|marker| marker.kind == MarkerKind::Chapter && marker.time < end)
            .map(|marker| {
                let label = marker
                    .label
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ");
                (marker.time, label)
            })
            .collect();
        marks.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut spans = Vec::with_capacity(marks.len());
        for (index, (start, label)) in marks.iter().enumerate() {
            let next = marks.get(index + 1).map_or(end, |(time, _)| *time);
            if next > *start {
                spans.push(ChapterSpan {
                    label: label.clone(),
                    start: *start,
                    end: next,
                });
            }
        }
        Chapters {
            spans,
            window: (clip.start, clip_end),
        }
    }

    /// The current chapter at `timelineTime` `t`: the one whose span holds
    /// it, half open, so a frame on a marker is the chapter it starts.
    /// None outside the clip, before the first chapter and past the end.
    pub fn at(&self, t: f64) -> Option<ChapterState> {
        if t < self.window.0 || t >= self.window.1 {
            return None;
        }
        let index = self
            .spans
            .iter()
            .position(|span| span.start <= t && t < span.end)?;
        let span = &self.spans[index];
        Some(ChapterState {
            index,
            total: self.spans.len(),
            progress: (t - span.start) / (span.end - span.start),
        })
    }

    /// Chapter `index`'s segment as fractions of the frame's width, left
    /// and right: its share of the time from the first chapter to the end.
    pub fn segment(&self, index: usize) -> (f64, f64) {
        let (Some(first), Some(last)) = (self.spans.first(), self.spans.last()) else {
            return (0.0, 0.0);
        };
        let whole = last.end - first.start;
        let span = &self.spans[index];
        (
            (span.start - first.start) / whole,
            (span.end - first.start) / whole,
        )
    }
}

/// The badge's words: the prefix, the chapter's number from 1 padded with
/// zeros to as many digits as the total has, a slash and the total.
pub fn badge_text(prefix: &str, number: usize, total: usize) -> String {
    let digits = total.to_string().len();
    format!("{prefix}{number:0digits$} / {total}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Command;
    use crate::commands::{ClipPatch, NewMedia};
    use crate::editor::Editor;
    use crate::model::MediaKind;
    use serde_json::json;

    fn spans(chapters: &Chapters) -> Vec<(f64, f64)> {
        chapters
            .spans
            .iter()
            .map(|span| (span.start, span.end))
            .collect()
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    /// An editor whose main lane holds `count` 4 s clips end to end from
    /// 0 s, and the main lane's id.
    fn cut(count: usize) -> (Editor, String, Vec<String>) {
        let mut editor = Editor::new();
        let media_id = editor
            .apply(Command::AddMedia {
                item: NewMedia {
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
        (editor, track_id, clips)
    }

    fn marker(editor: &mut Editor, time: f64, label: &str, kind: MarkerKind) -> String {
        editor
            .apply(Command::AddMarker {
                timeline_id: None,
                time,
                label: label.to_owned(),
                kind: Some(kind),
            })
            .expect("adds")
            .created_id
            .expect("a marker id")
    }

    fn overlay(editor: &mut Editor) -> String {
        editor
            .apply(Command::AddChapterOverlayClip {
                track_id: None,
                start: None,
                duration: None,
                style: None,
                name: None,
            })
            .expect("adds")
            .created_id
            .expect("a clip id")
    }

    fn chapters_of(editor: &Editor, clip_id: &str) -> Chapters {
        let timeline = editor.project().active();
        Chapters::of(timeline, timeline.clip(clip_id).expect("the overlay"))
    }

    /// A timeline whose other clips end at `content_end`, with chapter
    /// markers at `times`, and an overlay over `window`.
    fn layout(times: &[f64], content_end: f64, window: (f64, f64)) -> Chapters {
        let mut timeline = Timeline::default();
        let mut footage = Clip::blank("c1", "T1", ClipKind::Video, "a", 0.0, content_end);
        footage.media_id = "m1".into();
        let overlay = Clip::blank(
            "c2",
            "T2",
            ClipKind::ChapterOverlay,
            "Chapters",
            window.0,
            window.1 - window.0,
        );
        timeline.clips = vec![
            std::sync::Arc::new(footage),
            std::sync::Arc::new(overlay.clone()),
        ];
        timeline.markers = times
            .iter()
            .enumerate()
            .map(|(index, time)| crate::model::Marker {
                id: format!("mk{index}"),
                time: *time,
                label: format!("chapter {index}"),
                kind: MarkerKind::Chapter,
                extra: Default::default(),
            })
            .collect();
        Chapters::of(&timeline, &overlay)
    }

    #[test]
    fn the_spans_follow_the_chapter_markers_and_end_with_the_footage() {
        type Span = (f64, f64);
        type Case<'a> = (&'a [f64], f64, Span, &'a [Span]);
        let table: [Case<'_>; 4] = [
            (
                &[0.0, 3.0, 9.0],
                12.0,
                (0.0, 20.0),
                &[(0.0, 3.0), (3.0, 9.0), (9.0, 12.0)],
            ),
            (
                &[2.0, 2.0, 6.0],
                10.0,
                (0.0, 10.0),
                &[(2.0, 6.0), (6.0, 10.0)],
            ),
            (
                &[0.0, 4.0, 15.0],
                12.0,
                (0.0, 12.0),
                &[(0.0, 4.0), (4.0, 12.0)],
            ),
            (&[], 12.0, (0.0, 12.0), &[]),
        ];
        for (times, content_end, window, expected) in table {
            assert_eq!(
                spans(&layout(times, content_end, window)),
                expected,
                "{times:?} over {window:?}"
            );
        }
    }

    #[test]
    fn segments_are_each_chapters_share_of_the_bar() {
        let chapters = layout(&[0.0, 3.0, 9.0], 12.0, (0.0, 20.0));
        let segments: Vec<(f64, f64)> = (0..3).map(|index| chapters.segment(index)).collect();
        assert_eq!(segments, vec![(0.0, 0.25), (0.25, 0.75), (0.75, 1.0)]);
    }

    #[test]
    fn the_current_chapter_starts_on_its_marker() {
        let chapters = layout(&[0.0, 3.0, 9.0], 12.0, (0.0, 20.0));
        let at = |t| {
            chapters
                .at(t)
                .map(|state| (state.index, state.total, state.progress))
        };
        assert_eq!(at(0.0), Some((0, 3, 0.0)));
        assert_eq!(
            at(3.0),
            Some((1, 3, 0.0)),
            "a frame on a marker is the new chapter"
        );
        assert_eq!(at(6.0), Some((1, 3, 0.5)));
        let (index, _, progress) = at(11.4).expect("in the last chapter");
        assert!(index == 2 && close(progress, 0.8), "{progress}");
        assert_eq!(at(12.0), None, "past the footage's end");
        assert_eq!(at(-1.0), None);
    }

    #[test]
    fn nothing_is_current_before_the_first_chapter_or_outside_the_clip() {
        let late = layout(&[2.0, 6.0], 10.0, (0.0, 10.0));
        assert_eq!(late.at(1.0), None);
        assert_eq!(late.at(2.0).map(|state| state.index), Some(0));
        let short = layout(&[0.0, 6.0], 10.0, (1.0, 5.0));
        assert_eq!(short.at(0.5), None, "before the clip");
        assert_eq!(short.at(5.0), None, "the clip's end is exclusive");
        assert_eq!(short.at(4.0).map(|state| state.index), Some(0));
    }

    #[test]
    fn no_chapter_markers_draw_no_chapter() {
        let none = layout(&[], 12.0, (0.0, 12.0));
        assert!(none.spans.is_empty());
        assert_eq!(none.at(3.0), None);
        assert_eq!(none.segment(0), (0.0, 0.0));
    }

    #[test]
    fn a_note_is_not_a_chapter_and_labels_are_collapsed() {
        let (mut editor, _, _) = cut(3);
        marker(&mut editor, 0.0, "開場", MarkerKind::Chapter);
        marker(&mut editor, 5.0, "check   this", MarkerKind::Note);
        marker(&mut editor, 8.0, "Prompt\n tips", MarkerKind::Chapter);
        let clip_id = overlay(&mut editor);
        let chapters = chapters_of(&editor, &clip_id);
        assert_eq!(spans(&chapters), vec![(0.0, 8.0), (8.0, 12.0)]);
        let labels: Vec<&str> = chapters
            .spans
            .iter()
            .map(|span| span.label.as_str())
            .collect();
        assert_eq!(labels, vec!["開場", "Prompt tips"]);
        assert_eq!(chapters.at(6.0).map(|state| state.index), Some(0));
    }

    #[test]
    fn the_badge_pads_its_number_to_the_totals_digits() {
        assert_eq!(badge_text("法則 ", 1, 10), "法則 01 / 10");
        assert_eq!(badge_text("Chapter ", 3, 8), "Chapter 3 / 8");
        assert_eq!(badge_text("", 3, 8), "3 / 8");
        assert_eq!(badge_text("", 7, 120), "007 / 120");
    }

    #[test]
    fn a_marker_moved_changes_the_chapter_at_the_same_time() {
        let (mut editor, _, _) = cut(3);
        marker(&mut editor, 0.0, "Intro", MarkerKind::Chapter);
        let middle = marker(&mut editor, 6.0, "Middle", MarkerKind::Chapter);
        let clip_id = overlay(&mut editor);
        assert_eq!(
            chapters_of(&editor, &clip_id).at(5.0).map(|s| s.index),
            Some(0)
        );
        editor
            .apply(Command::UpdateMarker {
                marker_id: middle,
                time: Some(4.0),
                label: None,
                kind: None,
            })
            .expect("moves");
        let moved = chapters_of(&editor, &clip_id);
        assert_eq!(
            moved.at(5.0).map(|s| (s.index, s.progress)),
            Some((1, 0.125))
        );
        editor.undo();
        assert_eq!(
            chapters_of(&editor, &clip_id).at(5.0).map(|s| s.index),
            Some(0)
        );
    }

    #[test]
    fn a_chapter_added_or_removed_changes_the_count() {
        let (mut editor, _, _) = cut(3);
        marker(&mut editor, 0.0, "Intro", MarkerKind::Chapter);
        let clip_id = overlay(&mut editor);
        assert_eq!(
            chapters_of(&editor, &clip_id).at(9.0).map(|s| s.total),
            Some(1)
        );
        let late = marker(&mut editor, 8.0, "Late", MarkerKind::Chapter);
        let added = chapters_of(&editor, &clip_id).at(9.0).expect("a chapter");
        assert_eq!((added.index, added.total), (1, 2));
        editor
            .apply(Command::RemoveMarkers {
                marker_ids: vec![late],
            })
            .expect("removes");
        assert_eq!(
            chapters_of(&editor, &clip_id).at(9.0).map(|s| s.total),
            Some(1)
        );
    }

    #[test]
    fn a_ripple_delete_on_the_main_lane_moves_the_chapters_under_the_overlay() {
        let (mut editor, _, clips) = cut(3);
        marker(&mut editor, 0.0, "Intro", MarkerKind::Chapter);
        marker(&mut editor, 8.0, "End", MarkerKind::Chapter);
        let clip_id = overlay(&mut editor);
        let before = chapters_of(&editor, &clip_id);
        assert_eq!(spans(&before), vec![(0.0, 8.0), (8.0, 12.0)]);
        assert_eq!(before.at(5.0).map(|s| s.index), Some(0));
        editor
            .apply(Command::RemoveClips {
                clip_ids: vec![clips[1].clone()],
                ripple: true,
            })
            .expect("removes");
        let after = chapters_of(&editor, &clip_id);
        let overlay = editor.project().active().clip(&clip_id).expect("kept");
        assert!(
            close(overlay.start, 0.0) && close(overlay.duration, 8.0),
            "the stored overlay ends with the remaining picture"
        );
        assert_eq!(
            spans(&after),
            vec![(0.0, 4.0), (4.0, 8.0)],
            "the footage's end bounds it"
        );
        assert_eq!(
            after.at(5.0).map(|s| (s.index, s.progress)),
            Some((1, 0.25))
        );
        assert_eq!(after.at(9.0), None, "past the footage nothing is drawn");
        assert_eq!(editor.project().active().duration(), 8.0);
    }

    fn alter_document(editor: &Editor, change: impl FnOnce(&mut serde_json::Value)) -> Editor {
        let mut document = editor.to_document(&settings());
        change(&mut document["timelines"][0]);
        Editor::from_document(&document).expect("fixture opens")
    }

    fn remove(editor: &mut Editor, ids: Vec<String>, ripple: bool) {
        editor
            .apply(Command::RemoveClips {
                clip_ids: ids,
                ripple,
            })
            .expect("removes");
    }

    fn assert_round_trip(editor: &Editor) {
        let saved = editor.to_document(&settings());
        let reopened = Editor::from_document(&saved).expect("reopens");
        assert_eq!(reopened.project(), editor.project());
    }

    #[test]
    // spectra-scenario: chapter-overlays / Main-lane ripple deletion shortens stored overlays
    // spectra-scenario: chapter-overlays / Main-lane ripple deletion shortens stored overlays / Caps do not extend short overlays
    // spectra-scenario: chapter-overlays / Save and reopen preserves the adjustment
    fn deletion_caps_shifted_spans_without_extending_them_and_is_one_history_step() {
        for (start, duration, expected) in [
            (0.0, 12.0, Some(8.0)),
            (0.0, 6.0, Some(6.0)),
            (13.0, 3.0, None),
        ] {
            let (mut editor, _, clips) = cut(3);
            marker(&mut editor, 8.0, "Chapter", MarkerKind::Chapter);
            let id = overlay(&mut editor);
            let mut editor = alter_document(&editor, |timeline| {
                let clip = timeline["clips"]
                    .as_array_mut()
                    .unwrap()
                    .iter_mut()
                    .find(|c| c["id"] == id)
                    .unwrap();
                clip["start"] = json!(start);
                clip["duration"] = json!(duration);
            });
            let before = editor.project().clone();
            remove(&mut editor, vec![clips[1].clone()], true);
            let actual = editor.project().active().clip(&id);
            assert_eq!(actual.map(|c| c.duration), expected);
            if let Some(clip) = actual {
                assert_eq!(clip.start, start);
            }
            let after = editor.project().clone();
            assert_round_trip(&editor);
            assert!(editor.undo());
            assert_eq!(editor.project(), &before);
            assert_round_trip(&editor);
            assert!(editor.redo());
            assert_eq!(editor.project(), &after);
        }
    }

    #[test]
    // spectra-scenario: chapter-overlays / All main pictures removed with undo
    // spectra-scenario: chapter-overlays / Save and reopen preserves the adjustment
    fn deleting_all_main_pictures_does_not_promote_an_upper_image() {
        let (mut editor, _, clips) = cut(3);
        let id = overlay(&mut editor);
        marker(&mut editor, 8.0, "Chapter", MarkerKind::Chapter);
        let mut editor = alter_document(&editor, |timeline| {
            let list = timeline["clips"].as_array_mut().unwrap();
            let mut image = list[0].clone();
            image["id"] = json!("upper-image");
            image["kind"] = json!("image");
            image["trackId"] = list.last().unwrap()["trackId"].clone();
            image["start"] = json!(20.0);
            list.push(image);
        });
        let before = editor.project().clone();
        remove(&mut editor, clips, true);
        assert!(editor.project().active().clip(&id).is_none());
        assert!(editor.project().active().clip("upper-image").is_some());
        let after = editor.project().clone();
        assert_round_trip(&editor);
        assert!(editor.undo());
        assert_eq!(editor.project(), &before);
        assert!(editor.redo());
        assert_eq!(editor.project(), &after);
    }

    #[test]
    fn image_removal_caps_to_pictures_not_later_audio_or_upper_pictures() {
        let (mut editor, main, clips) = cut(3);
        let id = overlay(&mut editor);
        let mut editor = alter_document(&editor, |timeline| {
            let list = timeline["clips"].as_array_mut().unwrap();
            for clip in list.iter_mut().filter(|clip| clip["trackId"] == main) {
                clip["kind"] = json!("image");
            }
            let mut audio = list[0].clone();
            audio["id"] = json!("audio");
            audio["kind"] = json!("audio");
            audio["start"] = json!(20.0);
            let mut upper = list[0].clone();
            upper["id"] = json!("upper");
            upper["trackId"] = list.last().unwrap()["trackId"].clone();
            upper["start"] = json!(24.0);
            list.extend([audio, upper]);
        });
        let mut expected_audio = editor.project().active().clip("audio").unwrap().clone();
        expected_audio.start = 16.0;
        let mut expected_upper = editor.project().active().clip("upper").unwrap().clone();
        expected_upper.start = 20.0;
        remove(&mut editor, vec![clips[1].clone()], true);
        let timeline = editor.project().active();
        assert_eq!(timeline.clip(&id).unwrap().duration, 8.0);
        assert_eq!(timeline.clip("audio"), Some(&expected_audio));
        assert_eq!(timeline.clip("upper"), Some(&expected_upper));
    }

    #[test]
    // spectra-scenario: chapter-overlays / Non-triggering edits retain prior behavior
    fn non_triggering_deletions_do_not_cap_overlays() {
        for case in [
            "linkage-off",
            "ripple-off",
            "nonmain",
            "unknown",
            "empty",
            "nonpicture",
        ] {
            let (mut editor, main, clips) = cut(3);
            let id = overlay(&mut editor);
            let mut editor = alter_document(&editor, |timeline| {
                if case == "linkage-off" {
                    timeline["linkage"] = json!(false);
                }
                let list = timeline["clips"].as_array_mut().unwrap();
                let mut extra = list[0].clone();
                extra["id"] = json!("extra");
                extra["start"] = json!(12.0);
                if case == "nonpicture" {
                    extra["kind"] = json!("audio");
                    extra["trackId"] = json!(main);
                } else {
                    extra["trackId"] = list.last().unwrap()["trackId"].clone();
                }
                list.push(extra);
            });
            let ids = match case {
                "nonmain" | "nonpicture" => vec!["extra".into()],
                "unknown" => vec!["missing".into()],
                "empty" => vec![],
                _ => vec![clips[1].clone()],
            };
            let before = editor.project().active().clip(&id).unwrap().clone();
            remove(&mut editor, ids, case != "ripple-off");
            assert_eq!(editor.project().active().clip(&id), Some(&before), "{case}");
        }
    }

    #[test]
    fn split_overlays_are_capped_after_multitrack_shifts() {
        let (mut editor, _, clips) = cut(3);
        let id = overlay(&mut editor);
        editor
            .apply(Command::SplitClips {
                clip_ids: vec![id.clone()],
                time: 5.0,
            })
            .unwrap();
        let tail = editor
            .project()
            .active()
            .clips
            .iter()
            .find(|c| c.kind == ClipKind::ChapterOverlay && c.id != id)
            .unwrap()
            .id
            .clone();
        let mut editor = alter_document(&editor, |timeline| {
            let list = timeline["clips"].as_array_mut().unwrap();
            let mut extra = list[0].clone();
            extra["id"] = json!("extra");
            extra["trackId"] = list.last().unwrap()["trackId"].clone();
            extra["duration"] = json!(1.0);
            list.push(extra);
        });
        remove(&mut editor, vec![clips[1].clone(), "extra".into()], true);
        let timeline = editor.project().active();
        let head = timeline.clip(&id).unwrap();
        let tail = timeline.clip(&tail).unwrap();
        assert_eq!((head.start, head.duration), (0.0, 5.0));
        assert_eq!((tail.start, tail.duration), (4.0, 4.0));
        assert_eq!(head.chapter_overlay, tail.chapter_overlay);
    }

    #[test]
    fn the_minimum_span_is_kept_but_a_smaller_span_is_removed() {
        let min = crate::model::ranges::MIN_CLIP_DURATION;
        for end in [min, min / 2.0] {
            let (mut editor, _, clips) = cut(3);
            let id = overlay(&mut editor);
            let mut editor = alter_document(&editor, |timeline| {
                // End at min, then start the overlay halfway through it for the short case.
                timeline["clips"][0]["duration"] = json!(min);
                let clip = timeline["clips"]
                    .as_array_mut()
                    .unwrap()
                    .iter_mut()
                    .find(|c| c["id"] == id)
                    .unwrap();
                clip["start"] = json!(min - end);
            });
            remove(&mut editor, clips[1..].to_vec(), true);
            let actual = editor.project().active().clip(&id);
            if end == min {
                assert_eq!(actual.unwrap().duration, min);
            } else {
                assert!(actual.is_none());
            }
        }
    }

    #[test]
    fn capping_uses_end_trim_key_windows_and_keeps_fades() {
        let (mut editor, _, clips) = cut(3);
        let id = overlay(&mut editor);
        let mut editor = alter_document(&editor, |timeline| {
            let clip = timeline["clips"]
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .find(|c| c["id"] == id)
                .unwrap();
            clip["fadeIn"] = json!(2.0);
            clip["fadeOut"] = json!(10.0);
            clip["keys"] = json!([
                {"property":"opacity", "at":0.0, "value":0.0, "ease":"linear"},
                {"property":"opacity", "at":0.5, "value":0.6, "ease":"linear"},
                {"property":"opacity", "at":1.0, "value":1.0, "ease":"linear"}
            ]);
        });
        let mut expected = editor.project().active().clip(&id).unwrap().clone();
        assert_eq!(expected.keys.len(), 3);
        expected.duration = 8.0;
        expected.rewindow_keys_with_tolerance(
            12.0,
            0.0,
            8.0,
            crate::model::KeyTolerance::new(12.0, editor.project().active().video.rate()),
        );
        remove(&mut editor, vec![clips[1].clone()], true);
        assert_eq!(editor.project().active().clip(&id), Some(&expected));
        assert_eq!((expected.fade_in, expected.fade_out), (2.0, 10.0));
        assert!(expected.keys.iter().any(|key| close(key.at, 0.75)));
        assert_round_trip(&editor);
    }

    #[test]
    fn a_style_is_held_to_its_ranges() {
        let wild = ChapterOverlayStyle {
            height: 3.0,
            ..ChapterOverlayStyle::default()
        };
        assert_eq!(wild.tidy().height, ChapterOverlayStyle::MAX_HEIGHT);
        let thin = ChapterOverlayStyle {
            height: 0.0,
            ..ChapterOverlayStyle::default()
        };
        assert_eq!(thin.tidy().height, ChapterOverlayStyle::MIN_HEIGHT);
        let style: ChapterOverlayStyle =
            serde_json::from_value(json!({ "badgePrefix": "Chapter " })).expect("parses");
        assert_eq!(
            style,
            ChapterOverlayStyle {
                badge_prefix: "Chapter ".into(),
                ..ChapterOverlayStyle::default()
            }
        );
    }

    #[test]
    fn the_patch_replaces_an_overlays_look_and_no_other_clips() {
        let (mut editor, _, clips) = cut(1);
        let clip_id = overlay(&mut editor);
        let look = ChapterOverlayStyle {
            badge_prefix: "Chapter ".into(),
            height: 9.0,
            ..ChapterOverlayStyle::default()
        };
        let patch = |clip_id: &str| Command::UpdateClip {
            clip_id: clip_id.to_owned(),
            patch: ClipPatch {
                chapter_overlay: Some(look.clone()),
                ..ClipPatch::default()
            },
        };
        assert!(editor.apply(patch(&clip_id)).expect("applies").applied);
        let style = editor
            .project()
            .active()
            .clip(&clip_id)
            .and_then(|clip| clip.chapter_overlay.clone())
            .expect("styled");
        assert_eq!(style.badge_prefix, "Chapter ");
        assert_eq!(style.height, ChapterOverlayStyle::MAX_HEIGHT, "tidied");
        assert!(!editor.apply(patch(&clips[0])).expect("applies").applied);
        assert!(
            editor
                .project()
                .active()
                .clip(&clips[0])
                .expect("kept")
                .chapter_overlay
                .is_none()
        );
        editor.undo();
        assert_eq!(
            editor
                .project()
                .active()
                .clip(&clip_id)
                .and_then(|clip| clip.chapter_overlay.clone()),
            Some(ChapterOverlayStyle::default())
        );
    }

    #[test]
    fn it_is_placed_over_the_picture_across_the_edit() {
        let (mut editor, main, _) = cut(3);
        let clip_id = overlay(&mut editor);
        let timeline = editor.project().active();
        let clip = timeline.clip(&clip_id).expect("placed");
        assert_eq!(clip.kind, ClipKind::ChapterOverlay);
        assert!(close(clip.start, 0.0) && close(clip.duration, 12.0));
        assert_ne!(clip.track_id, main, "over the footage");
        assert_eq!(clip.chapter_overlay, Some(ChapterOverlayStyle::default()));
        assert_eq!(clip.name, "Chapters");
        assert_eq!(
            timeline.background_lane(),
            Some(main.as_str()),
            "never the main lane"
        );
        editor.undo();
        assert!(
            editor.project().active().clip(&clip_id).is_none(),
            "one undo"
        );
    }

    #[test]
    fn on_an_empty_timeline_it_runs_five_seconds() {
        let mut editor = Editor::new();
        let clip_id = overlay(&mut editor);
        let clip = editor.project().active().clip(&clip_id).expect("placed");
        assert!(close(clip.duration, 5.0), "{}", clip.duration);
    }

    #[test]
    fn a_gone_track_and_a_nan_are_refused() {
        let (mut editor, _, _) = cut(1);
        let before = editor.project().clone();
        let gone = Command::AddChapterOverlayClip {
            track_id: Some("nope".into()),
            start: None,
            duration: None,
            style: None,
            name: None,
        };
        assert_eq!(
            editor.apply(gone).expect_err("refused"),
            crate::CommandError::TrackGone
        );
        let nan = Command::AddChapterOverlayClip {
            track_id: None,
            start: Some(f64::NAN),
            duration: None,
            style: None,
            name: None,
        };
        assert_eq!(
            editor.apply(nan).expect_err("refused"),
            crate::CommandError::NotANumber
        );
        assert_eq!(editor.project(), &before);
    }

    #[test]
    // spectra-scenario: chapter-overlays / Split keeps the look
    fn a_split_gives_two_overlays_with_one_look() {
        let (mut editor, _, _) = cut(3);
        let clip_id = overlay(&mut editor);
        editor
            .apply(Command::SplitClips {
                clip_ids: vec![clip_id.clone()],
                time: 5.0,
            })
            .expect("splits");
        let halves: Vec<&Clip> = editor
            .project()
            .active()
            .clips
            .iter()
            .filter(|clip| clip.kind == ClipKind::ChapterOverlay)
            .map(|clip| clip.as_ref())
            .collect();
        assert_eq!(halves.len(), 2);
        assert_eq!(halves[0].chapter_overlay, halves[1].chapter_overlay);
    }

    // Reading and writing documents.

    fn settings() -> crate::doc::DocumentSettings {
        crate::doc::DocumentSettings {
            name: "Cut".to_owned(),
            width: 1920,
            height: 1080,
            rate_num: 30,
            rate_den: 1,
            canvas: [0, 0, 0, 255],
        }
    }

    #[test]
    fn a_document_without_the_kind_saves_as_it_did() {
        let (mut editor, _, _) = cut(2);
        marker(&mut editor, 0.0, "Intro", MarkerKind::Chapter);
        let saved = editor.to_document(&settings());
        let reopened = Editor::from_document(&saved).expect("opens");
        assert_eq!(reopened.to_document(&settings()), saved);
        assert!(!saved.to_string().contains("chapterOverlay"), "{saved}");
        assert_eq!(crate::document_version(&saved), 2);
    }

    #[test]
    fn the_kind_and_its_look_round_trip() {
        let (mut editor, _, _) = cut(1);
        let clip_id = overlay(&mut editor);
        let look = ChapterOverlayStyle {
            badge_prefix: "法則 ".into(),
            fill_color: "#ff0000".into(),
            ..ChapterOverlayStyle::default()
        };
        editor
            .apply(Command::UpdateClip {
                clip_id: clip_id.clone(),
                patch: ClipPatch {
                    chapter_overlay: Some(look.clone()),
                    ..ClipPatch::default()
                },
            })
            .expect("applies");
        let saved = editor.to_document(&settings());
        let entry = saved["timelines"][0]["clips"]
            .as_array()
            .expect("clips")
            .iter()
            .find(|clip| clip["id"] == json!(clip_id))
            .expect("saved");
        assert_eq!(entry["kind"], json!("chapterOverlay"));
        assert_eq!(entry["chapterOverlay"]["badgePrefix"], json!("法則 "));
        let reopened = Editor::from_document(&saved).expect("opens");
        let clip = reopened.project().active().clip(&clip_id).expect("kept");
        assert_eq!(clip.kind, ClipKind::ChapterOverlay);
        assert_eq!(clip.chapter_overlay, Some(look));
        assert_eq!(reopened.project(), editor.project());
    }

    #[test]
    fn a_build_that_does_not_know_the_kind_drops_only_that_clip() {
        let (mut editor, _, clips) = cut(1);
        marker(&mut editor, 0.0, "Intro", MarkerKind::Chapter);
        marker(&mut editor, 4.0, "Later", MarkerKind::Chapter);
        let clip_id = overlay(&mut editor);
        let mut saved = editor.to_document(&settings());
        for list in ["/timelines/0/clips", "/clips"] {
            for clip in saved
                .pointer_mut(list)
                .and_then(|clips| clips.as_array_mut())
                .expect("clips")
            {
                if clip["id"] == json!(clip_id) {
                    clip["kind"] = json!("chapterOverlayFromTheFuture");
                }
            }
        }
        let older = Editor::from_document(&saved).expect("the document still opens");
        let timeline = older.project().active();
        let ids: Vec<&str> = timeline.clips.iter().map(|clip| clip.id.as_str()).collect();
        assert_eq!(ids, vec![clips[0].as_str()], "only the overlay is lost");
        assert_eq!(timeline.markers.len(), 2, "the chapters are kept");
        let resaved = older.to_document(&settings());
        assert!(
            !resaved.to_string().contains(&format!("\"{clip_id}\"")),
            "{resaved}"
        );
    }

    #[test]
    fn a_look_on_another_kind_is_dropped_on_read() {
        let (editor, _, clips) = cut(1);
        let mut saved = editor.to_document(&settings());
        saved["timelines"][0]["clips"][0]["chapterOverlay"] = json!({ "badge": false });
        let reopened = Editor::from_document(&saved).expect("opens");
        let clip = reopened.project().active().clip(&clips[0]).expect("kept");
        assert!(clip.chapter_overlay.is_none());
    }
}
