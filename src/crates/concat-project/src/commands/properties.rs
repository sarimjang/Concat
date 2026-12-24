// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! What a placed clip looks and sounds like: its patchable fields, speed, transform, keys and cutout.
//!
//! One arm per command, exactly as [`super::apply`] routes them here;
//! everything these arms share lives in the parent module.

use super::*;
use crate::model::KeyTolerance;

/// Applies one of this module's commands. Any other is a routing error.
pub(super) fn apply(
    project: &mut Project,
    _mint: &mut IdMint,
    command: Command,
) -> Result<Outcome, CommandError> {
    match command {
        Command::UpdateClip { clip_id, patch } => {
            let timeline = project.active_mut();
            let Some(clip) = timeline.clip_mut(&clip_id) else {
                return Ok(Outcome::default());
            };
            let mut applied = false;
            if let Some(name) = patch.name {
                applied |= assign(&mut clip.name, name);
            }
            if let Some(volume) = patch.volume {
                applied |= assign(&mut clip.volume, volume.max(0.0));
            }
            if let Some(fade_in) = patch.fade_in {
                applied |= assign(&mut clip.fade_in, fade_in.max(0.0));
            }
            if let Some(fade_out) = patch.fade_out {
                applied |= assign(&mut clip.fade_out, fade_out.max(0.0));
            }
            if let Some(opacity) = patch.opacity {
                applied |= assign(&mut clip.opacity, opacity.clamp(0.0, 1.0));
            }
            if let Some(preserve) = patch.preserve_pitch {
                applied |= assign(&mut clip.preserve_pitch, preserve);
            }
            if let Some(muted) = patch.muted {
                // Unmuted is the absent value, so a document never carries
                // a `muted: false` that means the same as nothing.
                applied |= assign(&mut clip.muted, muted.then_some(true));
            }
            if let Some(flip) = patch.flip_h {
                applied |= assign(&mut clip.flip_h, flip);
            }
            if let Some(flip) = patch.flip_v {
                applied |= assign(&mut clip.flip_v, flip);
            }
            if let Some(blend) = patch.blend {
                let blend = if blend == "normal" {
                    String::new()
                } else {
                    blend
                };
                applied |= assign(&mut clip.blend, blend);
            }
            if let Some(crop) = patch.crop {
                let crop = crop.map(Crop::tidy).filter(|crop| !crop.is_none());
                applied |= assign(&mut clip.crop, crop);
            }
            if let Some(mask) = patch.mask {
                applied |= assign(&mut clip.mask, mask.map(ClipMask::tidy));
            }
            if let Some(filters) = patch.filters {
                applied |= assign(&mut clip.filters, filters);
            }
            if let Some(effects) = patch.video_effects {
                applied |= assign(&mut clip.video_effects, effects);
            }
            if let Some(transition) = patch.transition_in {
                applied |= assign(&mut clip.transition_in, transition);
            }
            if let Some(text) = patch.text {
                // The name follows the words, like addTextClip snapshots it.
                if let Some(style) = &text {
                    applied |= assign(&mut clip.name, first_line(&style.content));
                }
                applied |= assign(&mut clip.text, text);
            }
            if let Some(shape) = patch.shape
                && clip.kind == crate::model::ClipKind::Shape
            {
                applied |= assign(&mut clip.shape, Some(shape.tidy()));
            }
            if let Some(look) = patch.chapter_overlay
                && clip.kind == crate::model::ClipKind::ChapterOverlay
            {
                applied |= assign(&mut clip.chapter_overlay, Some(look.tidy()));
            }
            if let Some(stream) = patch.audio_stream {
                applied |= assign(&mut clip.audio_stream, stream);
            }
            if let Some(background) = patch.background {
                applied |= assign(&mut clip.background, background.map(Background::tidy));
            }
            Ok(Outcome {
                created_id: None,
                applied,
            })
        }

        Command::StyleTextRange {
            clip_id,
            start,
            end,
            patch,
        } => {
            let Some(clip) = project.active_mut().clip_mut(&clip_id) else {
                return Ok(Outcome::default());
            };
            if clip.kind != ClipKind::Text {
                return Ok(Outcome::default());
            }
            let Some(text) = clip.text.as_mut() else {
                return Ok(Outcome::default());
            };
            let before = text.runs.clone();
            text.style_range(start, end, &patch);
            Ok(Outcome {
                created_id: None,
                applied: text.runs != before,
            })
        }

        Command::ClearTextStyles {
            clip_id,
            start,
            end,
        } => {
            let Some(clip) = project.active_mut().clip_mut(&clip_id) else {
                return Ok(Outcome::default());
            };
            if clip.kind != ClipKind::Text {
                return Ok(Outcome::default());
            }
            let Some(text) = clip.text.as_mut() else {
                return Ok(Outcome::default());
            };
            let before = text.runs.clone();
            match (start, end) {
                (Some(start), Some(end)) => text.clear_range(start, end),
                _ => text.runs.clear(),
            }
            Ok(Outcome {
                created_id: None,
                applied: text.runs != before,
            })
        }

        Command::SetClipSpeed {
            clip_id,
            speed,
            ripple,
        } => {
            let timeline = project.active_mut();
            let Some(clip) = timeline.clip_mut(&clip_id) else {
                return Ok(Outcome::default());
            };
            // The amount of source covered is held constant - that is what
            // makes this a speed change rather than a trim.
            let next = speed.clamp(MIN_SPEED, MAX_SPEED);
            let source_covered = clip.duration * clip.speed;
            let before = clip.clone();
            // Bitwise so no assignment is short-circuited away. A rate set
            // by hand is a constant rate: the curve goes.
            let applied = assign(&mut clip.speed, next)
                | assign(
                    &mut clip.duration,
                    (source_covered / next).max(MIN_CLIP_DURATION),
                )
                | assign(&mut clip.speed_curve, None);
            make_room(timeline, &before, ripple);
            Ok(Outcome {
                created_id: None,
                applied,
            })
        }

        Command::SetClipCutout { clip_id, cutout } => {
            let timeline = project.active_mut();
            let Some(clip) = timeline.clip_mut(&clip_id) else {
                return Ok(Outcome::default());
            };
            let applied = assign(&mut clip.cutout, cutout.map(Cutout::tidy));
            Ok(Outcome {
                created_id: None,
                applied,
            })
        }

        Command::SetClipStabilize { clip_id, stabilize } => {
            let timeline = project.active_mut();
            let Some(clip) = timeline.clip_mut(&clip_id) else {
                return Ok(Outcome::default());
            };
            // Only footage has a camera that moved: a still, a title, a
            // shape or a layer has nothing to steady.
            if clip.kind != ClipKind::Video && stabilize.is_some() {
                return Ok(Outcome::default());
            }
            let applied = assign(&mut clip.stabilize, stabilize.map(Stabilize::tidy));
            Ok(Outcome {
                created_id: None,
                applied,
            })
        }

        Command::AddCutoutStroke { clip_id, stroke } => {
            let timeline = project.active_mut();
            let Some(clip) = timeline.clip_mut(&clip_id) else {
                return Ok(Outcome::default());
            };
            let Some(stroke) = stroke.tidy() else {
                return Ok(Outcome::default());
            };
            let cutout = clip.cutout.get_or_insert_with(Cutout::auto);
            cutout.mode = CutoutMode::Custom;
            cutout.strokes.push(stroke);
            Ok(Outcome {
                created_id: None,
                applied: true,
            })
        }

        Command::SetClipKey {
            clip_id,
            property,
            at,
            value,
            ease,
        } => {
            let timeline = project.active_mut();
            let fps = timeline.video.rate();
            let Some(clip) = timeline.clip_mut(&clip_id) else {
                return Ok(Outcome::default());
            };
            if !at.is_finite() || !value.is_finite() {
                return Ok(Outcome::default());
            }
            // Clamped the way the field itself is, so a key can never hold a
            // value the constant would have been refused. The clamps are the
            // ones ClipPatch applies; keeping them here as well is what stops
            // a key being the back door round them.
            let value = match property {
                KeyProperty::Scale => value.clamp(MIN_SCALE, MAX_SCALE),
                KeyProperty::Opacity => value.clamp(0.0, 1.0),
                // No ceiling, matching ClipPatch: the level fader goes to
                // +24 dB because quiet material needs it, and a key is the
                // same value at a different instant.
                KeyProperty::Volume => value.max(0.0),
                KeyProperty::OffsetX | KeyProperty::OffsetY | KeyProperty::Rotation => value,
                mask => ClipMask::clamp(mask, value),
            };
            let before = clip.keys.clone();
            clip.set_key_with_tolerance(
                property,
                at,
                value,
                ease,
                KeyTolerance::new(clip.duration, fps),
            );
            Ok(Outcome {
                created_id: None,
                applied: clip.keys != before,
            })
        }

        Command::ClearClipKey {
            clip_id,
            property,
            at,
        } => {
            let timeline = project.active_mut();
            let fps = timeline.video.rate();
            let Some(clip) = timeline.clip_mut(&clip_id) else {
                return Ok(Outcome::default());
            };
            let applied =
                clip.clear_key_with_tolerance(property, at, KeyTolerance::new(clip.duration, fps));
            Ok(Outcome {
                created_id: None,
                applied,
            })
        }

        Command::ClearClipKeys { clip_id, property } => {
            let timeline = project.active_mut();
            let Some(clip) = timeline.clip_mut(&clip_id) else {
                return Ok(Outcome::default());
            };
            let applied = clip.clear_keys(property);
            Ok(Outcome {
                created_id: None,
                applied,
            })
        }

        Command::SetEffectKey {
            clip_id,
            entry,
            key,
            at,
            value,
            ease,
        } => {
            let timeline = project.active_mut();
            let fps = timeline.video.rate();
            let Some(clip) = timeline.clip_mut(&clip_id) else {
                return Ok(Outcome::default());
            };
            let tolerance = KeyTolerance::new(clip.duration, fps);
            let Some(link) = clip.video_effects.get_mut(entry) else {
                return Ok(Outcome::default());
            };
            if !at.is_finite() || !value.is_finite() {
                return Ok(Outcome::default());
            }
            let before = link.keys.clone();
            link.set_key_with_tolerance(&key, at, value, ease, tolerance);
            Ok(Outcome {
                created_id: None,
                applied: link.keys != before,
            })
        }

        Command::ClearEffectKey {
            clip_id,
            entry,
            key,
            at,
        } => {
            let timeline = project.active_mut();
            let fps = timeline.video.rate();
            let Some(clip) = timeline.clip_mut(&clip_id) else {
                return Ok(Outcome::default());
            };
            let tolerance = KeyTolerance::new(clip.duration, fps);
            let Some(link) = clip.video_effects.get_mut(entry) else {
                return Ok(Outcome::default());
            };
            let applied = link.clear_key_with_tolerance(&key, at, tolerance);
            Ok(Outcome {
                created_id: None,
                applied,
            })
        }

        Command::ClearEffectKeys {
            clip_id,
            entry,
            key,
        } => {
            let timeline = project.active_mut();
            let Some(link) = timeline
                .clip_mut(&clip_id)
                .and_then(|clip| clip.video_effects.get_mut(entry))
            else {
                return Ok(Outcome::default());
            };
            let applied = link.clear_keys(&key);
            Ok(Outcome {
                created_id: None,
                applied,
            })
        }

        Command::SetClipSpeedCurve {
            clip_id,
            curve,
            ripple,
        } => {
            let timeline = project.active_mut();
            let Some(clip) = timeline.clip_mut(&clip_id) else {
                return Ok(Outcome::default());
            };
            let curve = curve.filter(|points| crate::speed::curve_of(points).is_some());
            let source_covered = clip.duration * clip.speed;
            let before = clip.clone();
            let mean = curve
                .as_ref()
                .map(|points| crate::speed::mean_of(points))
                .unwrap_or(clip.speed)
                .clamp(MIN_SPEED, MAX_SPEED);
            let applied = assign(&mut clip.speed_curve, curve)
                | assign(&mut clip.speed, mean)
                | assign(
                    &mut clip.duration,
                    (source_covered / mean).max(MIN_CLIP_DURATION),
                );
            make_room(timeline, &before, ripple);
            Ok(Outcome {
                created_id: None,
                applied,
            })
        }

        Command::MatchClip { clip_id, like } => {
            let timeline = project.active_mut();
            let Some(clip) = timeline.clip_mut(&clip_id) else {
                return Ok(Outcome::default());
            };
            let mut matched = *like;
            matched.id = clip.id.clone();
            matched.track_id = clip.track_id.clone();
            matched.media_id = clip.media_id.clone();
            matched.kind = clip.kind;
            matched.start = clip.start;
            matched.duration = clip.duration;
            matched.source_start = clip.source_start;
            matched.speed = clip.speed;
            matched.speed_curve = clip.speed_curve.clone();
            matched.detached_from = clip.detached_from.clone();
            matched.transition_in = clip.transition_in.clone();
            // A title's words and a shape's figure are what it is, and only
            // a clip of the same kind can wear them.
            if matched.text.is_some() != clip.text.is_some() {
                matched.text = clip.text.clone();
            }
            if matched.shape.is_some() != clip.shape.is_some() {
                matched.shape = clip.shape.clone();
            }
            let applied = assign(clip, matched);
            Ok(Outcome {
                created_id: None,
                applied,
            })
        }
        Command::SetClipTransform {
            clip_id,
            scale,
            offset_x,
            offset_y,
            rotation,
            stretch_x,
            stretch_y,
        } => {
            let timeline = project.active_mut();
            let Some(clip) = timeline.clip_mut(&clip_id) else {
                return Ok(Outcome::default());
            };
            let mut applied = false;
            if let Some(scale) = scale {
                applied |= assign(&mut clip.scale, scale.clamp(MIN_SCALE, MAX_SCALE));
            }
            if let Some(offset) = offset_x {
                applied |= assign(&mut clip.offset_x, offset.clamp(-MAX_OFFSET, MAX_OFFSET));
            }
            if let Some(offset) = offset_y {
                applied |= assign(&mut clip.offset_y, offset.clamp(-MAX_OFFSET, MAX_OFFSET));
            }
            if let Some(rotation) = rotation {
                applied |= assign(&mut clip.rotation, wrap_rotation(rotation));
            }
            if let Some(stretch) = stretch_x {
                applied |= assign(&mut clip.stretch_x, stretch.clamp(MIN_STRETCH, MAX_STRETCH));
            }
            if let Some(stretch) = stretch_y {
                applied |= assign(&mut clip.stretch_y, stretch.clamp(MIN_STRETCH, MAX_STRETCH));
            }
            Ok(Outcome {
                created_id: None,
                applied,
            })
        }

        Command::FrameClip {
            clip_id,
            framing,
            at,
        } => {
            let timeline = project.active();
            let frame = (timeline.video.width, timeline.video.height);
            let fps = timeline.video.rate();
            let Some(media) = timeline
                .clip(&clip_id)
                .and_then(|clip| project.media_by_id(&clip.media_id))
                .map(|item| (item.width, item.height))
            else {
                return Ok(Outcome::default());
            };
            let Some(clip) = project.active_mut().clip_mut(&clip_id) else {
                return Ok(Outcome::default());
            };
            let at = at.clamp(0.0, 1.0);
            let Some(scale) = clip.framing_scale(framing, media, frame, at) else {
                return Ok(Outcome::default());
            };
            let before = clip.clone();
            let tolerance = KeyTolerance::new(clip.duration, fps);
            clip.write_at_with_tolerance(KeyProperty::Scale, scale, at, tolerance);
            clip.write_at_with_tolerance(KeyProperty::OffsetX, 0.0, at, tolerance);
            clip.write_at_with_tolerance(KeyProperty::OffsetY, 0.0, at, tolerance);
            // A stretch is a picture pulled out of its shape, and neither a
            // fit nor a fill is: both are the picture as it was shot.
            clip.stretch_x = 1.0;
            clip.stretch_y = 1.0;
            Ok(Outcome {
                created_id: None,
                applied: *clip != before,
            })
        }

        _ => unreachable!("commands::apply routes only this module's commands here"),
    }
}

