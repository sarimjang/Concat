use super::*;
use crate::editing_profile::{Input, Metric, Platform, PlaybackSize, Scope, Surface, profile};
use crate::editing_strategies::Comparison;
use crate::render_checks::{Check, Display, Finding as RenderFinding, Lane};
use crate::social_diagnostics::{Alternative, Observation, Probe};
use crate::video_evidence::{
    EvidenceSpan, SignalFlags, SourceSpan, TickRange, TimeSpan, Visibility,
};
use concat_core::{FrameRate, Rational};

const SIZE: PlaybackSize = PlaybackSize {
    width: 640,
    height: 360,
};

fn intent() -> Input<'static> {
    Input {
        platform: Platform::Threads,
        surface: Surface::SingleVideo,
        audience: Some("learners"),
        goal: "explain the fix",
        metric: Metric::Replies,
        definition_revision: 1,
        scope: Scope::WholeVideo,
        playback_size: Some(SIZE),
        device: None,
        style: None,
        pace_up: true,
        lock_timing: false,
        reduce_motion: false,
        required: &[],
        prohibited: &[],
        professional: &[],
        personal_preferences: &[],
        shares: None,
        shares_verified: false,
        guidance: None,
    }
}

fn span(tick: u32) -> EvidenceSpan {
    let start = f64::from(tick) * 4.;
    let end = start + 4.;
    EvidenceSpan {
        version: 7,
        occurrence: "c".into(),
        range: TickRange {
            start: tick,
            end: tick + 1,
        },
        source: Some(SourceSpan {
            media: "m".into(),
            start,
            end,
        }),
        timeline: Some(TimeSpan { start, end }),
        retimed: false,
        visibility: Visibility::Visible,
        ui_refs: vec![(
            "choice".into(),
            MaskRect {
                x0: 0.,
                y0: 0.,
                x1: 120.,
                y1: 24.,
            },
        )],
        transcript_refs: vec![],
        signals: SignalFlags {
            channel_speech: vec![Some(false)],
            running: true,
            weak_transient: false,
            action: false,
            reading: false,
            consent: false,
            first_result: false,
            update: false,
            deliberate_pause: false,
            sensitive: false,
        },
    }
}

fn index(spans: Vec<EvidenceSpan>) -> VideoEvidenceIndex {
    let mut index = VideoEvidenceIndex::new(7, spans.len() as u32);
    for span in spans {
        index.push(span).expect("a valid span");
    }
    index
}

fn report(id: &'static str, status: Status) -> Report {
    let findings = if status == Status::Matched {
        Vec::new()
    } else {
        vec![RenderFinding {
            lane: Lane::Output,
            frame: Some(0),
            check: Check::Privacy,
            status,
        }]
    };
    Report {
        id: id.into(),
        version: 7,
        fps: FrameRate::from_int(10),
        duration: Some(Rational::from_int(1)),
        matrix: Some("BT709".into()),
        size: (16, 9),
        expected: 1,
        covered: [1, 1],
        findings,
        display: Display::default(),
        audio: None,
    }
}

fn diagnostic<'a>(span: &'a EvidenceSpan, finding: Finding) -> Diagnostic<'a> {
    Diagnostic {
        span,
        probe: Probe {
            version: 7,
            occurrence: "c",
            tick: span.range.start,
            target: "choice",
            size: SIZE,
            observation: Observation::Reveal,
        },
        revision: 1,
        catalog: Some(2),
        finding,
        alternative: Alternative::Explain,
        reason: "the observed reason",
        counterexample: "another cause looks the same",
        uncertainty: "one observation does not generalise",
    }
}

fn run<'a>(
    profile: &'a Profile<'a>,
    index: &'a VideoEvidenceIndex,
    render: Option<&'a Report>,
    diagnostics: &'a [Result<Diagnostic<'a>, Abstain>],
    comparison: Option<&'a Comparison<'a>>,
    preferences: &'a [Preference<'a>],
    focus: &'a [FocusBox<'a>],
    continuity: &'a [ContinuitySample<'a>],
) -> Result<Review<'a>, ReviewRefusal> {
    review(Source {
        version: 7,
        profile,
        index,
        render,
        diagnostics,
        comparison,
        preferences,
        focus,
        continuity,
    })
}

