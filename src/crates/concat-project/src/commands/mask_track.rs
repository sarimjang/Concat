// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Concat contributors

//! Applying a tracked mask trajectory (`maskX`/`maskY` keyframes + `Clip.mask`)
//! atomically onto an eligible `Video` or `Layer` clip in one undoable step.

use concat_core::Rational;

use super::mask_rect::PLACEMENT;
use super::*;
use crate::mask_rect::{MaskRect, MaskSpace, Placement, RectInput, to_mask};
use crate::model::{KeyTolerance, MaskShape};
use crate::source_map::engine_clip;

/// One simplified point of a tracked mask trajectory.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MaskTrackPoint {
    /// Instant in `sourceTime` seconds (or timeline seconds for a `Layer`).
    pub source_time: f64,
    /// Tracked rectangle in the command's declared `space` and `unit`.
    pub rect: MaskRect,
}

fn refuse(reason: impl Into<String>) -> CommandError {
    CommandError::MaskTrack {
        reason: reason.into(),
    }
}

/// Microsecond-level tolerance when checking whether a timestamp falls on the
/// active timeline's output frame grid (`1e-6` s).
const GRID_TOLERANCE_SECONDS: f64 = 1e-6;

/// Mask dimensions and rotation kept constant by v1 translation-only tracking;
/// any pre-existing keyframes on them would warp the tracked box.
const FIXED_MASK_KEYS: [KeyProperty; 3] = [
    KeyProperty::MaskWidth,
    KeyProperty::MaskHeight,
    KeyProperty::MaskRotation,
];

fn is_on_frame_grid(seconds: f64, fps: f64) -> bool {
    if !seconds.is_finite() || !fps.is_finite() || fps <= 0.0 {
        return false;
    }
    let frames = seconds * fps;
    let nearest = frames.round();
    (frames - nearest).abs() <= fps * GRID_TOLERANCE_SECONDS + 1e-9
}

fn interpolate_point(points: &[MaskTrackPoint], target_t: f64) -> MaskTrackPoint {
    debug_assert!(!points.is_empty());
    if points.len() == 1 || target_t <= points[0].source_time {
        return MaskTrackPoint {
            source_time: target_t,
            rect: points[0].rect,
        };
    }
    let last = points[points.len() - 1];
    if target_t >= last.source_time {
        return MaskTrackPoint {
            source_time: target_t,
            rect: last.rect,
        };
    }
    let pos = points.partition_point(|p| p.source_time < target_t);
    let b = points[pos];
    let a = points[pos.saturating_sub(1)];
    let dt = b.source_time - a.source_time;
    let u = if dt.abs() > 1e-12 {
        ((target_t - a.source_time) / dt).clamp(0.0, 1.0)
    } else {
        0.0
    };
    MaskTrackPoint {
        source_time: target_t,
        rect: MaskRect {
            x0: a.rect.x0 + u * (b.rect.x0 - a.rect.x0),
            y0: a.rect.y0 + u * (b.rect.y0 - a.rect.y0),
            x1: a.rect.x1 + u * (b.rect.x1 - a.rect.x1),
            y1: a.rect.y1 + u * (b.rect.y1 - a.rect.y1),
        },
    }
}

/// Clips a trajectory that may span wider than `[span_start, span_end]` to the
/// target clip span, linearly interpolating boundary points when the trajectory
/// crosses `span_start` or `span_end` without an exact keyframe there.
fn clip_points_to_span(
    points: &[MaskTrackPoint],
    span_start: f64,
    span_end: f64,
) -> Vec<MaskTrackPoint> {
    let mut out = Vec::with_capacity(points.len() + 2);
    let has_start = points
        .iter()
        .any(|p| (p.source_time - span_start).abs() <= GRID_TOLERANCE_SECONDS);
    if !has_start && points[0].source_time < span_start - GRID_TOLERANCE_SECONDS {
        out.push(interpolate_point(points, span_start));
    }
    for &pt in points {
        if pt.source_time >= span_start - GRID_TOLERANCE_SECONDS
            && pt.source_time <= span_end + GRID_TOLERANCE_SECONDS
            && out.last().is_none_or(|prev: &MaskTrackPoint| {
                (pt.source_time - prev.source_time).abs() > GRID_TOLERANCE_SECONDS
            })
        {
            out.push(pt);
        }
    }
    let last_input_t = points[points.len() - 1].source_time;
    if last_input_t > span_end + GRID_TOLERANCE_SECONDS
        && out
            .last()
            .is_none_or(|prev| (span_end - prev.source_time).abs() > GRID_TOLERANCE_SECONDS)
    {
        out.push(interpolate_point(points, span_end));
    }
    out
}

