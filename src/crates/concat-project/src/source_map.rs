// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Where a media item's source instants play on a timeline.
//!
//! The engine owns the map both ways - [`concat_core::Clip::source_time_at`]
//! and its inverse, [`concat_core::Clip::timeline_time_of`]. This module
//! only turns a project clip into the engine's clip, with the speed curve
//! the export builds for it, and asks the engine: it does no time
//! arithmetic of its own.

use concat_core::timeline::MediaRef;
use concat_core::{FrameRate, Rational};

use crate::model::ranges::{MAX_SPEED, MAX_TIME, MIN_SPEED};
use crate::model::{Clip, ClipKind, Timeline};
use crate::speed::curve_of;

/// The farthest source instant any clip reaches: an in-point at the
/// ceiling plus the longest clip played at the fastest speed. Nothing
/// plays past it, so an instant there is answered without the arithmetic.
pub const SOURCE_REACH: f64 = MAX_TIME + MAX_TIME * MAX_SPEED;

/// The engine's clip for a project clip in the project/audio microsecond
/// domain: its timing to the microsecond and the export's speed curve.
///
/// Video export/preview and picture-frame GUI readers instead quantise clip
/// `start`, `duration` and `source_start` onto the output frame grid first
/// through [`video_engine_clip`] and [`video_source_at`]; audio, waveforms,
/// transcription and `timeline.mapSourceTime` stay in this microsecond domain.
pub fn engine_clip(clip: &Clip) -> concat_core::Clip {
    // The document reader has already held these to their ranges.
    let exact = |value: f64| Rational::approximate(value).unwrap_or(Rational::ZERO);
    let mut engine =
        concat_core::Clip::new(MediaRef::new(""), exact(clip.start), exact(clip.duration));
    engine.source_start = exact(clip.source_start);
    engine.speed = Rational::approximate(clip.speed).unwrap_or(Rational::ONE);
    engine.retime = clip.speed_curve.as_deref().and_then(curve_of);
    engine
}

/// Rounds `seconds` to the nearest output frame boundary on `rate`, clamping
/// non-finite, negative, and oversize inputs cleanly without overflowing.
pub fn quantise_video_time(seconds: f64, rate: FrameRate) -> Rational {
    if seconds.is_nan() || seconds <= 0.0 {
        return Rational::ZERO;
    }
    let fps = rate.fps();
    let max_index = (i64::MAX / 4) / fps.denominator().max(1);
    let raw = (seconds * fps.as_f64()).round();
    let index = if !raw.is_finite() || raw >= max_index as f64 {
        max_index
    } else {
        (raw.max(0.0) as i64).min(max_index)
    };
    rate.time_of_frame(index)
}

/// Rebases a frame-grid timestamp around `origin` without rounding a raw
/// subtraction, matching video export's range-origin handling.
pub fn quantise_video_time_at(seconds: f64, rate: FrameRate, origin: f64) -> Rational {
    quantise_video_time(seconds + origin, rate) - quantise_video_time(origin, rate)
}

/// The engine's clip for `clip` on `rate`'s output frame grid, matching how
/// video export and preview flatten `start`, `duration` and `source_start`
/// individually onto the video grid before evaluating frames.
pub fn video_engine_clip(clip: &Clip, rate: FrameRate) -> concat_core::Clip {
    let start = quantise_video_time(clip.start, rate);
    let duration = quantise_video_time(clip.duration, rate);
    let mut engine = concat_core::Clip::new(MediaRef::new(""), start, duration);
    engine.source_start = quantise_video_time(clip.source_start, rate);
    if clip.kind != ClipKind::Image {
        let speed = if clip.speed.is_finite() {
            clip.speed.clamp(MIN_SPEED, MAX_SPEED)
        } else {
            1.0
        };
        engine.speed = Rational::approximate(speed).unwrap_or(Rational::ONE);
        engine.retime = clip.speed_curve.as_deref().and_then(curve_of);
    }
    engine
}

/// The source second shown for `clip` at timeline instant `at` on `rate`'s
/// video output frame grid: `at`, `clip.start`, `clip.duration` and
/// `clip.source_start` are quantised onto `rate` and held to the clip's
/// quantised `[source_start, source_start + source_duration]` span.
pub fn video_source_at(clip: &Clip, at: f64, rate: FrameRate) -> f64 {
    let engine = video_engine_clip(clip, rate);
    if at.is_nan() || at < 0.0 || engine.duration.is_zero() {
        return engine.source_start.as_f64();
    }
    let quantised_at = quantise_video_time(at, rate);
    if quantised_at < engine.start {
        return engine.source_start.as_f64();
    }
    engine
        .source_time_at(quantised_at)
        .unwrap_or_else(|| engine.source_start + engine.source_duration())
        .as_f64()
}

/// One place a source instant plays on a timeline.
#[derive(Clone, PartialEq, Debug)]
pub struct SourceHit {
    /// The clip that plays it.
    pub clip_id: String,
    /// The clip's lane.
    pub track_id: String,
    /// Timeline seconds at which the clip shows the instant.
    pub timeline_time: f64,
    /// The clip's start in timeline seconds, taken from the same engine
    /// clip as `timeline_time`, which therefore lies in
    /// `clip_start..clip_end`.
    pub clip_start: f64,
    /// The clip's end in timeline seconds.
    pub clip_end: f64,
    /// The clip's lane is hidden: its picture is left out of the
    /// composite. Its sound still plays.
    pub hidden: bool,
    /// The run the clip is part of, named by its first clip's id: clips
    /// that carry on from one another without a visible cut, each on the
    /// lane of the one before, starting where it ends and playing the item
    /// on from where it stops - a clip split and left in place. None when
    /// nothing continues the clip and it continues nothing.
    pub run: Option<String>,
    /// Where the run's last clip ends, in timeline seconds; none when the
    /// clip is in no run.
    pub run_end: Option<f64>,
}