fn found<'a>(review: &'a Review<'a>, dimension: Dimension, kind: Kind) -> &'a Judgement<'a> {
    review
        .judgements
        .iter()
        .find(|j| j.dimension == dimension && j.kind == kind)
        .expect("a judgement")
}

#[test]
fn a_technical_pass_is_not_a_professional_pass() {
    // spectra-scenario: editorial-reviews / A technical pass is not a professional pass
    // spectra-scenario: editorial-reviews / A technical pass is not a professional pass / Matched audio, no professional evidence
    let profile = profile(intent());
    let index = index(vec![span(0)]);
    let report = Report {
        audio: Some(crate::render_checks::AudioReport::default()),
        ..report("render-a", Status::Matched)
    };
    let review = run(&profile, &index, Some(&report), &[], None, &[], &[], &[]).expect("review");
    assert_eq!(
        found(&review, Dimension::Sound, Kind::Technical).verdict,
        Some(Verdict::Pass)
    );
    assert_eq!(
        found(&review, Dimension::Sound, Kind::Professional).verdict,
        Some(Verdict::Unknown)
    );
    assert_eq!(review.render, Some("render-a"));
}

#[test]
fn a_preference_is_recorded_not_a_rule() {
    // spectra-scenario: editorial-reviews / A preference is recorded, not turned into a rule
    let profile = profile(intent());
    let index = index(vec![span(0)]);
    let report = report("render-a", Status::Matched);
    let plain = run(&profile, &index, Some(&report), &[], None, &[], &[], &[]).expect("review");
    let preferences = [Preference {
        dimension: Dimension::Sound,
        choice: "warmer grade",
        reason: "it reads calmer to me",
    }];
    let mixed = run(
        &profile,
        &index,
        Some(&report),
        &[],
        None,
        &preferences,
        &[],
        &[],
    )
    .expect("review");
    let without: Vec<_> = mixed
        .judgements
        .iter()
        .filter(|j| j.kind != Kind::Preference)
        .cloned()
        .collect();
    assert_eq!(without, plain.judgements);
    let preference = found(&mixed, Dimension::Sound, Kind::Preference);
    assert!(
        preference
            .evidence
            .iter()
            .any(|c| c.source == CitationSource::Preference && c.detail == "it reads calmer to me")
    );
}

#[test]
fn a_blocked_check_outranks_a_good_opinion() {
    // spectra-scenario: editorial-reviews / The review never approves itself or moves a gate
    let profile = profile(intent());
    let index = index(vec![span(0)]);
    let covering = index.spans_at(0);
    let diagnostics = [Ok(diagnostic(covering[0], Finding::FirstResult))];
    let report = report("render-a", Status::Blocked);
    let review = run(
        &profile,
        &index,
        Some(&report),
        &diagnostics,
        None,
        &[],
        &[],
        &[],
    )
    .expect("review");
    assert_eq!(
        found(&review, Dimension::Emphasis, Kind::Professional).verdict,
        Some(Verdict::Pass)
    );
    assert_eq!(review.outcome(), Outcome::Blocked);
    assert!(!review.publishable());
}

#[test]
fn a_box_is_not_a_gaze() {
    // spectra-scenario: editorial-reviews / Absence of evidence is unknown, not a zero
    let profile = profile(intent());
    let index = index(vec![span(0)]);
    let focus = [FocusBox {
        occurrence: "c",
        target: "choice",
        rect: MaskRect {
            x0: 0.,
            y0: 0.,
            x1: 120.,
            y1: 24.,
        },
    }];
    let review = run(&profile, &index, None, &[], None, &[], &focus, &[]).expect("review");
    let continuity = found(&review, Dimension::Continuity, Kind::Professional);
    assert_eq!(continuity.verdict, Some(Verdict::Unknown));
    assert!(
        continuity
            .evidence
            .iter()
            .any(|c| c.source == CitationSource::Focus && c.detail == "choice")
    );
    assert_eq!(continuity.counterexample, Some("A box is not a gaze"));
}

