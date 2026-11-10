// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Masking a clip to a box; the conversion is [`crate::mask_rect`]'s.

use super::*;
use crate::mask_rect::{MaskSpace, Placement, RectInput, to_mask};
use crate::model::MaskShape;

/// The placement properties a key can move.
pub(super) const PLACEMENT: [KeyProperty; 4] = [
    KeyProperty::Scale,
    KeyProperty::OffsetX,
    KeyProperty::OffsetY,
    KeyProperty::Rotation,
];

/// The mask numbers the box sets; a key on one would hide the constant.
const BOXED: [KeyProperty; 5] = [
    KeyProperty::MaskX,
    KeyProperty::MaskY,
    KeyProperty::MaskWidth,
    KeyProperty::MaskHeight,
    KeyProperty::MaskRotation,
];

fn refuse(reason: &str) -> CommandError {
    CommandError::MaskRect {
        reason: reason.to_owned(),
    }
}

pub(super) fn apply(project: &mut Project, command: Command) -> Result<Outcome, CommandError> {
    let Command::SetClipMaskRect {
        clip_id,
        rect,
        space,
        unit,
        at_time,
        shape,
        invert,
    } = command
    else {
        return Ok(Outcome::default());
    };
    let timeline = project.active();
    let output = (timeline.video.width, timeline.video.height);
    let Some(clip) = timeline.clip(&clip_id) else {
        return Err(refuse("That clip is not on the active timeline."));
    };
    let layer = clip.kind == ClipKind::Layer;
    if !clip.kind.is_visual() && !layer {
        return Err(refuse(
            "Only a video or a still has a picture a box can mask, and an effect layer's picture is the output frame; a title, a shape, a transition, a chapter overlay, a sound layer or a sound has none.",
        ));
    }
    if layer && space == MaskSpace::MediaSource {
        return Err(refuse(
            "A layer has no media, so there is no media-source box; its picture is the output frame, so give the box in output-frame (clip-picture is the same frame, origin its centre).",
        ));
    }
    // A layer's picture is the output frame and its placement moves
    // nothing (DD-5): a frame-sized medium, uncropped and unplaced.
    let media = if layer {
        output
    } else {
        project
            .media_by_id(&clip.media_id)
            .and_then(|item| Some((item.width?, item.height?)))
            .ok_or_else(|| refuse("That clip's media has no known size."))?
    };
    if BOXED.into_iter().any(|property| clip.is_keyed(property)) {
        return Err(refuse(
            "That clip's mask position, size or turn is keyed, and keys replace what this sets; clear those keys first.",
        ));
    }
    if space == MaskSpace::MediaSource && clip.stabilize.is_some() {
        return Err(refuse(
            "A stabilized clip's media moves under its picture every frame; give the box in output-frame or clip-picture.",
        ));
    }
    let at = match at_time {
        Some(time) => {
            let end = clip.start + clip.duration;
            if time < clip.start || time > end {
                return Err(refuse("atTime is outside the clip."));
            }
            Some(if clip.duration > 0.0 {
                (time - clip.start) / clip.duration
            } else {
                0.0
            })
        }
        None => None,
    };
    let (crop, flips, placement) = if layer {
        ([0.0; 4], (false, false), Placement::IDENTITY)
    } else {
        let keyed = PLACEMENT
            .into_iter()
            .any(|property| clip.is_keyed(property));
        if space == MaskSpace::OutputFrame && keyed && at.is_none() {
            return Err(refuse(
                "That clip's placement is keyed, so where a frame box lands on its picture changes over time; give atTime, the timeline second the box was seen at.",
            ));
        }
        let value = |property: KeyProperty| match at {
            Some(at) => clip.value_at(property, at),
            None => clip.constant(property),
        };
        (
            clip.crop.map_or([0.0; 4], |crop| {
                [crop.left, crop.top, crop.right, crop.bottom]
            }),
            (clip.flip_h, clip.flip_v),
            Placement {
                scale: value(KeyProperty::Scale),
                offset_x: value(KeyProperty::OffsetX),
                offset_y: value(KeyProperty::OffsetY),
                rotation: value(KeyProperty::Rotation),
                stretch_x: clip.stretch_x,
                stretch_y: clip.stretch_y,
            },
        )
    };
    let input = RectInput {
        rect,
        space,
        unit,
        media,
        crop,
        flip_h: flips.0,
        flip_v: flips.1,
        output,
        placement,
        shape: shape.unwrap_or(MaskShape::Rectangle),
        invert: invert.unwrap_or(false),
    };
    let mask = to_mask(&input).map_err(|reason| CommandError::MaskRect { reason })?;
    let Some(clip) = project.active_mut().clip_mut(&clip_id) else {
        return Ok(Outcome::default());
    };
    Ok(Outcome {
        created_id: None,
        applied: assign(&mut clip.mask, Some(mask)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{ClipPatch, NewMedia};
    use crate::editor::Editor;
    use crate::mask_rect::{MaskRect, MaskUnit};

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    fn media(editor: &mut Editor, kind: MediaKind, size: Option<(u32, u32)>) -> String {
        editor
            .apply(Command::AddMedia {
                item: NewMedia {
                    path: format!("/m{}.mp4", editor.project().media.len()),
                    name: "m.mp4".into(),
                    duration: Some(4.0),
                    kind,
                    width: size.map(|size| size.0),
                    height: size.map(|size| size.1),
                    frame_rate: Some(30.0),
                    frame_rate_fraction: Some("30/1".into()),
                    video_codec: Some("h264".into()),
                    audio_codec: None,
                    has_audio: false,
                    audio_tracks: Vec::new(),
                    origin: None,
                    color_space: Default::default(),
                },
            })
            .expect("adds")
            .created_id
            .expect("id")
    }

    /// An editor with one 4 s clip at 0 s of a `size` video on the main
    /// lane of a 1920x1080 timeline, and that clip's id.
    fn one(kind: MediaKind, size: Option<(u32, u32)>) -> (Editor, String) {
        let mut editor = Editor::new();
        let media_id = media(&mut editor, kind, size);
        let track_id = editor.project().active().tracks[0].id.clone();
        let clip_id = editor
            .apply(Command::AddClip {
                media_id,
                track_id,
                start: 0.0,
                ripple: false,
            })
            .expect("adds")
            .created_id
            .expect("id");
        (editor, clip_id)
    }

    fn boxed(clip_id: &str, space: MaskSpace, rect: [f64; 4], at_time: Option<f64>) -> Command {
        Command::SetClipMaskRect {
            clip_id: clip_id.to_owned(),
            rect: MaskRect {
                x0: rect[0],
                y0: rect[1],
                x1: rect[2],
                y1: rect[3],
            },
            space,
            unit: MaskUnit::Px,
            at_time,
            shape: None,
            invert: None,
        }
    }

    fn mask_of(editor: &Editor, clip_id: &str) -> Option<ClipMask> {
        editor.project().active().clip(clip_id).expect("clip").mask
    }

    #[track_caller]
    fn refused(editor: &mut Editor, command: Command, says: &str) {
        let before = editor.project().clone();
        match editor.apply(command) {
            Err(CommandError::MaskRect { reason }) => {
                assert!(reason.contains(says), "{reason:?} lacks {says:?}")
            }
            other => panic!("not refused: {other:?}"),
        }
        assert_eq!(editor.project(), &before, "nothing changed");
    }

    const FRAME_BOX: [f64; 4] = [860.0, 440.0, 1060.0, 640.0];

    #[test]
    fn a_frame_box_becomes_the_clips_mask_and_only_the_mask_changes() {
        let (mut editor, clip_id) = one(MediaKind::Video, Some((1920, 1080)));
        let before = editor
            .project()
            .active()
            .clip(&clip_id)
            .expect("clip")
            .clone();
        let outcome = editor
            .apply(boxed(&clip_id, MaskSpace::OutputFrame, FRAME_BOX, None))
            .expect("applies");
        assert!(outcome.applied);
        let after = editor
            .project()
            .active()
            .clip(&clip_id)
            .expect("clip")
            .clone();
        let mask = after.mask.expect("a mask");
        assert_eq!(mask.shape, MaskShape::Rectangle);
        assert!(close(mask.x, 0.0) && close(mask.y, 0.0), "{mask:?}");
        assert!(close(mask.width, 200.0 / 1080.0) && close(mask.height, 200.0 / 1080.0));
        let mut unmasked = after.clone();
        unmasked.mask = None;
        assert_eq!(unmasked, before, "nothing but the mask");
        // The same box again changes nothing, and records no undo step.
        let again = editor
            .apply(boxed(&clip_id, MaskSpace::OutputFrame, FRAME_BOX, None))
            .expect("applies");
        assert!(!again.applied);
    }

    #[test]
    fn undo_takes_the_mask_off_and_redo_puts_it_back() {
        let (mut editor, clip_id) = one(MediaKind::Video, Some((1920, 1080)));
        editor
            .apply(boxed(&clip_id, MaskSpace::OutputFrame, FRAME_BOX, None))
            .expect("applies");
        let set = mask_of(&editor, &clip_id).expect("masked");
        assert!(editor.undo(), "one undo step");
        assert_eq!(mask_of(&editor, &clip_id), None);
        assert!(editor.redo(), "one redo step");
        assert_eq!(mask_of(&editor, &clip_id), Some(set));
        // Over a mask already there, undo gives that mask back.
        editor
            .apply(boxed(
                &clip_id,
                MaskSpace::OutputFrame,
                [0.0, 0.0, 100.0, 100.0],
                None,
            ))
            .expect("applies");
        assert!(editor.undo());
        assert_eq!(mask_of(&editor, &clip_id), Some(set));
    }

    #[test]
    fn a_keyed_placement_needs_at_time() {
        let (mut editor, clip_id) = one(MediaKind::Video, Some((1920, 1080)));
        for (at, value) in [(0.0, 1.0), (1.0, 2.0)] {
            editor
                .apply(Command::SetClipKey {
                    clip_id: clip_id.clone(),
                    property: KeyProperty::Scale,
                    at,
                    value,
                    ease: KeyEase::LINEAR,
                })
                .expect("keys");
        }
        refused(
            &mut editor,
            boxed(&clip_id, MaskSpace::OutputFrame, FRAME_BOX, None),
            "atTime",
        );
        // Halfway through the 4 s clip the scale is 1.5.
        editor
            .apply(boxed(
                &clip_id,
                MaskSpace::OutputFrame,
                FRAME_BOX,
                Some(2.0),
            ))
            .expect("converts at that time");
        let mask = mask_of(&editor, &clip_id).expect("masked");
        assert!(close(mask.width, 200.0 / 1.5 / 1080.0), "{mask:?}");
        refused(
            &mut editor,
            boxed(&clip_id, MaskSpace::OutputFrame, FRAME_BOX, Some(4.5)),
            "outside the clip",
        );
        // A box on the picture or the media does not depend on placement.
        editor
            .apply(boxed(
                &clip_id,
                MaskSpace::ClipPicture,
                [-50.0, -50.0, 50.0, 50.0],
                None,
            ))
            .expect("no time needed");
        editor
            .apply(boxed(
                &clip_id,
                MaskSpace::MediaSource,
                [0.0, 0.0, 100.0, 100.0],
                None,
            ))
            .expect("no time needed");
    }

    #[test]
    fn at_time_on_an_unkeyed_clip_reads_its_constants() {
        let (mut editor, clip_id) = one(MediaKind::Video, Some((1920, 1080)));
        editor
            .apply(Command::SetClipTransform {
                clip_id: clip_id.clone(),
                scale: Some(2.0),
                offset_x: None,
                offset_y: None,
                rotation: None,
                stretch_x: None,
                stretch_y: None,
            })
            .expect("scales");
        editor
            .apply(boxed(
                &clip_id,
                MaskSpace::OutputFrame,
                FRAME_BOX,
                Some(1.0),
            ))
            .expect("applies");
        let mask = mask_of(&editor, &clip_id).expect("masked");
        assert!(close(mask.width, 100.0 / 1080.0), "{mask:?}");
    }

    #[test]
    fn a_clip_without_a_picture_has_no_box() {
        let (mut editor, video) = one(MediaKind::Video, Some((1920, 1080)));
        let layer = editor
            .apply(Command::AddLayerClip {
                track_id: None,
                start: 0.0,
                duration: None,
                effect_id: "concat.pixelate".into(),
                name: "Pixelate".into(),
                sound: false,
            })
            .expect("adds")
            .created_id
            .expect("id");
        editor
            .apply(boxed(&layer, MaskSpace::OutputFrame, FRAME_BOX, None))
            .expect("a layer's picture is the output frame");
        let title = editor
            .apply(Command::AddTextClip {
                track_id: None,
                above: true,
                start: 0.0,
                style: None,
                duration: None,
                offset_y: None,
            })
            .expect("adds")
            .created_id
            .expect("id");
        refused(
            &mut editor,
            boxed(&title, MaskSpace::ClipPicture, [-1.0, -1.0, 1.0, 1.0], None),
            "Only a video or a still",
        );
        refused(
            &mut editor,
            boxed("c999", MaskSpace::OutputFrame, FRAME_BOX, None),
            "not on the active timeline",
        );
        assert!(mask_of(&editor, &video).is_none());
        let (mut sound, audio) = one(MediaKind::Audio, None);
        refused(
            &mut sound,
            boxed(&audio, MaskSpace::OutputFrame, FRAME_BOX, None),
            "Only a video or a still",
        );
    }

    fn layer(editor: &mut Editor, sound: bool) -> String {
        editor
            .apply(Command::AddLayerClip {
                track_id: None,
                start: 0.0,
                duration: None,
                effect_id: "concat.pixelate".into(),
                name: "Pixelate".into(),
                sound,
            })
            .expect("adds")
            .created_id
            .expect("id")
    }

    #[track_caller]
    fn assert_numbers(mask: ClipMask, want: [f64; 4]) {
        let got = [mask.x, mask.y, mask.width, mask.height];
        assert!(
            got.iter().zip(want).all(|(a, b)| close(*a, b)),
            "got {got:?}, want {want:?}"
        );
        assert_eq!(mask.rotation, 0.0);
    }

    #[test]
    fn a_layer_takes_a_frame_box_on_the_output_frame() {
        let (mut editor, _) = one(MediaKind::Video, Some((1440, 1080)));
        let layer = layer(&mut editor, false);
        editor
            .apply(boxed(
                &layer,
                MaskSpace::OutputFrame,
                [0.0, 0.0, 480.0, 270.0],
                None,
            ))
            .expect("a layer takes a frame box");
        let corner = [-0.375, -0.375, 480.0 / 1080.0, 270.0 / 1080.0];
        assert_numbers(mask_of(&editor, &layer).expect("masked"), corner);
        let mut fractions = boxed(&layer, MaskSpace::OutputFrame, [0.0; 4], None);
        if let Command::SetClipMaskRect { rect, unit, .. } = &mut fractions {
            *rect = MaskRect {
                x0: 860.0 / 1920.0,
                y0: 440.0 / 1080.0,
                x1: 1060.0 / 1920.0,
                y1: 640.0 / 1080.0,
            };
            *unit = MaskUnit::Fraction;
        }
        editor.apply(fractions).expect("fractions of the frame");
        let centred = [0.0, 0.0, 200.0 / 1080.0, 200.0 / 1080.0];
        assert_numbers(mask_of(&editor, &layer).expect("masked"), centred);
        // The layer's picture is the frame, centred: the same box.
        editor
            .apply(boxed(
                &layer,
                MaskSpace::ClipPicture,
                [-960.0, -540.0, -480.0, -270.0],
                None,
            ))
            .expect("a picture box");
        assert_numbers(mask_of(&editor, &layer).expect("masked"), corner);
    }

    #[test]
    fn a_layers_placement_does_not_move_its_box() {
        let (mut editor, _) = one(MediaKind::Video, Some((1920, 1080)));
        let layer = layer(&mut editor, false);
        editor
            .apply(Command::SetClipTransform {
                clip_id: layer.clone(),
                scale: Some(2.0),
                offset_x: Some(0.2),
                offset_y: Some(-0.1),
                rotation: Some(30.0),
                stretch_x: Some(1.5),
                stretch_y: None,
            })
            .expect("places");
        for (at, value) in [(0.0, 1.0), (1.0, 3.0)] {
            editor
                .apply(Command::SetClipKey {
                    clip_id: layer.clone(),
                    property: KeyProperty::Rotation,
                    at,
                    value,
                    ease: KeyEase::LINEAR,
                })
                .expect("keys");
        }
        editor
            .apply(boxed(&layer, MaskSpace::OutputFrame, FRAME_BOX, None))
            .expect("no atTime needed: the placement is not read");
        let centred = [0.0, 0.0, 200.0 / 1080.0, 200.0 / 1080.0];
        assert_numbers(mask_of(&editor, &layer).expect("masked"), centred);
        editor
            .apply(boxed(
                &layer,
                MaskSpace::OutputFrame,
                [0.0, 0.0, 480.0, 270.0],
                Some(2.0),
            ))
            .expect("atTime is no different");
        let corner = [-0.375, -0.375, 480.0 / 1080.0, 270.0 / 1080.0];
        assert_numbers(mask_of(&editor, &layer).expect("masked"), corner);
    }

    #[test]
    fn a_layer_refuses_a_media_box_one_off_the_frame_and_keyed_mask_numbers() {
        let (mut editor, _) = one(MediaKind::Video, Some((1920, 1080)));
        let layer = layer(&mut editor, false);
        refused(
            &mut editor,
            boxed(
                &layer,
                MaskSpace::MediaSource,
                [0.0, 0.0, 100.0, 100.0],
                None,
            ),
            "A layer has no media",
        );
        refused(
            &mut editor,
            boxed(
                &layer,
                MaskSpace::OutputFrame,
                [3000.0, 100.0, 3200.0, 300.0],
                None,
            ),
            "outside the output frame (1920 x 1080 px",
        );
        refused(
            &mut editor,
            boxed(
                &layer,
                MaskSpace::ClipPicture,
                [960.0, 0.0, 1000.0, 100.0],
                None,
            ),
            "outside the clip's picture (1920 x 1080 px",
        );
        assert!(mask_of(&editor, &layer).is_none());
        editor
            .apply(Command::SetClipKey {
                clip_id: layer.clone(),
                property: KeyProperty::MaskWidth,
                at: 0.5,
                value: 0.3,
                ease: KeyEase::LINEAR,
            })
            .expect("keys");
        refused(
            &mut editor,
            boxed(&layer, MaskSpace::OutputFrame, FRAME_BOX, None),
            "keyed",
        );
    }

    #[test]
    fn undo_and_redo_a_layers_box() {
        let (mut editor, _) = one(MediaKind::Video, Some((1920, 1080)));
        let layer = layer(&mut editor, false);
        editor
            .apply(boxed(&layer, MaskSpace::OutputFrame, FRAME_BOX, None))
            .expect("applies");
        let set = mask_of(&editor, &layer).expect("masked");
        assert!(editor.undo(), "one undo step");
        assert_eq!(mask_of(&editor, &layer), None);
        assert!(editor.redo(), "one redo step");
        assert_eq!(mask_of(&editor, &layer), Some(set));
    }

    #[test]
    fn a_sound_layer_has_no_box() {
        let (mut editor, _) = one(MediaKind::Video, Some((1920, 1080)));
        let sound = layer(&mut editor, true);
        let clip = editor.project().active().clip(&sound).expect("clip");
        assert_eq!(clip.kind, ClipKind::SoundLayer);
        refused(
            &mut editor,
            boxed(&sound, MaskSpace::OutputFrame, FRAME_BOX, None),
            "Only a video or a still",
        );
    }

    #[test]
    fn a_shape_a_transition_and_a_chapter_overlay_have_no_box() {
        let (mut editor, video) = one(MediaKind::Video, Some((1920, 1080)));
        let added = |editor: &mut Editor, command: Command| {
            editor.apply(command).expect("adds").created_id.expect("id")
        };
        let shape = added(
            &mut editor,
            Command::AddShapeClip {
                track_id: None,
                above: true,
                start: 0.0,
                style: None,
                duration: None,
                name: "Square".into(),
            },
        );
        let transition = added(
            &mut editor,
            Command::AddTransitionClip {
                track_id: None,
                start: 1.0,
                duration: None,
                transition_id: "concat.push".into(),
                name: "Push".into(),
            },
        );
        let overlay = added(
            &mut editor,
            Command::AddChapterOverlayClip {
                track_id: None,
                start: None,
                duration: None,
                style: None,
                name: None,
            },
        );
        for (clip_id, kind, names) in [
            (&shape, ClipKind::Shape, "shape"),
            (&transition, ClipKind::Transition, "transition"),
            (&overlay, ClipKind::ChapterOverlay, "chapter overlay"),
        ] {
            let clip = editor.project().active().clip(clip_id).expect("clip");
            assert_eq!(clip.kind, kind);
            refused(
                &mut editor,
                boxed(clip_id, MaskSpace::OutputFrame, FRAME_BOX, None),
                "Only a video or a still",
            );
            refused(
                &mut editor,
                boxed(
                    clip_id,
                    MaskSpace::ClipPicture,
                    [-1.0, -1.0, 1.0, 1.0],
                    None,
                ),
                names,
            );
        }
        assert!(mask_of(&editor, &video).is_none());
    }

    #[test]
    fn a_box_off_the_frame_is_refused_and_one_over_its_edge_is_kept() {
        let (mut editor, clip_id) = one(MediaKind::Video, Some((1920, 1080)));
        refused(
            &mut editor,
            boxed(
                &clip_id,
                MaskSpace::OutputFrame,
                [3000.0, 100.0, 3200.0, 300.0],
                None,
            ),
            "outside the output frame (1920 x 1080 px",
        );
        assert!(mask_of(&editor, &clip_id).is_none());
        editor
            .apply(boxed(
                &clip_id,
                MaskSpace::OutputFrame,
                [1900.0, 100.0, 2000.0, 300.0],
                None,
            ))
            .expect("a box over the edge is kept");
        let mask = mask_of(&editor, &clip_id).expect("masked");
        assert!(close(mask.x, (1950.0 - 960.0) / 1920.0), "{mask:?}");
    }

    #[test]
    fn media_of_unknown_size_is_refused() {
        let (mut editor, clip_id) = one(MediaKind::Video, None);
        refused(
            &mut editor,
            boxed(&clip_id, MaskSpace::OutputFrame, FRAME_BOX, None),
            "no known size",
        );
    }

    #[test]
    fn keyed_mask_numbers_are_refused() {
        let (mut editor, clip_id) = one(MediaKind::Video, Some((1920, 1080)));
        editor
            .apply(Command::SetClipKey {
                clip_id: clip_id.clone(),
                property: KeyProperty::MaskX,
                at: 0.5,
                value: 0.1,
                ease: KeyEase::LINEAR,
            })
            .expect("keys");
        refused(
            &mut editor,
            boxed(&clip_id, MaskSpace::OutputFrame, FRAME_BOX, None),
            "keyed",
        );
    }

    #[test]
    fn a_stabilized_clip_takes_no_box_on_its_media() {
        let (mut editor, clip_id) = one(MediaKind::Video, Some((1920, 1080)));
        editor
            .apply(Command::SetClipStabilize {
                clip_id: clip_id.clone(),
                stabilize: Some(Stabilize::default()),
            })
            .expect("stabilizes");
        refused(
            &mut editor,
            boxed(
                &clip_id,
                MaskSpace::MediaSource,
                [0.0, 0.0, 100.0, 100.0],
                None,
            ),
            "stabilized",
        );
        editor
            .apply(boxed(&clip_id, MaskSpace::OutputFrame, FRAME_BOX, None))
            .expect("a frame box is fine");
    }

    #[test]
    fn a_number_that_is_not_one_is_refused() {
        let (mut editor, clip_id) = one(MediaKind::Video, Some((1920, 1080)));
        let before = editor.project().clone();
        let nan = boxed(
            &clip_id,
            MaskSpace::OutputFrame,
            [f64::NAN, 0.0, 1.0, 1.0],
            None,
        );
        assert_eq!(
            editor.apply(nan).expect_err("refused"),
            CommandError::NotANumber
        );
        let late = boxed(
            &clip_id,
            MaskSpace::OutputFrame,
            FRAME_BOX,
            Some(f64::INFINITY),
        );
        assert_eq!(
            editor.apply(late).expect_err("refused"),
            CommandError::NotANumber
        );
        assert_eq!(editor.project(), &before);
    }

    #[test]
    fn the_wire_names_are_the_boundaries_names() {
        let command: Command = serde_json::from_value(serde_json::json!({
            "op": "setClipMaskRect",
            "clipId": "c1",
            "rect": {"x0": 1, "y0": 2, "x1": 3, "y1": 4},
            "space": "media-source",
            "unit": "fraction",
            "atTime": 0.5,
            "shape": "circle",
            "invert": true
        }))
        .expect("reads");
        let Command::SetClipMaskRect {
            space, unit, shape, ..
        } = &command
        else {
            panic!("{command:?}");
        };
        assert_eq!(*space, MaskSpace::MediaSource);
        assert_eq!(*unit, MaskUnit::Fraction);
        assert_eq!(*shape, Some(MaskShape::Circle));
        for (space, unit) in [("output-frame", "px"), ("clip-picture", "px")] {
            serde_json::from_value::<Command>(serde_json::json!({
                "op": "setClipMaskRect", "clipId": "c1",
                "rect": {"x0": 0, "y0": 0, "x1": 1, "y1": 1},
                "space": space, "unit": unit
            }))
            .expect("reads");
        }
        let mask_units = serde_json::from_value::<Command>(serde_json::json!({
            "op": "setClipMaskRect", "clipId": "c1",
            "rect": {"x0": 0, "y0": 0, "x1": 1, "y1": 1},
            "space": "clip-picture", "unit": "mask-units"
        }));
        assert!(
            mask_units.is_err(),
            "a box in mask units is the mask itself"
        );
    }

    fn settings() -> crate::doc::DocumentSettings {
        crate::doc::DocumentSettings {
            name: "Masks".to_owned(),
            width: 1920,
            height: 1080,
            rate_num: 30,
            rate_den: 1,
            canvas: [0, 0, 0, 255],
        }
    }

    #[test]
    fn a_document_with_old_masks_saves_as_it_read() {
        let (mut editor, clip_id) = one(MediaKind::Video, Some((1920, 1080)));
        let mut mask = ClipMask::of(MaskShape::Heart);
        mask.x = 0.1;
        mask.feather = 0.2;
        mask.invert = true;
        editor
            .apply(Command::UpdateClip {
                clip_id: clip_id.clone(),
                patch: ClipPatch {
                    mask: Some(Some(mask)),
                    ..ClipPatch::default()
                },
            })
            .expect("masks");
        editor
            .apply(Command::SetClipKey {
                clip_id: clip_id.clone(),
                property: KeyProperty::MaskY,
                at: 0.5,
                value: 0.2,
                ease: KeyEase::LINEAR,
            })
            .expect("keys");
        let saved = editor.to_document(&settings());
        let reopened = Editor::from_document(&saved).expect("opens");
        assert_eq!(reopened.to_document(&settings()), saved);
        assert_eq!(mask_of(&reopened, &clip_id), Some(mask));
    }

    #[test]
    fn the_command_writes_only_the_existing_mask_fields() {
        let (mut editor, clip_id) = one(MediaKind::Video, Some((1440, 1080)));
        let before = editor.to_document(&settings());
        editor
            .apply(boxed(
                &clip_id,
                MaskSpace::OutputFrame,
                [240.0, 0.0, 600.0, 270.0],
                None,
            ))
            .expect("applies");
        let after = editor.to_document(&settings());
        let known = [
            "shape",
            "x",
            "y",
            "width",
            "height",
            "rotation",
            "roundness",
            "feather",
            "invert",
        ];
        let mut unmasked = after.clone();
        let mut seen = 0;
        let mut strip = |clips: &mut serde_json::Value| {
            for clip in clips.as_array_mut().expect("clips") {
                if clip["id"] == clip_id.as_str() {
                    let mask = clip.as_object_mut().expect("clip").remove("mask");
                    let mask = mask.expect("a mask is written");
                    let fields = mask.as_object().expect("a mask object");
                    assert!(
                        fields.keys().all(|key| known.contains(&key.as_str())),
                        "{fields:?}"
                    );
                    seen += 1;
                }
            }
        };
        // The active timeline's clips are written at the top level as well.
        strip(&mut unmasked["clips"]);
        for timeline in unmasked["timelines"].as_array_mut().expect("timelines") {
            strip(&mut timeline["clips"]);
        }
        assert_eq!(seen, 2);
        assert_eq!(unmasked, before, "nothing but the mask is written");
        let reopened = Editor::from_document(&after).expect("opens");
        assert_eq!(mask_of(&reopened, &clip_id), mask_of(&editor, &clip_id));
        assert_eq!(reopened.to_document(&settings()), after);
    }
}
