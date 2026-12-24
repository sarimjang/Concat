// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Redaction: spans of a media item's source seconds, each with a box on
//! the media, laid as masked effect layers wherever the timeline plays them.

use super::clips::fresh_track;
use super::mask_rect::PLACEMENT;
use super::*;
use crate::mask_rect::{
    MaskRect, MaskSpace, MaskUnit, Placement, RectInput, media_to_frame, to_mask,
};
use crate::model::MaskShape;
use crate::source_map::map_source_span;

/// A span of a media item's source seconds and a box on its picture.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RedactionSpan {
    /// Seconds into the media the box is there from.
    pub source_start: f64,
    /// Seconds into the media it is gone by, past `source_start`.
    pub source_end: f64,
    /// The box, in `media-source` px: the media as shot, before crop and
    /// flips, origin top-left.
    pub rect: MaskRect,
}

const DEFAULT_EFFECT: &str = "concat.pixelate";
const DEFAULT_NAME: &str = "Redaction";

fn refuse(reason: impl Into<String>) -> CommandError {
    CommandError::Redaction {
        reason: reason.into(),
    }
}

/// A layer the command will add, worked out before anything is written.
struct Planned {
    start: f64,
    duration: f64,
    mask: ClipMask,
}

pub(super) fn apply(
    project: &mut Project,
    mint: &mut IdMint,
    command: Command,
) -> Result<Outcome, CommandError> {
    let Command::AddRedactionLayers {
        media_id,
        spans,
        effect_id,
        params,
        name,
    } = command
    else {
        return Ok(Outcome::default());
    };
    if spans.is_empty() {
        return Err(refuse(
            "No spans: nothing to redact, so no layer was added. Send at least one span.",
        ));
    }
    let effect_id = effect_id.unwrap_or_else(|| DEFAULT_EFFECT.to_owned());
    if effect_id.trim().is_empty() {
        return Err(refuse(
            "effectId is empty; name a picture effect such as concat.pixelate, or leave it out.",
        ));
    }
    let Some(item) = project.media_by_id(&media_id) else {
        return Err(refuse(format!(
            "Media {media_id} is not in the bin; give the mediaId of a bin item."
        )));
    };
    let Some(item_size) = known_size(item) else {
        return Err(refuse(format!(
            "Media {media_id} has no known picture size, so a box on it lands nowhere; redact a video whose size is known."
        )));
    };
    for (index, span) in spans.iter().enumerate() {
        if !(0.0 <= span.source_start && span.source_start < span.source_end) {
            return Err(refuse(format!(
                "Span {index} needs 0 <= sourceStart < sourceEnd, in seconds of the media."
            )));
        }
        let MaskRect { x0, y0, x1, y1 } = span.rect;
        if !(x0 < x1 && y0 < y1) {
            return Err(refuse(format!(
                "Span {index}'s rect needs x0 < x1 and y0 < y1, in media-source px."
            )));
        }
    }

    let timeline = project.active();
    let output = (timeline.video.width, timeline.video.height);
    let mut planned = Vec::new();
    for (index, span) in spans.iter().enumerate() {
        for hit in map_source_span(timeline, &media_id, span.source_start, span.source_end) {
            if hit.hidden {
                continue;
            }
            let Some(clip) = timeline
                .clip(&hit.clip_id)
                .filter(|clip| clip.kind == ClipKind::Video)
            else {
                continue;
            };
            let Some(frame_box) = frame_box(project, clip, span.rect, item_size, output)? else {
                continue;
            };
            let mask = to_mask(&RectInput {
                rect: frame_box,
                space: MaskSpace::OutputFrame,
                unit: MaskUnit::Px,
                media: output,
                crop: [0.0; 4],
                flip_h: false,
                flip_v: false,
                output,
                placement: Placement::IDENTITY,
                shape: MaskShape::Rectangle,
                invert: false,
            })
            .map_err(|reason| refuse(format!("Span {index} over clip {}: {reason}", clip.id)))?;
            let duration = hit.timeline_end - hit.timeline_start;
            if duration < MIN_CLIP_DURATION {
                return Err(refuse(format!(
                    "Span {index} maps to {duration:.6} seconds on clip {}: make it at least {MIN_CLIP_DURATION:.6} seconds",
                    clip.id
                )));
            }
            planned.push(Planned {
                start: hit.timeline_start,
                duration,
                mask,
            });
        }
    }
    if planned.is_empty() {
        return Ok(Outcome::default());
    }

    // Interval colouring: each layer on the first new lane free by its
    // start, so none is ever moved off its time to dodge another.
    planned.sort_by(|a, b| a.start.total_cmp(&b.start));
    let mut lane_ends: Vec<f64> = Vec::new();
    let lanes: Vec<usize> = planned
        .iter()
        .map(|layer| {
            let end = layer.start + layer.duration;
            match lane_ends.iter().position(|&taken| taken <= layer.start) {
                Some(lane) => {
                    lane_ends[lane] = end;
                    lane
                }
                None => {
                    lane_ends.push(end);
                    lane_ends.len() - 1
                }
            }
        })
        .collect();
    let timeline = project.active_mut();
    let tracks: Vec<String> = lane_ends
        .iter()
        .map(|_| fresh_track(timeline, mint))
        .collect();
    let name = name
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_NAME.to_owned());
    let mut effect = AppliedFilter::new(effect_id);
    effect.params = params.unwrap_or_default();
    let mut created = None;
    for (layer, lane) in planned.into_iter().zip(lanes) {
        let id = mint.next("c");
        let mut clip = Clip::blank(
            id.clone(),
            tracks[lane].clone(),
            ClipKind::Layer,
            name.clone(),
            layer.start,
            layer.duration,
        );
        clip.video_effects = vec![effect.clone()];
        clip.mask = Some(layer.mask);
        timeline.clips.push(Arc::new(clip));
        created = Some(id);
    }
    Ok(Outcome {
        created_id: created,
        applied: true,
    })
}

