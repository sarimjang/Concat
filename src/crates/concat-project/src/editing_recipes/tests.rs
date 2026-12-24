use super::*;
use crate::editing_profile::{Input, Metric, Platform, Surface, profile};
use crate::editing_rules::{CURRENT, Protection, replay};
use crate::mask_rect::MaskRect;
use crate::video_evidence::{EvidenceSpan, SignalFlags, TickRange, Visibility};

fn intent() -> Input<'static> {
    Input {
        platform: Platform::Threads,
        surface: Surface::SingleVideo,
        audience: Some("beginners"),
        goal: "Show the process",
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

fn wait() -> Request<'static> {
    Request {
        catalog: 2,
        version: 7,
        rule: Rule::Speed,
        recipe: Recipe::RetainWait(1),
        privacy_resolved: true,
        speed: 3,
        demonstration: false,
        target: None,
    }
}

fn observed(media: &str, occurrence: &str, start: f64, end: f64) -> EvidenceSpan {
    EvidenceSpan {
        version: 7,
        occurrence: occurrence.into(),
        range: TickRange { start: 0, end: 2 },
        source: Some(SourceSpan {
            media: media.into(),
            start,
            end,
        }),
        timeline: Some(TimeSpan { start, end }),
        visibility: Visibility::Visible,
        retimed: false,
        transcript_refs: vec![],
        ui_refs: vec![],
        signals: SignalFlags {
            channel_speech: vec![Some(false); 2],
            running: true,
            weak_transient: false,
            action: false,
            reading: false,
            update: false,
            consent: false,
            first_result: false,
            deliberate_pause: false,
            sensitive: false,
        },
    }
}
fn index(spans: impl IntoIterator<Item = EvidenceSpan>) -> VideoEvidenceIndex {
    let mut index = VideoEvidenceIndex::new(7, 2);
    for span in spans {
        index.push(span).unwrap();
    }
    index
}
fn a() -> EvidenceSpan {
    observed("A", "a", 2., 8.)
}
fn plan(
    input: Input<'_>,
    evidence: &VideoEvidenceIndex,
    request: Request<'_>,
    caps: Capabilities,
) -> Result<Plan, Refusal> {
    expand(&profile(input), evidence, request, caps)
}

// spectra-scenario: editing-recipes / Repeat a wait on different sources
// spectra-scenario: editing-recipes / Repeat a wait on different sources / Two sources one recipe
#[test]
fn two_sources_one_recipe() {
    for (media, occurrence, start, end) in [("A", "a", 2., 8.), ("B", "b", 10., 14.)] {
        let evidence = index([observed(media, occurrence, start, end)]);
        let original = evidence.clone();
        let run = || plan(intent(), &evidence, wait(), Capabilities::native());
        let result = run().unwrap();
        assert_eq!(result, run().unwrap());
        assert_eq!(evidence, original);
        assert_eq!(
            (result.catalog, result.recipe, result.anchor.version),
            (2, Recipe::RetainWait(1), 7)
        );
        assert_eq!(result.anchor.occurrence, occurrence);
        assert_eq!(
            result.anchor.source,
            SourceSpan {
                media: media.into(),
                start,
                end
            }
        );
        assert_eq!(result.anchor.timeline, TimeSpan { start, end });
        assert_eq!(result.rule.rule, Rule::Speed);
        assert!(!result.rule.source.is_empty() && !result.rule.veto.is_empty());
        assert_eq!(result.requires, [Capability::Split, Capability::Speed]);
        assert_eq!(
            result.steps,
            [Step::Preserve, Step::Isolate, Step::Speed(3)]
        );
        assert_eq!(result.alternative, Alternative::OriginalSpeed);
        assert_eq!(
            result.review,
            [Review::Continuity, Review::Speech, Review::SpeedLabel]
        );
        assert!(!result.description_only);
    }
}

