//! Output instants, clocks and presentation intervals sampled together.

use super::*;

// spectra-scenario: composition-evaluation / Shared explicit sample context
#[test]
fn membership_needs_a_positive_duration() {
    assert_eq!(
        [wt(0, 1), wt(-1, 2)]
            .map(|duration| { is_active(wt(1, 3), duration, wt(1, 3)).map_err(|e| e.code()) }),
        [Err("invalidValue"), Err("invalidValue")],
        "an empty window is a mistake, not an inactive one"
    );
}

// spectra-scenario: composition-evaluation / Shared explicit sample context
#[test]
fn output_instants_are_exact_from_an_off_grid_origin() {
    let ntsc = ratio(30_000, 1001);
    assert_eq!(output_instant(wt(0, 1), ntsc, 1), Ok(wt(1001, 30_000)));
    assert_eq!(output_instant(wt(1, 7), ratio(30, 1), 1), Ok(wt(37, 210)));
    assert_eq!(output_instant(wt(1, 7), ratio(30, 1), 0), Ok(wt(1, 7)));
    assert_eq!(
        [ratio(0, 1), ratio(-30, 1)]
            .map(|rate| output_instant(wt(0, 1), rate, 1).map_err(|e| e.code())),
        [Err("invalidValue"), Err("invalidValue")]
    );
}

/// Every output sample at 30 fps, by index, that a clip of one second of
/// 24 fps footage placed at `start` takes, with the source frame it shows.
fn frames_shown(start: WideTime, rate: Ratio128) -> Vec<(u64, usize)> {
    let footage = Interval::new(wt(0, 1), wt(1, 1)).unwrap();
    let clock = Clock::rate(footage, rate).unwrap();
    let ticks: Vec<i64> = (0..24).collect();
    let evidence = PresentationEvidence::new(stream(24, &ticks, &[1])).unwrap();
    assert_eq!(evidence.coverage_end(), footage.end());
    (0..100)
        .filter_map(|n| {
            let t = output_instant(wt(0, 1), ratio(30, 1), n).unwrap();
            let active = is_active(start, clock.duration(), t).unwrap();
            let content = clock.sample(t.checked_sub(start).unwrap()).unwrap();
            assert_eq!(active, content.is_some(), "sample {n}");
            Some((n, evidence.select(content?).unwrap()))
        })
        .collect()
}

// spectra-scenario: composition-evaluation / Native presentation intervals
#[test]
fn normal_speed_into_a_faster_output_repeats_every_fifth_frame() {
    let shown = frames_shown(wt(0, 1), ratio(1, 1));
    assert_eq!(shown.len(), 30);
    let first: Vec<usize> = shown[..10].iter().map(|(_, frame)| *frame).collect();
    assert_eq!(first, [0, 0, 1, 2, 3, 4, 4, 5, 6, 7]);
    // Sample 11 is source frame 8.8; the last is 23.2.
    assert_eq!((shown[11], shown[29]), ((11, 8), (29, 23)));
}

// spectra-scenario: composition-evaluation / Slow motion and off-grid placement
#[test]
fn an_off_grid_start_is_not_snapped_to_the_output() {
    // Placed at 1/7 for 2 s, the clip takes samples 5..=64. Snapped to
    // either output frame beside it, it would open on frame 0 three times.
    let shown = frames_shown(wt(1, 7), ratio(1, 2));
    assert_eq!((shown.len(), shown[0].0, shown[59].0), (60, 5, 64));
    let first: Vec<usize> = shown[..10].iter().map(|(_, frame)| *frame).collect();
    assert_eq!(first, [0, 0, 1, 1, 1, 2, 2, 3, 3, 3]);
}

// spectra-scenario: composition-evaluation / Presentation evidence and backend identity
#[test]
fn broken_presentation_evidence_is_refused_whatever_the_query() {
    // Frames at 0, 1/25 and 2/25 s, whose last one ends at `terminal`.
    let made = |ticks: &[i64], terminal: i64| {
        let last = terminal - ticks.iter().copied().max().unwrap_or(0);
        PresentationEvidence::new(stream(25, ticks, &[last]))
    };
    // Before, at, between and past the timestamps, and past every end.
    let queries = [
        wt(-1, 1),
        wt(0, 1),
        wt(3, 50),
        wt(2, 25),
        wt(3, 25),
        wt(1, 1),
    ];
    // No query is ever asked of these: they are refused when they are made.
    for (ticks, terminal) in [
        (&[0, 2, 2][..], 5),
        (&[], 5),
        (&[0, 1, 2], 2),
        (&[0, 1, 2], 1),
    ] {
        assert_eq!(
            made(ticks, terminal).map_err(|e| e.code()),
            Err("presentationEvidence"),
            "{ticks:?} until {terminal:?}"
        );
    }
    // Out of order is how frames are decoded, not a fault.
    for ticks in [[0, 1, 2], [0, 2, 1]] {
        let evidence = made(&ticks, 3).unwrap();
        assert_eq!(
            queries.map(|q| evidence.select(q).map_err(|e| e.code())),
            [
                Err("coverage"),
                Ok(0),
                Ok(1),
                Ok(2),
                Err("coverage"),
                Err("coverage")
            ]
        );
    }
}

