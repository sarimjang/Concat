use super::*;
use crate::editing_profile::{Input, Metric, Platform, PlaybackSize, Scope, Surface, profile};
use crate::editing_rules::{Protection, Reason};
use crate::editing_strategies::{
    Comparison, Guide, Openings, Picture, Style, Treatment, Veto as StrategyVeto,
};
use crate::social_diagnostics::{Observation, Probe, diagnose};
use crate::source_map::engine_clip;
use crate::video_evidence::{
    EvidenceSpan, SignalFlags, SourceSpan, TickRange, TimeSpan, Visibility,
};

const SIZE: PlaybackSize = PlaybackSize {
    width: 640,
    height: 360,
};

fn intent() -> Input<'static> {
    Input {
        platform: Platform::Threads,
        surface: Surface::SingleVideo,
        audience: Some("learners"),
        goal: "keep every operation",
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

fn clip() -> Clip {
    Clip {
        id: "c".into(),
        media_id: "m".into(),
        start: 10.,
        source_start: 30.,
        duration: 20.,
        ..Clip::default()
    }
}

fn span(tick: u32, start: f64, end: f64, edit: impl FnOnce(&mut EvidenceSpan)) -> EvidenceSpan {
    let engine = engine_clip(&clip());
    let at = |time: f64| {
        let t = Rational::approximate(time).expect("a time");
        if t == engine.start + engine.duration {
            (engine.source_start + engine.source_duration()).as_f64()
        } else {
            engine.source_time_at(t).expect("inside the clip").as_f64()
        }
    };
    let mut observed = EvidenceSpan {
        version: 7,
        occurrence: "c".into(),
        range: TickRange {
            start: tick,
            end: tick + 1,
        },
        source: Some(SourceSpan {
            media: "m".into(),
            start: at(start),
            end: at(end),
        }),
        timeline: Some(TimeSpan { start, end }),
        retimed: false,
        visibility: Visibility::Visible,
        ui_refs: vec![(
            "choice".into(),
            MaskRect {
                x0: 10.,
                y0: 20.,
                x1: 120.,
                y1: 40.,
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
    };
    edit(&mut observed);
    observed
}

fn index(spans: Vec<EvidenceSpan>) -> VideoEvidenceIndex {
    let mut index = VideoEvidenceIndex::new(7, spans.len() as u32);
    for span in spans {
        index.push(span).expect("a valid span");
    }
    index
}

fn probe(tick: u32, observation: Observation) -> Probe<'static> {
    Probe {
        version: 7,
        occurrence: "c",
        tick,
        target: "choice",
        size: SIZE,
        observation,
    }
}

fn style() -> Style {
    Style {
        primary: crate::editing_strategies::Palette::Cool,
        composition: crate::editing_strategies::PictureRole::Wide,
        light: crate::editing_strategies::Light::Off,
        typography: crate::editing_strategies::Type::Mono,
        motion: Guide::None,
        compare_pace: false,
        sound: crate::editing_strategies::Sound::Original,
    }
}

fn treatment<'a>(
    index: &'a VideoEvidenceIndex,
    probe: Probe<'static>,
    guide: Guide,
) -> Treatment<'a> {
    let profile = profile(intent());
    Treatment {
        diagnosis: diagnose(&profile, index, true, probe),
        picture: Picture::Original,
        guide,
        variants: [style(), style()],
        selected: style(),
        probe,
    }
}

fn comparison<'a>(body: Vec<Treatment<'a>>) -> Comparison<'a> {
    Comparison {
        revision: 1,
        openings: Openings {
            problem: Err(StrategyVeto::NoProblem),
            result: Err(StrategyVeto::NoResult),
            contrast: Err(StrategyVeto::NoPair),
            selected: Opening::Original,
        },
        body,
        history: None,
        reference: None,
        direction: None,
    }
}

fn wait() -> Observation {
    Observation::Wait {
        minimum_seconds: 3.,
        necessary: Some(false),
    }
}