/// What a retimed clip does to the lane behind it. One that ends later
/// than `old_end` and would cover what follows it pushes the rest of the
/// lane along by the growth, as a freeze frame's does. On the magnetic
/// timeline (`ripple`) the lane follows the clip's end either way, so a
/// clip sped up leaves no gap, as a magnetic trim leaves none. Shared by
/// the constant rate and the curve, which both stretch a clip; `before`
/// is the clip as it was before either.
fn make_room(timeline: &mut Timeline, before: &Clip, ripple: bool) {
    let (clip_id, old_end) = (before.id.as_str(), before.start + before.duration);
    let Some(clip) = timeline.clip(clip_id) else {
        return;
    };
    let retime = linked_retime::Retime::new(before, clip);
    let (track_id, start, duration) = (clip.track_id.clone(), clip.start, clip.duration);
    let moved = start + duration - old_end;
    let pushed = moved > 0.0 && !timeline.is_free(&track_id, start, duration, &[clip_id]);
    if (ripple && moved != 0.0) || pushed {
        let main = timeline.background_lane().map(str::to_owned);
        // What lies over the clip's footage is carried with it before the
        // end of its old span is taken out, and after more is put in, so
        // the ripple below never moves it a second time.
        if moved < 0.0 {
            linked_retime::carry(timeline, main.as_deref(), &track_id, &retime);
        }
        for other in timeline.clips_where(|other| {
            other.id != clip_id
                && other.track_id == track_id
                && other.start >= old_end - crate::placement::TOUCH
        }) {
            other.start = (other.start + moved).max(0.0);
        }
        // Linkage: sped up, the clip gave back the end of its old span;
        // slowed down, it put more in at its old end.
        let ripple = if moved < 0.0 {
            clips::Ripple::Removed(vec![(old_end + moved, old_end)])
        } else {
            clips::Ripple::Inserted {
                at: old_end,
                length: moved,
            }
        };
        clips::follow_main(timeline, main.as_deref(), &track_id, ripple);
        if moved > 0.0 {
            linked_retime::carry(timeline, main.as_deref(), &track_id, &retime);
        }
    }
}