// spectra-scenario: composition-evaluation / Coverage-preserving visual module clocks
#[test]
fn nested_speeds_multiply_past_the_primitive_limit() {
    let fastest = || {
        let span = Interval::new(wt(0, 1), wt(256, 1)).unwrap();
        Clock::rate(span, ratio(16, 1)).unwrap()
    };
    let (parent, child) = (fastest(), fastest());
    // Parent content 8, child content 128: 256x overall, not held to 16.
    let sampled = nested(&parent, wt(0, 1), &child, wt(1, 2));
    assert_eq!(sampled, Ok(Some(wt(128, 1))));
    let calls = [(wt(0, 1), &parent), (wt(0, 1), &child)];
    let back = inverse_through(&calls, Moment::exact(wt(128, 1)));
    assert_eq!(back.map(|at| at.time), Ok(wt(1, 2)));
}

// spectra-scenario: composition-evaluation / Versioned temporal compatibility
/// The wide rule divides `u/D` exactly before rounding, and adds the origin
/// exactly after. Rounding each time first, or adding the origin in
/// binary64, gives 59810114294237/200000000000000 for the first and exactly
/// 10^18 for the last.
#[test]
fn curve_clocks_follow_the_wide_operation_order() {
    let at = |start: WideTime| {
        let end = start.checked_add(wt(7, 3)).unwrap();
        let clock = easing_clock(Interval::new(start, end).unwrap());
        assert_eq!(
            clock.duration(),
            wt(11_666_666_666_666_667, 10_000_000_000_000_000)
        );
        clock.forward(wt(3, 11))
    };
    let offset = wt(29_905_057_147_118_513, 100_000_000_000_000_000);
    let far = wt(1_000_000_000_000_000_000, 1);
    assert_eq!(
        [at(wt(0, 1)), at(wt(1, 3)), at(far)],
        [
            Ok(offset),
            Ok(wt(189_715_171_441_355_539, 300_000_000_000_000_000)),
            Ok(far.checked_add(offset).unwrap()),
        ]
    );
}

// spectra-scenario: composition-evaluation / Constant and curve semantics are distinct
#[test]
fn a_flat_curve_is_not_a_constant_rate() {
    let frame = Interval::new(wt(0, 1), wt(1, 240)).unwrap();
    let constant = Clock::rate(frame, ratio(1, 1)).unwrap();
    let flat = Clock::curve_strict(frame, &[(0.0, 1.0), (1.0, 1.0)], None).unwrap();
    assert_eq!(
        (constant.duration(), flat.duration()),
        (
            wt(1, 240),
            wt(4_166_666_666_666_667, 1_000_000_000_000_000_000)
        )
    );
}

// spectra-scenario: composition-evaluation / Constant and curve semantics are distinct
#[test]
fn a_far_origin_costs_a_curve_no_precision() {
    // A curve reads only the length of its span; both ends of this one
    // round to the same binary64.
    let far = 1_000_000_000_000_000_000;
    let clock = easing_clock(Interval::new(wt(far, 1), wt(far + 8, 1)).unwrap());
    assert_eq!(clock.duration(), wt(4, 1));
    assert_eq!(
        clock.forward(wt(2, 1)),
        Ok(wt(4_000_000_000_000_000_011, 4))
    );
}

// spectra-scenario: composition-evaluation / Nested order and exclusive end
#[test]
fn a_child_may_start_anywhere_its_end_can_be_represented() {
    let clock = |len: i128, rate: (i128, i128)| {
        let span = Interval::new(wt(0, 1), wt(len, 1)).unwrap();
        Clock::rate(span, ratio(rate.0, rate.1)).unwrap()
    };
    // Eight seconds of parent content against a child of the same length.
    let sampled = |start, at| nested(&clock(8, (1, 1)), start, &clock(8, (1, 1)), at);
    assert_eq!(sampled(wt(-3, 1), wt(0, 1)), Ok(Some(wt(3, 1))));
    assert_eq!(
        sampled(wt(-3, 1), wt(5, 1)),
        Ok(None),
        "its end is exclusive"
    );
    assert_eq!(
        sampled(wt(-8, 1), wt(0, 1)),
        Ok(None),
        "over before it began"
    );
    assert_eq!(
        sampled(wt(8, 1), wt(7, 1)),
        Ok(None),
        "begins after it is over"
    );
    // So far off that the distance itself is not a Time128.
    for far in [wt(-i128::MAX, 1), wt(i128::MAX - 8, 1)] {
        assert_eq!(sampled(far, wt(7, 1)), Ok(None));
    }
    let refused = sampled(wt(i128::MAX - 7, 1), wt(7, 1)).unwrap_err();
    assert_eq!(refused.code(), "numericRepresentability");
}