// spectra-scenario: editing-recipes / Same recipe with a restricted set
#[test]
fn restrict_but_never_invent_or_clamp() {
    let evidence = index([a()]);
    let native = Capabilities::native();
    for (op, command) in [
        (
            Capability::Split,
            Command::SplitClips {
                clip_ids: vec!["a".into()],
                time: 2.,
            },
        ),
        (
            Capability::Speed,
            Command::SetClipSpeed {
                clip_id: "a".into(),
                speed: 3.,
                ripple: true,
            },
        ),
    ] {
        assert!(native.supports(&command));
        let restricted = native.without(op);
        assert!(!restricted.supports(&command));
        assert_eq!(
            plan(intent(), &evidence, wait(), restricted),
            Err(Refusal::Missing(op))
        );
    }
    assert!(!native.supports(&Command::Batch { commands: vec![] }));
    for speed in [0, 1, 17, 255] {
        assert_eq!(
            plan(intent(), &evidence, Request { speed, ..wait() }, native),
            Err(Refusal::Speed)
        );
    }
    for speed in [2, 5, 16] {
        assert_eq!(
            plan(intent(), &evidence, Request { speed, ..wait() }, native)
                .unwrap()
                .steps
                .last(),
            Some(&Step::Speed(speed))
        );
    }
}

// spectra-scenario: editing-recipes / Reject unsafe evidence and protected content
#[test]
fn protections_precede_capabilities() {
    use Protection::*;
    let check = |span, req, why| {
        assert_eq!(
            plan(
                intent(),
                &index([span]),
                req,
                Capabilities::native().without(Capability::Speed)
            ),
            Err(Refusal::Advice(Reason::Protected(why)))
        )
    };
    let mut span = a();
    span.signals.action = true;
    span.signals.sensitive = true;
    check(
        span,
        Request {
            catalog: 1,
            ..wait()
        },
        Stop,
    );
    check(
        a(),
        Request {
            privacy_resolved: false,
            ..wait()
        },
        Stop,
    );
    let mut span = a();
    span.range.end = 1;
    check(span, wait(), Incomplete);
    let mut span = a();
    span.signals.channel_speech[1] = None;
    check(span, wait(), Incomplete);
    for why in [Consent, Action, Update, Speech, Reading, UnknownPause] {
        let mut span = a();
        let f = &mut span.signals;
        match why {
            Consent => f.consent = true,
            Action => f.action = true,
            Update => f.first_result = true,
            Speech => f.channel_speech[1] = Some(true),
            Reading => f.reading = true,
            UnknownPause => f.deliberate_pause = true,
            _ => unreachable!(),
        }
        check(span, wait(), why);
    }
    let mut span = a();
    span.signals.update = true;
    check(span, wait(), Update);
    let mut span = a();
    span.signals.running = false;
    check(span, wait(), UnknownPause);
    let mut span = a();
    span.signals.weak_transient = true;
    assert!(plan(intent(), &index([span]), wait(), Capabilities::native()).is_ok());
    for input in [
        Input {
            lock_timing: true,
            ..intent()
        },
        Input {
            required: &["read"],
            ..intent()
        },
        Input {
            prohibited: &["retime"],
            ..intent()
        },
    ] {
        assert_eq!(
            plan(input, &index([a()]), wait(), Capabilities::native()),
            Err(Refusal::Advice(Reason::Protected(Locked)))
        );
    }
    assert_eq!(
        plan(
            Input {
                pace_up: false,
                ..intent()
            },
            &index([a()]),
            wait(),
            Capabilities::native()
        ),
        Err(Refusal::Advice(Reason::NoRequest))
    );
}

fn pair() -> [EvidenceSpan; 2] {
    let mut first = observed("A", "a", 2., 4.);
    first.range.end = 1;
    let mut next = observed("A", "a", 4., 8.);
    next.range.start = 1;
    [first, next]
}
// spectra-scenario: editing-recipes / Do not join unrelated observations
#[test]
fn require_one_visible_contiguous_binding() {
    let run = |spans| plan(intent(), &index(spans), wait(), Capabilities::native());
    let good = run(pair()).unwrap();
    assert_eq!(good.anchor.timeline, TimeSpan { start: 2., end: 8. });
    assert_eq!(good.anchor.source, a().source.unwrap());
    for case in 0..13 {
        let [first, mut second] = pair();
        match case {
            0 => second.occurrence = "other".into(),
            1 => second.source.as_mut().unwrap().media = "Z".into(),
            2 => second.source = None,
            3 => second.timeline = None,
            4 => second.retimed = true,
            5 => second.visibility = Visibility::Unknown,
            6 => second.timeline.as_mut().unwrap().start = 4.001,
            7 => second.source.as_mut().unwrap().start = 3.999,
            8 => second.timeline.as_mut().unwrap().end = 4.,
            9 => second.source.as_mut().unwrap().end = 4.,
            10 => second.visibility = Visibility::Cropped,
            11 => second.visibility = Visibility::Occluded,
            _ => second.source.as_mut().unwrap().media = " ".into(),
        }
        assert_eq!(run([first, second]), Err(Refusal::Binding), "case {case}");
    }
    let e = index([a()]);
    let scoped = |id| {
        plan(
            Input {
                scope: Scope::Segment(id),
                ..intent()
            },
            &e,
            wait(),
            Capabilities::native(),
        )
    };
    assert_eq!(scoped("a").unwrap(), good);
    assert_eq!(scoped("b"), Err(Refusal::Binding));
    assert_eq!(
        plan(
            intent(),
            &e,
            Request {
                version: 8,
                ..wait()
            },
            Capabilities::native()
        ),
        Err(Refusal::Binding)
    );
}