#[cfg(test)]
mod precision_tests {
    use super::*;
    use crate::model::{ClipKey, ParamKey};

    fn text_command() -> Command {
        Command::AddTextClip {
            track_id: None,
            above: true,
            start: 0.0,
            style: None,
            duration: Some(10_000.0),
            offset_y: None,
        }
    }

    fn fixture(num: i64, den: i64) -> (Project, IdMint, String) {
        let mut project = Project::default();
        project.active_mut().video.rate_num = num;
        project.active_mut().video.rate_den = den;
        let mut mint = IdMint::default();
        let id = crate::commands::apply(&mut project, &mut mint, text_command())
            .unwrap()
            .created_id
            .unwrap();
        project
            .active_mut()
            .clip_mut(&id)
            .unwrap()
            .video_effects
            .push(AppliedFilter {
                id: "precision-effect".into(),
                params: Default::default(),
                enabled: true,
                keys: Default::default(),
            });
        (project, mint, id)
    }

    fn set(id: &str, effect: bool, at: f64, value: f64) -> Command {
        if effect {
            Command::SetEffectKey {
                clip_id: id.into(),
                entry: 0,
                key: "amount".into(),
                at,
                value,
                ease: KeyEase::LINEAR,
            }
        } else {
            Command::SetClipKey {
                clip_id: id.into(),
                property: KeyProperty::OffsetX,
                at,
                value,
                ease: KeyEase::LINEAR,
            }
        }
    }

