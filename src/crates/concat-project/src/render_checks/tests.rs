use super::*;
use crate::mask_rect::{MaskRect, Placement, media_to_frame};
use crate::video_evidence::{EvidenceSpan, SignalFlags, TickRange, Visibility};
use Check::*;
use Lane::{Difference, Preview};
use Status::*;
fn solid(w: u32, h: u32, v: u8) -> Frame {
    let mut f = Frame::black(w, h);
    f.fill([v, v, v, 255]);
    f
}
fn plan<'a>(frames: &'a [Expected<'a>]) -> Plan<'a> {
    Plan {
        version: 7,
        size: (16, 9),
        fps: FrameRate::from_int(10),
        safe: [1, 1, 15, 8],
        tolerance: 2,
        matrix: "BT709",
        frames,
        reading: None,
        motion: None,
        audio: None,
    }
}
fn output(n: usize) -> Output<'static> {
    Output {
        id: "render-a",
        matrix: Some("BT709"),
        duration: Some(Rational::new(n as i64, 10)),
        sound: None,
    }
}
fn span(i: u32) -> EvidenceSpan {
    EvidenceSpan {
        version: 7,
        occurrence: "c".into(),
        range: TickRange {
            start: i,
            end: i + 1,
        },
        source: None,
        timeline: None,
        retimed: false,
        visibility: Visibility::Visible,
        ui_refs: vec![],
        transcript_refs: vec![],
        signals: SignalFlags {
            channel_speech: vec![Some(false)],
            running: false,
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
fn evidence(n: u32, mut edit: impl FnMut(&mut EvidenceSpan)) -> VideoEvidenceIndex {
    let mut s = VideoEvidenceIndex::new(7, n);
    for i in 0..n {
        let mut e = span(i);
        edit(&mut e);
        s.push(e).unwrap();
    }
    s
}
fn pair(i: usize, f: Frame) -> Pair {
    let time = Some(Rational::new(i as i64, 10));
    Pair {
        preview: Picture::Decoded(f.clone(), time),
        output: Picture::Decoded(f, time),
        clearance: None,
    }
}
fn good(i: usize) -> Pair {
    pair(i, solid(16, 9, 80))
}
fn run(p: &Plan<'_>, slots: impl IntoIterator<Item = Pair>) -> Report {
    inspect(
        p,
        &evidence(p.frames.len() as u32, |_| {}),
        &output(p.frames.len()),
        slots,
    )
}
fn has(r: &Report, lane: Lane, frame: Option<usize>, check: Check, status: Status) {
    assert!(
        r.findings.contains(&Finding {
            lane,
            frame,
            check,
            status
        }),
        "{r:?}"
    );
}
mod audio;
mod display;

// spectra-scenario: render-diagnostics / Refuse privacy gaps and leaks
#[test]
fn privacy_covers_preview_and_unverified_tail() {
    let img = solid(2, 1, 80);
    let frames = [Expected {
        private: true,
        patches: vec![Patch {
            role: Role::Mask,
            rect: [1, 1, 3, 2],
            image: &img,
        }],
        ..Default::default()
    }];
    let p = plan(&frames);
    let base = || Pair {
        clearance: Some((true, true)),
        ..good(0)
    };
    let r = run(
        &p,
        [Pair {
            preview: Picture::Missing,
            ..base()
        }],
    );
    has(&r, Preview, Some(0), Privacy, Blocked);
    let r = run(
        &p,
        [
            base(),
            Pair {
                preview: Picture::Missing,
                ..good(1)
            },
        ],
    );
    has(&r, Lane::Output, Some(1), Privacy, Blocked);
    let r = inspect(&p, &evidence(1, |_| {}), &output(2), [base()]);
    assert_eq!(r.status(), Blocked);
}
// spectra-scenario: render-diagnostics / Refuse an incomplete comparison
#[test]
fn extra_preview_does_not_incriminate_the_file() {
    let frames = [Expected::default()];
    let p = plan(&frames);
    let r = run(
        &p,
        [
            good(0),
            Pair {
                output: Picture::Missing,
                ..good(1)
            },
        ],
    );
    has(&r, Preview, Some(1), Duration, Failed);
    assert!(r.findings.iter().all(|f| f.lane == Preview));
    let r = run(
        &p,
        [Pair {
            output: Picture::Decoded(Frame::transparent(16, 9), Some(Rational::ZERO)),
            ..good(0)
        }],
    );
    has(&r, Lane::Output, Some(0), Format, Failed);
    let r = inspect(
        &p,
        &evidence(1, |_| {}),
        &Output {
            duration: None,
            matrix: None,
            ..output(1)
        },
        [good(0)],
    );
    for check in [Duration, Matrix] {
        has(&r, Lane::Output, None, check, Unchecked);
    }
    let bad = Plan {
        fps: FrameRate::from_int(1_000_001),
        ..p
    };
    has(&run(&bad, [good(0)]), Lane::Plan, None, Contract, Unchecked);
}
// spectra-scenario: render-diagnostics / Detect one-frame content regressions
#[test]
fn consent_and_updated_result_need_visible_witnesses() {
    let frames = [Expected::default()];
    let p = plan(&frames);
    let s = evidence(1, |s| {
        s.signals.consent = true;
        s.signals.update = true;
    });
    let r = inspect(&p, &s, &output(1), [good(0)]);
    for role in [Role::Button, Role::Result] {
        has(&r, Lane::Output, Some(0), Region(role), Unchecked);
    }
}
// spectra-scenario: render-diagnostics / A good preview cannot clear a bad output
#[test]
fn separate_decode_timing_and_signal() {
    let frames = vec![
        Expected {
            brightness: Some((70, 90)),
            ..Default::default()
        };
        2
    ];
    let p = plan(&frames);
    let ok = run(&p, [good(0), good(1)]);
    assert_eq!(ok.status(), Matched);
    assert_eq!(ok.covered, [2, 2]);
    for (bad, check, status) in [
        (Picture::Error, Decode, Failed),
        (Picture::Missing, Decode, Unchecked),
        (
            Picture::Decoded(solid(16, 9, 80), None),
            Timestamp,
            Unchecked,
        ),
        (
            Picture::Decoded(solid(16, 9, 80), Some(Rational::ZERO)),
            Timestamp,
            Failed,
        ),
        (
            Picture::Decoded(solid(8, 9, 80), Some(Rational::new(1, 10))),
            Format,
            Failed,
        ),
        (
            Picture::Decoded(solid(16, 9, 0), Some(Rational::new(1, 10))),
            Black,
            Failed,
        ),
        (
            Picture::Decoded(solid(16, 9, 140), Some(Rational::new(1, 10))),
            Brightness,
            Failed,
        ),
    ] {
        let r = run(
            &p,
            [
                good(0),
                Pair {
                    output: bad,
                    ..good(1)
                },
            ],
        );
        has(&r, Lane::Output, Some(1), check, status);
        assert!(r.findings.iter().all(|x| x.lane != Preview));
    }
    let r = run(
        &p,
        [
            good(0),
            Pair {
                output: Picture::Decoded(solid(16, 9, 83), Some(Rational::new(1, 10))),
                ..good(1)
            },
        ],
    );
    has(&r, Difference, Some(1), PreviewDelta, Failed);
    let r = inspect(
        &p,
        &evidence(2, |_| {}),
        &Output {
            matrix: Some("BT601"),
            ..output(3)
        },
        [good(0), good(1), good(2)],
    );
    for c in [Duration, Matrix] {
        has(&r, Lane::Output, None, c, Failed);
    }
    let black = [Expected {
        allow_black: true,
        ..Default::default()
    }];
    assert_eq!(
        run(&plan(&black), [pair(0, Frame::black(16, 9))]).status(),
        Matched
    );
}
// spectra-scenario: render-diagnostics / Refuse an incomplete comparison
#[test]
fn incomplete_preview_or_index_never_passes() {
    let frames = [Expected::default(), Expected::default()];
    let p = plan(&frames);
    let r = run(
        &p,
        [
            Pair {
                preview: Picture::Missing,
                ..good(0)
            },
            good(1),
        ],
    );
    assert_eq!(r.covered, [1, 2]);
    has(&r, Preview, Some(0), Decode, Unchecked);
    assert_eq!(r.status(), Unchecked);
    let r = run(&p, [good(0)]);
    has(&r, Lane::Output, Some(1), Decode, Unchecked);
    for index in [
        evidence(1, |_| {}),
        evidence(3, |_| {}),
        evidence(2, |s| s.signals.channel_speech[0] = None),
        VideoEvidenceIndex::new(7, 2),
    ] {
        let r = inspect(&p, &index, &output(2), [good(0), good(1)]);
        assert_ne!(r.status(), Matched);
        assert!(r.findings.iter().any(|f| f.check == Evidence));
    }
    let stale = Plan { version: 8, ..p };
    let r = run(&stale, [good(0), good(1)]);
    has(&r, Lane::Plan, Some(0), Evidence, Unchecked);
    assert_ne!(run(&plan(&[]), []).status(), Matched);
}
// spectra-scenario: render-diagnostics / Detect one-frame content regressions
// spectra-scenario: render-diagnostics / Detect one-frame content regressions / Pillarbox placement
#[test]
fn mapped_operation_and_missing_witness() {
    let rect = media_to_frame(
        MaskRect {
            x0: 0.,
            y0: 0.,
            x1: 4.,
            y1: 3.,
        },
        (4, 3),
        [0.; 4],
        (false, false),
        (16, 9),
        Placement::IDENTITY,
    )
    .unwrap();
    assert_eq!([rect.x0, rect.y0, rect.x1, rect.y1], [2., 0., 14., 9.]);
    let image = solid(12, 9, 80);
    let patch = Patch {
        role: Role::Action,
        rect: [2, 0, 14, 9],
        image: &image,
    };
    let frames = [Expected {
        patches: vec![patch],
        ..Default::default()
    }];
    let index = evidence(1, |s| s.signals.action = true);
    let mut f = solid(16, 9, 80);
    f.set_pixel(0, 0, [0, 0, 0, 255]);
    assert_eq!(
        inspect(&plan(&frames), &index, &output(1), [pair(0, f)]).status(),
        Matched
    );
    for (role, index) in [
        (Role::Action, index),
        (Role::Result, evidence(1, |s| s.signals.first_result = true)),
    ] {
        let r = inspect(&plan(&[Expected::default()]), &index, &output(1), [good(0)]);
        has(&r, Lane::Output, Some(0), Region(role), Unchecked);
    }
}
// spectra-scenario: render-diagnostics / Detect one-frame content regressions
#[test]
fn localized_overlap_cuts_labels_and_portrait_bounds() {
    let image = solid(4, 2, 80);
    for role in [
        Role::Keyword,
        Role::Button,
        Role::Caption,
        Role::Action,
        Role::Result,
        Role::BeforeCut,
        Role::AfterCut,
        Role::Transition,
        Role::Speed,
        Role::Focus,
        Role::Camera,
    ] {
        let frames = vec![
            Expected {
                patches: vec![Patch {
                    role,
                    rect: [3, 2, 7, 4],
                    image: &image
                }],
                ..Default::default()
            };
            3
        ];
        let mut f = solid(16, 9, 80);
        f.set_pixel(6, 3, [255; 4]);
        let s = evidence(3, |s| s.retimed = true);
        let r = inspect(
            &plan(&frames),
            &s,
            &output(3),
            [good(0), pair(1, f), good(2)],
        );
        has(&r, Lane::Output, Some(1), Region(role), Failed);
        assert!(r.findings.iter().all(|x| x.frame == Some(1)));
    }
    for (rect, reason) in [
        ([6, 12, 10, 14], Bounds(Role::Caption)),
        ([5, 12, 9, 14], SafeArea),
    ] {
        let frames = [Expected {
            patches: vec![Patch {
                role: Role::Caption,
                rect,
                image: &image,
            }],
            ..Default::default()
        }];
        let p = Plan {
            size: (9, 16),
            safe: [1, 1, 8, 15],
            ..plan(&frames)
        };
        has(
            &run(&p, [pair(0, solid(9, 16, 80))]),
            Lane::Output,
            Some(0),
            reason,
            Failed,
        );
    }
}
// spectra-scenario: render-diagnostics / Refuse privacy gaps and leaks
#[test]
fn privacy_requires_exact_pixels_and_separate_clearances() {
    let image = solid(4, 2, 80);
    let mask = Patch {
        role: Role::Mask,
        rect: [3, 2, 7, 4],
        image: &image,
    };
    let frames = [Expected {
        patches: vec![mask],
        ..Default::default()
    }];
    let s = evidence(1, |s| s.signals.sensitive = true);
    let cleared = || Pair {
        clearance: Some((true, true)),
        ..good(0)
    };
    assert_eq!(
        inspect(&plan(&frames), &s, &output(1), [cleared()]).status(),
        Matched
    );
    let mut leak = solid(16, 9, 80);
    leak.set_pixel(3, 2, [81, 80, 80, 255]);
    for v in [
        good(0),
        Pair {
            clearance: Some((true, false)),
            ..good(0)
        },
        Pair {
            clearance: Some((false, true)),
            ..good(0)
        },
        Pair {
            output: Picture::Missing,
            ..cleared()
        },
        Pair {
            clearance: Some((true, true)),
            ..pair(0, leak)
        },
    ] {
        let r = inspect(&plan(&frames), &s, &output(1), [v]);
        has(&r, Lane::Output, Some(0), Privacy, Blocked);
        assert_eq!(r.status(), Blocked);
    }
    assert_eq!(
        inspect(&plan(&[Expected::default()]), &s, &output(1), [cleared()]).status(),
        Blocked
    );
    assert_eq!(
        run(
            &plan(&[Expected {
                private: true,
                ..Default::default()
            }]),
            [cleared()]
        )
        .status(),
        Blocked
    );
}