#[test]
fn same_colour_different_object_is_a_conflict() {
    // spectra-scenario: editorial-reviews / Absence of evidence is unknown, not a zero
    let profile = profile(intent());
    let index = index(vec![span(0)]);
    let rect = MaskRect {
        x0: 0.,
        y0: 0.,
        x1: 10.,
        y1: 10.,
    };
    let continuity = [ContinuitySample {
        before: ObjectView {
            identity: "cup",
            average: [10, 20, 30],
            rect,
        },
        after: ObjectView {
            identity: "mug",
            average: [10, 20, 30],
            rect,
        },
    }];
    let review = run(&profile, &index, None, &[], None, &[], &[], &continuity).expect("review");
    let judged = found(&review, Dimension::Continuity, Kind::Professional);
    assert_eq!(judged.verdict, Some(Verdict::Conflict));
    for identity in ["cup", "mug"] {
        assert!(judged.evidence.iter().any(|c| c.detail == identity));
    }
}

#[test]
fn the_same_evidence_gives_the_same_review() {
    // spectra-scenario: editorial-reviews / The same evidence gives the same review
    let profile = profile(intent());
    let index = index(vec![span(0)]);
    let report = report("render-a", Status::Matched);
    let first = run(&profile, &index, Some(&report), &[], None, &[], &[], &[]).expect("review");
    let second = run(&profile, &index, Some(&report), &[], None, &[], &[], &[]).expect("review");
    assert_eq!(first, second);
}

#[test]
fn an_old_review_is_not_reused() {
    // spectra-scenario: editorial-reviews / An old review is not reused
    let profile = profile(intent());
    let index = index(vec![span(0)]);
    let refused = review(Source {
        version: 6,
        profile: &profile,
        index: &index,
        render: None,
        diagnostics: &[],
        comparison: None,
        preferences: &[],
        focus: &[],
        continuity: &[],
    });
    assert_eq!(
        refused,
        Err(ReviewRefusal::Version {
            expected: 7,
            found: 6
        })
    );
}

#[test]
fn a_matched_report_without_audio_is_not_a_sound_pass() {
    let profile = profile(intent());
    let index = index(vec![span(0)]);
    let report = report("render-a", Status::Matched);
    let review = run(&profile, &index, Some(&report), &[], None, &[], &[], &[]).expect("review");
    assert_eq!(
        found(&review, Dimension::Sound, Kind::Technical).verdict,
        Some(Verdict::Unknown),
        "no audio was checked, so sound is unknown"
    );
}

#[test]
fn a_gap_is_refused_rather_than_checked_in_part() {
    let profile = profile(intent());
    let mut index = VideoEvidenceIndex::new(7, 6);
    index.push(span(0)).expect("first");
    index.push(span(5)).expect("second");
    assert_eq!(
        run(&profile, &index, None, &[], None, &[], &[], &[]),
        Err(ReviewRefusal::Incomplete)
    );
}

#[test]
fn an_empty_index_is_refused() {
    let profile = profile(intent());
    let index = VideoEvidenceIndex::new(7, 0);
    assert_eq!(
        run(&profile, &index, None, &[], None, &[], &[], &[]),
        Err(ReviewRefusal::Empty)
    );
}

#[test]
fn a_preference_has_no_quality_verdict() {
    let profile = profile(intent());
    let index = index(vec![span(0)]);
    let preferences = [Preference {
        dimension: Dimension::Sound,
        choice: "warmer grade",
        reason: "it reads calmer to me",
    }];
    let review = run(&profile, &index, None, &[], None, &preferences, &[], &[]).expect("review");
    assert_eq!(
        found(&review, Dimension::Sound, Kind::Preference).verdict,
        None
    );
}