// spectra-scenario: edit-plans / Two openings from the same evidence
// spectra-scenario: edit-plans / Two openings from the same evidence / One result, two orders
#[test]
fn two_openings_from_the_same_evidence() {
    let index = index(vec![
        span(0, 12., 15., |_| {}),
        span(1, 15., 18., |span| span.signals.first_result = true),
        span(2, 18., 20., |_| {}),
    ]);
    let before = index.clone();
    let comparison = comparison(vec![
        treatment(&index, probe(0, wait()), Guide::None),
        treatment(&index, probe(1, Observation::Reveal), Guide::None),
        treatment(
            &index,
            probe(
                2,
                Observation::Context {
                    newcomer: true,
                    introduced: Some(false),
                },
            ),
            Guide::None,
        ),
    ]);
    let profile = profile(intent());
    let video = clip();
    let plans = plan(Source {
        profile: &profile,
        clip: &video,
        index: &index,
        privacy_resolved: true,
        comparison: &comparison,
        caps: Capabilities::native(),
        speed: None,
        alternatives: &[],
    })
    .expect("plans");
    assert_eq!(index, before, "the index is not changed");
    assert_eq!(video, clip(), "the clip is not changed");
    assert_eq!(plans.original.kind, PlanKind::Original);
    let first = plans.result_first.as_ref().expect("a result-first plan");
    assert_eq!(first.kind, PlanKind::ResultFirst);
    assert_eq!(
        first.shots[0].evidence.first().map(|e| e.finding),
        Some(Finding::FirstResult)
    );
    let mut a: Vec<_> = plans
        .original
        .steps
        .iter()
        .map(|s| (s.step, s.name))
        .collect();
    let mut b: Vec<_> = first.steps.iter().map(|s| (s.step, s.name)).collect();
    a.sort_unstable();
    b.sort_unstable();
    assert_eq!(a, b, "the same set of steps");
    assert_ne!(plans.original.steps, first.steps, "a different order");
}

// spectra-scenario: edit-plans / Result first needs result evidence
// spectra-scenario: edit-plans / Result first needs result evidence / No result, no result-first plan
#[test]
fn result_first_needs_result_evidence() {
    let index = index(vec![span(0, 12., 15., |_| {}), span(1, 15., 17., |_| {})]);
    let comparison = comparison(vec![
        treatment(&index, probe(0, wait()), Guide::None),
        treatment(
            &index,
            probe(
                1,
                Observation::Context {
                    newcomer: true,
                    introduced: Some(false),
                },
            ),
            Guide::None,
        ),
    ]);
    let profile = profile(intent());
    let video = clip();
    let plans = plan(Source {
        profile: &profile,
        clip: &video,
        index: &index,
        privacy_resolved: true,
        comparison: &comparison,
        caps: Capabilities::native(),
        speed: None,
        alternatives: &[],
    })
    .expect("the original plan");
    assert_eq!(plans.result_first, Err(OpeningVeto::MissingResult));
}

// spectra-scenario: edit-plans / A silent operation stays protected
#[test]
fn a_silent_operation_is_protected_not_sped_up() {
    let index = index(vec![span(0, 12., 15., |span| span.signals.action = true)]);
    let comparison = comparison(vec![treatment(&index, probe(0, wait()), Guide::None)]);
    let profile = profile(intent());
    let video = clip();
    let plans = plan(Source {
        profile: &profile,
        clip: &video,
        index: &index,
        privacy_resolved: true,
        comparison: &comparison,
        caps: Capabilities::native(),
        speed: Some(3),
        alternatives: &[],
    })
    .expect("kept at its pace");
    let shot = &plans.original.shots[0];
    assert_eq!(shot.pace, Pace::Original);
    assert_eq!(shot.protected, Some(Reason::Protected(Protection::Action)));
    assert!(
        plans
            .original
            .steps
            .iter()
            .all(|step| step.name != StepName::Speed)
    );
}

// spectra-scenario: edit-plans / A box is a focus, not a gaze
#[test]
fn a_box_is_a_focus_not_a_gaze() {
    let index = index(vec![span(0, 12., 15., |_| {})]);
    let comparison = comparison(vec![treatment(
        &index,
        probe(
            0,
            Observation::Cue {
                height: 10,
                minimum: 12,
                legible: Some(false),
                noticed: Some(false),
                emphasized: Some(1),
            },
        ),
        Guide::Static,
    )]);
    let profile = profile(intent());
    let video = clip();
    let plans = plan(Source {
        profile: &profile,
        clip: &video,
        index: &index,
        privacy_resolved: true,
        comparison: &comparison,
        caps: Capabilities::native(),
        speed: None,
        alternatives: &[],
    })
    .expect("plans");
    assert_eq!(
        plans.original.shots[0].focus,
        Some(MaskRect {
            x0: 10.,
            y0: 20.,
            x1: 120.,
            y1: 40.
        })
    );
}

