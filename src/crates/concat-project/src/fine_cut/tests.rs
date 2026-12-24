use super::*;
use crate::editing_profile::{Input, Metric, Platform, Scope, Surface, profile};
use crate::editing_recipes::{Capability, Step};
use crate::editing_rules::{Protection, Reason};
use crate::video_evidence::{
    EvidenceSpan, SignalFlags, SourceSpan, TickRange, TimeSpan, Visibility,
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
        playback_size: None,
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
fn observation(start: f64, end: f64) -> EvidenceSpan {
    let engine = engine_clip(&clip());
    let source = |at| {
        let t = Rational::approximate(at).unwrap();
        if t == engine.start + engine.duration {
            (engine.source_start + engine.source_duration()).as_f64()
        } else {
            engine.source_time_at(t).unwrap().as_f64()
        }
    };
    EvidenceSpan {
        version: 7,
        occurrence: "c".into(),
        source: Some(SourceSpan {
            media: "m".into(),
            start: source(start),
            end: source(end),
        }),
        timeline: Some(TimeSpan { start, end }),
        range: TickRange { start: 0, end: 2 },
        retimed: false,
        visibility: Visibility::Visible,
        transcript_refs: vec![],
        ui_refs: vec![],
        signals: SignalFlags {
            channel_speech: vec![Some(false); 2],
            running: true,
            action: false,
            weak_transient: false,
            update: false,
            deliberate_pause: false,
            reading: false,
            consent: false,
            first_result: false,
            sensitive: false,
        },
    }
}
fn window(span: EvidenceSpan) -> Window<'static> {
    let mut evidence = VideoEvidenceIndex::new(7, 2);
    evidence.push(span).unwrap();
    Window {
        evidence,
        edges: [Edge::Clear; 2],
        line: None,
        compare_next: None,
    }
}
fn run(windows: &[Window<'_>]) -> Result<Vec<Candidate>, Block> {
    plan(
        &profile(intent()),
        &clip(),
        7,
        true,
        Capabilities::native(),
        windows,
    )
}
// spectra-scenario: fine-cut-candidates / Duration controls the comparison
// spectra-scenario: fine-cut-candidates / Duration controls the comparison / Equal input clocks are not required
#[test]
fn compare_actual_recipe_on_different_clocks() {
    let windows = [window(observation(12., 18.))];
    let original = windows[0].evidence.clone();
    let video = clip();
    let result = plan(
        &profile(intent()),
        &video,
        7,
        true,
        Capabilities::native(),
        &windows,
    )
    .unwrap();
    assert_eq!(result, run(&windows).unwrap());
    assert_eq!(windows[0].evidence, original);
    assert_eq!(video, clip());
    let candidate = &result[0];
    assert_eq!(
        candidate.anchor.source,
        SourceSpan {
            media: "m".into(),
            start: 32.,
            end: 38.
        }
    );
    assert_eq!(
        candidate.anchor.timeline,
        TimeSpan {
            start: 12.,
            end: 18.
        }
    );
    assert_eq!(candidate.anchor.occurrence, "c");
    assert_eq!(candidate.anchor.version, 7);
    assert_eq!(
        (candidate.speed, candidate.saved),
        (3, Rational::from_int(4))
    );
    let p = candidate.recipe.as_ref().unwrap();
    assert_eq!(p.anchor, candidate.anchor);
    assert_eq!(p.recipe, Recipe::RetainWait(1));
    assert_eq!(p.steps.last(), Some(&Step::Speed(3)));
    assert_eq!(
        candidate.rates,
        [
            (2, Rational::from_int(3), None),
            (3, Rational::from_int(4), None),
            (5, Rational::new(24, 5), Some(Veto::TooBrief))
        ]
        .map(|(speed, saved, veto)| Rate { speed, saved, veto })
    );
    assert_eq!(candidate.other, OtherCuts::Preserve);
}
// spectra-scenario: fine-cut-candidates / Duration controls the comparison
#[test]
fn keep_two_seconds_and_compare_at_exact_thresholds() {
    for (end, speed) in [
        (15.999999, 1),
        (16., 2),
        (17.999999, 2),
        (18., 3),
        (21.999999, 3),
        (22., 5),
    ] {
        let c = run(&[window(observation(12., end))]).unwrap().remove(0);
        assert_eq!(c.speed, speed, "{end}");
        assert_eq!(c.recipe.is_none(), speed == 1);
        if speed == 1 {
            assert_eq!(c.saved, Rational::ZERO);
            assert!(c.rates.iter().all(|r| r.veto == Some(Veto::TooBrief)));
        }
    }
}
// spectra-scenario: fine-cut-candidates / Equal silence is not equal advice
#[test]
fn same_duration_different_protections() {
    use Protection::*;
    for why in [Action, Reading, Speech, Update, Consent, UnknownPause] {
        let mut span = observation(12., 18.);
        let s = &mut span.signals;
        match why {
            Action => s.action = true,
            Reading => s.reading = true,
            Speech => s.channel_speech[1] = Some(true),
            Update => s.first_result = true,
            Consent => s.consent = true,
            UnknownPause => s.deliberate_pause = true,
            _ => unreachable!(),
        }
        let candidate = run(&[window(span)]).unwrap().remove(0);
        kept(
            &candidate,
            Veto::Recipe(Refusal::Advice(Reason::Protected(why))),
        );
    }
    let mut span = observation(12., 18.);
    span.signals.weak_transient = true;
    assert_eq!(run(&[window(span.clone())]).unwrap()[0].speed, 3);
    span.signals.update = true;
    kept(
        &run(&[window(span)]).unwrap()[0],
        Veto::Recipe(Refusal::Advice(Reason::Protected(Update))),
    );
    let native = Capabilities::native();
    for (input, caps, reason) in [
        (
            Input {
                pace_up: false,
                ..intent()
            },
            native,
            Refusal::Advice(Reason::NoRequest),
        ),
        (
            Input {
                lock_timing: true,
                ..intent()
            },
            native,
            Refusal::Advice(Reason::Protected(Locked)),
        ),
        (
            intent(),
            native.without(Capability::Speed),
            Refusal::Missing(Capability::Speed),
        ),
        (
            intent(),
            native.without(Capability::Split),
            Refusal::Missing(Capability::Split),
        ),
    ] {
        let c = plan(
            &profile(input),
            &clip(),
            7,
            true,
            caps,
            &[window(observation(12., 18.))],
        )
        .unwrap();
        kept(&c[0], Veto::Recipe(reason));
    }
}
// spectra-scenario: fine-cut-candidates / Inspect both sides of a cut
#[test]
fn guard_edges_and_native_split_limits() {
    for edge in [Edge::Word, Edge::Breath, Edge::Unknown] {
        for (side, veto) in [(0, Veto::Entry(edge)), (1, Veto::Exit(edge))] {
            let mut w = window(observation(12., 18.));
            w.edges[side] = edge;
            kept(&run(&[w]).unwrap()[0], veto);
        }
    }
    for (start, end) in [(10.01, 18.), (12., 29.99), (12., 12.01)] {
        kept(
            &run(&[window(observation(start, end))]).unwrap()[0],
            Veto::Sliver,
        );
    }
    let pair = run(&[
        window(observation(10., 16.)),
        window(observation(16.01, 30.)),
    ])
    .unwrap();
    for c in &pair {
        kept(c, Veto::Sliver);
    }
}
fn split_window(mut left: EvidenceSpan, mut right: EvidenceSpan) -> Window<'static> {
    left.range.end = 1;
    right.range.start = 1;
    let mut w = window(left);
    w.evidence.push(right).unwrap();
    w
}
// spectra-scenario: fine-cut-candidates / Fail closed on untrusted observations
#[test]
fn privacy_before_any_batch_failure_and_missing_data() {
    assert!(run(&[]).unwrap().is_empty());
    let missing = || {
        window(EvidenceSpan {
            range: TickRange { start: 1, end: 2 },
            ..observation(12., 18.)
        })
    };
    let mut sensitive = observation(16., 18.);
    sensitive.signals.sensitive = true;
    assert_eq!(
        run(&[missing(), split_window(observation(12., 16.), sensitive)]),
        Err(Block::Stop)
    );
    assert_eq!(
        plan(
            &profile(intent()),
            &clip(),
            7,
            false,
            Capabilities::native(),
            &[missing()]
        ),
        Err(Block::Stop)
    );
    assert_eq!(
        run(&[window(observation(18., 24.)), missing()]),
        Err(Block::Incomplete)
    );
    let mut span = observation(12., 18.);
    span.signals.channel_speech[1] = None;
    assert_eq!(run(&[window(span)]), Err(Block::Incomplete));
}
// spectra-scenario: fine-cut-candidates / Fail closed on untrusted observations
#[test]
fn every_span_must_match_the_original_engine_map() {
    let obs = || observation(12., 18.);
    let clips = [
        Clip {
            speed: 2.,
            ..clip()
        },
        Clip {
            speed_curve: Some(vec![]),
            ..clip()
        },
        Clip {
            kind: crate::model::ClipKind::Audio,
            ..clip()
        },
        Clip {
            start: f64::NAN,
            ..clip()
        },
        Clip {
            source_start: -1.,
            ..clip()
        },
        Clip {
            duration: 1e300,
            ..clip()
        },
    ];
    for video in clips {
        assert_eq!(
            plan(
                &profile(intent()),
                &video,
                7,
                true,
                Capabilities::native(),
                &[window(obs())]
            ),
            Err(Block::Clip)
        );
    }
    assert_eq!(
        plan(
            &profile(intent()),
            &clip(),
            8,
            true,
            Capabilities::native(),
            &[window(obs())]
        ),
        Err(Block::Binding)
    );
    assert_eq!(
        plan(
            &profile(Input {
                scope: Scope::Segment("other"),
                ..intent()
            }),
            &clip(),
            7,
            true,
            Capabilities::native(),
            &[window(obs())]
        ),
        Err(Block::Binding)
    );
    for span in [
        EvidenceSpan {
            source: None,
            ..obs()
        },
        EvidenceSpan {
            timeline: None,
            ..obs()
        },
        EvidenceSpan {
            visibility: Visibility::Occluded,
            ..obs()
        },
        EvidenceSpan {
            retimed: true,
            ..obs()
        },
        EvidenceSpan {
            occurrence: "other".into(),
            ..obs()
        },
        EvidenceSpan {
            source: Some(SourceSpan {
                media: "other".into(),
                start: 32.,
                end: 38.,
            }),
            ..obs()
        },
        EvidenceSpan {
            timeline: Some(TimeSpan {
                start: 12.,
                end: 31.,
            }),
            ..obs()
        },
    ] {
        assert_eq!(
            run(&[window(observation(18., 24.)), window(span)]),
            Err(Block::Binding)
        );
    }
    let mut early = observation(12., 15.);
    let mut late = observation(15., 18.);
    early.source.as_mut().unwrap().end = 36.;
    late.source.as_mut().unwrap().start = 36.;
    assert_eq!(run(&[split_window(early, late)]), Err(Block::Binding));
    assert_eq!(
        run(&[split_window(
            observation(12., 15.),
            observation(15.000001, 18.)
        )]),
        Err(Block::Binding)
    );
    let c = run(&[split_window(observation(12., 15.), observation(15., 18.))])
        .unwrap()
        .remove(0);
    assert_eq!(c.speed, 3);
    assert_eq!(c.anchor, c.recipe.unwrap().anchor);
}
// spectra-scenario: fine-cut-candidates / Protect every overlap without merging occurrences
#[test]
fn sweep_nested_duplicates_protected_and_touching() {
    let mut action = observation(17., 19.);
    action.signals.action = true;
    let windows = [
        observation(22., 30.),
        observation(11., 12.),
        observation(10., 18.),
        action,
        observation(18.5, 22.),
        observation(11., 12.),
    ]
    .map(window);
    let candidates = run(&windows).unwrap();
    assert_eq!(candidates.len(), 6);
    assert_eq!(candidates[0].speed, 3);
    assert_eq!(candidates[0].anchor.source.end, 50.);
    for i in [1, 2, 4, 5] {
        kept(&candidates[i], Veto::Overlap);
    }
    kept(
        &candidates[3],
        Veto::Recipe(Refusal::Advice(Reason::Protected(Protection::Action))),
    );
    let pair = run(&[window(observation(20., 30.)), window(observation(10., 20.))]).unwrap();
    assert_eq!((pair[0].speed, pair[1].speed), (5, 5));
    assert_eq!(pair[0].anchor.timeline.start, 20.);
    assert_eq!(pair[1].anchor.timeline.start, 10.);
}
fn voice(id: &str, start: f64, end: f64) -> EvidenceSpan {
    let mut s = observation(start, end);
    s.signals.running = false;
    s.signals.channel_speech[0] = Some(true);
    s.transcript_refs.push(id.into());
    s
}
fn takes() -> [Window<'static>; 2] {
    let mut a = window(voice("first", 10., 15.));
    let mut b = window(voice("second", 15., 22.));
    a.compare_next = Some(Audio::Mixed);
    a.line = Some(Line {
        id: "first",
        words: " 請允許連線 ",
    });
    b.line = Some(Line {
        id: "second",
        words: "請允許連線",
    });
    [a, b]
}
// spectra-scenario: fine-cut-candidates / A verbatim repeat permits review only
#[test]
fn identical_verified_lines_never_issue_a_cut() {
    for (audio, limit) in [
        (Audio::Mixed, AudioLimit::NoIndependentTrack),
        (Audio::Separate, AudioLimit::Unverified),
    ] {
        let mut pair = takes();
        pair[0].compare_next = Some(audio);
        let c = run(&pair).unwrap();
        assert_eq!(c.len(), 2);
        for take in &c {
            kept(
                take,
                Veto::Recipe(Refusal::Advice(Reason::Protected(Protection::Speech))),
            );
        }
        assert_eq!(
            c[0].other,
            OtherCuts::ReviewOnly {
                lines: ["first".into(), "second".into()],
                options: [ReviewCut::Shorten, ReviewCut::RemoveFirst, ReviewCut::Jump],
                j_l_fade: limit
            }
        );
        assert_eq!(c[1].other, OtherCuts::Preserve);
    }
}
// spectra-scenario: fine-cut-candidates / A changed word or unique action defeats removal
#[test]
fn reject_ambiguous_or_changed_repeats() {
    use RetakeVeto::*;
    let check = |pair: &[Window<'_>], reason| {
        let c = run(pair).unwrap();
        assert_eq!(c[0].other, OtherCuts::Refused(reason));
        assert!(c.iter().all(|t| t.speed == 1 && t.recipe.is_none()));
    };
    check(&takes()[..1], NotAdjacent);
    let mut p = takes();
    p[1].evidence = window(voice("second", 16., 22.)).evidence;
    check(&p, NotAdjacent);
    for words in ["請不允許連線", "   "] {
        let mut p = takes();
        p[1].line.as_mut().unwrap().words = words;
        check(&p, Wording);
    }
    let mut p = takes();
    p[1].line = None;
    check(&p, Transcript);
    let mut p = takes();
    p[0].line.as_mut().unwrap().id = "unrelated";
    check(&p, Transcript);
    let mut p = takes();
    p[1].line = p[0].line;
    p[1].evidence = window(voice("first", 15., 22.)).evidence;
    check(&p, Transcript);
    let mut p = takes();
    let mut a = voice("first", 10., 15.);
    a.transcript_refs.push("other".into());
    p[0].evidence = window(a).evidence;
    check(&p, Transcript);
    let mut p = takes();
    p[0].evidence = split_window(voice("first", 10., 12.), voice("unrelated", 12., 15.)).evidence;
    check(&p, Transcript);
    for i in 0..2 {
        for j in 0..2 {
            let mut p = takes();
            p[i].edges[j] = Edge::Word;
            check(&p, UnsafeEdge);
        }
    }
}
// spectra-scenario: fine-cut-candidates / A changed word or unique action defeats removal
#[test]
fn speech_does_not_hide_other_protections() {
    for i in 0..2 {
        for flag in 0..6 {
            let mut p = takes();
            let mut span = if i == 0 {
                voice("first", 10., 15.)
            } else {
                voice("second", 15., 22.)
            };
            let s = &mut span.signals;
            match flag {
                0 => s.action = true,
                1 => s.reading = true,
                2 => s.first_result = true,
                3 => s.update = true,
                4 => s.consent = true,
                _ => s.deliberate_pause = true,
            }
            p[i].evidence = window(span).evidence;
            let c = run(&p).unwrap();
            assert_eq!(c[0].other, OtherCuts::Refused(RetakeVeto::Protected));
            assert!(c.iter().all(|t| t.recipe.is_none() && t.speed == 1));
        }
    }
    let mut p = takes();
    p[1].evidence = window(observation(15., 22.)).evidence;
    let c = run(&p).unwrap();
    assert_eq!(c[0].other, OtherCuts::Refused(RetakeVeto::Protected));
    assert!(c.iter().all(|t| t.recipe.is_none() && t.speed == 1));
    let locked = profile(Input {
        required: &["all speech"],
        ..intent()
    });
    let c = plan(&locked, &clip(), 7, true, Capabilities::native(), &takes()).unwrap();
    assert_eq!(c[0].other, OtherCuts::Refused(RetakeVeto::Protected));
}
// spectra-scenario: fine-cut-candidates / Inspect both sides of a cut
#[test]
fn adjacent_wait_cannot_override_a_crossing_word() {
    let mut left = window(voice("s", 10., 16.));
    left.edges[1] = Edge::Word;
    let mut right = window(voice("t", 24., 30.));
    right.edges[0] = Edge::Breath;
    let waits = [
        window(observation(20., 24.)),
        left,
        window(observation(16., 20.)),
        right,
    ];
    let c = run(&waits).unwrap();
    kept(&c[0], Veto::Exit(Edge::Breath));
    kept(&c[2], Veto::Entry(Edge::Word));
}

// spectra-scenario: fine-cut-candidates / Equal silence is not equal advice
#[test]
fn weak_transient_without_running_is_not_a_wait() {
    let mut s = observation(12., 18.);
    s.signals.running = false;
    s.signals.weak_transient = true;
    kept(
        &run(&[window(s)]).unwrap()[0],
        Veto::Recipe(Refusal::Advice(Reason::Protected(Protection::UnknownPause))),
    );
}

// spectra-scenario: fine-cut-candidates / Fail closed on untrusted observations
#[test]
fn privacy_precedes_even_an_empty_batch() {
    assert_eq!(
        plan(
            &profile(intent()),
            &clip(),
            7,
            false,
            Capabilities::native(),
            &[]
        ),
        Err(Block::Stop)
    );
}

fn kept(c: &Candidate, reason: Veto) {
    assert_eq!((c.speed, c.saved), (1, Rational::ZERO));
    assert!(c.recipe.is_none());
    assert!(
        c.rates.iter().all(|r| r.veto == Some(reason)),
        "{:?}",
        c.rates
    );
}