// spectra-scenario: editing-recipes / Old advice cannot authorize a plan
#[test]
fn current_advice_only() {
    let run = |req| plan(intent(), &index([a()]), req, Capabilities::native());
    for (catalog, error) in [(1, VersionError::Stale), (99, VersionError::Unknown)] {
        assert_eq!(
            run(Request { catalog, ..wait() }),
            Err(Refusal::Catalog(error))
        );
    }
    assert_eq!(
        run(Request {
            rule: Rule::Camera,
            ..wait()
        }),
        Err(Refusal::Advice(Reason::Withdrawn))
    );
    for recipe in [
        Recipe::RetainWait(0),
        Recipe::RetainWait(2),
        Recipe::HighlightOperation(1),
    ] {
        assert_eq!(run(Request { recipe, ..wait() }), Err(Refusal::Recipe));
    }
    for rule in [Rule::BeatAlignment, Rule::SilentDeletion] {
        assert_eq!(
            run(Request { rule, ..wait() }),
            Err(Refusal::Advice(Reason::Unsupported))
        );
    }
    let historical = replay(
        CURRENT,
        &Facts {
            privacy_resolved: true,
            complete: true,
            context: Context::ContinuousWait,
            faster: true,
            ..Facts::default()
        },
        &[Rule::Speed],
    )
    .unwrap();
    assert_eq!(historical.outcomes[0].reason, Reason::Eligible);
    assert!(historical.outcomes[0].recipe.is_none());
}

fn target() -> Target<'static> {
    Target {
        id: "ref-7",
        frame: (1920, 1080),
        version: 7,
        occurrence: "a",
    }
}
fn focus() -> Request<'static> {
    Request {
        rule: Rule::Attention,
        recipe: Recipe::HighlightOperation(1),
        demonstration: true,
        target: Some(target()),
        ..wait()
    }
}
fn demo() -> [EvidenceSpan; 2] {
    let mut spans = pair();
    for span in &mut spans {
        span.signals.running = false;
        span.ui_refs.push((
            "ref-7".into(),
            MaskRect {
                x0: 30.,
                y0: 40.,
                x1: 60.,
                y1: 50.,
            },
        ));
    }
    spans
}
// spectra-scenario: editing-recipes / Describe focus without enabling a renderer
#[test]
fn focus_is_only_a_capability_description() {
    let native = Capabilities::native();
    let evidence = index(demo());
    let run = |caps| {
        plan(
            Input {
                reduce_motion: true,
                ..intent()
            },
            &evidence,
            focus(),
            caps,
        )
    };
    assert_eq!(native.focus_revision(), None);
    assert_eq!(
        plan(
            intent(),
            &evidence,
            Request {
                demonstration: false,
                ..focus()
            },
            native.describe_focus(1)
        ),
        Err(Refusal::Advice(Reason::Protected(Protection::UnknownPause)))
    );
    assert_eq!(run(native), Err(Refusal::Missing(Capability::Focus(1))));
    for rev in [0, 2] {
        assert_eq!(
            run(native.describe_focus(rev)),
            Err(Refusal::ModuleRevision(rev))
        );
    }
    let simulated = native.describe_focus(1);
    assert_eq!(simulated.focus_revision(), Some(1));
    assert_eq!(
        simulated.without(Capability::Focus(1)).focus_revision(),
        None
    );
    let result = run(simulated).unwrap();
    assert_eq!(result, run(simulated).unwrap());
    assert!(result.description_only);
    assert_eq!(result.requires, [Capability::Focus(1)]);
    assert_eq!(
        result.steps,
        [
            Step::Preserve,
            Step::StaticFocus("ref-7".into()),
            Step::Read,
            Step::Return
        ]
    );
    assert_eq!(result.cost, 7);
    assert_eq!(result.alternative, Alternative::StablePicture);
    assert_eq!(
        result.review,
        [Review::Continuity, Review::Options, Review::Visibility]
    );
    assert_eq!(result.rule.rule, Rule::Attention);
    assert_eq!(native.focus_revision(), None);
    let mut private = demo();
    private[1].signals.sensitive = true;
    assert_eq!(
        plan(intent(), &index(private), focus(), native),
        Err(Refusal::Advice(Reason::Protected(Protection::Stop)))
    );
}

