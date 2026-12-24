use super::*;

use crate::beat_map::{self, Beat};
use crate::model::SpeedPoint;
use crate::source_map::engine_clip;
use crate::video_evidence::{
    EvidenceSpan, SignalFlags, SourceSpan, TickRange, TimeSpan, Visibility,
};
use concat_core::Rational;

fn signals() -> SignalFlags {
    SignalFlags {
        channel_speech: vec![Some(false)],
        weak_transient: false,
        update: false,
        deliberate_pause: false,
        running: false,
        action: false,
        reading: false,
        consent: false,
        first_result: false,
        sensitive: false,
    }
}

fn pulses(len: usize, positions: &[usize], amplitudes: &[i16]) -> Vec<i16> {
    let mut pcm = vec![0i16; len];
    for (i, &at) in positions.iter().enumerate() {
        pcm[at] = amplitudes[i % amplitudes.len()];
    }
    pcm
}

fn clip(id: &str, start: f64, source_start: f64) -> Clip {
    Clip {
        id: id.to_string(),
        media_id: "m".to_string(),
        start,
        source_start,
        duration: 20.0,
        ..Clip::default()
    }
}

fn observation(clip: &Clip, start: f64, end: f64) -> EvidenceSpan {
    let engine = engine_clip(clip);
    let source = |at: f64| {
        let time = Rational::approximate(at).expect("a time");
        if time == engine.start + engine.duration {
            (engine.source_start + engine.source_duration()).as_f64()
        } else {
            engine
                .source_time_at(time)
                .expect("inside the clip")
                .as_f64()
        }
    };
    EvidenceSpan {
        version: 1,
        range: TickRange { start: 0, end: 1 },
        retimed: clip.speed_curve.is_some(),
        transcript_refs: Vec::new(),
        ui_refs: Vec::new(),
        occurrence: clip.id.clone(),
        source: Some(SourceSpan {
            media: clip.media_id.clone(),
            start: source(start),
            end: source(end),
        }),
        timeline: Some(TimeSpan { start, end }),
        visibility: Visibility::Visible,
        signals: signals(),
    }
}

fn index(spans: Vec<EvidenceSpan>) -> VideoEvidenceIndex {
    let mut index = VideoEvidenceIndex::new(1, spans.len() as u32);
    for (tick, span) in spans.into_iter().enumerate() {
        let mut span = span;
        span.range = TickRange {
            start: tick as u32,
            end: tick as u32 + 1,
        };
        index.push(span).expect("a span");
    }
    index
}

fn request<'a>(
    beats: &'a BeatMap,
    index: &'a VideoEvidenceIndex,
    clips: &'a [Clip],
) -> Request<'a> {
    Request {
        beats,
        version: CURRENT,
        index,
        clips,
        confirmed: false,
    }
}

// spectra-scenario: beat-cuts / A beat at the end is not in the span
#[test]
fn a_beat_at_the_span_end_is_not_mapped() {
    let one = clip("c", 0.0, 0.0);
    let index = index(vec![observation(&one, 0.0, 2.0)]);
    let beats = beat_map::detect(&pulses(3000, &[0, 1000, 2000], &[20000]), 1000);
    let cuts = map(request(&beats, &index, &[one])).expect("maps");
    let mapped: Vec<f64> = cuts.cuts.iter().map(|cut| cut.source_time).collect();
    assert_eq!(mapped, [0.0, 1.0]);
}

// spectra-scenario: beat-cuts / Reused media maps each occurrence
#[test]
fn reused_media_maps_each_occurrence() {
    let a = clip("a", 0.0, 0.0);
    let b = clip("b", 20.0, 0.0);
    let index = index(vec![observation(&a, 0.0, 3.0), observation(&b, 20.0, 23.0)]);
    let beats = beat_map::detect(&pulses(3000, &[0, 1000, 2000], &[20000]), 1000);
    let cuts = map(request(&beats, &index, &[a, b])).expect("maps");
    let first: Vec<(&str, f64)> = cuts
        .cuts
        .iter()
        .filter(|cut| cut.beat == 0)
        .map(|cut| (cut.occurrence.as_str(), cut.timeline_time))
        .collect();
    assert_eq!(first, [("a", 0.0), ("b", 20.0)]);
}

