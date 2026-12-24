use super::*;
use crate::editing_profile::{Input, Metric, Platform, PlaybackSize, Scope, Surface, profile};
use crate::mask_rect::MaskRect;
use crate::social_diagnostics::{Observation, diagnose};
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
        audience: Some("newcomer"),
        goal: "teach",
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
        occurrence: "demo".into(),
        range: TickRange {
            start: tick,
            end: tick + 1,
        },
        source: Some(SourceSpan {
            media: "lesson".into(),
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
            running: false,
            action: false,
            consent: false,
            reading: false,
            first_result: false,
            weak_transient: false,
            deliberate_pause: false,
            sensitive: false,
            update: false,
        },
    }
}
fn index(spans: Vec<EvidenceSpan>) -> VideoEvidenceIndex {
    let mut i = VideoEvidenceIndex::new(7, spans.len() as u32);
    for s in spans {
        i.push(s).unwrap();
    }
    i
}
fn outcome(tick: u32) -> EvidenceSpan {
    let mut s = span(tick);
    s.signals.first_result = true;
    s
}
fn step(tick: u32, observation: Observation) -> Step<'static> {
    Step {
        probe: Probe {
            tick,
            version: 7,
            occurrence: "demo",
            size: SIZE,
            target: "choice",
            observation,
        },
        options_intact: true,
        detail: Detail::None,
        important: false,
        spare: true,
    }
}
fn cue(tick: u32, height: u32, legible: bool, emphasized: u32) -> Step<'static> {
    step(
        tick,
        Observation::Cue {
            height,
            minimum: 12,
            legible: Some(legible),
            noticed: Some(false),
            emphasized: Some(emphasized),
        },
    )
}
// spectra-scenario: editing-strategies / Prefer readability to emphasis
// spectra-scenario: editing-strategies / Prefer readability to emphasis / Preserve the permission wording
#[test]
fn inspect_the_original_before_reflow() {
    let mut s = span(0);
    s.signals.consent = true;
    let i = index(vec![s]);
    let p = profile(intent());
    let mut q = cue(0, 8, false, 1);
    q.important = true;
    for (detail, expected) in [
        (
            Detail::Readings("Allow once", "Allow once"),
            Picture::Reflow("Allow once"),
        ),
        (
            Detail::Readings("Allow once", "Always allow"),
            Picture::Review,
        ),
        (Detail::Readings(" ", " "), Picture::Review),
        (Detail::None, Picture::Review),
        (Detail::Masked, Picture::Review),
        (Detail::SafeCloseUp, Picture::Review),
    ] {
        q.detail = detail;
        let c = compare(&p, &i, true, brief(), &[q]).unwrap();
        let t = &c.body[0];
        assert_eq!(t.picture, expected);
        assert_eq!(t.guide, Guide::None);
        assert_eq!(
            t.picture.label(),
            if matches!(expected, Picture::Reflow(_)) {
                Some("依實錄重排")
            } else {
                None
            }
        );
    }
    q = cue(0, 8, true, 1);
    q.detail = Detail::SafeCloseUp;
    assert_eq!(
        compare(&p, &i, true, brief(), &[q]).unwrap().body[0].picture,
        Picture::CloseUp
    );
    for detail in [
        Detail::SafeCloseUp,
        Detail::Readings("Allow once", "Allow once"),
    ] {
        q.detail = detail;
        q.options_intact = false;
        assert_eq!(
            compare(&p, &i, true, brief(), &[q]).unwrap().body[0].picture,
            Picture::Review
        );
    }
}
// spectra-scenario: editing-strategies / Preserve workflow and choices
#[test]
fn no_receipt_or_click_from_a_status_label() {
    let mut a = span(0);
    a.signals.action = true;
    let mut b = span(1);
    b.signals.consent = true;
    let i = index(vec![a.clone(), b.clone(), outcome(2)]);
    let p = profile(intent());
    let mut s = [
        cue(0, 14, true, 1),
        cue(1, 14, true, 1),
        step(2, Observation::Reveal),
    ];
    s[2].detail = Detail::Workflow {
        action: 0,
        consent: 1,
    };
    let c = compare(&p, &i, true, brief(), &s).unwrap();
    assert_eq!(c.body[2].picture, Picture::Diagram([0, 1, 2]));
    assert_eq!(c.body[2].picture.label(), Some("流程示意"));
    for n in 0..3 {
        let mut unsafe_step = s;
        unsafe_step[n].options_intact = false;
        assert_eq!(
            compare(&p, &i, true, brief(), &unsafe_step).unwrap().body[2].picture,
            Picture::Review
        );
    }
    for (action, consent) in [(1, 0), (0, 0), (0, 3)] {
        let mut wrong = s;
        wrong[2].detail = Detail::Workflow { action, consent };
        assert_eq!(
            compare(&p, &i, true, brief(), &wrong).unwrap().body[2].picture,
            Picture::Review
        );
    }
    for bad in [
        index(vec![span(0), b.clone(), outcome(2)]),
        index(vec![a.clone(), span(1), outcome(2)]),
        index(vec![a, b, span(2)]),
    ] {
        assert_eq!(
            compare(&p, &bad, true, brief(), &s).unwrap().body[2].picture,
            Picture::Review
        );
    }
}
// spectra-scenario: editing-strategies / Calibrate attention and pace
#[test]
fn avoid_motion_when_the_cue_is_not_the_problem() {
    let mut a = span(0);
    a.signals.consent = true;
    let mut b = span(1);
    b.signals.running = true;
    let i = index(vec![a, b, span(2)]);
    for (size, important, reduce_motion, emphasized, guide) in [
        (SIZE, true, false, 1, Guide::Local),
        (SIZE, false, false, 1, Guide::Light),
        (
            PlaybackSize {
                width: 960,
                height: 540,
            },
            true,
            false,
            1,
            Guide::Light,
        ),
        (SIZE, true, true, 1, Guide::Static),
        (SIZE, true, false, 2, Guide::Separate),
        (SIZE, true, true, 2, Guide::Static),
    ] {
        let mut q = cue(0, 14, true, emphasized);
        q.important = important;
        q.probe.size = size;
        let p = profile(Input {
            playback_size: Some(size),
            reduce_motion,
            ..intent()
        });
        let c = compare(&p, &i, true, brief(), &[q]).unwrap();
        assert_eq!(c.body[0].guide, guide);
        assert_eq!(c.body[0].picture, Picture::Original);
    }
    let mut wait = step(
        1,
        Observation::Wait {
            minimum_seconds: 3.,
            necessary: Some(false),
        },
    );
    wait.important = true;
    let clear = step(
        2,
        Observation::Cue {
            height: 14,
            minimum: 12,
            legible: Some(true),
            noticed: Some(true),
            emphasized: Some(1),
        },
    );
    let c = compare(&profile(intent()), &i, true, brief(), &[wait, clear]).unwrap();
    assert!(
        c.body
            .iter()
            .all(|r| r.picture == Picture::Original && r.guide == Guide::None)
    );
    assert!(c.body[0].selected.compare_pace);
    assert!(!c.body[1].selected.compare_pace);
    assert_eq!(
        c.body[0].diagnosis.as_ref().unwrap().catalog,
        Some(crate::editing_rules::CURRENT)
    );
    assert_eq!(c.body[1].diagnosis, Err(Abstain::Unsupported));
    let c = compare(
        &profile(Input {
            lock_timing: true,
            ..intent()
        }),
        &i,
        true,
        brief(),
        &[wait],
    )
    .unwrap();
    assert_eq!(
        c.body[0].diagnosis,
        Err(Abstain::Rule(crate::editing_rules::Reason::Protected(
            crate::editing_rules::Protection::Locked
        )))
    );
}
fn story() -> [Step<'static>; 2] {
    [
        step(
            0,
            Observation::Context {
                newcomer: true,
                introduced: Some(false),
            },
        ),
        step(1, Observation::Reveal),
    ]
}
fn brief() -> Brief<'static> {
    Brief {
        opening: Opening::Contrast,
        verified_contrast: Some([0, 1]),
        ..Brief::default()
    }
}
// spectra-scenario: editing-strategies / Match evidence to an opening
// spectra-scenario: editing-strategies / Match evidence to an opening / Contrast with a control
#[test]
fn all_openings_cite_unchanged_observations() {
    let p = profile(intent());
    let i = index(vec![span(0), outcome(1)]);
    let original = i.clone();
    let steps = story();
    for opening in [
        Opening::Original,
        Opening::Problem,
        Opening::Result,
        Opening::Contrast,
    ] {
        let c = compare(&p, &i, true, Brief { opening, ..brief() }, &steps).unwrap();
        assert_eq!(c.revision, 1);
        assert_eq!(
            c.openings,
            Openings {
                problem: Ok(0),
                result: Ok(1),
                contrast: Ok([0, 1]),
                selected: opening
            }
        );
        assert_eq!(c.body.len(), 2);
        for (pos, start) in [(0, 0.), (1, 4.)] {
            let d = c.body[pos].diagnosis.as_ref().unwrap();
            assert_eq!(d, &diagnose(&p, &i, true, steps[pos].probe).unwrap());
            assert_eq!(
                d.span.timeline,
                Some(TimeSpan {
                    start,
                    end: start + 4.
                })
            );
            assert!(std::ptr::eq(d.span, i.spans_at(pos as u32)[0]));
        }
    }
    assert_eq!(original, i);
}
// spectra-scenario: editing-strategies / Match evidence to an opening
#[test]
fn never_synthesize_a_story_or_override_locks() {
    let p = profile(intent());
    let i = index(vec![span(0), outcome(1)]);
    for pair in [None, Some([1, 0]), Some([0, 0]), Some([0, 9])] {
        let c = compare(
            &p,
            &i,
            true,
            Brief {
                verified_contrast: pair,
                ..brief()
            },
            &story(),
        )
        .unwrap();
        assert_eq!(c.openings.contrast, Err(Veto::NoPair));
        assert_eq!(c.openings.selected, Opening::Original);
    }
    for input in [
        Input {
            lock_timing: true,
            ..intent()
        },
        Input {
            required: &["intro"],
            ..intent()
        },
        Input {
            prohibited: &["reorder"],
            ..intent()
        },
    ] {
        let c = compare(&profile(input), &i, true, brief(), &story()).unwrap();
        assert_eq!(
            c.openings,
            Openings {
                problem: Err(Veto::Locked),
                result: Err(Veto::Locked),
                contrast: Err(Veto::Locked),
                selected: Opening::Original
            }
        );
    }
    let mut steps = story();
    steps[0].options_intact = false;
    let c = compare(
        &p,
        &i,
        true,
        Brief {
            opening: Opening::Problem,
            ..brief()
        },
        &steps,
    )
    .unwrap();
    assert_eq!(c.openings.problem, Err(Veto::NoProblem));
    assert_eq!(c.openings.selected, Opening::Original);
    let c = compare(
        &p,
        &i,
        true,
        Brief {
            opening: Opening::Result,
            ..brief()
        },
        &steps[..1],
    )
    .unwrap();
    assert_eq!(c.openings.result, Err(Veto::NoResult));
    assert_eq!(c.openings.selected, Opening::Original);
}
// spectra-scenario: editing-strategies / Protect reading before decoration
#[test]
fn mixing_one_role_does_not_change_the_edit() {
    let p = profile(Input {
        style: Some("fashion"),
        ..intent()
    });
    let i = index(vec![span(0)]);
    let q = cue(0, 14, true, 1);
    let unaltered = compare(&p, &i, true, brief(), &[q]).unwrap();
    let t = &unaltered.body[0];
    assert_eq!(unaltered.direction, Some("fashion"));
    let [cool, warm] = t.variants;
    assert_eq!(
        cool,
        Style {
            primary: Palette::Cool,
            composition: PictureRole::Wide,
            light: Light::Rim,
            typography: Type::Mono,
            motion: Guide::Light,
            compare_pace: false,
            sound: Sound::Pulse
        }
    );
    assert_eq!(
        warm,
        Style {
            primary: Palette::Warm,
            light: Light::Bounce,
            typography: Type::Sans,
            sound: Sound::Pad,
            ..cool
        }
    );
    let mix = Mix {
        primary: Palette::Warm,
        typography: Some(Type::Mono),
        sound: None,
    };
    let c = compare(&p, &i, true, Brief { mix, ..brief() }, &[q]).unwrap();
    assert_eq!(
        c.body[0].selected,
        Style {
            typography: Type::Mono,
            ..warm
        }
    );
    assert_eq!(c.body[0].variants, t.variants);
    assert_eq!(c.body[0].diagnosis, t.diagnosis);
    for (reduce_motion, spare, reading) in [
        (true, true, false),
        (false, false, false),
        (false, true, true),
    ] {
        let mut a = span(0);
        a.signals.reading = reading;
        let i = index(vec![a]);
        let p = profile(Input {
            reduce_motion,
            ..intent()
        });
        let c = compare(
            &p,
            &i,
            true,
            Brief {
                mix: Mix {
                    sound: Some(Sound::Pulse),
                    ..mix
                },
                ..brief()
            },
            &[Step { spare, ..q }],
        )
        .unwrap();
        let t = &c.body[0];
        for v in [t.selected, t.variants[0], t.variants[1]] {
            assert_eq!(v.light, Light::Off);
            assert_eq!(v.sound, Sound::Original);
            assert_eq!(v.motion, Guide::Static);
            assert_eq!(v.composition, PictureRole::Wide);
            assert!(!v.compare_pace);
        }
    }
}
// spectra-scenario: editing-strategies / Protect reading before decoration
#[test]
fn prohibited_content_is_not_rewritten_or_decorated() {
    let i = index(vec![span(0), span(1)]);
    let p = profile(Input {
        prohibited: &["do not restyle this control"],
        ..intent()
    });
    let mut small = cue(0, 8, false, 1);
    small.detail = Detail::Readings("OK", "OK");
    let c = compare(&p, &i, true, brief(), &[small, cue(1, 14, true, 1)]).unwrap();
    for t in c.body {
        assert_eq!(t.picture, Picture::Review);
        assert_eq!(t.guide, Guide::None);
        assert_eq!(t.selected.light, Light::Off);
        assert_eq!(t.selected.sound, Sound::Original);
    }
}
// spectra-scenario: editing-strategies / Calibrate attention and pace
#[test]
fn a_wait_cannot_inherit_consent_emphasis_or_masked_pace() {
    let mut s = span(0);
    s.signals.running = true;
    let i = index(vec![s]);
    let p = profile(intent());
    let mut q = cue(0, 14, true, 1);
    q.important = true;
    assert_ne!(
        compare(&p, &i, true, brief(), &[q]).unwrap().body[0].guide,
        Guide::Local
    );
    q.probe.observation = Observation::Wait {
        minimum_seconds: 3.,
        necessary: Some(false),
    };
    q.detail = Detail::Masked;
    let c = compare(&p, &i, true, brief(), &[q]).unwrap();
    assert_eq!(c.body[0].picture, Picture::Review);
    assert!(!c.body[0].selected.compare_pace);
}
// spectra-scenario: editing-strategies / Constrain optional sources
#[test]
fn history_is_not_a_visual_parameter() {
    let p = profile(intent());
    let i = index(vec![span(0), outcome(1)]);
    let baseline = compare(&p, &i, true, brief(), &story()).unwrap();
    assert_eq!((baseline.history, baseline.reference), (None, None));
    let source = ObservationSource {
        format: Format::Text,
        origin: "Threads/P10/fixture-A",
        samples: 7,
        limits: "text only",
        hypothesis: "show a counterexample",
    };
    for (sample, authorized, expected) in [
        (source, true, Ok(source)),
        (
            ObservationSource {
                format: Format::Video,
                ..source
            },
            true,
            Ok(ObservationSource {
                format: Format::Video,
                ..source
            }),
        ),
        (source, false, Err(Ignored::Unauthorized)),
        (
            ObservationSource {
                samples: 0,
                ..source
            },
            true,
            Err(Ignored::Insufficient),
        ),
        (
            ObservationSource {
                origin: " ",
                ..source
            },
            true,
            Err(Ignored::Insufficient),
        ),
        (
            ObservationSource {
                limits: "",
                ..source
            },
            true,
            Err(Ignored::Insufficient),
        ),
        (
            ObservationSource {
                hypothesis: "",
                ..source
            },
            true,
            Err(Ignored::Insufficient),
        ),
    ] {
        let c = compare(
            &p,
            &i,
            true,
            Brief {
                history: Some((sample, authorized)),
                reference: Some(8),
                ..brief()
            },
            &story(),
        )
        .unwrap();
        assert_eq!(c.history, Some(expected));
        assert_eq!(c.reference, Some(Ignored::ReferenceUnavailable(8)));
        assert_eq!(c.openings, baseline.openings);
        assert_eq!(c.body, baseline.body);
    }
}
// spectra-scenario: editing-strategies / Fail closed on invalid observations
#[test]
fn vetoes_are_atomic() {
    let p = profile(intent());
    let i = index(vec![span(0), outcome(1)]);
    let s = story();
    let check = |i: &VideoEvidenceIndex, privacy, steps: &[Step<'_>], why| {
        assert_eq!(compare(&p, i, privacy, brief(), steps), Err(why))
    };
    check(&i, false, &[], Block::Evidence(Abstain::Privacy));
    check(&i, true, &[], Block::Empty);
    check(&i, true, &[s[1], s[0]], Block::Order);
    check(&i, true, &[s[0], s[0]], Block::Order);
    let mut stale = s;
    stale[1].probe.version = 6;
    check(&i, true, &stale, Block::Evidence(Abstain::Binding));
    let mut bad = outcome(1);
    bad.signals.sensitive = true;
    check(
        &index(vec![span(0), bad]),
        true,
        &stale,
        Block::Evidence(Abstain::Privacy),
    );
    let mut bad = outcome(1);
    bad.signals.channel_speech[0] = None;
    check(
        &index(vec![span(0), bad]),
        true,
        &s,
        Block::Evidence(Abstain::Incomplete),
    );
    for (bad, why) in [
        (
            EvidenceSpan {
                timeline: None,
                ..outcome(1)
            },
            Abstain::Position,
        ),
        (
            EvidenceSpan {
                visibility: Visibility::Occluded,
                ..outcome(1)
            },
            Abstain::Picture,
        ),
    ] {
        check(&index(vec![span(0), bad]), true, &s, Block::Evidence(why));
    }
}