/// How far apart, in seconds of the item, one clip's source end and the
/// next one's source start may be and still continue it: each is rounded
/// to the microsecond on its own, so a split off the grid leaves them a
/// microsecond apart either way.
const SOURCE_SEAM: f64 = 2e-6;

/// Every place each of `sources`, seconds into media item `media_id`,
/// plays on `timeline`: one list per instant, in the order asked, empty
/// where the footage was cut out.
///
/// A clip plays the item when it is a `Video` or `Audio` clip of it, or of
/// its enhanced copy (`enhanced.original` is the item), which stands in for
/// it frame for frame from `enhanced.offset` seconds in: a copy of only the
/// span the clip shows starts that far into the item, so an instant of the
/// item is that much earlier in the copy. A clip on the item's reversed
/// copy plays another file, backwards, and does not. Each instant is
/// rounded to the microsecond, as everything entering the engine is; one no clip can
/// reach, or one that is negative or not a number, has no hits. Hits are
/// ordered by timeline time, then from the top lane down - the last of
/// `tracks` first, the stack being stored bottom first.
pub fn map_source_times(
    timeline: &Timeline,
    media_id: &str,
    sources: &[f64],
) -> Vec<Vec<SourceHit>> {
    // The clips playing the item, found once for every instant asked.
    let playing: Vec<Playing> = timeline
        .clips
        .iter()
        .filter_map(|clip| {
            let offset = plays(clip, media_id)?;
            let lane = timeline
                .tracks
                .iter()
                .position(|track| track.id == clip.track_id)?;
            Some(Playing {
                clip,
                engine: engine_clip(clip),
                offset,
                lane,
                hidden: !timeline.tracks[lane].visible,
                run: None,
                run_end: None,
            })
        })
        .collect();
    let playing = with_runs(playing);
    sources
        .iter()
        .map(|&source| hits_at(&playing, source))
        .collect()
}

/// A clip that plays the item asked about, ready to be asked.
struct Playing<'a> {
    clip: &'a Clip,
    engine: concat_core::Clip,
    /// How far into the item the clip's own media starts: zero for the
    /// item itself, the copy's offset for its enhanced copy.
    offset: Rational,
    /// Its lane's place in the stack, the bottom lane 0.
    lane: usize,
    hidden: bool,
    /// See [`SourceHit::run`] and [`SourceHit::run_end`].
    run: Option<String>,
    run_end: Option<f64>,
}

impl Playing<'_> {
    /// Where the clip starts and stops on the timeline, and the item's
    /// seconds it plays from and to.
    fn bounds(&self) -> Option<(f64, f64, f64, f64)> {
        let engine = &self.engine;
        let first = engine.source_time_at(engine.start)? + self.offset;
        let last = first + engine.source_duration();
        let end = engine.start + engine.duration;
        Some((
            engine.start.as_f64(),
            end.as_f64(),
            first.as_f64(),
            last.as_f64(),
        ))
    }
}

/// `playing` with each clip's run (see [`SourceHit::run`]). The clip
/// that continues another is the earliest on the timeline that does, so a
/// document holding two such clips - only one written by hand can - still
/// gives one answer.
fn with_runs(mut playing: Vec<Playing>) -> Vec<Playing> {
    let bounds: Vec<_> = playing.iter().map(Playing::bounds).collect();
    let next: Vec<Option<usize>> = (0..playing.len())
        .map(|at| {
            let (_, end, _, last) = bounds[at]?;
            (0..playing.len())
                .filter(|&other| {
                    other != at
                        && playing[other].clip.track_id == playing[at].clip.track_id
                        && bounds[other].is_some_and(|(start, _, first, _)| {
                            (start - end).abs() <= crate::placement::TOUCH
                                && (first - last).abs() <= SOURCE_SEAM
                        })
                })
                .min_by(|&a, &b| playing[a].engine.start.cmp(&playing[b].engine.start))
        })
        .collect();
    let mut before: Vec<Option<usize>> = vec![None; playing.len()];
    for (at, following) in next.iter().enumerate() {
        if let Some(following) = *following {
            before[following].get_or_insert(at);
        }
    }
    for at in 0..playing.len() {
        // Back to the run's first clip and on to its last; never more
        // steps than there are clips, which also ends a loop only a
        // document written by hand could hold.
        let mut first = at;
        for _ in 0..playing.len() {
            match before[first] {
                Some(earlier) if earlier != at => first = earlier,
                _ => break,
            }
        }
        let mut last = first;
        for _ in 0..playing.len() {
            match next[last] {
                Some(later) if later != first => last = later,
                _ => break,
            }
        }
        if first != last {
            playing[at].run = Some(playing[first].clip.id.clone());
            playing[at].run_end = bounds[last].map(|(_, end, _, _)| end);
        }
    }
    playing
}

