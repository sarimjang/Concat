// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! A chapter overlay clip as the stills that draw it.
//!
//! Each chapter under the clip is two frame-sized pictures over the same
//! span: the bar as it stands at the chapter's start, and the same bar with
//! the current segment filled, stacked over it and revealed from the
//! segment's left edge by a straight-line mask whose `maskX` is keyed from
//! where the fill is at the span's start to where it is at its end. The
//! compositor eases the key frame by frame, so the fill moves on every
//! frame while each picture is painted once. Worked out afresh whenever
//! the timeline is drawn; nothing of it is stored.

use concat_export::ExportKey;
use concat_project::chapter_overlay::{Chapters, badge_text};
use concat_project::model::{Clip, ClipMask, MaskShape, Timeline};
use concat_text::{ChapterBar, ChapterSegment};

/// One still of a chapter overlay.
pub(crate) struct Piece {
    /// `timelineTime` where it is first drawn.
    pub start: f64,
    /// For how long.
    pub duration: f64,
    /// What it shows.
    pub bar: ChapterBar,
    /// For the filled picture, the mask's `maskX` at the piece's start and
    /// at its end; none for the picture under it.
    pub reveal: Option<(f64, f64)>,
}

/// The stills `clip` is drawn as on `timeline`, two per chapter it spans;
/// none without chapter markers.
pub(crate) fn pieces(timeline: &Timeline, clip: &Clip) -> Vec<Piece> {
    let chapters = Chapters::of(timeline, clip);
    let style = clip.chapter_overlay.clone().unwrap_or_default();
    let (from, to) = chapters.window;
    let total = chapters.spans.len();
    let segments: Vec<ChapterSegment> = (0..total)
        .map(|index| {
            let (left, right) = chapters.segment(index);
            ChapterSegment {
                left,
                right,
                label: chapters.spans[index].label.clone(),
            }
        })
        .collect();
    let mut out = Vec::with_capacity(total * 2);
    for (index, span) in chapters.spans.iter().enumerate() {
        let (start, end) = (span.start.max(from), span.end.min(to));
        if end <= start {
            continue;
        }
        let bar = |filled: bool| ChapterBar {
            segments: segments.clone(),
            current: index,
            filled,
            height: style.height,
            bar_color: style.bar_color.clone(),
            current_color: style.current_color.clone(),
            fill_color: style.fill_color.clone(),
            text_color: style.text_color.clone(),
            badge_color: style.badge_color.clone(),
            badge: style
                .badge
                .then(|| badge_text(&style.badge_prefix, index + 1, total)),
        };
        let (left, right) = (segments[index].left, segments[index].right);
        let edge = |t: f64| {
            let progress = (t - span.start) / (span.end - span.start);
            left + progress * (right - left) - 0.5
        };
        out.push(Piece {
            start,
            duration: end - start,
            bar: bar(false),
            reveal: None,
        });
        out.push(Piece {
            start,
            duration: end - start,
            bar: bar(true),
            reveal: Some((edge(start), edge(end))),
        });
    }
    out
}

/// The mask that keeps what is left of the fill's edge: a straight line,
/// turned so the side it keeps is the left, at `x` of the picture's width
/// from its centre.
pub(crate) fn reveal_mask(x: f64) -> ClipMask {
    ClipMask {
        x,
        rotation: 270.0,
        feather: 0.0,
        ..ClipMask::of(MaskShape::Linear)
    }
}