// spectra-scenario: beat-cuts / A weak beat alone is not a cut
#[test]
fn a_weak_beat_alone_is_not_a_cut() {
    let one = clip("c", 0.0, 0.0);
    let index = index(vec![observation(&one, 0.0, 4.0)]);
    let beats = beat_map::detect(&pulses(4000, &[0, 1000, 2000, 3000], &[20000, 13000]), 1000);
    let strengths: Vec<Strength> = beats
        .effective_beats()
        .iter()
        .map(|beat| beat.strength)
        .collect();
    assert_eq!(
        strengths,
        [
            Strength::Strong,
            Strength::Weak,
            Strength::Strong,
            Strength::Weak
        ]
    );
    let cuts = map(request(&beats, &index, &[one])).expect("maps");
    let weak: Vec<&Cut> = cuts
        .cuts
        .iter()
        .filter(|cut| cut.strength == Strength::Weak)
        .collect();
    assert!(!weak.is_empty());
    assert!(
        weak.iter()
            .all(|cut| cut.decision == Decision::Hint(Hint::WeakAlone))
    );
    assert!(
        cuts.cuts
            .iter()
            .any(|cut| cut.strength == Strength::Strong && cut.decision == Decision::Cut)
    );
}

// spectra-scenario: beat-cuts / Speech over a beat
#[test]
fn speech_over_a_beat_is_only_a_hint() {
    let one = clip("c", 0.0, 0.0);
    let mut span = observation(&one, 0.0, 3.0);
    span.signals.channel_speech = vec![Some(true)];
    let index = index(vec![span]);
    let beats = beat_map::detect(&pulses(3000, &[0, 1000, 2000], &[20000]), 1000);
    let cuts = map(request(&beats, &index, &[one])).expect("maps");
    assert!(!cuts.cuts.is_empty());
    assert!(
        cuts.cuts
            .iter()
            .all(|cut| cut.decision == Decision::Hint(Hint::Speech))
    );
}

// spectra-scenario: beat-cuts / A speed curve keeps the beat's identity
#[test]
fn a_speed_curve_keeps_the_beat_identity() {
    let curved = Clip {
        speed_curve: Some(vec![
            SpeedPoint {
                at: 0.0,
                speed: 0.5,
                slope: None,
            },
            SpeedPoint {
                at: 0.5,
                speed: 1.0,
                slope: None,
            },
            SpeedPoint {
                at: 1.0,
                speed: 2.0,
                slope: None,
            },
        ]),
        ..clip("c", 0.0, 0.0)
    };
    let index = index(vec![observation(&curved, 0.0, 5.0)]);
    let beats = beat_map::detect(&pulses(6000, &[0, 1000, 2000, 3000, 4000], &[20000]), 1000);
    let engine = engine_clip(&curved);
    let cuts = map(request(&beats, &index, &[curved])).expect("maps");
    assert!(!cuts.cuts.is_empty());
    for cut in &cuts.cuts {
        let source = beats
            .source_time(&beats.effective_beats()[cut.beat])
            .expect("a source time");
        assert_eq!(cut.source_time, source);
        let expected = engine
            .timeline_time_of(Rational::approximate(source).expect("a rational"))
            .expect("mapped")
            .as_f64();
        assert_eq!(cut.timeline_time, expected);
    }
}

