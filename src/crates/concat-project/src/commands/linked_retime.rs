// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Linkage under a speed change: what lies over a retimed main-lane clip
//! follows its footage instead of the time its end gained or lost.

use concat_core::Rational;

use super::*;
use crate::placement::TOUCH;
use crate::source_map::engine_clip;

/// What a speed change did to the time inside the retimed clip: where an
/// instant of its old span plays now. The clip keeps its start, so only
/// the end and what lies between move.
pub(super) struct Retime {
    before: concat_core::Clip,
    after: concat_core::Clip,
    start: f64,
    old_end: f64,
    new_end: f64,
}

impl Retime {
    /// `before` is the retimed clip as it was, `after` as it is now.
    pub(super) fn new(before: &Clip, after: &Clip) -> Retime {
        Retime {
            before: engine_clip(before),
            after: engine_clip(after),
            start: before.start,
            old_end: before.start + before.duration,
            new_end: after.start + after.duration,
        }
    }

    /// Where the footage shown at `t`, timeline seconds over the old span,
    /// is shown now. Both ends are answered here: the engine's maps are
    /// half-open, and a caption ending on the clip's end ends on its new
    /// one. Constant rates scale in proportion, exactly; a curve goes
    /// through the engine's map, source and back.
    fn at(&self, t: f64) -> f64 {
        if t <= self.start {
            return self.start;
        }
        if t >= self.old_end {
            return self.new_end;
        }
        if self.constant() {
            let scale = (self.new_end - self.start) / (self.old_end - self.start);
            return self.start + (t - self.start) * scale;
        }
        Rational::approximate(t)
            .and_then(|t| self.before.source_time_at(t))
            .and_then(|source| self.after.timeline_time_of(source))
            .map_or(self.new_end, Rational::as_f64)
            .clamp(self.start, self.new_end)
    }

    /// Where a point at `t` over the old span is now, by [`Retime::at`];
    /// None for one outside the span (within [`TOUCH`] of it counts as
    /// in), which the ripple moves instead.
    pub(super) fn carried_time(&self, t: f64) -> Option<f64> {
        (t >= self.start - TOUCH && t <= self.old_end + TOUCH).then(|| self.at(t))
    }

    fn constant(&self) -> bool {
        self.before.retime.is_none() && self.after.retime.is_none()
    }

    /// `clip` carried through the map, or None for a sound or a picture
    /// whose rate would leave the range a speed can have: that one follows
    /// the main lane's ripple as it did before.
    fn carried(&self, clip: &Clip) -> Option<Clip> {
        let start = self.at(clip.start);
        let duration = (self.at(clip.start + clip.duration) - start).max(MIN_CLIP_DURATION);
        // Held to a frame, it ends on the clip's new end rather than over
        // the next clip; the clip itself is never shorter than a frame.
        let start = start.min(self.new_end - duration).max(self.start);
        let ratio = duration / clip.duration;
        let mut carried = clip.clone();
        // Footage keeps the stretch of source it covers, as a speed change
        // does; only its rate follows the time it now has.
        if matches!(clip.kind, ClipKind::Video | ClipKind::Audio) {
            let rate =
                |speed: f64| Some(speed / ratio).filter(|s| (MIN_SPEED..=MAX_SPEED).contains(s));
            carried.speed = rate(clip.speed)?;
            for point in carried.speed_curve.iter_mut().flatten() {
                point.speed = rate(point.speed)?;
                point.slope = point.slope.map(|slope| slope / ratio);
            }
        }
        carried.start = start;
        carried.duration = duration;
        carried.fade_in = (clip.fade_in * ratio).min(duration);
        carried.fade_out = (clip.fade_out * ratio).min(duration);
        // A key is a fraction of the clip, which a proportional map keeps
        // on the same frame; under a curve each one is mapped itself.
        if !self.constant() {
            let warp = |at: f64| {
                ((self.at(clip.start + at * clip.duration) - start) / duration).clamp(0.0, 1.0)
            };
            for key in &mut carried.keys {
                key.at = warp(key.at);
            }
            for link in carried
                .filters
                .iter_mut()
                .chain(carried.video_effects.iter_mut())
            {
                for key in link.keys.values_mut().flatten() {
                    key.at = warp(key.at);
                }
            }
        }
        Some(carried)
    }
}