/// Whether `clip` plays item `media_id`, and if it does, how far into the
/// item the clip's own media starts. An offset no edit makes - negative, or
/// past the longest media - comes only from a document written by hand, and
/// such a copy is not taken to play the item: the document's load does not
/// tidy the offset, and an instant less a huge one overflows.
fn plays(clip: &Clip, media_id: &str) -> Option<Rational> {
    if !matches!(clip.kind, ClipKind::Video | ClipKind::Audio) {
        return None;
    }
    if clip.media_id == media_id {
        return Some(Rational::ZERO);
    }
    let link = clip.enhanced.as_ref()?;
    if link.original != media_id || !(0.0..=MAX_TIME).contains(&link.offset) {
        return None;
    }
    Rational::approximate(link.offset)
}

fn hits_at(playing: &[Playing], source: f64) -> Vec<SourceHit> {
    if !(0.0..=SOURCE_REACH).contains(&source) {
        return Vec::new();
    }
    let Some(source) = Rational::approximate(source) else {
        return Vec::new();
    };
    let mut hits: Vec<(Rational, usize, SourceHit)> = playing
        .iter()
        .filter_map(|playing| {
            let time = playing.engine.timeline_time_of(source - playing.offset)?;
            let start = playing.engine.start;
            let hit = SourceHit {
                clip_id: playing.clip.id.clone(),
                track_id: playing.clip.track_id.clone(),
                timeline_time: time.as_f64(),
                clip_start: start.as_f64(),
                clip_end: (start + playing.engine.duration).as_f64(),
                hidden: playing.hidden,
                run: playing.run.clone(),
                run_end: playing.run_end,
            };
            Some((time, playing.lane, hit))
        })
        .collect();
    hits.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)));
    hits.into_iter().map(|(_, _, hit)| hit).collect()
}

/// One place a span of source seconds plays on a timeline.
#[derive(Clone, PartialEq, Debug)]
pub struct SpanHit {
    /// The clip that plays it.
    pub clip_id: String,
    /// The clip's lane.
    pub track_id: String,
    /// Timeline seconds at which the clip starts showing the span: the
    /// clip's own start where the span began before the clip's in-point.
    pub timeline_start: f64,
    /// Timeline seconds at which it stops: the clip's own end where the
    /// span runs past what the clip plays.
    pub timeline_end: f64,
    /// The clip's lane is hidden; see [`SourceHit::hidden`].
    pub hidden: bool,
}

