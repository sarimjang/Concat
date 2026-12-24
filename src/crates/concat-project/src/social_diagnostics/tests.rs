use super::*;
use crate::editing_profile::{Input, Metric, Platform, Scope, Surface, profile};
use crate::mask_rect::MaskRect;
use crate::video_evidence::{SignalFlags, SourceSpan, TickRange, TimeSpan, Visibility};
const SIZE: PlaybackSize = PlaybackSize {
    width: 640,
    height: 360,
};
fn intent() -> Input<'static> {
    Input {
        platform: Platform::Threads,
        surface: Surface::SingleVideo,
        audience: Some("newcomers"),
        goal: "teach",
        metric: Metric::Shares,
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
        shares: Some(700),
        shares_verified: true,
        guidance: None,
    }
}
fn probe() -> Probe<'static> {
    Probe {
        version: 7,
        occurrence: "take",
        tick: 3,
        target: "result",
        size: SIZE,
        observation: Observation::Reveal,
    }
}
fn reveal() -> EvidenceSpan {
    EvidenceSpan {
        version: 7,
        range: TickRange { start: 3, end: 4 },
        retimed: false,
        transcript_refs: vec![],
        ui_refs: vec![(
            "result".into(),
            MaskRect {
                x0: 1.,
                y0: 2.,
                x1: 300.,
                y1: 250.,
            },
        )],
        occurrence: "take".into(),
        source: Some(SourceSpan {
            media: "m".into(),
            start: 42.,
            end: 44.,
        }),
        timeline: Some(TimeSpan {
            start: 32.,
            end: 34.,
        }),
        visibility: Visibility::Visible,
        signals: SignalFlags {
            channel_speech: vec![Some(false)],
            weak_transient: false,
            update: false,
            deliberate_pause: false,
            running: false,
            action: false,
            reading: false,
            consent: false,
            first_result: true,
            sensitive: false,
        },
    }
}
fn intro() -> EvidenceSpan {
    let mut s = reveal();
    s.range = TickRange { start: 0, end: 3 };
    s.timeline = Some(TimeSpan {
        start: 0.,
        end: 32.,
    });
    s.source = Some(SourceSpan {
        media: "m".into(),
        start: 10.,
        end: 42.,
    });
    s.signals.first_result = false;
    s
}
fn index(s: EvidenceSpan) -> VideoEvidenceIndex {
    let mut i = VideoEvidenceIndex::new(7, 4);
    i.push(intro()).unwrap();
    i.push(s).unwrap();
    i
}
use crate::editing_rules::{Protection, Reason};
use Observation::{Context, Cue, Wait};
fn cue(
    height: u32,
    legible: Option<bool>,
    noticed: Option<bool>,
    emphasized: Option<u32>,
) -> Observation {
    Cue {
        height,
        minimum: 12,
        legible,
        noticed,
        emphasized,
    }
}
// spectra-scenario: social-diagnostics / Different evidence for the same complaint
#[test]
fn separate_reading_attention_and_context_at_same_tick() {
    let i = index(reveal());
    let p = profile(intent());
    let y = Some(true);
    let n = Some(false);
    for (observation, finding, option) in [
        (
            cue(8, y, n, Some(1)),
            Finding::Readability,
            Alternative::Enlarge,
        ),
        (
            cue(16, n, n, Some(2)),
            Finding::Readability,
            Alternative::Enlarge,
        ),
        (
            cue(12, y, n, Some(1)),
            Finding::MissedCue,
            Alternative::StaticCue,
        ),
        (
            cue(12, y, n, Some(2)),
            Finding::Competition,
            Alternative::Separate,
        ),
        (
            Context {
                newcomer: true,
                introduced: n,
            },
            Finding::MissingContext,
            Alternative::Explain,
        ),
    ] {
        let q = Probe {
            observation,
            ..probe()
        };
        let d = diagnose(&p, &i, true, q).unwrap();
        assert_eq!((d.finding, d.alternative, d.probe), (finding, option, q));
        assert_ne!(d.reason, d.counterexample);
        assert!(
            [d.reason, d.counterexample, d.uncertainty]
                .iter()
                .all(|s| !s.is_empty())
        );
        let no_shares = profile(Input {
            shares: None,
            shares_verified: false,
            ..intent()
        });
        assert_eq!(diagnose(&no_shares, &i, true, q).unwrap(), d);
    }
    for observation in [
        cue(0, y, n, Some(1)),
        cue(12, None, n, Some(1)),
        cue(12, y, None, Some(1)),
        cue(12, y, n, None),
        cue(12, y, y, Some(1)),
        cue(12, y, n, Some(0)),
        Context {
            newcomer: false,
            introduced: n,
        },
        Context {
            newcomer: true,
            introduced: y,
        },
        Context {
            newcomer: true,
            introduced: None,
        },
    ] {
        assert_eq!(
            diagnose(
                &p,
                &i,
                true,
                Probe {
                    observation,
                    ..probe()
                }
            ),
            Err(Abstain::Unsupported)
        );
    }
}
fn wait() -> EvidenceSpan {
    let mut s = reveal();
    s.signals.first_result = false;
    s.signals.running = true;
    s
}
fn pace() -> Probe<'static> {
    Probe {
        observation: Wait {
            minimum_seconds: 2.,
            necessary: Some(false),
        },
        ..probe()
    }
}
// spectra-scenario: social-diagnostics / A pause is not permission
#[test]
fn only_explicit_optional_waits_get_a_pace_comparison() {
    let p = profile(intent());
    let i = index(wait());
    let d = diagnose(&p, &i, true, pace()).unwrap();
    assert_eq!(d.catalog, Some(crate::editing_rules::CURRENT));
    assert_eq!(
        (d.finding, d.alternative),
        (Finding::ExcessWait, Alternative::ComparePace)
    );
    for (seconds, necessary) in [
        (2., Some(true)),
        (2., None),
        (3., Some(false)),
        (0., Some(false)),
        (f64::NAN, Some(false)),
    ] {
        assert_eq!(
            diagnose(
                &p,
                &i,
                true,
                Probe {
                    observation: Wait {
                        minimum_seconds: seconds,
                        necessary
                    },
                    ..probe()
                }
            ),
            Err(Abstain::Unsupported)
        );
    }
    let mut quiet = wait();
    quiet.signals.running = false;
    assert!(diagnose(&p, &index(quiet), true, pace()).is_err());
    for (input, why) in [
        (
            Input {
                pace_up: false,
                ..intent()
            },
            Reason::NoRequest,
        ),
        (
            Input {
                lock_timing: true,
                ..intent()
            },
            Reason::Protected(Protection::Locked),
        ),
        (
            Input {
                required: &["wait"],
                ..intent()
            },
            Reason::Protected(Protection::Locked),
        ),
        (
            Input {
                prohibited: &["change"],
                ..intent()
            },
            Reason::Protected(Protection::Locked),
        ),
    ] {
        assert_eq!(
            diagnose(&profile(input), &i, true, pace()),
            Err(Abstain::Rule(why))
        );
    }
}
// spectra-scenario: social-diagnostics / A pause is not permission
#[test]
fn reading_buildup_and_operations_override_long_pauses() {
    let p = profile(intent());
    for guard in [
        Protection::Reading,
        Protection::Speech,
        Protection::Consent,
        Protection::Action,
        Protection::Update,
        Protection::UnknownPause,
    ] {
        let mut s = wait();
        match guard {
            Protection::Reading => s.signals.reading = true,
            Protection::Speech => s.signals.channel_speech[0] = Some(true),
            Protection::Consent => s.signals.consent = true,
            Protection::Action => s.signals.action = true,
            Protection::Update => s.signals.update = true,
            Protection::UnknownPause => s.signals.deliberate_pause = true,
            _ => unreachable!(),
        };
        assert_eq!(
            diagnose(&p, &index(s), true, pace()),
            Err(Abstain::Rule(Reason::Protected(guard)))
        );
    }
    let mut first = wait();
    first.signals.first_result = true;
    assert_eq!(
        diagnose(&p, &index(first), true, pace()),
        Err(Abstain::Rule(Reason::Protected(Protection::Update)))
    );
}
// spectra-scenario: social-diagnostics / Abstain without a trustworthy anchor
#[test]
fn ticks_alone_do_not_prove_a_continuous_reveal_history() {
    for timeline in [
        None,
        Some(TimeSpan {
            start: 0.,
            end: 31.,
        }),
        Some(TimeSpan {
            start: 0.,
            end: 33.,
        }),
        Some(TimeSpan {
            start: 32.,
            end: 32.,
        }),
    ] {
        let mut i = VideoEvidenceIndex::new(7, 4);
        i.push(EvidenceSpan {
            timeline,
            ..intro()
        })
        .unwrap();
        i.push(reveal()).unwrap();
        assert!(i.is_complete());
        assert_eq!(
            diagnose(&profile(intent()), &i, true, probe()),
            Err(Abstain::Position)
        );
    }
}
// spectra-scenario: social-diagnostics / Different evidence for the same complaint
#[test]
fn measurement_must_fit_the_observed_target() {
    let i = index(reveal());
    let mut q = probe();
    q.observation = cue(249, Some(true), Some(false), Some(1));
    assert_eq!(
        diagnose(&profile(intent()), &i, true, q),
        Err(Abstain::Unsupported)
    );
}
// spectra-scenario: social-diagnostics / A pause is not permission
#[test]
fn retimed_windows_are_not_new_speed_candidates() {
    let i = index(EvidenceSpan {
        retimed: true,
        ..wait()
    });
    assert_eq!(
        diagnose(&profile(intent()), &i, true, pace()),
        Err(Abstain::Unsupported)
    );
}
// spectra-scenario: social-diagnostics / Locate the promised result
// spectra-scenario: social-diagnostics / Locate the promised result / Tutorial reveal
#[test]
fn reveal_is_a_timeline_location_not_a_tick() {
    let i = index(reveal());
    let copy = i.clone();
    let p = profile(intent());
    let result = diagnose(&p, &i, true, probe()).unwrap();
    assert_eq!(result.finding, Finding::FirstResult);
    assert_eq!(result.alternative, Alternative::CompareOpening);
    assert!(std::ptr::eq(result.span, i.spans_at(3)[0]));
    assert_eq!(
        result.span.timeline,
        Some(TimeSpan {
            start: 32.,
            end: 34.
        })
    );
    assert_eq!(result.probe, probe());
    assert_eq!(result.revision, 1);
    assert_eq!(result.catalog, None);
    assert_eq!(i, copy);
    let mut first = intro();
    first.signals.first_result = true;
    let mut double = VideoEvidenceIndex::new(7, 4);
    double.push(first).unwrap();
    double.push(reveal()).unwrap();
    assert_eq!(
        diagnose(&p, &double, true, probe()),
        Err(Abstain::Unsupported)
    );
    let mut absent = reveal();
    absent.signals.first_result = false;
    assert_eq!(
        diagnose(&p, &index(absent), true, probe()),
        Err(Abstain::Unsupported)
    );
}
// spectra-scenario: social-diagnostics / Abstain without a trustworthy anchor
#[test]
fn reject_wrong_scope_clock_and_unverified_targets() {
    let p = profile(intent());
    let i = index(reveal());
    let q = probe();
    for bad in [
        Probe { version: 6, ..q },
        Probe {
            occurrence: "other",
            ..q
        },
        Probe {
            size: PlaybackSize {
                width: 320,
                height: 180,
            },
            ..q
        },
    ] {
        assert_eq!(diagnose(&p, &i, true, bad), Err(Abstain::Binding));
    }
    for bad in [
        Input {
            scope: Scope::Segment("other"),
            ..intent()
        },
        Input {
            playback_size: None,
            ..intent()
        },
    ] {
        assert_eq!(diagnose(&profile(bad), &i, true, q), Err(Abstain::Binding));
    }
    assert_eq!(
        diagnose(&p, &i, true, Probe { tick: 4, ..q }),
        Err(Abstain::Position)
    );
    for s in [
        EvidenceSpan {
            timeline: None,
            ..reveal()
        },
        EvidenceSpan {
            source: None,
            ..reveal()
        },
        EvidenceSpan {
            timeline: Some(TimeSpan {
                start: 32.,
                end: 32.,
            }),
            ..reveal()
        },
    ] {
        assert_eq!(diagnose(&p, &index(s), true, q), Err(Abstain::Position));
    }
    let mut dup = reveal();
    dup.ui_refs.push(dup.ui_refs[0].clone());
    let mut off = reveal();
    off.ui_refs[0].1.x1 = 641.;
    let mut nan = reveal();
    nan.ui_refs[0].1.x0 = f64::NAN;
    for s in [
        dup,
        off,
        nan,
        EvidenceSpan {
            ui_refs: vec![],
            ..reveal()
        },
        EvidenceSpan {
            visibility: Visibility::Cropped,
            ..reveal()
        },
        EvidenceSpan {
            visibility: Visibility::Occluded,
            ..reveal()
        },
        EvidenceSpan {
            visibility: Visibility::Unknown,
            ..reveal()
        },
    ] {
        assert_eq!(diagnose(&p, &index(s), true, q), Err(Abstain::Picture));
    }
}
// spectra-scenario: social-diagnostics / Abstain without a trustworthy anchor
#[test]
fn privacy_before_missing_or_foreign_evidence() {
    let p = profile(intent());
    let mut gap = VideoEvidenceIndex::new(7, 4);
    gap.push(reveal()).unwrap();
    assert_eq!(diagnose(&p, &gap, true, probe()), Err(Abstain::Incomplete));
    assert_eq!(diagnose(&p, &gap, false, probe()), Err(Abstain::Privacy));
    let mut s = intro();
    s.signals.sensitive = true;
    let mut i = VideoEvidenceIndex::new(7, 4);
    i.push(s).unwrap();
    i.push(reveal()).unwrap();
    assert_eq!(
        diagnose(
            &p,
            &i,
            true,
            Probe {
                version: 99,
                ..probe()
            }
        ),
        Err(Abstain::Privacy)
    );
    let mut s = reveal();
    s.signals.channel_speech.push(None);
    let mut a = intro();
    a.signals.channel_speech.push(Some(false));
    let mut j = VideoEvidenceIndex::new(7, 4);
    j.push(a).unwrap();
    j.push(s).unwrap();
    assert_eq!(diagnose(&p, &j, true, probe()), Err(Abstain::Incomplete));
}