// spectra-scenario: edit-plans / A claim is not a measurement
#[test]
fn a_claim_is_not_a_measurement() {
    let board = storyboard(&[
        Claim {
            text: "the problem is fixed",
            evidence: None,
        },
        Claim {
            text: "the button moved",
            evidence: Some("ui span 3"),
        },
    ]);
    assert_eq!(board.claims, ["the problem is fixed", "the button moved"]);
    assert_eq!(board.evidence, ["ui span 3"]);
    assert_eq!(board.missing, ["the problem is fixed"]);
    assert!(!board.evidence.contains(&"the problem is fixed"));
}

// spectra-scenario: edit-plans / One bad step refuses everything
#[test]
fn one_bad_step_refuses_everything() {
    let mut outside = span(2, 25., 30., |_| {});
    outside.timeline = Some(TimeSpan {
        start: 25.,
        end: 35.,
    });
    let index = index(vec![
        span(0, 12., 15., |_| {}),
        span(1, 15., 18., |_| {}),
        outside,
    ]);
    let comparison = comparison(vec![
        treatment(&index, probe(0, wait()), Guide::None),
        treatment(&index, probe(1, wait()), Guide::None),
        treatment(&index, probe(2, wait()), Guide::None),
    ]);
    let profile = profile(intent());
    let video = clip();
    assert_eq!(
        plan(Source {
            profile: &profile,
            clip: &video,
            index: &index,
            privacy_resolved: true,
            comparison: &comparison,
            caps: Capabilities::native(),
            speed: None,
            alternatives: &[],
        }),
        Err(PlanRefusal::Binding)
    );
}

// spectra-scenario: edit-plans / Stale evidence is not reused
#[test]
fn stale_evidence_is_not_reused() {
    let index = index(vec![span(0, 12., 15., |_| {})]);
    let stale = Probe {
        version: 6,
        ..probe(0, wait())
    };
    let comparison = comparison(vec![treatment(&index, stale, Guide::None)]);
    let profile = profile(intent());
    let video = clip();
    assert_eq!(
        plan(Source {
            profile: &profile,
            clip: &video,
            index: &index,
            privacy_resolved: true,
            comparison: &comparison,
            caps: Capabilities::native(),
            speed: None,
            alternatives: &[],
        }),
        Err(PlanRefusal::Version {
            expected: 7,
            found: 6
        })
    );
}

// spectra-scenario: edit-plans / A vetoed alternative is still listed
#[test]
fn a_vetoed_alternative_is_still_listed() {
    let index = index(vec![span(0, 12., 15., |_| {})]);
    let comparison = comparison(vec![treatment(&index, probe(0, wait()), Guide::None)]);
    let alternatives = [
        AlternativeCut {
            name: "Tighten".into(),
            steps: vec!["speed".into()],
            expected_delta: Rational::from_int(1),
            veto: Some(crate::fine_cut::Veto::Overlap),
            no_effect: false,
        },
        AlternativeCut {
            name: "Nudge".into(),
            steps: vec!["focus".into()],
            expected_delta: Rational::ZERO,
            veto: None,
            no_effect: true,
        },
    ];
    let profile = profile(intent());
    let video = clip();
    let plans = plan(Source {
        profile: &profile,
        clip: &video,
        index: &index,
        privacy_resolved: true,
        comparison: &comparison,
        caps: Capabilities::native(),
        speed: None,
        alternatives: &alternatives,
    })
    .expect("plans");
    assert_eq!(plans.original.alternatives, alternatives);
    assert!(
        plans
            .original
            .alternatives
            .iter()
            .any(|a| a.name == "Tighten" && a.veto.is_some())
    );
}

// spectra-scenario: edit-plans / A changed span changes the answer
#[test]
fn a_changed_span_changes_the_answer() {
    let make = |end: f64| {
        let index = index(vec![span(0, 12., end, |_| {})]);
        let comparison = comparison(vec![treatment(&index, probe(0, wait()), Guide::None)]);
        let profile = profile(intent());
        let video = clip();
        plan(Source {
            profile: &profile,
            clip: &video,
            index: &index,
            privacy_resolved: true,
            comparison: &comparison,
            caps: Capabilities::native(),
            speed: None,
            alternatives: &[],
        })
    };
    let first = make(18.);
    let second = make(17.999);
    assert_ne!(first, second, "a changed span changes the plan");
}