/// Staged mask + keyframe write prepared before mutating the project.
struct Staged {
    initial_mask: ClipMask,
    keys: Vec<(f64, f64, f64)>,
    tolerance: KeyTolerance,
}

pub(super) fn apply(project: &mut Project, command: Command) -> Result<Outcome, CommandError> {
    let Command::ApplyMaskTrack {
        clip_id,
        points,
        space,
        unit,
        shape,
        invert,
        lost_at,
    } = command
    else {
        return Ok(Outcome::default());
    };

    if let Some(at) = lost_at {
        return Err(refuse(format!(
            "Mask tracking was lost at {at:.6} s; v1 refuses partial application of lost tracks. Re-track a shorter span or clear occlusion before applying."
        )));
    }
    if points.is_empty() {
        return Err(refuse(
            "points is empty: supply at least one tracked rectangle covering the clip span.",
        ));
    }
    if !matches!(space, MaskSpace::MediaSource | MaskSpace::OutputFrame) {
        return Err(refuse(
            "applyMaskTrack only accepts space \"media-source\" or \"output-frame\".",
        ));
    }

    let timeline = project.active();
    let output = (timeline.video.width, timeline.video.height);
    let fps = if timeline.video.rate_den > 0 && timeline.video.rate_num > 0 {
        timeline.video.rate_num as f64 / timeline.video.rate_den as f64
    } else {
        return Err(refuse(
            "Active timeline has an invalid frame rate, so output frame grid alignment cannot be verified.",
        ));
    };

    let Some(clip) = timeline.clip(&clip_id) else {
        return Err(refuse(format!(
            "Clip {clip_id} is not on the active timeline."
        )));
    };
    let is_layer = clip.kind == ClipKind::Layer;
    if clip.kind != ClipKind::Video && !is_layer {
        return Err(refuse(format!(
            "Clip {clip_id} is not a Video or Layer clip; applyMaskTrack v1 only supports Video and Layer clips."
        )));
    }
    if is_layer && space == MaskSpace::MediaSource {
        return Err(refuse(
            "A Layer clip has no media, so space \"media-source\" is refused; pass space \"output-frame\" instead.",
        ));
    }

    // v1 speed & freeze admission: constant 1x normal speed only.
    if clip.speed_curve.is_some() || (clip.speed - 1.0).abs() > 1e-9 {
        return Err(refuse(format!(
            "Clip {clip_id} does not play at constant 1x speed (speed={}, curved={}); applyMaskTrack v1 only supports constant 1x clips without speed curves or freeze.",
            clip.speed,
            clip.speed_curve.is_some()
        )));
    }

    // v1 frame-grid alignment admission (does not alter concat-egy.3.15 policy).
    if !is_on_frame_grid(clip.start, fps) || !is_on_frame_grid(clip.duration, fps) {
        return Err(refuse(format!(
            "Clip {clip_id} start ({:.6} s) or duration ({:.6} s) is not aligned to the active timeline's {fps:.3} fps output frame grid; align the clip to the frame grid before applying in v1.",
            clip.start, clip.duration
        )));
    }
    if !is_layer && !is_on_frame_grid(clip.source_start, fps) {
        return Err(refuse(format!(
            "Clip {clip_id} sourceStart ({:.6} s) is not aligned to the active timeline's {fps:.3} fps output frame grid; align sourceStart to the frame grid before applying in v1.",
            clip.source_start
        )));
    }

    // Placement keyframes and stabilization are refused in v1.
    if PLACEMENT.into_iter().any(|p| clip.is_keyed(p)) {
        return Err(refuse(format!(
            "Clip {clip_id} has keyframes on scale, offsetX, offsetY or rotation; clear placement keyframes before applying mask tracking."
        )));
    }
    if clip.stabilize.is_some() {
        return Err(refuse(format!(
            "Clip {clip_id} has stabilization enabled; disable stabilization before applying mask tracking."
        )));
    }
    if FIXED_MASK_KEYS.into_iter().any(|p| clip.is_keyed(p)) {
        return Err(refuse(format!(
            "Clip {clip_id} has keyframes on maskWidth, maskHeight or maskRotation; clear those mask keyframes before applying translation-only mask tracking."
        )));
    }

    // Validate point ordering and boxes.
    for (idx, pt) in points.iter().enumerate() {
        if !(pt.rect.x0 < pt.rect.x1 && pt.rect.y0 < pt.rect.y1) {
            return Err(refuse(format!(
                "points[{idx}].rect must satisfy x0 < x1 and y0 < y1."
            )));
        }
        if idx > 0 && pt.source_time <= points[idx - 1].source_time {
            return Err(refuse(format!(
                "points must be strictly increasing by sourceTime (points[{idx}] <= points[{}]).",
                idx - 1
            )));
        }
    }

    // Full target span coverage check: accept half-open frame sampling whose
    // final sample sits at the last displayed frame start (`span_end - 1/fps`).
    let (span_start, span_end) = if is_layer {
        (clip.start, clip.start + clip.duration)
    } else {
        (clip.source_start, clip.source_start + clip.duration)
    };
    let frame_duration = 1.0 / fps;
    let min_last_t = (span_end - frame_duration).max(span_start);
    let first_t = points.first().expect("non-empty").source_time;
    let last_t = points.last().expect("non-empty").source_time;
    if first_t > span_start + GRID_TOLERANCE_SECONDS || last_t < min_last_t - GRID_TOLERANCE_SECONDS
    {
        return Err(refuse(format!(
            "Tracked points [{first_t:.6}, {last_t:.6}] do not cover the full target span [{span_start:.6}, {span_end:.6}] of clip {clip_id} (last sample must reach at least {min_last_t:.6} s)."
        )));
    }

    let clipped = clip_points_to_span(&points, span_start, span_end);

    let (media, crop, flips, placement) = if is_layer {
        (output, [0.0; 4], (false, false), Placement::IDENTITY)
    } else {
        let media = project
            .media_by_id(&clip.media_id)
            .and_then(|item| item.width.zip(item.height))
            .filter(|&(w, h)| w > 0 && h > 0)
            .ok_or_else(|| {
                refuse(format!(
                    "Clip {clip_id}'s media has no known width and height."
                ))
            })?;
        let crop = clip
            .crop
            .map_or([0.0; 4], |c| [c.left, c.top, c.right, c.bottom]);
        let placement = Placement {
            scale: clip.constant(KeyProperty::Scale),
            offset_x: clip.constant(KeyProperty::OffsetX),
            offset_y: clip.constant(KeyProperty::OffsetY),
            rotation: clip.constant(KeyProperty::Rotation),
            stretch_x: clip.stretch_x,
            stretch_y: clip.stretch_y,
        };
        (media, crop, (clip.flip_h, clip.flip_v), placement)
    };

    let shape = shape.unwrap_or(MaskShape::Rectangle);
    let invert = invert.unwrap_or(false);
    let engine = engine_clip(clip);

    let mut initial_mask: Option<ClipMask> = None;
    let mut keys: Vec<(f64, f64, f64)> = Vec::with_capacity(clipped.len());

    for (idx, pt) in clipped.iter().enumerate() {
        let timeline_time = if is_layer {
            pt.source_time.clamp(clip.start, clip.start + clip.duration)
        } else if (pt.source_time - span_end).abs() <= GRID_TOLERANCE_SECONDS {
            // Exact clip end maps to clip.start + clip.duration (clipFraction = 1.0).
            clip.start + clip.duration
        } else {
            let clamped = pt.source_time.clamp(clip.source_start, span_end);
            let r = Rational::approximate(clamped)
                .ok_or_else(|| refuse(format!("points[{idx}].sourceTime is out of range.")))?;
            match engine.timeline_time_of(r) {
                Some(t) => t.as_f64(),
                None => {
                    if (clamped - span_end).abs() <= GRID_TOLERANCE_SECONDS {
                        clip.start + clip.duration
                    } else {
                        return Err(refuse(format!(
                            "points[{idx}].sourceTime ({:.6} s) could not be mapped onto clip {clip_id}.",
                            pt.source_time
                        )));
                    }
                }
            }
        };

        let mask = to_mask(&RectInput {
            rect: pt.rect,
            space,
            unit,
            media,
            crop,
            flip_h: flips.0,
            flip_v: flips.1,
            output,
            placement,
            shape,
            invert,
        })
        .map_err(|reason| refuse(format!("points[{idx}]: {reason}")))?;

        let at = if clip.duration > 0.0 {
            ((timeline_time - clip.start) / clip.duration).clamp(0.0, 1.0)
        } else {
            0.0
        };
        if initial_mask.is_none() {
            initial_mask = Some(mask);
        }
        keys.push((at, mask.x, mask.y));
    }

    let Some(initial_mask) = initial_mask else {
        return Err(refuse(format!(
            "No tracked points landed inside clip {clip_id}'s span."
        )));
    };

    let staged = Staged {
        initial_mask,
        keys,
        tolerance: KeyTolerance::new(clip.duration, fps),
    };

    // Commit staged writes atomically, reporting applied=false when state is unchanged.
    let Some(clip) = project.active_mut().clip_mut(&clip_id) else {
        return Ok(Outcome::default());
    };
    let prev_mask = clip.mask;
    let prev_keys = clip.keys.clone();
    clip.mask = Some(staged.initial_mask);
    clip.clear_keys(KeyProperty::MaskX);
    clip.clear_keys(KeyProperty::MaskY);
    for (at, x, y) in staged.keys {
        clip.set_key_with_tolerance(KeyProperty::MaskX, at, x, KeyEase::LINEAR, staged.tolerance);
        clip.set_key_with_tolerance(KeyProperty::MaskY, at, y, KeyEase::LINEAR, staged.tolerance);
    }
    let changed = clip.mask != prev_mask || clip.keys != prev_keys;

    Ok(Outcome {
        created_id: None,
        applied: changed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::NewMedia;
    use crate::editor::Editor;
    use crate::mask_rect::MaskUnit;
    use crate::model::{SpeedPoint, Stabilize};

    fn project_with_video(start: f64, duration: f64, source_start: f64) -> (Editor, String) {
        let mut editor = Editor::new();
        let media = editor
            .apply(Command::AddMedia {
                item: NewMedia {
                    name: "clip.mp4".to_owned(),
                    path: "clip.mp4".to_owned(),
                    kind: MediaKind::Video,
                    duration: Some(duration + source_start),
                    width: Some(1920),
                    height: Some(1080),
                    frame_rate: Some(30.0),
                    frame_rate_fraction: Some("30/1".to_owned()),
                    video_codec: Some("h264".to_owned()),
                    audio_codec: None,
                    has_audio: false,
                    audio_tracks: Vec::new(),
                    origin: None,
                    color_space: Default::default(),
                },
            })
            .expect("add media")
            .created_id
            .expect("media id");
        let track = editor.project().active().tracks[0].id.clone();
        let initial_start = (start - source_start).max(0.0);
        let clip_id = editor
            .apply(Command::AddClip {
                track_id: track,
                media_id: media,
                start: initial_start,
                ripple: false,
            })
            .expect("add clip")
            .created_id
            .expect("clip id");
        if source_start > 0.0 {
            editor
                .apply(Command::TrimClip {
                    clip_id: clip_id.clone(),
                    edge: TrimEdge::Start,
                    delta: source_start,
                    ripple: false,
                })
                .expect("trim start");
        }
        (editor, clip_id)
    }

    fn sample_points(t0: f64, t1: f64) -> Vec<MaskTrackPoint> {
        let mid = 0.5 * (t0 + t1);
        vec![
            MaskTrackPoint {
                source_time: t0,
                rect: MaskRect {
                    x0: 860.0,
                    y0: 440.0,
                    x1: 1060.0,
                    y1: 640.0,
                },
            },
            MaskTrackPoint {
                source_time: mid,
                rect: MaskRect {
                    x0: 960.0,
                    y0: 490.0,
                    x1: 1160.0,
                    y1: 690.0,
                },
            },
            MaskTrackPoint {
                source_time: t1,
                rect: MaskRect {
                    x0: 1060.0,
                    y0: 540.0,
                    x1: 1260.0,
                    y1: 740.0,
                },
            },
        ]
    }

    #[test]
    // spectra-scenario: mask-tracking / Eligible clip receives mask and keyframes in one undo step
    fn eligible_video_clip_receives_mask_and_keyframes_in_one_undo_step() {
        let (mut editor, clip_id) = project_with_video(1.0, 2.0, 1.0);
        let before = editor.project().clone();

        let outcome = editor
            .apply(Command::ApplyMaskTrack {
                clip_id: clip_id.clone(),
                points: sample_points(1.0, 3.0),
                space: MaskSpace::MediaSource,
                unit: MaskUnit::Px,
                shape: None,
                invert: None,
                lost_at: None,
            })
            .expect("eligible clip accepted");
        assert!(outcome.applied);

        let clip = editor.project().active().clip(&clip_id).expect("clip");
        let mask = clip.mask.expect("mask set");
        assert_eq!(mask.shape, MaskShape::Rectangle);
        assert!((mask.x - 0.0).abs() < 1e-6);
        assert!((mask.y - 0.0).abs() < 1e-6);
        assert!((mask.width - 200.0 / 1080.0).abs() < 1e-6);
        assert!((mask.height - 200.0 / 1080.0).abs() < 1e-6);

        let mx: Vec<_> = clip
            .keys
            .iter()
            .filter(|k| k.property == KeyProperty::MaskX)
            .collect();
        let my: Vec<_> = clip
            .keys
            .iter()
            .filter(|k| k.property == KeyProperty::MaskY)
            .collect();
        assert_eq!(mx.len(), 3);
        assert_eq!(my.len(), 3);
        assert!((mx[0].at - 0.0).abs() < 1e-6);
        assert!((mx[1].at - 0.5).abs() < 1e-6);
        assert!((mx[2].at - 1.0).abs() < 1e-6);
        assert!((mx[2].value - 200.0 / 1920.0).abs() < 1e-6);
        assert!((my[2].value - 100.0 / 1080.0).abs() < 1e-6);

        let after = editor.project().clone();
        assert!(editor.undo());
        assert_eq!(editor.project(), &before);
        assert!(editor.redo());
        assert_eq!(editor.project(), &after);
    }

    #[test]
    // spectra-scenario: mask-tracking / Ineligible clip or lost track is refused atomically
    // spectra-scenario: mask-tracking / Ineligible clip or lost track is refused atomically / v1 clip admission rules
    fn eligible_layer_clip_accepts_output_frame_and_refuses_media_source() {
        let mut editor = Editor::new();
        let track = editor.project().active().tracks[0].id.clone();
        let layer_id = editor
            .apply(Command::AddLayerClip {
                track_id: Some(track),
                start: 1.0,
                duration: Some(2.0),
                name: "Redact".to_owned(),
                effect_id: "concat.pixelate".to_owned(),
                sound: false,
            })
            .expect("add layer")
            .created_id
            .expect("layer id");
        let before = editor.project().clone();

        let err = editor
            .apply(Command::ApplyMaskTrack {
                clip_id: layer_id.clone(),
                points: sample_points(1.0, 3.0),
                space: MaskSpace::MediaSource,
                unit: MaskUnit::Px,
                shape: None,
                invert: None,
                lost_at: None,
            })
            .expect_err("layer must refuse media-source");
        assert!(err.to_string().contains("media-source"));
        assert_eq!(editor.project(), &before);

        editor
            .apply(Command::ApplyMaskTrack {
                clip_id: layer_id.clone(),
                points: sample_points(1.0, 3.0),
                space: MaskSpace::OutputFrame,
                unit: MaskUnit::Px,
                shape: None,
                invert: None,
                lost_at: None,
            })
            .expect("layer accepts output-frame");
        let layer = editor.project().active().clip(&layer_id).expect("layer");
        assert!(layer.mask.is_some());
        assert_eq!(
            layer
                .keys
                .iter()
                .filter(|k| k.property == KeyProperty::MaskX)
                .count(),
            3
        );
    }

    #[test]
    // spectra-scenario: mask-tracking / Ineligible clip or lost track is refused atomically
    // spectra-scenario: mask-tracking / Ineligible clip or lost track is refused atomically / v1 clip admission rules
    fn refuses_lost_track_non_1x_off_grid_keyed_placement_and_stabilized_atomically() {
        // 1. Lost track refused
        let (mut editor, clip_id) = project_with_video(0.0, 2.0, 0.0);
        let before = editor.project().clone();
        let err = editor
            .apply(Command::ApplyMaskTrack {
                clip_id: clip_id.clone(),
                points: sample_points(0.0, 2.0),
                space: MaskSpace::MediaSource,
                unit: MaskUnit::Px,
                shape: None,
                invert: None,
                lost_at: Some(1.2),
            })
            .expect_err("lost track must be refused");
        assert!(err.to_string().contains("lost"));
        assert_eq!(editor.project(), &before);

        // 2. Speed != 1x refused
        editor
            .apply(Command::SetClipSpeed {
                clip_id: clip_id.clone(),
                speed: 2.0,
                ripple: false,
            })
            .expect("set speed");
        let before_speed = editor.project().clone();
        assert!(
            editor
                .apply(Command::ApplyMaskTrack {
                    clip_id: clip_id.clone(),
                    points: sample_points(0.0, 2.0),
                    space: MaskSpace::MediaSource,
                    unit: MaskUnit::Px,
                    shape: None,
                    invert: None,
                    lost_at: None,
                })
                .is_err()
        );
        assert_eq!(editor.project(), &before_speed);

        // 3. Speed curve refused
        let (mut editor, clip_id) = project_with_video(0.0, 2.0, 0.0);
        editor
            .apply(Command::SetClipSpeedCurve {
                clip_id: clip_id.clone(),
                curve: Some(vec![
                    SpeedPoint {
                        at: 0.0,
                        speed: 1.0,
                        slope: None,
                    },
                    SpeedPoint {
                        at: 1.0,
                        speed: 2.0,
                        slope: None,
                    },
                ]),
                ripple: false,
            })
            .expect("set curve");
        assert!(
            editor
                .apply(Command::ApplyMaskTrack {
                    clip_id: clip_id.clone(),
                    points: sample_points(0.0, 2.0),
                    space: MaskSpace::MediaSource,
                    unit: MaskUnit::Px,
                    shape: None,
                    invert: None,
                    lost_at: None,
                })
                .is_err()
        );

        // 4. Off-grid start (1.01 s on 30 fps timeline) refused
        let (mut editor, clip_id) = project_with_video(1.01, 2.0, 0.0);
        let before_grid = editor.project().clone();
        let err = editor
            .apply(Command::ApplyMaskTrack {
                clip_id: clip_id.clone(),
                points: sample_points(0.0, 2.0),
                space: MaskSpace::MediaSource,
                unit: MaskUnit::Px,
                shape: None,
                invert: None,
                lost_at: None,
            })
            .expect_err("off-grid start must be refused");
        assert!(err.to_string().contains("frame grid"));
        assert_eq!(editor.project(), &before_grid);

        // 5. Keyed placement refused
        let (mut editor, clip_id) = project_with_video(0.0, 2.0, 0.0);
        editor
            .apply(Command::SetClipKey {
                clip_id: clip_id.clone(),
                property: KeyProperty::Scale,
                at: 0.5,
                value: 1.5,
                ease: KeyEase::LINEAR,
            })
            .expect("key scale");
        assert!(
            editor
                .apply(Command::ApplyMaskTrack {
                    clip_id: clip_id.clone(),
                    points: sample_points(0.0, 2.0),
                    space: MaskSpace::MediaSource,
                    unit: MaskUnit::Px,
                    shape: None,
                    invert: None,
                    lost_at: None,
                })
                .is_err()
        );

        // 6. Stabilized clip refused
        let (mut editor, clip_id) = project_with_video(0.0, 2.0, 0.0);
        editor
            .apply(Command::SetClipStabilize {
                clip_id: clip_id.clone(),
                stabilize: Some(Stabilize::default()),
            })
            .expect("stabilize");
        assert!(
            editor
                .apply(Command::ApplyMaskTrack {
                    clip_id: clip_id.clone(),
                    points: sample_points(0.0, 2.0),
                    space: MaskSpace::MediaSource,
                    unit: MaskUnit::Px,
                    shape: None,
                    invert: None,
                    lost_at: None,
                })
                .is_err()
        );
    }

    #[test]
    fn accepts_half_open_final_sample_interpolates_wider_span_and_skips_redundant_undo() {
        // 1. Half-open sampling ending at last displayed frame (29/30 s for 1.0 s clip).
        let (mut editor, clip_id) = project_with_video(0.0, 1.0, 0.0);
        let cmd = Command::ApplyMaskTrack {
            clip_id: clip_id.clone(),
            points: vec![
                MaskTrackPoint {
                    source_time: 0.0,
                    rect: MaskRect {
                        x0: 860.0,
                        y0: 440.0,
                        x1: 1060.0,
                        y1: 640.0,
                    },
                },
                MaskTrackPoint {
                    source_time: 29.0 / 30.0,
                    rect: MaskRect {
                        x0: 960.0,
                        y0: 440.0,
                        x1: 1160.0,
                        y1: 640.0,
                    },
                },
            ],
            space: MaskSpace::MediaSource,
            unit: MaskUnit::Px,
            shape: None,
            invert: None,
            lost_at: None,
        };
        let first = editor
            .apply(cmd.clone())
            .expect("accepts 29/30 final frame");
        assert!(first.applied);

        // 2. Re-applying identical command does not record a phantom undo step.
        let second = editor.apply(cmd).expect("idempotent re-apply succeeds");
        assert!(
            !second.applied,
            "re-applying identical track must report applied=false"
        );

        // 3. Keyed maskWidth/Height/Rotation must be refused atomically.
        editor
            .apply(Command::SetClipKey {
                clip_id: clip_id.clone(),
                property: KeyProperty::MaskWidth,
                at: 0.0,
                value: 0.5,
                ease: KeyEase::LINEAR,
            })
            .expect("key maskWidth");
        let before_mask_key_refusal = editor.project().clone();
        let err = editor
            .apply(Command::ApplyMaskTrack {
                clip_id: clip_id.clone(),
                points: sample_points(0.0, 1.0),
                space: MaskSpace::MediaSource,
                unit: MaskUnit::Px,
                shape: None,
                invert: None,
                lost_at: None,
            })
            .expect_err("keyed maskWidth must be refused");
        assert!(err.to_string().contains("maskWidth"));
        assert_eq!(editor.project(), &before_mask_key_refusal);

        // 4. Wider 2-point trajectory [0..5 s] clipped onto [1..3 s] interpolates endpoints.
        let (mut editor, subclip_id) = project_with_video(0.0, 2.0, 1.0);
        editor
            .apply(Command::ApplyMaskTrack {
                clip_id: subclip_id.clone(),
                points: vec![
                    MaskTrackPoint {
                        source_time: 0.0,
                        rect: MaskRect {
                            x0: 860.0,
                            y0: 440.0,
                            x1: 1060.0,
                            y1: 640.0,
                        },
                    },
                    MaskTrackPoint {
                        source_time: 5.0,
                        rect: MaskRect {
                            x0: 1360.0,
                            y0: 440.0,
                            x1: 1560.0,
                            y1: 640.0,
                        },
                    },
                ],
                space: MaskSpace::MediaSource,
                unit: MaskUnit::Px,
                shape: None,
                invert: None,
                lost_at: None,
            })
            .expect("wider trajectory interpolates clip endpoints");
        let clip = editor.project().active().clip(&subclip_id).expect("clip");
        let mx: Vec<_> = clip
            .keys
            .iter()
            .filter(|k| k.property == KeyProperty::MaskX)
            .collect();
        assert_eq!(mx.len(), 2);
        // At t=1.0 (u=0.2), x0=960 -> center=1060 -> offset=+100 px -> 100/1920
        assert!(
            (mx[0].value - 100.0 / 1920.0).abs() < 1e-6,
            "got {}",
            mx[0].value
        );
        // At t=3.0 (u=0.6), x0=1160 -> center=1260 -> offset=+300 px -> 300/1920
        assert!(
            (mx[1].value - 300.0 / 1920.0).abs() < 1e-6,
            "got {}",
            mx[1].value
        );
    }
}