/// Linkage over a retimed main-lane clip: every clip on another lane that
/// lies wholly over its old span is carried with the footage it was placed
/// against - a caption on its words, a mosaic on its face - rather than
/// left on the old time or deleted with the end of the span. Off the main
/// lane, or with linkage off, nothing is.
pub(super) fn carry(timeline: &mut Timeline, main: Option<&str>, lane: &str, retime: &Retime) {
    if !timeline.linkage || main != Some(lane) {
        return;
    }
    super::markers::carry(timeline, retime);
    for clip in timeline.clips_where(|clip| {
        clip.track_id != lane
            && clip.start >= retime.start - TOUCH
            && clip.start + clip.duration <= retime.old_end + TOUCH
    }) {
        if let Some(carried) = retime.carried(clip) {
            *clip = carried;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::Editor;

    /// Two 4 s clips of one file on the main lane, at 0 and 4 s.
    fn cut() -> (Editor, String, [String; 2]) {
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
        let mut add = |start: f64| {
            editor
                .apply(Command::AddClip {
                    media_id: media_id.clone(),
                    track_id: track_id.clone(),
                    start,
                    ripple: false,
                })
                .expect("adds")
                .created_id
                .expect("id")
        };
        let main = [add(0.0), add(4.0)];
        (editor, media_id, main)
    }

    /// [`cut`] with a third 4 s clip at 8 s, and 1 s transitions over
    /// the cuts at 4 and 8 s on the lane above.
    fn cut_with_transitions() -> (Editor, [String; 3], [String; 2]) {
        let (mut editor, media_id, [a, b]) = cut();
        let track_id = editor.project().active().tracks[0].id.clone();
        let c = editor
            .apply(Command::AddClip {
                media_id,
                track_id,
                start: 8.0,
                ripple: false,
            })
            .expect("adds")
            .created_id
            .expect("id");
        let mut transition = |start: f64| {
            editor
                .apply(Command::AddTransitionClip {
                    track_id: None,
                    start,
                    duration: Some(1.0),
                    transition_id: "concat.push".to_owned(),
                    name: "Push".to_owned(),
                })
                .expect("adds")
                .created_id
                .expect("id")
        };
        let over = [transition(3.5), transition(7.5)];
        (editor, [a, b, c], over)
    }

    /// clip-timing, "Linked lanes follow the main lane", Example
    /// concat-egy.18: a transition follows its cut by its centre.
    #[test]
    fn a_transition_stays_centred_on_its_cut() {
        let (mut editor, [a, _, _], [at4, at8]) = cut_with_transitions();
        editor
            .apply(Command::SetClipSpeed {
                clip_id: a,
                speed: 0.5,
                ripple: true,
            })
            .expect("slows");
        assert_span(
            &editor,
            &at4,
            (7.5, 8.5),
            "slowed: over the cut, now at 8 s",
        );
        assert_span(
            &editor,
            &at8,
            (11.5, 12.5),
            "slowed: moved with the later cut",
        );

        let (mut editor, [a, _, _], [at4, _]) = cut_with_transitions();
        editor
            .apply(Command::SetClipSpeed {
                clip_id: a,
                speed: 2.0,
                ripple: true,
            })
            .expect("speeds up");
        assert_span(&editor, &at4, (1.5, 2.5), "sped up: onto the cut at 2 s");

        let (mut editor, [_, b, _], [at4, at8]) = cut_with_transitions();
        editor
            .apply(Command::RemoveClips {
                clip_ids: vec![b],
                ripple: true,
            })
            .expect("removes");
        assert_span(&editor, &at8, (3.5, 4.5), "removed: onto the cut at 4 s");
        assert_span(
            &editor,
            &at4,
            (3.5, 4.5),
            "removed: stays on the cut at 4 s",
        );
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

    fn span(editor: &Editor, clip_id: &str) -> (f64, f64) {
        let clip = editor
            .project()
            .active()
            .clip(clip_id)
            .unwrap_or_else(|| panic!("{clip_id} is still there"));
        (clip.start, clip.start + clip.duration)
    }

    #[track_caller]
    fn assert_span(editor: &Editor, clip_id: &str, expected: (f64, f64), why: &str) {
        let (start, end) = span(editor, clip_id);
        assert!(
            (start - expected.0).abs() < 1e-9 && (end - expected.1).abs() < 1e-9,
            "{why}: {clip_id} spans {start}..{end}, expected {}..{}",
            expected.0,
            expected.1
        );
    }

    fn speed(clip_id: &str, speed: f64, ripple: bool) -> Command {
        Command::SetClipSpeed {
            clip_id: clip_id.to_owned(),
            speed,
            ripple,
        }
    }

    /// concat-egy.3.16: captions placed on the words of a 4 s clip stay on
    /// them when the clip is sped up, and none is deleted.
    #[test]
    fn a_speed_up_carries_the_captions_over_the_footage() {
        let (mut editor, _, main) = cut();
        let first = caption(&mut editor, 0.5, 1.5);
        let second = caption(&mut editor, 2.5, 3.5);
        let third = caption(&mut editor, 4.5, 5.0);
        editor.apply(speed(&main[0], 2.0, true)).expect("retimes");
        assert_span(&editor, &main[1], (2.0, 6.0), "the main lane closes up");
        assert_span(&editor, &first, (0.25, 0.75), "carried with its words");
        assert_span(&editor, &second, (1.25, 1.75), "carried, not deleted");
        assert_span(&editor, &third, (2.5, 3.0), "after the clip: follows");
    }

    fn speed_up_with_captions(editor: &mut Editor) -> [String; 3] {
        [
            caption(editor, 0.5, 1.5),
            caption(editor, 2.5, 3.5),
            caption(editor, 4.5, 5.0),
        ]
    }

    fn clip<'a>(editor: &'a Editor, clip_id: &str) -> &'a Clip {
        editor.project().active().clip(clip_id).expect("there")
    }

    /// A clip of `kind` placed on a lane of its own, out of any command's
    /// way, as a document can hold it.
    fn placed(editor: &mut Editor, id: &str, kind: ClipKind, start: f64, end: f64) -> String {
        let track_id = editor
            .apply(Command::AddTrack { bottom: false })
            .expect("adds")
            .created_id
            .expect("id");
        let clip = Clip::blank(id, &track_id, kind, id, start, end - start);
        editor
            .project_mut()
            .active_mut()
            .clips
            .push(std::sync::Arc::new(clip));
        id.to_owned()
    }

    #[test]
    fn a_slow_down_stretches_what_lies_over_the_clip() {
        let (mut editor, _, main) = cut();
        let faded = caption(&mut editor, 0.5, 1.5);
        editor
            .apply(Command::UpdateClip {
                clip_id: faded.clone(),
                patch: ClipPatch {
                    fade_in: Some(0.2),
                    fade_out: Some(0.2),
                    ..ClipPatch::default()
                },
            })
            .expect("fades");
        let last = caption(&mut editor, 3.5, 4.0);
        let after = caption(&mut editor, 4.5, 5.0);
        editor.apply(speed(&main[0], 0.5, true)).expect("retimes");
        assert_span(&editor, &main[1], (8.0, 12.0), "the main lane opens");
        assert_span(&editor, &faded, (1.0, 3.0), "stretched with its words");
        let faded = clip(&editor, &faded);
        assert!((faded.fade_in - 0.4).abs() < 1e-9, "{}", faded.fade_in);
        assert!((faded.fade_out - 0.4).abs() < 1e-9, "{}", faded.fade_out);
        assert_span(&editor, &last, (7.0, 8.0), "past the old end, moved once");
        assert_span(&editor, &after, (8.5, 9.0), "after the clip: along");
    }

    #[test]
    fn a_caption_ending_on_the_clip_ends_on_its_new_end() {
        let (mut editor, _, main) = cut();
        let words = caption(&mut editor, 3.0, 4.0);
        editor.apply(speed(&main[0], 2.0, true)).expect("retimes");
        assert_span(&editor, &words, (1.5, 2.0), "ends where the clip ends");
    }

    /// What runs across the old end is not over the clip's footage alone,
    /// and keeps the rule it had: one starting before the span that went
    /// stays, one starting inside it lands on the cut.
    #[test]
    fn a_clip_across_the_edit_keeps_the_upstream_rule() {
        let (mut editor, _, main) = cut();
        let early = caption(&mut editor, 1.0, 5.0);
        let late = caption(&mut editor, 3.0, 5.0);
        editor.apply(speed(&main[0], 2.0, true)).expect("retimes");
        assert_span(&editor, &early, (1.0, 5.0), "starts before the cut: stays");
        assert_span(
            &editor,
            &late,
            (2.0, 4.0),
            "starts in what went: on the cut",
        );
    }

    #[test]
    fn with_linkage_off_the_other_lanes_stay() {
        let (mut editor, _, main) = cut();
        let captions = speed_up_with_captions(&mut editor);
        let timeline_id = editor.project().active().id.clone();
        editor
            .apply(Command::SetTimelineLinkage {
                timeline_id,
                on: false,
            })
            .expect("unlinks");
        editor.apply(speed(&main[0], 2.0, true)).expect("retimes");
        assert_span(&editor, &main[1], (2.0, 6.0), "its own lane closes");
        assert_span(&editor, &captions[0], (0.5, 1.5), "unlinked");
        assert_span(&editor, &captions[1], (2.5, 3.5), "unlinked");
        assert_span(&editor, &captions[2], (4.5, 5.0), "unlinked");
    }

    #[test]
    fn a_retime_off_the_main_lane_carries_nothing() {
        let (mut editor, media_id, _) = cut();
        let upper = editor.project().active().tracks[1].id.clone();
        let broll = editor
            .apply(Command::AddClip {
                media_id,
                track_id: upper,
                start: 10.0,
                ripple: false,
            })
            .expect("adds")
            .created_id
            .expect("id");
        let words = caption(&mut editor, 10.5, 11.5);
        editor.apply(speed(&broll, 2.0, true)).expect("retimes");
        assert_span(&editor, &broll, (10.0, 12.0), "retimed");
        assert_span(&editor, &words, (10.5, 11.5), "not the main lane");
    }

    #[test]
    fn a_plain_speed_up_carries_nothing() {
        let (mut editor, _, main) = cut();
        let captions = speed_up_with_captions(&mut editor);
        editor.apply(speed(&main[0], 2.0, false)).expect("retimes");
        assert_span(&editor, &main[1], (4.0, 8.0), "the gap stays");
        assert_span(&editor, &captions[0], (0.5, 1.5), "no ripple, no linkage");
        assert_span(&editor, &captions[1], (2.5, 3.5), "no ripple, no linkage");
        assert_span(&editor, &captions[2], (4.5, 5.0), "no ripple, no linkage");
    }

    #[test]
    fn a_carried_clip_is_never_shorter_than_a_frame_of_sixty() {
        let (mut editor, _, main) = cut();
        let blink = caption(&mut editor, 1.0, 1.05);
        editor.apply(speed(&main[0], 16.0, true)).expect("retimes");
        let (start, end) = span(&editor, &blink);
        assert!((start - 1.0 / 16.0).abs() < 1e-9, "{start}");
        assert!((end - start - MIN_CLIP_DURATION).abs() < 1e-9, "{end}");
    }

    /// The last frame of sixty of the clip, sped up, is shorter than a
    /// frame and held to one, which must not end past the clip's new end.
    #[test]
    fn a_floored_caption_at_the_end_stays_inside_the_clip() {
        let (mut editor, _, main) = cut();
        let tail = caption(&mut editor, 4.0 - MIN_CLIP_DURATION, 4.0);
        editor.apply(speed(&main[0], 16.0, true)).expect("retimes");
        assert_span(
            &editor,
            &tail,
            (0.25 - MIN_CLIP_DURATION, 0.25),
            "kept, ending on the new end",
        );
    }

    /// The same floor near the end, short of the deleting tolerance: the
    /// caption must not run over the next clip's footage.
    #[test]
    fn a_floored_clip_never_runs_past_the_new_end() {
        let (mut editor, _, main) = cut();
        let words = caption(&mut editor, 3.95, 4.0);
        let mosaic = placed(&mut editor, "mosaic", ClipKind::Layer, 3.95, 4.0);
        editor.apply(speed(&main[0], 16.0, true)).expect("retimes");
        let expected = (0.25 - MIN_CLIP_DURATION, 0.25);
        assert_span(&editor, &words, expected, "held to a frame, inside");
        assert_span(&editor, &mosaic, expected, "held to a frame, inside");
    }

    fn key(editor: &mut Editor, clip_id: &str, at: f64, value: f64) {
        editor
            .apply(Command::SetClipKey {
                clip_id: clip_id.to_owned(),
                property: KeyProperty::Opacity,
                at,
                value,
                ease: KeyEase::LINEAR,
            })
            .expect("keys");
    }

    fn key_ats(editor: &Editor, clip_id: &str) -> Vec<f64> {
        clip(editor, clip_id)
            .keys
            .iter()
            .map(|key| key.at)
            .collect()
    }

    #[test]
    fn a_constant_rate_leaves_the_keys_where_they_are() {
        let (mut editor, _, main) = cut();
        let words = caption(&mut editor, 1.0, 3.0);
        key(&mut editor, &words, 0.25, 0.0);
        key(&mut editor, &words, 0.75, 1.0);
        let before = key_ats(&editor, &words);
        editor.apply(speed(&main[0], 2.0, true)).expect("retimes");
        assert_span(&editor, &words, (0.5, 1.5), "carried");
        assert_eq!(key_ats(&editor, &words), before);
    }

    fn ramp() -> Vec<SpeedPoint> {
        [(0.0, 1.0), (1.0, 3.0)]
            .into_iter()
            .map(|(at, speed)| SpeedPoint {
                at,
                speed,
                slope: None,
            })
            .collect()
    }

    /// Under a curve the time map is the engine's, source and back, and a
    /// key rides it to stay on its frame.
    #[test]
    fn a_curve_carries_through_the_engine_map() {
        let (mut editor, _, main) = cut();
        let words = caption(&mut editor, 1.0, 2.0);
        key(&mut editor, &words, 0.5, 1.0);
        let mosaic = placed(&mut editor, "mosaic", ClipKind::Layer, 1.0, 2.0);
        editor
            .project_mut()
            .active_mut()
            .clip_mut(&mosaic)
            .expect("there")
            .video_effects
            .push(AppliedFilter {
                id: "concat.pixelate".into(),
                params: Default::default(),
                enabled: true,
                keys: [(
                    "size".to_owned(),
                    vec![crate::model::ParamKey {
                        at: 0.5,
                        value: 1.0,
                        ease: KeyEase::LINEAR,
                    }],
                )]
                .into(),
            });
        let before = engine_clip(clip(&editor, &main[0]));
        editor
            .apply(Command::SetClipSpeedCurve {
                clip_id: main[0].clone(),
                curve: Some(ramp()),
                ripple: true,
            })
            .expect("ramps");
        let engine = |t: f64| {
            let after = engine_clip(clip(&editor, &main[0]));
            let source = before
                .source_time_at(Rational::approximate(t).expect("a time"))
                .expect("inside");
            after.timeline_time_of(source).expect("inside").as_f64()
        };
        let (start, end) = span(&editor, &words);
        assert!(
            (start - engine(1.0)).abs() < 1e-5,
            "{start} vs {}",
            engine(1.0)
        );
        assert!((end - engine(2.0)).abs() < 1e-5, "{end} vs {}", engine(2.0));
        assert!(end < 2.0, "sped up over the ramp: {end}");
        let at = key_ats(&editor, &words)[0];
        let expected = (engine(1.5) - start) / (end - start);
        assert!((at - expected).abs() < 1e-4, "{at} vs {expected}");
        assert!(
            (at - 0.5).abs() > 1e-3,
            "the key moved with its frame: {at}"
        );
        let effect = clip(&editor, &mosaic).video_effects[0].keys["size"][0].at;
        assert!(
            (effect - at).abs() < 1e-9,
            "an effect's key rides too: {effect}"
        );
    }

    /// A curve that averages 1x moves the footage inside the clip but not
    /// the clip's end, and only a moved end or a push starts a carry.
    #[test]
    fn a_curve_that_keeps_the_length_carries_nothing() {
        let (mut editor, _, main) = cut();
        let words = caption(&mut editor, 0.5, 1.5);
        let mut curve = ramp();
        (curve[0].speed, curve[1].speed) = (0.5, 1.5);
        let outcome = editor
            .apply(Command::SetClipSpeedCurve {
                clip_id: main[0].clone(),
                curve: Some(curve),
                ripple: true,
            })
            .expect("reshapes");
        assert!(outcome.applied && clip(&editor, &main[0]).speed_curve.is_some());
        assert_eq!(span(&editor, &main[0]), (0.0, 4.0), "as long as before");
        assert_eq!(span(&editor, &main[1]), (4.0, 8.0), "nothing pushed");
        // The footage under it now starts playing at 0.83 s.
        assert_eq!(span(&editor, &words), (0.5, 1.5), "not carried");
    }

    /// A caption may stick out by [`TOUCH`] at either end of the clip and
    /// still be over it; past that it follows the ripple instead.
    #[test]
    fn a_caption_is_over_the_clip_up_to_the_touching_distance() {
        let (within, past) = (TOUCH / 2.0, TOUCH * 2.0);
        let (mut editor, _, main) = cut();
        let over = caption(&mut editor, 3.0, 4.0 + within);
        let across = caption(&mut editor, 3.0, 4.0 + past);
        editor.apply(speed(&main[0], 2.0, true)).expect("retimes");
        assert_span(&editor, &over, (1.5, 2.0), "carried, onto the new end");
        assert_span(&editor, &across, (2.0, 3.0 + past), "on the cut, unscaled");

        let (mut editor, _, main) = cut();
        let over = caption(&mut editor, 4.0 - within, 5.0);
        let across = caption(&mut editor, 4.0 - past, 5.0);
        editor.apply(speed(&main[1], 2.0, true)).expect("retimes");
        assert_span(&editor, &over, (4.0, 4.5), "carried, from the start");
        assert_span(&editor, &across, (4.0 - past, 5.0), "starts before: stays");
    }

    #[test]
    fn layers_shapes_sound_layers_and_stills_are_carried() {
        let (mut editor, _, main) = cut();
        let kinds = [
            ClipKind::Layer,
            ClipKind::SoundLayer,
            ClipKind::Shape,
            ClipKind::Image,
        ];
        let ids: Vec<String> = kinds
            .iter()
            .enumerate()
            .map(|(n, kind)| placed(&mut editor, &format!("x{n}"), *kind, 0.5, 1.5))
            .collect();
        editor.apply(speed(&main[0], 2.0, true)).expect("retimes");
        for id in &ids {
            assert_span(&editor, id, (0.25, 0.75), "carried");
            assert_eq!(clip(&editor, id).speed, 1.0, "no footage, no rate");
        }
    }

    #[test]
    fn detached_sound_is_retimed_with_its_picture() {
        let (mut editor, _, main) = cut();
        editor
            .apply(Command::DetachAudio {
                clip_id: main[0].clone(),
            })
            .expect("detaches");
        let sound = editor
            .project()
            .active()
            .clips
            .iter()
            .find(|clip| clip.detached_from.as_deref() == Some(main[0].as_str()))
            .expect("detached")
            .id
            .clone();
        editor.apply(speed(&main[0], 2.0, true)).expect("retimes");
        assert_span(&editor, &sound, (0.0, 2.0), "with its picture");
        let sound = clip(&editor, &sound);
        assert_eq!(sound.speed, 2.0);
        assert!(
            (sound.duration * sound.speed - 4.0).abs() < 1e-9,
            "same source"
        );
    }

    /// Footage already at the fastest rate cannot be sped up with the
    /// picture under it, and keeps the rule it had.
    #[test]
    fn footage_past_the_fastest_rate_is_left_to_the_upstream_rule() {
        let (mut editor, _, main) = cut();
        let fast = placed(&mut editor, "fast", ClipKind::Video, 1.0, 1.25);
        editor
            .project_mut()
            .active_mut()
            .clip_mut(&fast)
            .expect("there")
            .speed = MAX_SPEED;
        editor.apply(speed(&main[0], 2.0, true)).expect("retimes");
        assert_span(&editor, &fast, (1.0, 1.25), "starts before the cut: stays");
        assert_eq!(clip(&editor, &fast).speed, MAX_SPEED);
    }

    #[test]
    fn hidden_lanes_are_carried_as_shown_ones() {
        let (mut editor, _, main) = cut();
        let captions = speed_up_with_captions(&mut editor);
        for track in &mut editor.project_mut().active_mut().tracks {
            track.visible = false;
        }
        editor.apply(speed(&main[0], 2.0, true)).expect("retimes");
        assert_span(&editor, &captions[0], (0.25, 0.75), "hidden, carried");
        assert_span(&editor, &captions[1], (1.25, 1.75), "hidden, carried");
        assert_span(&editor, &captions[2], (2.5, 3.0), "hidden, follows");
    }

    #[test]
    fn one_undo_takes_the_speed_change_and_the_carry_back() {
        let (mut editor, _, main) = cut();
        let captions = speed_up_with_captions(&mut editor);
        let before = editor.project().active().clone();
        editor.apply(speed(&main[0], 2.0, true)).expect("retimes");
        assert!(editor.undo());
        assert_eq!(editor.project().active(), &before);
        assert_span(&editor, &captions[1], (2.5, 3.5), "back over its words");
    }
}