/// The mask's edge keyed straight from `from` at the piece's start to `to`
/// at its end.
pub(crate) fn reveal_keys((from, to): (f64, f64)) -> Vec<ExportKey> {
    [(0.0, from), (1.0, to)]
        .into_iter()
        .map(|(at, value)| ExportKey {
            property: "maskX".to_owned(),
            at,
            value,
            ease: [0.0, 0.0, 1.0, 1.0],
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dirs::AppDirs;
    use crate::titles::Titles;
    use concat_export::ClipKind;
    use concat_project::Command;
    use concat_project::commands::NewMedia;
    use concat_project::editor::Editor;
    use concat_project::model::{MarkerKind, MediaKind};

    fn scratch(name: &str) -> AppDirs {
        let dir = std::env::temp_dir().join(format!(
            "concat-chapters-test-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        AppDirs {
            config: dir.join("config"),
            data: dir.join("data"),
        }
    }

    /// Three 4 s clips on the main lane, chapters at 0, 3 and 9 s with a
    /// note at 5 s, and an overlay over the edit. The overlay's id, and
    /// the markers' ids in order.
    fn edit() -> (Editor, String, Vec<String>) {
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
        for index in 0..3 {
            editor
                .apply(Command::AddClip {
                    media_id: media_id.clone(),
                    track_id: track_id.clone(),
                    start: 4.0 * f64::from(index),
                    ripple: false,
                })
                .expect("adds");
        }
        let markers = [
            (0.0, "開場", MarkerKind::Chapter),
            (3.0, "Prompt tips", MarkerKind::Chapter),
            (5.0, "check", MarkerKind::Note),
            (9.0, "結尾", MarkerKind::Chapter),
        ]
        .into_iter()
        .map(|(time, label, kind)| {
            editor
                .apply(Command::AddMarker {
                    timeline_id: None,
                    time,
                    label: label.to_owned(),
                    kind: Some(kind),
                })
                .expect("adds")
                .created_id
                .expect("a marker")
        })
        .collect();
        let overlay = editor
            .apply(Command::AddChapterOverlayClip {
                track_id: None,
                start: None,
                duration: None,
                style: None,
                name: None,
            })
            .expect("adds")
            .created_id
            .expect("an overlay");
        (editor, overlay, markers)
    }

    fn pieces_of(editor: &Editor, overlay: &str) -> Vec<Piece> {
        let timeline = editor.project().active();
        pieces(timeline, timeline.clip(overlay).expect("the overlay"))
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn each_chapter_is_a_still_and_its_fill_over_the_chapters_span() {
        let (editor, overlay, _) = edit();
        let pieces = pieces_of(&editor, &overlay);
        let spans: Vec<(f64, f64, bool)> = pieces
            .iter()
            .map(|piece| (piece.start, piece.duration, piece.reveal.is_some()))
            .collect();
        assert_eq!(
            spans,
            vec![
                (0.0, 3.0, false),
                (0.0, 3.0, true),
                (3.0, 6.0, false),
                (3.0, 6.0, true),
                (9.0, 3.0, false),
                (9.0, 3.0, true),
            ]
        );
        let second = &pieces[3].bar;
        assert_eq!((second.current, second.filled), (1, true));
        assert!(!pieces[2].bar.filled);
        assert_eq!(second.badge.as_deref(), Some("2 / 3"));
        let labels: Vec<&str> = second.segments.iter().map(|s| s.label.as_str()).collect();
        assert_eq!(labels, vec!["開場", "Prompt tips", "結尾"]);
        let edges: Vec<(f64, f64)> = second.segments.iter().map(|s| (s.left, s.right)).collect();
        assert_eq!(edges, vec![(0.0, 0.25), (0.25, 0.75), (0.75, 1.0)]);
        let (from, to) = pieces[3].reveal.expect("the fill");
        assert!(
            close(from, 0.25 - 0.5) && close(to, 0.75 - 0.5),
            "{from} {to}"
        );
    }

    #[test]
    fn a_chapter_cut_by_the_clip_starts_its_fill_part_way() {
        let (mut editor, overlay, _) = edit();
        editor
            .apply(Command::TrimClip {
                clip_id: overlay.clone(),
                edge: concat_project::commands::TrimEdge::Start,
                delta: 6.0,
                ripple: false,
            })
            .expect("trims");
        let pieces = pieces_of(&editor, &overlay);
        assert!(close(pieces[0].start, 6.0) && close(pieces[0].duration, 3.0));
        let (from, to) = pieces[1].reveal.expect("the fill");
        assert!(
            close(from, 0.25 + 0.5 * 0.5 - 0.5),
            "half way through the chapter: {from}"
        );
        assert!(close(to, 0.25), "{to}");
    }

    #[test]
    fn without_chapter_markers_nothing_is_drawn() {
        let (mut editor, overlay, markers) = edit();
        let chapters = vec![markers[0].clone(), markers[1].clone(), markers[3].clone()];
        editor
            .apply(Command::RemoveMarkers {
                marker_ids: chapters,
            })
            .expect("removes");
        assert!(
            pieces_of(&editor, &overlay).is_empty(),
            "a note alone draws nothing"
        );
        let dirs = scratch("none");
        assert!(
            Titles::new(&dirs)
                .clips(editor.project(), 320, 180)
                .is_empty()
        );
        let _ = std::fs::remove_dir_all(dirs.data.parent().expect("a scratch root"));
    }

    #[test]
    fn the_badge_can_be_left_off_and_takes_its_prefix() {
        let (mut editor, overlay, _) = edit();
        let mut look = concat_project::chapter_overlay::ChapterOverlayStyle {
            badge_prefix: "Chapter ".into(),
            ..Default::default()
        };
        let restyle =
            |look: concat_project::chapter_overlay::ChapterOverlayStyle| Command::UpdateClip {
                clip_id: overlay.clone(),
                patch: concat_project::commands::ClipPatch {
                    chapter_overlay: Some(look),
                    ..Default::default()
                },
            };
        editor.apply(restyle(look.clone())).expect("restyles");
        assert_eq!(
            pieces_of(&editor, &overlay)[4].bar.badge.as_deref(),
            Some("Chapter 3 / 3")
        );
        look.badge = false;
        editor.apply(restyle(look)).expect("restyles");
        assert!(
            pieces_of(&editor, &overlay)
                .iter()
                .all(|piece| piece.bar.badge.is_none())
        );
    }

    /// The still under `t` on the overlay's lane and the fill's edge there,
    /// as the compositor works it out from the clip's keys.
    fn drawn_at(clips: &[concat_export::ExportClip], t: f64) -> Option<(usize, f64)> {
        let under = clips
            .iter()
            .find(|clip| clip.sublane == 0 && clip.start <= t && t < clip.start + clip.duration)?;
        let fill = clips
            .iter()
            .find(|clip| clip.sublane == 1 && clip.start <= t && t < clip.start + clip.duration)?;
        assert!(
            close(under.start, fill.start),
            "the fill rides with its still"
        );
        let at = (t - fill.start) / fill.duration;
        let keys: Vec<f64> = fill.animation.iter().map(|key| key.value).collect();
        let chapter = clips
            .iter()
            .filter(|clip| clip.sublane == 0)
            .position(|clip| clip.start == under.start)?;
        Some((chapter, keys[0] + (keys[1] - keys[0]) * at))
    }

    #[test]
    fn titles_rejoin_the_overlay_as_stacked_stills_on_its_lane() {
        let (editor, overlay, _) = edit();
        let dirs = scratch("rejoin");
        let out = Titles::new(&dirs).clips(editor.project(), 320, 180);
        assert_eq!(out.len(), 6);
        let lane = editor
            .project()
            .active()
            .tracks
            .iter()
            .position(|track| {
                Some(track.id.as_str())
                    == editor
                        .project()
                        .active()
                        .clip(&overlay)
                        .map(|c| c.track_id.as_str())
            })
            .expect("its lane");
        for title in &out {
            let clip = &title.clip;
            assert_eq!(title.clip_id, overlay);
            assert!(clip.kind == ClipKind::Image);
            assert_eq!(clip.track, lane);
            assert!(
                std::path::Path::new(&clip.path).is_file(),
                "painted to disk"
            );
            assert_eq!(
                (clip.media_width, clip.media_height),
                (Some(320), Some(180))
            );
            match clip.sublane {
                0 => assert!(clip.mask.is_none() && clip.animation.is_empty()),
                _ => {
                    let mask = clip.mask.expect("the fill is masked");
                    assert_eq!(mask.shape, MaskShape::Linear);
                    assert_eq!(mask.rotation, 270.0);
                    assert!(clip.animation.iter().all(|key| key.property == "maskX"));
                    assert_eq!(clip.animation.len(), 2);
                }
            }
        }
        let clips: Vec<concat_export::ExportClip> =
            out.into_iter().map(|title| title.clip).collect();
        let (chapter, edge) = drawn_at(&clips, 6.0).expect("drawn at 6 s");
        assert_eq!(chapter, 1);
        assert!(
            close(edge, 0.5 - 0.5),
            "half way through 0.25..0.75: {edge}"
        );
        assert_eq!(
            drawn_at(&clips, 3.0).map(|(chapter, _)| chapter),
            Some(1),
            "on the marker"
        );
        let live = Titles::new(&dirs).clips_live(editor.project(), 320, 180);
        assert!(
            live.iter().all(|title| title.frame.is_some()),
            "the monitor's are pixels"
        );
        let _ = std::fs::remove_dir_all(dirs.data.parent().expect("a scratch root"));
    }

    #[test]
    fn a_marker_moved_or_a_ripple_redraws_the_same_time() {
        let (mut editor, overlay, markers) = edit();
        let dirs = scratch("redraw");
        let titles = Titles::new(&dirs);
        let drawn = |editor: &Editor| {
            let clips: Vec<concat_export::ExportClip> = titles
                .clips(editor.project(), 320, 180)
                .into_iter()
                .map(|title| title.clip)
                .collect();
            drawn_at(&clips, 2.5)
        };
        let (chapter, edge) = drawn(&editor).expect("drawn");
        assert_eq!(chapter, 0);
        assert!(close(edge, 0.25 * 2.5 / 3.0 - 0.5));
        editor
            .apply(Command::UpdateMarker {
                marker_id: markers[1].clone(),
                time: Some(2.0),
                label: None,
                kind: None,
            })
            .expect("moves");
        assert_eq!(
            drawn(&editor).map(|(chapter, _)| chapter),
            Some(1),
            "the moved chapter"
        );
        editor.undo();
        let main_clips: Vec<String> = editor
            .project()
            .active()
            .clips
            .iter()
            .filter(|clip| clip.id != overlay)
            .map(|clip| clip.id.clone())
            .collect();
        editor
            .apply(Command::RemoveClips {
                clip_ids: vec![main_clips[0].clone()],
                ripple: true,
            })
            .expect("removes");
        let after = pieces_of(&editor, &overlay);
        let starts: Vec<f64> = after.iter().step_by(2).map(|piece| piece.start).collect();
        assert_eq!(
            starts,
            vec![0.0, 5.0],
            "the first chapter's marker fell to the cut"
        );
        let (chapter, _) = drawn(&editor).expect("drawn");
        assert_eq!(chapter, 0);
        let _ = std::fs::remove_dir_all(dirs.data.parent().expect("a scratch root"));
    }
}