// spectra-scenario: beat-cuts / A tempo change is not a timeline grid
#[test]
fn a_section_period_is_not_a_timeline_grid() {
    let mut positions = Vec::new();
    for k in 0..5 {
        positions.push(6000 + 24_000 * k);
    }
    for k in 0..8 {
        positions.push(114_000 + 19_200 * k);
    }
    let beats = beat_map::detect(&pulses(5500 * 48, &positions, &[20000]), 48_000);
    let periods: Vec<f64> = beats
        .sections()
        .iter()
        .filter_map(|section| section.period_samples)
        .collect();
    assert!(
        periods.contains(&24_000.0) && periods.contains(&19_200.0),
        "{periods:?}"
    );
    let half = Clip {
        speed: 2.0,
        ..clip("c", 0.0, 0.0)
    };
    let index = index(vec![observation(&half, 0.0, 5.0)]);
    let cuts = map(request(&beats, &index, &[half])).expect("maps");
    assert!(cuts.cuts.len() >= 3);
    for pair in cuts.cuts.windows(2) {
        let source = pair[1].source_time - pair[0].source_time;
        let timeline = pair[1].timeline_time - pair[0].timeline_time;
        assert!(
            (timeline - source / 2.0).abs() < 1e-9,
            "source {source} timeline {timeline}"
        );
    }
    let slow = cuts
        .cuts
        .windows(2)
        .find(|pair| (pair[1].source_time - pair[0].source_time - 0.5).abs() < 0.01)
        .expect("a slow pair");
    assert!((slow[1].timeline_time - slow[0].timeline_time - 0.5).abs() > 0.1);
}

// spectra-scenario: beat-cuts / Silence yields no hint
#[test]
fn silence_yields_no_hint() {
    let one = clip("c", 0.0, 0.0);
    let index = index(vec![observation(&one, 0.0, 4.0)]);
    let beats = beat_map::detect(&[0i16; 4000], 1000);
    let cuts = map(request(&beats, &index, &[one])).expect("maps");
    assert!(cuts.cuts.is_empty());
    assert!(cuts.dropped.is_empty());
}

#[test]
fn an_unstable_section_adds_no_hint() {
    let one = clip("c", 0.0, 0.0);
    let index = index(vec![observation(&one, 0.0, 4.0)]);
    let irregular = [
        80, 137, 401, 512, 940, 967, 1500, 2010, 2380, 2905, 3200, 3650,
    ];
    let beats = beat_map::detect(&pulses(4000, &irregular, &[22000]), 1000);
    let corrected = beats
        .corrected(vec![Beat {
            source_sample: 500,
            strength: Strength::Strong,
            confidence: 1.0,
        }])
        .expect("a correction");
    let cuts = map(request(&corrected, &index, &[one])).expect("maps");
    assert!(cuts.cuts.is_empty());
    assert!(
        cuts.dropped
            .iter()
            .any(|dropped| dropped.reason == Drop::UnstableSection)
    );
}

// spectra-scenario: beat-cuts / A correction changes the answer
#[test]
fn a_correction_changes_the_answer() {
    let one = clip("c", 0.0, 0.0);
    let index = index(vec![observation(&one, 0.0, 4.0)]);
    let beats = beat_map::detect(&pulses(4000, &[0, 1000, 2000, 3000], &[20000]), 1000);
    let original = map(request(&beats, &index, std::slice::from_ref(&one))).expect("maps");
    let corrected = beats
        .corrected(vec![Beat {
            source_sample: 1500,
            strength: Strength::Strong,
            confidence: 1.0,
        }])
        .expect("a correction");
    let after = map(request(&corrected, &index, &[one])).expect("maps");
    assert_ne!(original, after);
}

#[test]
fn an_older_version_is_refused() {
    let one = clip("c", 0.0, 0.0);
    let index = index(vec![observation(&one, 0.0, 2.0)]);
    let beats = beat_map::detect(&pulses(2000, &[0, 1000], &[20000]), 1000);
    let previous = [one.clone()];
    let mut old = request(&beats, &index, &previous);
    old.version = CURRENT - 1;
    assert_eq!(
        map(old),
        Err(Refusal::Stale {
            expected: CURRENT,
            found: CURRENT - 1
        })
    );
    let next = [one];
    let mut future = request(&beats, &index, &next);
    future.version = CURRENT + 1;
    assert_eq!(map(future), Err(Refusal::Unknown { found: CURRENT + 1 }));
}