fn known_size(item: &MediaItem) -> Option<(u32, u32)> {
    item.width
        .zip(item.height)
        .filter(|&(width, height)| width > 0 && height > 0)
}

/// Where `rect`, a box of the item's pixels, lands on the frame through
/// `clip`, or `None` when the clip's crop or the frame leaves none of it.
fn frame_box(
    project: &Project,
    clip: &Clip,
    rect: MaskRect,
    item: (u32, u32),
    output: (u32, u32),
) -> Result<Option<MaskRect>, CommandError> {
    let id = &clip.id;
    if PLACEMENT
        .into_iter()
        .any(|property| clip.is_keyed(property))
    {
        return Err(refuse(format!(
            "Clip {id}'s scale, offset or rotation is keyed, so where its media lands on the frame changes over time; clear those keys first, or mask it with setClipMaskRect and atTime."
        )));
    }
    if clip.stabilize.is_some() {
        return Err(refuse(format!(
            "Clip {id} is stabilized, so its media moves under its picture every frame; turn stabilization off first, or mask it with setClipMaskRect in output-frame."
        )));
    }
    let Some(own) = project.media_by_id(&clip.media_id).and_then(known_size) else {
        return Err(refuse(format!("Clip {id}'s media has no known size.")));
    };
    // An enhanced copy can be upscaled; the box is of the item's pixels.
    let (sx, sy) = (
        f64::from(own.0) / f64::from(item.0),
        f64::from(own.1) / f64::from(item.1),
    );
    let rect = MaskRect {
        x0: rect.x0 * sx,
        y0: rect.y0 * sy,
        x1: rect.x1 * sx,
        y1: rect.y1 * sy,
    };
    let crop = clip.crop.map_or([0.0; 4], |crop| {
        [crop.left, crop.top, crop.right, crop.bottom]
    });
    let placement = Placement {
        scale: clip.constant(KeyProperty::Scale),
        offset_x: clip.constant(KeyProperty::OffsetX),
        offset_y: clip.constant(KeyProperty::OffsetY),
        rotation: clip.constant(KeyProperty::Rotation),
        stretch_x: clip.stretch_x,
        stretch_y: clip.stretch_y,
    };
    let Some(frame_box) = media_to_frame(
        rect,
        own,
        crop,
        (clip.flip_h, clip.flip_v),
        output,
        placement,
    ) else {
        return Ok(None);
    };
    // Read back onto the clip's picture, as setClipMaskRect would: its
    // refusal of a stretched picture turned off a right angle is this one's.
    to_mask(&RectInput {
        rect: frame_box,
        space: MaskSpace::OutputFrame,
        unit: MaskUnit::Px,
        media: own,
        crop,
        flip_h: clip.flip_h,
        flip_v: clip.flip_v,
        output,
        placement,
        shape: MaskShape::Rectangle,
        invert: false,
    })
    .map_err(|reason| refuse(format!("Clip {id}: {reason}")))?;
    Ok(Some(frame_box))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::commands::NewMedia;
    use crate::editor::Editor;
    use crate::mask_rect::{MaskRect, MaskSpace, MaskUnit};

    fn rect(edges: [f64; 4]) -> MaskRect {
        MaskRect {
            x0: edges[0],
            y0: edges[1],
            x1: edges[2],
            y1: edges[3],
        }
    }

    fn item(path: &str, size: (u32, u32)) -> NewMedia {
        NewMedia {
            path: path.to_owned(),
            name: path.to_owned(),
            duration: Some(100.0),
            kind: MediaKind::Video,
            width: Some(size.0),
            height: Some(size.1),
            frame_rate: Some(30.0),
            frame_rate_fraction: Some("30/1".to_owned()),
            video_codec: Some("h264".to_owned()),
            audio_codec: None,
            has_audio: false,
            audio_tracks: Vec::new(),
            origin: None,
            color_space: Default::default(),
        }
    }

    /// An editor with a 100 s 1920x1080 item placed whole at 0 on the
    /// bottom lane of a 1920x1080 timeline: the item's id and the clip's.
    fn placed() -> (Editor, String, String) {
        let mut editor = Editor::new();
        let media = editor
            .apply(Command::AddMedia {
                item: item("/m.mp4", (1920, 1080)),
            })
            .expect("adds")
            .created_id
            .expect("id");
        let track_id = editor.project().active().tracks[0].id.clone();
        let clip = editor
            .apply(Command::AddClip {
                media_id: media.clone(),
                track_id,
                start: 0.0,
                ripple: false,
            })
            .expect("adds")
            .created_id
            .expect("id");
        (editor, media, clip)
    }

    fn redact(media: &str, spans: &[(f64, f64, [f64; 4])]) -> Command {
        Command::AddRedactionLayers {
            media_id: media.to_owned(),
            spans: spans
                .iter()
                .map(|&(source_start, source_end, edges)| RedactionSpan {
                    source_start,
                    source_end,
                    rect: rect(edges),
                })
                .collect(),
            effect_id: None,
            params: Some(BTreeMap::from([("size".to_owned(), 32.0)])),
            name: None,
        }
    }

    fn layers(editor: &Editor) -> Vec<Clip> {
        editor
            .project()
            .active()
            .clips
            .iter()
            .filter(|clip| clip.kind == ClipKind::Layer)
            .map(|clip| clip.as_ref().clone())
            .collect()
    }

    /// The mask `setClipMaskRect` lays on a fresh layer for `frame_box`,
    /// given in output-frame px.
    fn mask_rect_gives(frame_box: [f64; 4]) -> ClipMask {
        let (mut editor, _, _) = placed();
        let layer = editor
            .apply(Command::AddLayerClip {
                track_id: None,
                start: 0.0,
                duration: None,
                effect_id: "concat.pixelate".to_owned(),
                name: "Pixelate".to_owned(),
                sound: false,
            })
            .expect("adds")
            .created_id
            .expect("id");
        editor
            .apply(Command::SetClipMaskRect {
                clip_id: layer.clone(),
                rect: rect(frame_box),
                space: MaskSpace::OutputFrame,
                unit: MaskUnit::Px,
                at_time: None,
                shape: None,
                invert: None,
            })
            .expect("masks");
        editor
            .project()
            .active()
            .clip(&layer)
            .and_then(|clip| clip.mask)
            .expect("masked")
    }

    #[track_caller]
    fn assert_close(got: f64, want: f64) {
        assert!((got - want).abs() < 1e-6, "got {got}, want {want}");
    }

    #[track_caller]
    fn refused(editor: &mut Editor, command: Command, says: &str) {
        let before = editor.project().clone();
        match editor.apply(command) {
            Err(CommandError::Redaction { reason }) => {
                assert!(reason.contains(says), "{reason:?} lacks {says:?}")
            }
            other => panic!("not refused: {other:?}"),
        }
        assert_eq!(editor.project(), &before, "nothing changed");
    }

    const BOX: [f64; 4] = [446.0, 291.0, 896.0, 951.0];

    #[test]
    fn a_span_becomes_a_layer_on_a_new_top_lane_masked_as_set_clip_mask_rect_masks_it() {
        let (mut editor, media, _) = placed();
        let lanes = editor.project().active().tracks.clone();
        let outcome = editor
            .apply(redact(&media, &[(10.0, 20.0, BOX)]))
            .expect("adds");
        assert!(outcome.applied);
        let added = layers(&editor);
        assert_eq!(added.len(), 1);
        let layer = &added[0];
        assert_eq!(outcome.created_id.as_deref(), Some(layer.id.as_str()));
        assert_eq!((layer.start, layer.duration), (10.0, 10.0));
        assert_eq!(layer.name, "Redaction");
        let mut effect = AppliedFilter::new("concat.pixelate");
        effect.params.insert("size".to_owned(), 32.0);
        assert_eq!(layer.video_effects, [effect]);
        // An unplaced picture filling the frame: the media box is the frame box.
        assert_eq!(layer.mask, Some(mask_rect_gives(BOX)));
        let tracks = &editor.project().active().tracks;
        assert_eq!(tracks.len(), lanes.len() + 1);
        assert_eq!(
            tracks[..lanes.len()],
            lanes[..],
            "the old lanes as they were"
        );
        assert_eq!(tracks.last().map(|track| &track.id), Some(&layer.track_id));
    }

    #[test]
    fn effect_and_name_are_the_callers_when_given() {
        let (mut editor, media, _) = placed();
        let mut command = redact(&media, &[(10.0, 20.0, BOX)]);
        if let Command::AddRedactionLayers {
            effect_id,
            params,
            name,
            ..
        } = &mut command
        {
            *effect_id = Some("concat.blur".to_owned());
            *params = None;
            *name = Some("Faces".to_owned());
        }
        editor.apply(command).expect("adds");
        let layer = &layers(&editor)[0];
        assert_eq!(layer.video_effects, [AppliedFilter::new("concat.blur")]);
        assert_eq!(layer.name, "Faces");
    }

    #[test]
    fn footage_cut_in_two_gets_a_layer_over_each_piece() {
        let (mut editor, media, clip) = placed();
        let timeline = editor.project_mut().active_mut();
        let first = timeline.clip_mut(&clip).expect("clip");
        (first.start, first.duration, first.source_start) = (0.0, 10.0, 5.0);
        let mut second = first.clone();
        second.id = "c900".to_owned();
        (second.start, second.duration, second.source_start) = (20.0, 15.0, 25.0);
        timeline.clips.push(Arc::new(second));
        editor
            .apply(redact(&media, &[(10.0, 30.0, BOX)]))
            .expect("adds");
        let times: Vec<(f64, f64)> = layers(&editor)
            .iter()
            .map(|layer| (layer.start, layer.start + layer.duration))
            .collect();
        assert_eq!(times, [(5.0, 10.0), (20.0, 25.0)]);
    }

    #[test]
    fn footage_at_double_speed_gets_a_layer_half_as_long() {
        let (mut editor, media, clip) = placed();
        let fast = editor
            .project_mut()
            .active_mut()
            .clip_mut(&clip)
            .expect("clip");
        (fast.start, fast.duration, fast.speed) = (100.0, 30.0, 2.0);
        editor
            .apply(redact(&media, &[(10.0, 20.0, BOX)]))
            .expect("adds");
        let layer = &layers(&editor)[0];
        assert_eq!((layer.start, layer.start + layer.duration), (105.0, 110.0));
    }

    #[test]
    fn overlapping_spans_go_on_different_new_lanes_and_keep_their_times() {
        let (mut editor, media, _) = placed();
        let lanes = editor.project().active().tracks.len();
        editor
            .apply(redact(
                &media,
                &[(10.0, 20.0, BOX), (15.0, 25.0, BOX), (20.0, 30.0, BOX)],
            ))
            .expect("adds");
        let added = layers(&editor);
        let times: Vec<(f64, f64)> = added
            .iter()
            .map(|layer| (layer.start, layer.duration))
            .collect();
        assert_eq!(times, [(10.0, 10.0), (15.0, 10.0), (20.0, 10.0)]);
        let tracks = &editor.project().active().tracks;
        assert_eq!(tracks.len(), lanes + 2, "two lanes hold three layers");
        let lane = |layer: &Clip| {
            tracks
                .iter()
                .position(|track| track.id == layer.track_id)
                .expect("a lane")
        };
        assert!(lane(&added[0]) >= lanes && lane(&added[1]) >= lanes);
        assert_ne!(
            lane(&added[0]),
            lane(&added[1]),
            "10..20 and 15..25 overlap"
        );
        assert_ne!(
            lane(&added[1]),
            lane(&added[2]),
            "15..25 and 20..30 overlap"
        );
        assert_eq!(
            lane(&added[0]),
            lane(&added[2]),
            "10..20 and 20..30 only touch"
        );
    }

    #[test]
    fn one_undo_returns_the_document_field_for_field() {
        let (mut editor, media, _) = placed();
        let settings = crate::doc::DocumentSettings {
            name: "Redaction".to_owned(),
            width: 1920,
            height: 1080,
            rate_num: 30,
            rate_den: 1,
            canvas: [0, 0, 0, 255],
        };
        let before = editor.to_document(&settings);
        let project = editor.project().clone();
        editor
            .apply(redact(&media, &[(10.0, 20.0, BOX), (15.0, 25.0, BOX)]))
            .expect("adds");
        assert_eq!(layers(&editor).len(), 2);
        assert!(editor.undo(), "one step");
        assert_eq!(editor.to_document(&settings), before);
        assert_eq!(editor.project(), &project);
        assert!(editor.undo(), "the clip's placing was the step before");
        assert!(editor.project().active().clips.is_empty());
    }

    #[test]
    fn no_spans_are_refused_and_add_no_undo_step() {
        let (mut editor, media, _) = placed();
        refused(&mut editor, redact(&media, &[]), "No spans");
        assert!(editor.undo(), "the clip's placing is still the last step");
        assert!(editor.project().active().clips.is_empty());
    }

    #[test]
    fn a_keyed_placement_is_refused_naming_the_clip() {
        let (mut editor, media, clip) = placed();
        for (at, value) in [(0.0, 1.0), (1.0, 2.0)] {
            editor
                .apply(Command::SetClipKey {
                    clip_id: clip.clone(),
                    property: KeyProperty::Scale,
                    at,
                    value,
                    ease: KeyEase::LINEAR,
                })
                .expect("keys");
        }
        refused(&mut editor, redact(&media, &[(10.0, 20.0, BOX)]), &clip);
        // A span the clip does not reach does not read its keys.
        let outcome = editor
            .apply(redact(&media, &[(150.0, 160.0, BOX)]))
            .expect("nothing reached");
        assert!(!outcome.applied);
    }

    #[test]
    fn a_stabilized_or_stretched_and_turned_clip_is_refused() {
        let (mut editor, media, clip) = placed();
        editor
            .apply(Command::SetClipStabilize {
                clip_id: clip.clone(),
                stabilize: Some(Stabilize::default()),
            })
            .expect("stabilizes");
        refused(
            &mut editor,
            redact(&media, &[(10.0, 20.0, BOX)]),
            "stabilized",
        );
        editor
            .apply(Command::SetClipStabilize {
                clip_id: clip.clone(),
                stabilize: None,
            })
            .expect("steadies");
        editor
            .apply(Command::SetClipTransform {
                clip_id: clip.clone(),
                scale: Some(0.5),
                offset_x: None,
                offset_y: None,
                rotation: Some(30.0),
                stretch_x: Some(1.5),
                stretch_y: None,
            })
            .expect("places");
        refused(
            &mut editor,
            redact(&media, &[(10.0, 20.0, BOX)]),
            "stretched",
        );
    }

    #[test]
    fn spans_boxes_media_and_effects_that_cannot_be_are_refused() {
        let (mut editor, media, _) = placed();
        refused(
            &mut editor,
            redact("m999", &[(10.0, 20.0, BOX)]),
            "not in the bin",
        );
        refused(
            &mut editor,
            redact(&media, &[(20.0, 20.0, BOX)]),
            "sourceStart",
        );
        refused(
            &mut editor,
            redact(&media, &[(20.0, 10.0, BOX)]),
            "sourceStart",
        );
        refused(
            &mut editor,
            redact(&media, &[(10.0, 10.001, BOX)]),
            "make it at least",
        );
        refused(
            &mut editor,
            redact(&media, &[(-1.0, 10.0, BOX)]),
            "sourceStart",
        );
        refused(
            &mut editor,
            redact(&media, &[(10.0, 20.0, [500.0, 0.0, 400.0, 10.0])]),
            "x0 < x1",
        );
        let mut nameless = redact(&media, &[(10.0, 20.0, BOX)]);
        if let Command::AddRedactionLayers { effect_id, .. } = &mut nameless {
            *effect_id = Some(" ".to_owned());
        }
        refused(&mut editor, nameless, "effectId");
        let before = editor.project().clone();
        assert_eq!(
            editor
                .apply(redact(&media, &[(f64::NAN, 20.0, BOX)]))
                .expect_err("refused"),
            CommandError::NotANumber
        );
        let mut infinite = redact(&media, &[(10.0, 20.0, BOX)]);
        if let Command::AddRedactionLayers { params, .. } = &mut infinite {
            *params = Some(BTreeMap::from([("size".to_owned(), f64::INFINITY)]));
        }
        assert_eq!(
            editor.apply(infinite).expect_err("refused"),
            CommandError::NotANumber
        );
        assert_eq!(editor.project(), &before);
    }

    #[test]
    fn a_hidden_lane_a_cut_out_span_and_a_box_cropped_away_add_nothing() {
        let (mut editor, media, clip) = placed();
        let before = editor.project().clone();
        let outcome = editor
            .apply(redact(&media, &[(150.0, 160.0, BOX)]))
            .expect("nothing plays it");
        assert!(!outcome.applied && outcome.created_id.is_none());
        assert_eq!(editor.project(), &before, "no lane minted");
        editor
            .apply(Command::UpdateClip {
                clip_id: clip.clone(),
                patch: ClipPatch {
                    crop: Some(Some(Crop {
                        left: 0.5,
                        ..Crop::default()
                    })),
                    ..ClipPatch::default()
                },
            })
            .expect("crops");
        let cropped = editor.project().clone();
        let outcome = editor
            .apply(redact(&media, &[(10.0, 20.0, [0.0, 0.0, 900.0, 100.0])]))
            .expect("cropped away");
        assert!(!outcome.applied);
        assert_eq!(editor.project(), &cropped);
        let track_id = editor.project().active().tracks[0].id.clone();
        editor
            .apply(Command::SetTrackFlag {
                track_id,
                flag: TrackFlag::Visible,
                value: false,
            })
            .expect("hides");
        let hidden = editor.project().clone();
        let outcome = editor
            .apply(redact(
                &media,
                &[(10.0, 20.0, [1000.0, 0.0, 1900.0, 100.0])],
            ))
            .expect("hidden lane skipped");
        assert!(!outcome.applied);
        assert_eq!(editor.project(), &hidden);
    }

    /// The layer a span with `edges` adds over a clip cropped a quarter off
    /// the left, mirrored, halved and moved right a tenth of the frame.
    fn over_a_placed_clip(edges: [f64; 4]) -> Clip {
        let (mut editor, media, clip) = placed();
        editor
            .apply(Command::UpdateClip {
                clip_id: clip.clone(),
                patch: ClipPatch {
                    crop: Some(Some(Crop {
                        left: 0.25,
                        ..Crop::default()
                    })),
                    flip_h: Some(true),
                    ..ClipPatch::default()
                },
            })
            .expect("crops and flips");
        editor
            .apply(Command::SetClipTransform {
                clip_id: clip,
                scale: Some(0.5),
                offset_x: Some(0.1),
                offset_y: None,
                rotation: None,
                stretch_x: None,
                stretch_y: None,
            })
            .expect("places");
        editor
            .apply(redact(&media, &[(10.0, 20.0, edges)]))
            .expect("adds");
        layers(&editor).remove(0)
    }

    #[test]
    fn a_scaled_moved_cropped_and_flipped_clip_masks_where_the_box_lands() {
        // Media x 480..840 is the cropped picture's left quarter, mirrored
        // to its right quarter: picture x 360..720 from its centre, halved
        // about the centre at frame x 1152. Media y 0..270 is the top quarter.
        let layer = over_a_placed_clip([480.0, 0.0, 840.0, 270.0]);
        assert_eq!(
            layer.mask,
            Some(mask_rect_gives([1332.0, 270.0, 1512.0, 405.0]))
        );
        assert_eq!(
            over_a_placed_clip([0.0, 0.0, 840.0, 270.0]).mask,
            layer.mask,
            "what the crop cuts off is not masked"
        );
    }

    /// concat-egy.6.9: a sliver thinner than a mask holds is widened to it
    /// around its centre, and the edit says so, rather than refused.
    #[test]
    fn a_sliver_too_thin_to_mask_is_widened() {
        let (mut editor, media, clip) = placed();
        editor
            .apply(Command::UpdateClip {
                clip_id: clip.clone(),
                patch: ClipPatch {
                    crop: Some(Some(Crop {
                        left: 0.25,
                        ..Crop::default()
                    })),
                    ..ClipPatch::default()
                },
            })
            .expect("crops");
        // The crop keeps 2 px of it, under a hundredth of the frame's height.
        let outcome = editor
            .apply(redact(&media, &[(10.0, 20.0, [400.0, 0.0, 482.0, 270.0])]))
            .expect("widened, not refused");
        assert!(outcome.applied);
        let notes = crate::notes::take();
        assert!(
            notes.iter().any(|note| note.contains("widened")),
            "{notes:?}"
        );
    }

    #[test]
    fn an_enhanced_copy_at_twice_the_size_masks_the_same_place() {
        let (mut editor, media, clip) = placed();
        editor
            .apply(Command::ReplaceClipMedia {
                clip_id: clip.clone(),
                item: item("/m.enhanced.mp4", (3840, 2160)),
                source_start: None,
                enhanced: true,
                offset: 0.0,
            })
            .expect("re-points");
        editor
            .apply(redact(&media, &[(10.0, 20.0, BOX)]))
            .expect("adds");
        let layer = &layers(&editor)[0];
        assert_eq!((layer.start, layer.duration), (10.0, 10.0));
        let mask = layer.mask.expect("masked");
        let want = mask_rect_gives(BOX);
        for (got, want) in [
            (mask.x, want.x),
            (mask.y, want.y),
            (mask.width, want.width),
            (mask.height, want.height),
        ] {
            assert_close(got, want);
        }
    }

    #[test]
    fn the_wire_shape_is_the_designs() {
        let command: Command = serde_json::from_value(serde_json::json!({
            "op": "addRedactionLayers",
            "mediaId": "m1",
            "effectId": "concat.pixelate",
            "params": {"size": 32},
            "name": "Redaction",
            "spans": [{"sourceStart": 6587.5, "sourceEnd": 7968.5,
                       "rect": {"x0": 446, "y0": 291, "x1": 896, "y1": 951}}]
        }))
        .expect("reads");
        assert_eq!(command, {
            let mut want = redact("m1", &[(6587.5, 7968.5, BOX)]);
            if let Command::AddRedactionLayers {
                effect_id, name, ..
            } = &mut want
            {
                *effect_id = Some("concat.pixelate".to_owned());
                *name = Some("Redaction".to_owned());
            }
            want
        });
        let least: Command = serde_json::from_value(serde_json::json!({
            "op": "addRedactionLayers", "mediaId": "m1", "spans": []
        }))
        .expect("the optional fields may be left out");
        assert!(matches!(
            least,
            Command::AddRedactionLayers {
                effect_id: None,
                params: None,
                name: None,
                ..
            }
        ));
    }
}