// spectra-scenario: editing-recipes / Describe focus without enabling a renderer
#[test]
fn focus_requires_the_same_verified_target_everywhere() {
    let caps = Capabilities::native().describe_focus(1);
    let run = |spans, verified| {
        plan(
            intent(),
            &index(spans),
            Request {
                target: verified,
                ..focus()
            },
            caps,
        )
    };
    for bad in [
        None,
        Some(Target {
            id: " ",
            ..target()
        }),
        Some(Target {
            id: "other",
            ..target()
        }),
        Some(Target {
            version: 8,
            ..target()
        }),
        Some(Target {
            occurrence: "b",
            ..target()
        }),
        Some(Target {
            frame: (0, 0),
            ..target()
        }),
    ] {
        assert_eq!(
            run(demo(), bad),
            Err(Refusal::Advice(Reason::TargetMissing))
        );
    }
    for case in 0..9 {
        let mut spans = demo();
        let last = &mut spans[1];
        match case {
            0 => last.ui_refs.clear(),
            1 => last.ui_refs.push(last.ui_refs[0].clone()),
            2 => last.visibility = Visibility::Occluded,
            3 => last.ui_refs[0].1.x1 = f64::NAN,
            4 => last.ui_refs[0].1.y0 = 50.,
            5 => last.ui_refs[0].1.x1 = 1921.,
            6 => last.ui_refs[0].1.y0 = -1.,
            7 => last.ui_refs[0].1.y1 = f64::INFINITY,
            _ => last.ui_refs[0].1.x0 = 61.,
        }
        assert_eq!(
            run(spans, Some(target())),
            Err(Refusal::Advice(Reason::TargetMissing)),
            "case {case}"
        );
    }
    let mut spans = demo();
    spans[1].signals.deliberate_pause = true;
    assert_eq!(
        run(spans, Some(target())),
        Err(Refusal::Advice(Reason::Protected(Protection::UnknownPause)))
    );
}

// spectra-scenario: editing-recipes / Refuse invalid declarations atomically
#[test]
fn inclusive_limits_and_cycles() {
    use Part::{Emit, Include};
    static CYCLE: [Part<'static>; 2] = [Emit(Step::Preserve), Include(&CYCLE)];
    assert_eq!(unfold(&CYCLE), Err(Refusal::Cycle));
    let one = [Emit(Step::Read)];
    let two = [Include(&one)];
    let three = [Include(&two)];
    let four = [Include(&three)];
    assert_eq!(unfold(&four), Ok((vec![Step::Read], 1)));
    assert_eq!(unfold(&[Include(&four)]), Err(Refusal::Depth));
    let steps: Vec<_> = (0..9).map(|_| Include(&one)).collect();
    assert_eq!(unfold(&steps[..8]), Ok((vec![Step::Read; 8], 8)));
    assert_eq!(unfold(&steps), Err(Refusal::Steps));
    let heavy: Vec<_> = (0..5)
        .map(|_| Emit(Step::StaticFocus("ref".into())))
        .collect();
    assert_eq!(
        unfold(&heavy[..4]),
        Ok((vec![Step::StaticFocus("ref".into()); 4], 16))
    );
    assert_eq!(unfold(&heavy), Err(Refusal::Cost));
}