/// Every place the span `source_start..source_end`, seconds into media
/// item `media_id`, plays on `timeline`: for each clip
/// [`map_source_times`] would answer with, the part of the span the clip
/// plays, its ends mapped by the engine. A span the timeline cut out has
/// no hits; one cut in two has a hit in each piece. Ordered as
/// [`map_source_times`] orders an instant's hits, by start.
pub fn map_source_span(
    timeline: &Timeline,
    media_id: &str,
    source_start: f64,
    source_end: f64,
) -> Vec<SpanHit> {
    if source_start.is_nan() || source_end.is_nan() || source_start >= source_end {
        return Vec::new();
    }
    let (Some(from), Some(to)) = (
        Rational::approximate(source_start.max(0.0)),
        Rational::approximate(source_end.min(SOURCE_REACH)),
    ) else {
        return Vec::new();
    };
    let mut hits: Vec<(Rational, usize, SpanHit)> = timeline
        .clips
        .iter()
        .filter_map(|clip| {
            let offset = plays(clip, media_id)?;
            let lane = timeline
                .tracks
                .iter()
                .position(|track| track.id == clip.track_id)?;
            let engine = engine_clip(clip);
            let clip_end = engine.start + engine.duration;
            let first = engine.source_time_at(engine.start)?;
            let last = first + engine.source_duration();
            let (from, to) = (from - offset, to - offset);
            if from >= last || to <= first {
                return None;
            }
            let start = if from <= first {
                engine.start
            } else {
                engine.timeline_time_of(from)?
            };
            let end = if to >= last {
                clip_end
            } else {
                engine.timeline_time_of(to)?
            };
            (start < end).then(|| {
                let hit = SpanHit {
                    clip_id: clip.id.clone(),
                    track_id: clip.track_id.clone(),
                    timeline_start: start.as_f64(),
                    timeline_end: end.as_f64(),
                    hidden: !timeline.tracks[lane].visible,
                };
                (start, lane, hit)
            })
        })
        .collect();
    hits.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)));
    hits.into_iter().map(|(_, _, hit)| hit).collect()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::commands::{Command, NewMedia};
    use crate::editor::Editor;
    use crate::model::{Enhanced, MediaKind, SpeedPoint, Track};

    fn lane(id: &str, visible: bool) -> Track {
        Track {
            id: id.to_owned(),
            visible,
            ..Track::default()
        }
    }

    /// A clip of `media` on `track`, `duration` long from `start`, from
    /// `source_start` into the media, at normal speed.
    fn cut(
        id: &str,
        track: &str,
        media: &str,
        start: f64,
        duration: f64,
        source_start: f64,
    ) -> Clip {
        let mut clip = Clip::blank(id, track, ClipKind::Video, id, start, duration);
        clip.media_id = media.to_owned();
        clip.source_start = source_start;
        clip
    }

    /// The timeline of the spec's examples: M plays source 10..20 in A at 0
    /// on T1, and source 15..25 in B at 30 on T2, the lane above.
    fn with_a_and_b() -> Timeline {
        Timeline {
            tracks: vec![lane("T1", true), lane("T2", true)],
            clips: vec![
                Arc::new(cut("A", "T1", "M", 0.0, 10.0, 10.0)),
                Arc::new(cut("B", "T2", "M", 30.0, 10.0, 15.0)),
            ],
            ..Timeline::default()
        }
    }

    fn places(hits: &[SourceHit]) -> Vec<(&str, f64)> {
        hits.iter()
            .map(|hit| (hit.clip_id.as_str(), hit.timeline_time))
            .collect()
    }

    /// The spec's "A clip split in three" and "A gap is not a continuation".
    #[test]
    fn a_split_clip_is_continued_by_its_other_halves() {
        let split = |gap: f64| Timeline {
            tracks: vec![lane("T1", true)],
            clips: vec![
                Arc::new(cut("C1", "T1", "M", 0.0, 3.0, 10.0)),
                Arc::new(cut("C2", "T1", "M", 3.0 + gap, 3.0, 13.0)),
                Arc::new(cut("C3", "T1", "M", 6.0 + gap, 4.0, 16.0)),
            ],
            ..Timeline::default()
        };
        let hits = map_source_times(&split(0.0), "M", &[11.0, 14.0, 18.0]);
        let run = |hit: &SourceHit| (hit.clip_id.clone(), hit.run.clone(), hit.run_end);
        let c1 = Some("C1".to_owned());
        assert_eq!(run(&hits[0][0]), ("C1".into(), c1.clone(), Some(10.0)));
        assert_eq!(run(&hits[1][0]), ("C2".into(), c1.clone(), Some(10.0)));
        assert_eq!(run(&hits[2][0]), ("C3".into(), c1, Some(10.0)));
        let gapped = map_source_times(&split(1.0), "M", &[11.0, 18.0]);
        assert_eq!(run(&gapped[0][0]), ("C1".into(), None, None));
        let c2 = Some("C2".to_owned());
        assert_eq!(run(&gapped[1][0]), ("C3".into(), c2, Some(11.0)));
    }

    #[test]
    fn footage_used_twice_is_found_in_both_clips_and_cut_footage_in_none() {
        let hits = map_source_times(&with_a_and_b(), "M", &[12.0, 17.0, 22.0, 20.0, 30.0]);
        assert_eq!(places(&hits[0]), [("A", 2.0)]);
        assert_eq!(places(&hits[1]), [("A", 7.0), ("B", 32.0)]);
        assert_eq!(places(&hits[2]), [("B", 37.0)]);
        assert_eq!(places(&hits[3]), [("B", 35.0)], "A's span ends at 20");
        assert!(hits[4].is_empty(), "cut out");
        let a = &hits[0][0];
        assert_eq!(
            (a.track_id.as_str(), a.clip_start, a.clip_end, a.hidden),
            ("T1", 0.0, 10.0, false)
        );
    }

    #[test]
    fn a_hidden_lane_still_answers_and_says_so() {
        let mut timeline = with_a_and_b();
        timeline.tracks[1].visible = false;
        let hits = map_source_times(&timeline, "M", &[22.0, 17.0]);
        assert_eq!(places(&hits[0]), [("B", 37.0)]);
        assert!(hits[0][0].hidden);
        assert!(!hits[1][0].hidden && hits[1][1].hidden);
    }

    #[test]
    fn only_video_and_audio_clips_have_source_time() {
        let mut timeline = with_a_and_b();
        for (id, kind) in [("still", ClipKind::Image), ("title", ClipKind::Text)] {
            let mut clip = cut(id, "T1", "M", 50.0, 10.0, 10.0);
            clip.kind = kind;
            timeline.clips.push(Arc::new(clip));
        }
        let mut sound = cut("sound", "T1", "M", 60.0, 10.0, 10.0);
        sound.kind = ClipKind::Audio;
        timeline.clips.push(Arc::new(sound));
        let hits = map_source_times(&timeline, "M", &[12.0]);
        assert_eq!(places(&hits[0]), [("A", 2.0), ("sound", 62.0)]);
    }

    #[test]
    fn instants_no_clip_can_reach_have_no_hits() {
        let mut timeline = with_a_and_b();
        let far = Clip {
            speed: MAX_SPEED,
            ..cut("far", "T1", "M", MAX_TIME, MAX_TIME, MAX_TIME)
        };
        timeline.clips.push(Arc::new(far));
        let hits = map_source_times(
            &timeline,
            "M",
            &[6_119_999.0, 6_120_001.0, 1e15, -1.0, f64::NAN],
        );
        assert_eq!(places(&hits[0]).len(), 1, "the far clip's last stretch");
        assert!(hits[1..].iter().all(Vec::is_empty));
    }

    #[test]
    fn the_engine_clip_maps_as_the_engine_does() {
        let mut steady = cut("c", "T1", "M", 2.0, 3.0, 10.0);
        steady.speed = 2.0;
        let engine = engine_clip(&steady);
        assert_eq!(
            engine.source_time_at(Rational::from_int(4)),
            Some(Rational::from_int(14))
        );
        let mut ramped = cut("r", "T1", "M", 0.0, 2.0, 0.0);
        ramped.speed_curve = Some(vec![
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
        ]);
        let engine = engine_clip(&ramped);
        assert_eq!(
            engine.source_time_at(Rational::ONE),
            Some(Rational::new(3, 2))
        );
        let hits = map_source_times(
            &Timeline {
                tracks: vec![lane("T1", true)],
                clips: vec![Arc::new(ramped)],
                ..Timeline::default()
            },
            "M",
            &[1.5, 0.5],
        );
        assert_eq!(places(&hits[0]), [("r", 1.0)]);
        assert_eq!(places(&hits[1]), [("r", 0.414214)]);
    }

    fn video_file(path: &str) -> NewMedia {
        NewMedia {
            path: path.to_owned(),
            name: path.to_owned(),
            duration: Some(10.0),
            kind: MediaKind::Video,
            width: Some(1920),
            height: Some(1080),
            frame_rate: Some(30.0),
            frame_rate_fraction: Some("30/1".to_owned()),
            video_codec: Some("h264".to_owned()),
            audio_codec: Some("aac".to_owned()),
            has_audio: true,
            audio_tracks: Vec::new(),
            origin: None,
            color_space: Default::default(),
        }
    }

    /// An editor with media M placed at 0 on the bottom lane.
    fn placed() -> (Editor, String, String) {
        let mut editor = Editor::new();
        let media = editor
            .apply(Command::AddMedia {
                item: video_file("/m.mp4"),
            })
            .expect("adds")
            .created_id
            .expect("an id");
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
            .expect("an id");
        (editor, media, clip)
    }

    fn hits_of(editor: &Editor, media: &str, source: f64) -> Vec<SourceHit> {
        map_source_times(editor.project().active(), media, &[source]).remove(0)
    }

    /// A split off the microsecond grid at speed 1.5 rounds each half on
    /// its own, so their footage can meet a microsecond apart; the second
    /// half still continues the first.
    #[test]
    fn a_split_off_the_grid_at_speed_still_runs_on() {
        let (mut editor, media, clip) = placed();
        editor
            .apply(Command::SetClipSpeed {
                clip_id: clip.clone(),
                speed: 1.5,
                ripple: false,
            })
            .expect("speeds up");
        editor
            .apply(Command::SplitClips {
                clip_ids: vec![clip],
                time: 1.333_333_7,
            })
            .expect("splits");
        let timeline = editor.project().active();
        assert_eq!(timeline.clips.len(), 2);
        let end = timeline
            .clips
            .iter()
            .map(|clip| clip.start + clip.duration)
            .fold(0.0, f64::max);
        let early = hits_of(&editor, &media, 0.5);
        let late = hits_of(&editor, &media, 3.0);
        assert!(early[0].run.is_some(), "{early:?}");
        assert_ne!(early[0].clip_id, late[0].clip_id);
        assert_eq!(early[0].run, late[0].run);
        assert!(
            (early[0].run_end.expect("a run") - end).abs() < 1e-6,
            "{early:?}"
        );
    }

    #[test]
    fn an_enhanced_clip_plays_its_original_whether_or_not_it_shows_the_copy() {
        let (mut editor, media, clip) = placed();
        let copy = editor
            .apply(Command::ReplaceClipMedia {
                clip_id: clip.clone(),
                item: video_file("/m.enhanced.mp4"),
                source_start: None,
                enhanced: true,
                offset: 0.0,
            })
            .expect("re-points")
            .created_id
            .expect("the copy");
        assert_eq!(
            places(&hits_of(&editor, &media, 2.0)),
            [(clip.as_str(), 2.0)]
        );
        assert_eq!(
            places(&hits_of(&editor, &copy, 2.0)),
            [(clip.as_str(), 2.0)]
        );
        editor
            .apply(Command::SetClipEnhanced {
                clip_id: clip.clone(),
                on: false,
            })
            .expect("switches");
        assert_eq!(
            places(&hits_of(&editor, &media, 2.0)),
            [(clip.as_str(), 2.0)]
        );
        assert!(
            hits_of(&editor, &copy, 2.0).is_empty(),
            "the copy is not on screen"
        );
    }

    /// A copy of only the span a clip shows starts `offset` seconds into the
    /// original, and while the clip shows it the in-point is in the copy's
    /// seconds: an instant of the original plays where the copy shows it,
    /// and in the same place once the clip is switched back.
    #[test]
    fn a_partial_enhanced_copy_maps_the_original_through_its_offset() {
        // Copy C starts at original 10; the clip shows copy 3..7, which is
        // original 13..17, at 0.
        let mut shown = cut("e", "T1", "C", 0.0, 4.0, 3.0);
        shown.enhanced = Some(Enhanced {
            original: "M".to_owned(),
            copy: "C".to_owned(),
            on: true,
            offset: 10.0,
        });
        let timeline = |clip: Clip| Timeline {
            tracks: vec![lane("T1", true)],
            clips: vec![Arc::new(clip)],
            ..Timeline::default()
        };
        let hits = map_source_times(&timeline(shown.clone()), "M", &[15.0, 12.0]);
        assert_eq!(places(&hits[0]), [("e", 2.0)]);
        assert!(hits[1].is_empty(), "original 12 is before the in-point");
        // The copy's own seconds are taken as they are.
        let in_copy = map_source_times(&timeline(shown.clone()), "C", &[5.0]);
        assert_eq!(places(&in_copy[0]), [("e", 2.0)]);
        // Switched back, the clip shows the original from 13.
        let mut original = shown;
        original.media_id = "M".to_owned();
        original.source_start = 13.0;
        original.enhanced.as_mut().expect("the link").on = false;
        let hits = map_source_times(&timeline(original), "M", &[15.0]);
        assert_eq!(places(&hits[0]), [("e", 2.0)]);
    }

    /// An offset no edit makes - negative, or past the longest media - comes
    /// only from a document written by hand: the clip is then not taken to
    /// play the item, so there is no hit and no arithmetic on the offset.
    #[test]
    fn an_enhanced_offset_out_of_range_gives_no_hit() {
        for offset in [-9_223_372_036_000.0, -1.0, MAX_TIME + 1.0, 1e12] {
            let mut shown = cut("e", "T1", "C", 0.0, 4.0, 3.0);
            shown.enhanced = Some(Enhanced {
                original: "M".to_owned(),
                copy: "C".to_owned(),
                on: true,
                offset,
            });
            let timeline = Timeline {
                tracks: vec![lane("T1", true)],
                clips: vec![Arc::new(shown)],
                ..Timeline::default()
            };
            let hits = map_source_times(&timeline, "M", &[1000.000001, 15.0]);
            assert!(hits.iter().all(Vec::is_empty), "offset {offset}");
        }
    }

    #[test]
    fn a_clip_pointed_at_a_reversed_copy_no_longer_plays_the_original() {
        let (mut editor, media, clip) = placed();
        editor
            .apply(Command::ReplaceClipMedia {
                clip_id: clip,
                item: video_file("/m.reversed.mp4"),
                source_start: Some(0.0),
                enhanced: false,
                offset: 0.0,
            })
            .expect("re-points");
        assert!(hits_of(&editor, &media, 2.0).is_empty());
    }

    #[test]
    fn detached_sound_on_the_lane_above_comes_first() {
        let (mut editor, media, clip) = placed();
        editor
            .apply(Command::DetachAudio {
                clip_id: clip.clone(),
            })
            .expect("detaches");
        let hits = hits_of(&editor, &media, 2.0);
        assert_eq!(hits.len(), 2, "{hits:?}");
        assert_ne!(hits[0].clip_id, clip, "the sound, a lane up, first");
        assert_eq!(hits[1].clip_id, clip);
        assert!(hits.iter().all(|hit| hit.timeline_time == 2.0));
    }

    fn spans(hits: &[SpanHit]) -> Vec<(&str, f64, f64)> {
        hits.iter()
            .map(|hit| (hit.clip_id.as_str(), hit.timeline_start, hit.timeline_end))
            .collect()
    }

    #[test]
    fn a_span_over_footage_cut_in_two_is_found_in_both_pieces() {
        let timeline = Timeline {
            tracks: vec![lane("T1", true)],
            clips: vec![
                Arc::new(cut("first", "T1", "M", 0.0, 10.0, 5.0)),
                Arc::new(cut("second", "T1", "M", 20.0, 15.0, 25.0)),
            ],
            ..Timeline::default()
        };
        assert_eq!(
            spans(&map_source_span(&timeline, "M", 10.0, 30.0)),
            [("first", 5.0, 10.0), ("second", 20.0, 25.0)]
        );
        assert!(
            map_source_span(&timeline, "M", 16.0, 24.0).is_empty(),
            "cut out"
        );
        assert!(
            map_source_span(&timeline, "M", 15.0, 25.0).is_empty(),
            "the ends only touch"
        );
        let hit = &map_source_span(&timeline, "M", 6.0, 8.0)[0];
        assert_eq!(
            (
                hit.track_id.as_str(),
                hit.hidden,
                hit.timeline_start,
                hit.timeline_end
            ),
            ("T1", false, 1.0, 3.0)
        );
    }

    #[test]
    fn a_span_at_double_speed_takes_half_the_time() {
        let mut fast = cut("fast", "T1", "M", 100.0, 30.0, 0.0);
        fast.speed = 2.0;
        let timeline = Timeline {
            tracks: vec![lane("T1", true)],
            clips: vec![Arc::new(fast)],
            ..Timeline::default()
        };
        assert_eq!(
            spans(&map_source_span(&timeline, "M", 10.0, 20.0)),
            [("fast", 105.0, 110.0)]
        );
        assert_eq!(
            spans(&map_source_span(&timeline, "M", 50.0, 90.0)),
            [("fast", 125.0, 130.0)],
            "to the clip's end"
        );
    }

    #[test]
    fn a_span_on_a_speed_curve_ends_where_the_engine_maps_its_ends() {
        let mut ramped = cut("r", "T2", "M", 4.0, 2.0, 1.0);
        ramped.speed_curve = Some(vec![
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
        ]);
        let engine = engine_clip(&ramped);
        let timeline = Timeline {
            tracks: vec![lane("T2", false)],
            clips: vec![Arc::new(ramped.clone())],
            ..Timeline::default()
        };
        let at = |source: f64| {
            engine
                .timeline_time_of(Rational::approximate(source).expect("exact"))
                .expect("shown")
                .as_f64()
        };
        let hits = map_source_span(&timeline, "M", 1.5, 2.5);
        assert_eq!(spans(&hits), [("r", at(1.5), at(2.5))]);
        assert!(hits[0].hidden, "the lane is hidden");
        // From before the in-point to past the out-point: the whole clip.
        assert_eq!(
            spans(&map_source_span(&timeline, "M", 0.0, 100.0)),
            [("r", 4.0, 6.0)]
        );
    }

    #[test]
    fn an_enhanced_copy_maps_a_span_as_it_maps_its_instants() {
        let mut shown = cut("e", "T1", "C", 0.0, 4.0, 3.0);
        shown.enhanced = Some(Enhanced {
            original: "M".to_owned(),
            copy: "C".to_owned(),
            on: true,
            offset: 10.0,
        });
        let timeline = Timeline {
            tracks: vec![lane("T1", true)],
            clips: vec![Arc::new(shown)],
            ..Timeline::default()
        };
        let instants = map_source_times(&timeline, "M", &[14.0, 16.0]);
        assert_eq!(
            spans(&map_source_span(&timeline, "M", 14.0, 16.0)),
            [(
                "e",
                instants[0][0].timeline_time,
                instants[1][0].timeline_time
            )]
        );
        assert_eq!(
            spans(&map_source_span(&timeline, "M", 0.0, 100.0)),
            [("e", 0.0, 4.0)]
        );
    }

    #[test]
    fn a_span_that_is_empty_backwards_or_not_a_number_has_no_hits() {
        let timeline = with_a_and_b();
        for (start, end) in [
            (12.0, 12.0),
            (14.0, 12.0),
            (f64::NAN, 15.0),
            (12.0, f64::NAN),
            (-5.0, -1.0),
        ] {
            assert!(
                map_source_span(&timeline, "M", start, end).is_empty(),
                "{start}..{end}"
            );
        }
        assert_eq!(
            spans(&map_source_span(&timeline, "M", -5.0, 12.0)),
            [("A", 0.0, 2.0)]
        );
    }

    #[test]
    // spectra-scenario: time-mapping / Shared video frame-grid quantisation matches export and resists non-finite inputs
    fn quantise_video_time_rounds_to_frame_grid_and_resists_extremes() {
        use crate::model::VideoSettings;
        use concat_core::FrameRate;

        let ntsc = FrameRate::NTSC_30;
        assert_eq!(
            quantise_video_time(1.001, ntsc),
            Rational::new(30030, 30000),
            "30 frames at 30000/1001"
        );
        assert_eq!(
            quantise_video_time_at(2.01, FrameRate::THIRTY, 0.02),
            Rational::from_int(2)
        );
        assert_eq!(
            quantise_video_time_at(0.02, FrameRate::THIRTY, 0.02),
            Rational::ZERO
        );
        for bad in [f64::NAN, f64::NEG_INFINITY, -5.0, 0.0] {
            assert_eq!(quantise_video_time(bad, FrameRate::THIRTY), Rational::ZERO);
            assert_eq!(quantise_video_time(bad, ntsc), Rational::ZERO);
        }
        for huge in [f64::INFINITY, 1e300] {
            let q30 = quantise_video_time(huge, FrameRate::THIRTY);
            let qntsc = quantise_video_time(huge, ntsc);
            assert!(q30 > Rational::ZERO);
            assert!(qntsc > Rational::ZERO);
            assert_eq!(
                quantise_video_time_at(huge, ntsc, 10.0),
                qntsc - quantise_video_time(10.0, ntsc)
            );
        }

        let valid = VideoSettings {
            rate_num: 30000,
            rate_den: 1001,
            ..Timeline::default().video
        };
        assert_eq!(valid.frame_rate(), FrameRate::NTSC_30);
        let broken = VideoSettings {
            rate_num: 0,
            rate_den: -1,
            ..valid
        };
        assert_eq!(broken.frame_rate(), FrameRate::THIRTY);
    }

    #[test]
    // spectra-scenario: time-mapping / Off-grid clips match video export frames through video_engine_clip and video_source_at
    // spectra-scenario: time-mapping / Off-grid clips match video export frames through video_engine_clip and video_source_at / Empirical off-grid 30 fps cases from concat-egy.3.15
    fn video_source_at_matches_empirical_off_grid_cases_and_handles_edge_clips() {
        use concat_core::FrameRate;

        let rate = FrameRate::THIRTY;
        let source_id_300fps = |source_sec: f64| (source_sec * 300.0).floor() as i64;
        let micro_source_at = |clip: &Clip, at: f64| {
            engine_clip(clip)
                .source_time_at(Rational::approximate(at).expect("exact"))
                .expect("in span")
                .as_f64()
        };

        // 1. Constant 2x off-grid: start=2.01, dur=1.01, source_start=0, at=2.5 -> video 1.0 (ID 300), micro ID 294.
        let mut steady = cut("steady", "T1", "M", 2.01, 1.01, 0.0);
        steady.speed = 2.0;
        let v_steady = video_source_at(&steady, 2.5, rate);
        assert_eq!(v_steady, 1.0);
        assert_eq!(source_id_300fps(v_steady), 300);
        assert_eq!(source_id_300fps(micro_source_at(&steady, 2.5)), 294);

        // 2. Linear ramp 1->3 off-grid: start=0, dur=1.01, at=29/30 -> video ID 570, micro ID 567.
        let mut ramp_up = cut("up", "T1", "M", 0.0, 1.01, 0.0);
        ramp_up.speed = 2.0;
        ramp_up.speed_curve = Some(vec![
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
        ]);
        let v_up = video_source_at(&ramp_up, 29.0 / 30.0, rate);
        assert!((v_up - 1.901111).abs() < 1e-6, "{v_up}");
        assert_eq!(source_id_300fps(v_up), 570);
        assert_eq!(
            source_id_300fps(micro_source_at(&ramp_up, 29.0 / 30.0)),
            567
        );

        // 3. Linear ramp 16->0.1 off-grid: start=0, dur=1.01, at=29/30 -> video ID 2411, micro ID 2433.
        let mut ramp_down = cut("down", "T1", "M", 0.0, 1.01, 0.0);
        ramp_down.speed = 8.05;
        ramp_down.speed_curve = Some(vec![
            SpeedPoint {
                at: 0.0,
                speed: 16.0,
                slope: None,
            },
            SpeedPoint {
                at: 1.0,
                speed: 0.1,
                slope: None,
            },
        ]);
        let v_down = video_source_at(&ramp_down, 29.0 / 30.0, rate);
        assert!((v_down - 8.037833).abs() < 1e-6, "{v_down}");
        assert_eq!(source_id_300fps(v_down), 2411);
        assert_eq!(
            source_id_300fps(micro_source_at(&ramp_down, 29.0 / 30.0)),
            2433
        );

        // 4. In-point 0.01 off-grid: start=0, dur=1.0, source_start=0.01, at=0.5 -> video 0.5 (ID 150), micro ID 153.
        let inpoint = cut("in", "T1", "M", 0.0, 1.0, 0.01);
        let v_in = video_source_at(&inpoint, 0.5, rate);
        assert_eq!(v_in, 0.5);
        assert_eq!(source_id_300fps(v_in), 150);
        assert_eq!(source_id_300fps(micro_source_at(&inpoint, 0.5)), 153);

        // 5. Aligned controls match both models identically at the exact frame rational
        // and within <= 2 us (same 300 fps source frame ID) under f64 microsecond rounding.
        let mut ctrl = cut("ctrl", "T1", "M", 2.0, 1.0, 0.0);
        ctrl.speed = 2.0;
        assert_eq!(
            video_source_at(&ctrl, 2.5, rate),
            micro_source_at(&ctrl, 2.5)
        );
        let mut ctrl_up = ramp_up.clone();
        ctrl_up.duration = 1.0;
        assert_eq!(
            video_source_at(&ctrl_up, 29.0 / 30.0, rate),
            engine_clip(&ctrl_up)
                .source_time_at(Rational::new(29, 30))
                .expect("in span")
                .as_f64()
        );
        assert_eq!(
            source_id_300fps(video_source_at(&ctrl_up, 29.0 / 30.0, rate)),
            source_id_300fps(micro_source_at(&ctrl_up, 29.0 / 30.0))
        );
        let mut ctrl_down = ramp_down.clone();
        ctrl_down.duration = 1.0;
        assert_eq!(
            video_source_at(&ctrl_down, 29.0 / 30.0, rate),
            engine_clip(&ctrl_down)
                .source_time_at(Rational::new(29, 30))
                .expect("in span")
                .as_f64()
        );
        assert_eq!(
            source_id_300fps(video_source_at(&ctrl_down, 29.0 / 30.0, rate)),
            source_id_300fps(micro_source_at(&ctrl_down, 29.0 / 30.0))
        );

        // 6. Edge clips: 0-frame duration clamps cleanly to source_start; Image ignores speed; NaN/past-end clamps.
        let mut tiny = cut("tiny", "T1", "M", 1.0, 0.001, 0.2);
        tiny.speed = 4.0;
        assert!((video_source_at(&tiny, 1.0, rate) - 0.2).abs() < 1e-9);
        assert!((video_source_at(&steady, f64::NAN, rate) - 0.0).abs() < 1e-9);
        assert!((video_source_at(&steady, 99.0, rate) - 2.0).abs() < 1e-9);

        let mut still = cut("still", "T1", "M", 0.0, 2.0, 0.0);
        still.kind = ClipKind::Image;
        still.speed = 4.0;
        assert_eq!(video_engine_clip(&still, rate).speed, Rational::ONE);
    }

    #[test]
    // spectra-scenario: time-mapping / Audio, editing and source-to-timeline API paths stay on microsecond timing
    fn microsecond_engine_clip_and_inverse_maps_preserve_off_grid_continuity() {
        let mut left = cut("L", "T1", "M", 0.0, 1.01, 0.0);
        left.speed = 2.0;
        let mut right = cut("R", "T1", "M", 1.01, 1.01, 2.02);
        right.speed = 2.0;
        let timeline = Timeline {
            tracks: vec![lane("T1", true)],
            clips: vec![Arc::new(left), Arc::new(right)],
            ..Timeline::default()
        };

        // Inverse map preserves exact microsecond start/seam and continuous `run`.
        let hits = map_source_times(&timeline, "M", &[1.0, 2.5]);
        assert_eq!(hits[0][0].clip_id, "L");
        assert!((hits[0][0].timeline_time - 0.5).abs() < 1e-9);
        assert_eq!(hits[1][0].clip_id, "R");
        assert_eq!(hits[1][0].run.as_deref(), Some("L"));
        assert!((hits[1][0].run_end.expect("run_end") - 2.02).abs() < 1e-9);

        let span = map_source_span(&timeline, "M", 1.0, 2.02);
        assert_eq!(spans(&span), [("L", 0.5, 1.01)]);
    }
}