#[test]
fn the_same_evidence_gives_the_same_hints() {
    let one = clip("c", 0.0, 0.0);
    let index = index(vec![observation(&one, 0.0, 4.0)]);
    let beats = beat_map::detect(&pulses(4000, &[0, 1000, 2000, 3000], &[20000]), 1000);
    assert_eq!(
        map(request(&beats, &index, std::slice::from_ref(&one))),
        map(request(&beats, &index, &[one]))
    );
}

#[test]
fn no_beat_found_yields_no_hint() {
    let one = clip("c", 0.0, 0.0);
    let index = index(vec![observation(&one, 0.0, 1.0)]);
    let beats = beat_map::detect(&[], 1000);
    let cuts = map(request(&beats, &index, &[one])).expect("maps");
    assert!(cuts.cuts.is_empty());
}

#[test]
fn a_later_span_after_a_gap_is_still_reachable() {
    let one = clip("c", 0.0, 0.0);
    let mut index = VideoEvidenceIndex::new(1, 6);
    let mut early = observation(&one, 0.0, 4.0);
    early.range = TickRange { start: 0, end: 1 };
    index.push(early).expect("early span");
    let mut late = observation(&one, 10.0, 12.0);
    late.range = TickRange { start: 5, end: 6 };
    index.push(late).expect("late span");
    assert_eq!(index.coverage_gaps(), [TickRange { start: 1, end: 5 }]);
    let beats = beat_map::detect(&pulses(16_000, &[8500, 10_500, 12_500], &[20000]), 1000);
    let cuts = map(request(&beats, &index, &[one])).expect("maps");
    let mapped: Vec<f64> = cuts.cuts.iter().map(|cut| cut.source_time).collect();
    assert_eq!(mapped, [10.5]);
}

#[test]
fn a_first_span_not_at_zero_is_reachable() {
    let one = clip("c", 0.0, 0.0);
    let mut index = VideoEvidenceIndex::new(1, 4);
    let mut only = observation(&one, 10.0, 12.0);
    only.range = TickRange { start: 2, end: 3 };
    index.push(only).expect("span");
    let beats = beat_map::detect(&pulses(16_000, &[8500, 10_500, 12_500], &[20000]), 1000);
    let cuts = map(request(&beats, &index, &[one])).expect("maps");
    let mapped: Vec<f64> = cuts.cuts.iter().map(|cut| cut.source_time).collect();
    assert_eq!(mapped, [10.5]);
}

#[test]
fn a_weak_run_reaches_a_cut_without_confirmation() {
    let one = clip("c", 0.0, 0.0);
    let index = index(vec![observation(&one, 0.0, 4.0)]);
    let base = beat_map::detect(&pulses(4000, &[0, 1000, 2000, 3000], &[20000]), 1000);
    let weak = |samples: &[usize]| {
        base.corrected(
            samples
                .iter()
                .map(|&source_sample| Beat {
                    source_sample,
                    strength: Strength::Weak,
                    confidence: 1.0,
                })
                .collect(),
        )
        .expect("weak beats")
    };
    let three = weak(&[100, 1100, 2100]);
    let unconfirmed = map(request(&three, &index, std::slice::from_ref(&one))).expect("maps");
    assert!(!unconfirmed.cuts.is_empty());
    assert!(
        unconfirmed
            .cuts
            .iter()
            .all(|cut| cut.decision == Decision::Cut),
        "several weak beats in a row are enough, as the spec says"
    );
    let ask_clips = [one.clone()];
    let mut ask = request(&three, &index, &ask_clips);
    ask.confirmed = true;
    assert!(
        map(ask)
            .expect("maps")
            .cuts
            .iter()
            .all(|cut| cut.decision == Decision::Cut)
    );
    let two = weak(&[100, 1100]);
    let short = map(request(&two, &index, &[one])).expect("maps");
    assert!(
        short
            .cuts
            .iter()
            .all(|cut| cut.decision == Decision::Hint(Hint::WeakAlone))
    );
}