    fn clear(id: &str, effect: bool, at: f64) -> Command {
        if effect {
            Command::ClearEffectKey {
                clip_id: id.into(),
                entry: 0,
                key: "amount".into(),
                at,
            }
        } else {
            Command::ClearClipKey {
                clip_id: id.into(),
                property: KeyProperty::OffsetX,
                at,
            }
        }
    }

    fn run(project: &mut Project, mint: &mut IdMint, command: Command) -> bool {
        crate::commands::apply(project, mint, command)
            .unwrap()
            .applied
    }

    fn values(project: &Project, id: &str, effect: bool) -> Vec<(f64, f64)> {
        let clip = project.active().clip(id).unwrap();
        if effect {
            clip.video_effects[0]
                .keys_on("amount")
                .iter()
                .map(|k| (k.at, k.value))
                .collect()
        } else {
            clip.keys_on(KeyProperty::OffsetX)
                .map(|k| (k.at, k.value))
                .collect()
        }
    }

    fn seed(clip: &mut Clip, positions: &[(f64, f64)]) {
        clip.keys = positions
            .iter()
            .map(|&(at, value)| ClipKey {
                property: KeyProperty::OffsetX,
                at,
                value,
                ease: KeyEase::LINEAR,
            })
            .collect();
        clip.video_effects[0].keys.insert(
            "amount".into(),
            positions
                .iter()
                .map(|&(at, value)| ParamKey {
                    at,
                    value,
                    ease: KeyEase::LINEAR,
                })
                .collect(),
        );
    }

    #[test]
    fn precision_preserves_documented_key_guard_examples() {
        let (mut p, mut m, id) = fixture(30, 1);
        p.active_mut().clip_mut(&id).unwrap().duration = 10.0;
        assert!(run(
            &mut p,
            &mut m,
            Command::SetClipKey {
                clip_id: id.clone(),
                property: KeyProperty::MaskWidth,
                at: 0.5,
                value: 9.0,
                ease: KeyEase::LINEAR,
            }
        ));
        assert_eq!(p.active().clip(&id).unwrap().keys[0].value, 4.0);
        assert!(run(&mut p, &mut m, set(&id, false, 1.4, 2.0)));
        assert_eq!(values(&p, &id, false), vec![(1.0, 2.0)]);
        p.active_mut().clip_mut(&id).unwrap().keys.clear();
        assert!(run(&mut p, &mut m, set(&id, false, 0.51, 1.0)));
        assert!(!run(&mut p, &mut m, clear(&id, false, 0.5)));
        p.active_mut()
            .clip_mut(&id)
            .unwrap()
            .video_effects
            .push(AppliedFilter::new("second"));
        let before = p.clone();
        assert!(!run(
            &mut p,
            &mut m,
            Command::SetEffectKey {
                clip_id: id,
                entry: 5,
                key: "amount".into(),
                at: 0.5,
                value: 1.0,
                ease: KeyEase::LINEAR,
            }
        ));
        assert_eq!(p, before);
    }