#[test]
fn each_conflict_yields_its_own_hint() {
    let one = clip("c", 0.0, 0.0);
    let beats = beat_map::detect(&pulses(4000, &[0, 1000, 2000, 3000], &[20000]), 1000);
    type Case = (fn(&mut SignalFlags), Hint);
    let cases: [Case; 6] = [
        (|signals| signals.consent = true, Hint::Protected),
        (|signals| signals.sensitive = true, Hint::Protected),
        (|signals| signals.action = true, Hint::OneTimeOperation),
        (|signals| signals.reading = true, Hint::ReadingResult),
        (|signals| signals.first_result = true, Hint::ReadingResult),
        (|signals| signals.update = true, Hint::ReadingResult),
    ];
    for (edit, hint) in cases {
        let mut span = observation(&one, 0.0, 4.0);
        edit(&mut span.signals);
        let index = index(vec![span]);
        let cuts = map(request(&beats, &index, std::slice::from_ref(&one))).expect("maps");
        assert!(!cuts.cuts.is_empty());
        assert!(
            cuts.cuts
                .iter()
                .all(|cut| cut.decision == Decision::Hint(hint)),
            "{hint:?}"
        );
        assert!(!cuts.cuts.iter().any(|cut| cut.decision == Decision::Cut));
    }
}

#[test]
fn an_occluded_span_drops_its_beat() {
    let one = clip("c", 0.0, 0.0);
    let mut span = observation(&one, 0.0, 4.0);
    span.visibility = Visibility::Occluded;
    let index = index(vec![span]);
    let beats = beat_map::detect(&pulses(4000, &[0, 1000, 2000, 3000], &[20000]), 1000);
    let cuts = map(request(&beats, &index, &[one])).expect("maps");
    assert!(cuts.cuts.is_empty());
    assert_eq!(cuts.dropped.len(), 4);
    for dropped in &cuts.dropped {
        assert_eq!(dropped.reason, Drop::NotVisible);
        assert_eq!(dropped.occurrence.as_deref(), Some("c"));
    }
}

#[test]
fn stale_evidence_version_is_refused() {
    let one = clip("c", 0.0, 0.0);
    let mut index = VideoEvidenceIndex::new(0, 1);
    let mut span = observation(&one, 0.0, 2.0);
    span.version = 0;
    index.push(span).expect("stale span");
    let beats = beat_map::detect(&pulses(2000, &[0, 1000], &[20000]), 1000);
    assert_eq!(
        map(request(&beats, &index, std::slice::from_ref(&one))),
        Err(Refusal::Stale {
            expected: CURRENT,
            found: 0
        })
    );

    let mut index = VideoEvidenceIndex::new(CURRENT + 1, 1);
    let mut span = observation(&one, 0.0, 2.0);
    span.version = CURRENT + 1;
    index.push(span).expect("future span");
    assert_eq!(
        map(request(&beats, &index, &[one])),
        Err(Refusal::Unknown { found: CURRENT + 1 })
    );
}

#[test]
fn cuts_follow_the_given_clip_order() {
    let a = clip("a", 0.0, 0.0);
    let b = clip("b", 20.0, 0.0);
    let index = index(vec![observation(&a, 0.0, 3.0), observation(&b, 20.0, 23.0)]);
    let beats = beat_map::detect(&pulses(3000, &[0, 1000, 2000], &[20000]), 1000);
    let cuts = map(request(&beats, &index, &[b, a])).expect("maps");
    let first: Vec<&str> = cuts
        .cuts
        .iter()
        .filter(|cut| cut.beat == 0)
        .map(|cut| cut.occurrence.as_str())
        .collect();
    assert_eq!(first, ["b", "a"]);
}