    #[test]
    fn precision_preserves_documented_split_and_speed_examples() {
        let (mut p, mut m, id) = fixture(30, 1);
        p.active_mut().clip_mut(&id).unwrap().duration = 10.0;
        for (at, value) in [(0.0, 0.0), (1.0, 1.0)] {
            run(
                &mut p,
                &mut m,
                Command::SetClipKey {
                    clip_id: id.clone(),
                    property: KeyProperty::Opacity,
                    at,
                    value,
                    ease: KeyEase::LINEAR,
                },
            );
        }
        assert!(run(
            &mut p,
            &mut m,
            Command::SplitClips {
                clip_ids: vec![id],
                time: 5.0
            }
        ));
        let mut clips = p.active().clips.iter().collect::<Vec<_>>();
        assert_eq!(clips.len(), 2);
        clips.sort_by(|a, b| a.start.total_cmp(&b.start));
        for (clip, expected) in clips
            .iter()
            .zip([vec![(0.0, 0.0), (1.0, 0.5)], vec![(0.0, 0.5), (1.0, 1.0)]])
        {
            let keys = clip
                .keys_on(KeyProperty::Opacity)
                .map(|k| (k.at, k.value))
                .collect::<Vec<_>>();
            assert_eq!(keys, expected);
        }
        let (mut p, mut m, id) = fixture(30, 1);
        p.active_mut().clip_mut(&id).unwrap().duration = 10.0;
        run(&mut p, &mut m, set(&id, false, 0.5, 1.0));
        assert!(run(
            &mut p,
            &mut m,
            Command::SetClipSpeed {
                clip_id: id.clone(),
                speed: 2.0,
                ripple: false
            }
        ));
        let clip = p.active().clip(&id).unwrap();
        assert_eq!(clip.duration, 5.0);
        assert_eq!(clip.keys[0].at, 0.5);
        assert_eq!(clip.keys[0].at * clip.duration, 2.5);
    }

    #[test]
    fn command_precision_one_frame_keys_survive_at_all_timeline_rates() {
        for (num, den) in [(24, 1), (30, 1), (60, 1), (30000, 1001)] {
            for effect in [false, true] {
                let (mut p, mut m, id) = fixture(num, den);
                let frame = den as f64 / num as f64 / 10_000.0;
                assert!(run(&mut p, &mut m, set(&id, effect, 0.5, 1.0)));
                assert!(run(&mut p, &mut m, set(&id, effect, 0.5 + frame, 2.0)));
                assert_eq!(
                    values(&p, &id, effect),
                    vec![(0.5, 1.0), (0.5 + frame, 2.0)],
                    "rate={num}/{den}, effect={effect}"
                );
                assert!(!run(&mut p, &mut m, set(&id, effect, 0.5 + frame, 2.0)));
            }
        }
    }

    #[test]
    fn command_precision_inclusive_half_frame_and_positive_outside() {
        for (num, den) in [(24, 1), (30, 1), (60, 1), (30000, 1001)] {
            let half = (0.5 / (num as f64 / den as f64)) / 10_000.0;
            for effect in [false, true] {
                for (distance, count) in [(half * 0.75, 1), (half, 1), (half * 1.01, 2)] {
                    let (mut p, mut m, id) = fixture(num, den);
                    run(&mut p, &mut m, set(&id, effect, 0.0, 1.0));
                    run(&mut p, &mut m, set(&id, effect, distance, 2.0));
                    assert_eq!(
                        values(&p, &id, effect).len(),
                        count,
                        "rate={num}/{den}, effect={effect}, distance={distance}"
                    );
                }
            }
        }
    }

    #[test]
    fn command_precision_clear_only_nearest_dense_key() {
        for effect in [false, true] {
            let (mut p, mut m, id) = fixture(30, 1);
            let half = 1.0 / 600_000.0;
            let positions = [(0.5, 1.0), (0.5 + half * 0.75, 2.0)];
            seed(p.active_mut().clip_mut(&id).unwrap(), &positions);
            assert!(run(&mut p, &mut m, clear(&id, effect, positions[1].0)));
            assert_eq!(values(&p, &id, effect), vec![positions[0]]);
            assert!(!run(&mut p, &mut m, clear(&id, effect, 0.75)));
        }
    }

    #[test]
    fn command_precision_history_wire_and_nonfinite_rejection() {
        let mut editor = crate::Editor::new();
        let id = editor.apply(text_command()).unwrap().created_id.unwrap();
        let first = set(&id, false, 0.5, 1.0);
        let wire = serde_json::to_value(&first).unwrap();
        assert_eq!(wire["at"], 0.5);
        assert_eq!(wire["value"], 1.0);
        assert!(wire.get("tolerance").is_none());
        editor.apply(serde_json::from_value(wire).unwrap()).unwrap();
        let second = 0.5 + 1.0 / 300_000.0;
        editor.apply(set(&id, false, second, 2.0)).unwrap();
        assert_eq!(values(editor.project(), &id, false).len(), 2);
        editor.apply(clear(&id, false, second)).unwrap();
        assert_eq!(values(editor.project(), &id, false), vec![(0.5, 1.0)]);
        assert!(editor.undo());
        assert_eq!(values(editor.project(), &id, false).len(), 2);
        assert!(editor.redo());
        let before = editor.project().clone();
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            for effect in [false, true] {
                assert!(editor.apply(set(&id, effect, bad, 1.0)).is_err());
                assert!(editor.apply(set(&id, effect, 0.5, bad)).is_err());
                assert!(editor.apply(clear(&id, effect, bad)).is_err());
            }
        }
        assert_eq!(editor.project(), &before);
    }

    #[test]
    fn command_precision_trim_split_freeze_use_old_duration_for_edges() {
        for operation in ["trim", "split", "freeze"] {
            let (mut p, mut m, id) = fixture(30, 1);
            let frame = 1.0 / 300_000.0;
            let clip = p.active_mut().clip_mut(&id).unwrap();
            // Image permits FreezeFrame without an external still asset.
            if operation == "freeze" {
                clip.kind = ClipKind::Image;
            }
            seed(clip, &[(0.5 - frame, 0.0), (0.5 + frame * 0.75, 1.0)]);
            let command = match operation {
                "trim" => Command::TrimClip {
                    clip_id: id.clone(),
                    edge: TrimEdge::End,
                    delta: -5000.0,
                    ripple: false,
                },
                "split" => Command::SplitClips {
                    clip_ids: vec![id.clone()],
                    time: 5000.0,
                },
                _ => Command::FreezeFrame {
                    clip_id: id.clone(),
                    time: 5000.0,
                    duration: Some(1.0),
                    still: None,
                },
            };
            assert!(run(&mut p, &mut m, command));
            assert_eq!(p.active().clip(&id).unwrap().duration, 5000.0);
            for effect in [false, true] {
                let keys = values(&p, &id, effect);
                assert_eq!(keys.len(), 2, "{operation}, effect={effect}");
                assert_eq!(keys[1].0, 1.0);
                assert!(
                    (keys[1].1 - 4.0 / 7.0).abs() < 1e-9,
                    "{operation}, effect={effect}: must interpolate, not clamp outside key: {keys:?}"
                );
            }
        }
    }

    #[test]
    fn command_precision_chapter_overlay_cap_reanchors_with_old_duration() {
        let (mut p, mut m, id) = fixture(30, 1);
        p.active_mut().clip_mut(&id).unwrap().kind = ClipKind::Image;
        p.active_mut().linkage = true;
        run(
            &mut p,
            &mut m,
            Command::SplitClips {
                clip_ids: vec![id.clone()],
                time: 5000.0,
            },
        );
        let tail = p
            .active()
            .clips
            .iter()
            .find(|clip| clip.id != id)
            .unwrap()
            .id
            .clone();
        let overlay = crate::commands::apply(
            &mut p,
            &mut m,
            Command::AddChapterOverlayClip {
                track_id: None,
                start: Some(0.0),
                duration: Some(10_000.0),
                style: None,
                name: None,
            },
        )
        .unwrap()
        .created_id
        .unwrap();
        let frame = 1.0 / 300_000.0;
        let clip = p.active_mut().clip_mut(&overlay).unwrap();
        clip.video_effects.push(AppliedFilter {
            id: "precision-effect".into(),
            params: Default::default(),
            enabled: true,
            keys: Default::default(),
        });
        seed(clip, &[(0.5 - frame, 0.0), (0.5 + frame * 0.75, 1.0)]);
        assert!(run(
            &mut p,
            &mut m,
            Command::RemoveClips {
                clip_ids: vec![tail],
                ripple: true,
            }
        ));
        assert_eq!(p.active().clip(&overlay).unwrap().duration, 5000.0);
        for effect in [false, true] {
            let keys = values(&p, &overlay, effect);
            assert_eq!(keys.len(), 2);
            assert_eq!(keys[1].0, 1.0);
            assert!((keys[1].1 - 4.0 / 7.0).abs() < 1e-9, "{keys:?}");
        }
    }

    #[test]
    fn command_precision_merge_uses_new_destination_duration() {
        let (mut p, mut m, id) = fixture(30, 1);
        let frame = 1.0 / 300_000.0;
        seed(
            p.active_mut().clip_mut(&id).unwrap(),
            &[(0.5, 1.0), (0.5 + frame, 2.0)],
        );
        assert!(run(
            &mut p,
            &mut m,
            Command::SplitClips {
                clip_ids: vec![id.clone()],
                time: 2500.0,
            }
        ));
        let ids = p
            .active()
            .clips
            .iter()
            .map(|clip| clip.id.clone())
            .collect();
        assert!(run(&mut p, &mut m, Command::MergeClips { clip_ids: ids }));
        for effect in [false, true] {
            let keys = values(&p, &id, effect);
            assert!(
                keys.iter()
                    .any(|&(at, value)| (at - 0.5).abs() < 1e-14 && value == 1.0),
                "{keys:?}"
            );
            assert!(
                keys.iter()
                    .any(|&(at, value)| (at - (0.5 + frame)).abs() < 1e-14 && value == 2.0),
                "{keys:?}"
            );
        }
    }
}
