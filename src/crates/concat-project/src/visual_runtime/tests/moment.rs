//! How far off a clock says a moment may be, against what exact rationals
//! say it is.

use super::exact::{Exact, Shape};
use super::*;
use concat_core::Enclosure;

const FLAT: Shape = Shape(&[(0.0, 1.0), (1.0, 1.0)], None);
const RAMP: Shape = Shape(&[(0.0, 1.0), (1.0, 2.0)], None);
const SMOOTH: Shape = Shape(&[(0.0, 1.0), (1.0, 3.0)], Some(&[0.0, 0.0]));
const PEAK: Shape = Shape(&[(0.0, 0.0625), (0.5, 16.0), (1.0, 0.0625)], None);
const BENT: Shape = Shape(
    &[(0.0, 1.0), (0.5, 3.0), (1.0, 2.0)],
    Some(&[2.0, 0.0, -1.0]),
);
/// Two knots next to each other, with nearly all there is between them.
const EDGE: Shape = Shape(
    &[
        (0.0, 1.0),
        (0.5, 1.0),
        (0.500_000_000_000_000_1, 16.0),
        (1.0, 16.0),
    ],
    None,
);
const SHAPES: [Shape; 6] = [FLAT, RAMP, SMOOTH, PEAK, BENT, EDGE];

fn clock(shape: Shape, start: WideTime, length: WideTime) -> Clock {
    let span = Interval::new(start, start.checked_add(length).unwrap()).unwrap();
    Clock::curve_strict(span, shape.0, shape.1).unwrap()
}

fn from_zero(shape: Shape, length: WideTime) -> Clock {
    clock(shape, wt(0, 1), length)
}

fn at_rate(length: WideTime, rate: Ratio128) -> Clock {
    Clock::rate(Interval::new(wt(0, 1), length).unwrap(), rate).unwrap()
}

fn off_by(time: WideTime, error: f64) -> Moment {
    Moment::new(time, error).unwrap()
}

fn sampled(clock: &Clock, u: Moment) -> ClockSample {
    let found = clock.sample_from(wt(0, 1), u);
    found.unwrap_or_else(|e| panic!("{e}")).expect("it plays")
}

/// How far into its content a clock of its own duration really is.
fn truth(shape: Shape, clock: &Clock, u: Exact) -> Exact {
    let duration = Exact::from(clock.duration());
    duration.clone() * shape.area(&(u / duration))
}

/// Holds `made` to `truth`, and to an error that says something.
fn holds(made: Moment, truth: Exact, most: f64, what: &str) {
    let gap = (Exact::from(made.time) - truth).abs();
    assert!(gap <= made.error.into(), "{what}: {made:?} is off by more");
    assert!(made.error <= most, "{what}: {made:?} is above {most:e}");
}

/// The moments of a clock `duration` long that are tried: all along it, and
/// right after and before its ends.
fn moments(duration: WideTime) -> impl Iterator<Item = WideTime> {
    let part = move |k| duration.checked_mul_ratio(ratio(k, 61)).unwrap();
    let tiny = wt(1, 1_000_000_000_000_000_000);
    let half = duration.checked_mul_ratio(ratio(1, 2)).unwrap();
    let ends = [tiny, duration.checked_sub(tiny).unwrap(), half];
    (1..61).map(part).chain(ends)
}

#[test]
fn the_exact_area_is_within_every_enclosure_and_every_error() {
    let lengths = [wt(8, 1), wt(7, 3), wt(100, 240), wt(3_000_001, 3)];
    for shape in SHAPES {
        for length in lengths {
            let clock = from_zero(shape, length);
            let curve = SpeedCurve::with_slopes(shape.0, shape.1).unwrap();
            let duration = clock.duration();
            for u in moments(duration) {
                let what = format!("{shape:?}, {length:?} long, at {u:?}");
                let exact = truth(shape, &clock, u.into());
                let x = u.checked_div(duration).unwrap().enclosure();
                let within = duration.enclosure() * curve.consumed_within(x);
                let (low, high) = (Exact::from(within.low), Exact::from(within.high));
                assert!(low <= exact && exact <= high, "{what}: not in {within:?}");
                let most = 1e-13 * length.to_f64_rn().unwrap();
                holds(sampled(&clock, Moment::exact(u)).at, exact, most, &what);
            }
        }
    }
}

#[test]
fn an_enclosure_over_several_stretches_holds_the_area_at_each_of_its_numbers() {
    let ends = [0.0, 0.1, 0.5, 0.500_000_000_000_000_1, 0.7, 1.0];
    for shape in SHAPES {
        let curve = SpeedCurve::with_slopes(shape.0, shape.1).unwrap();
        for (at, low) in ends.into_iter().enumerate() {
            for high in &ends[at..] {
                let within = curve.consumed_within(Enclosure::around(&[low, *high]));
                for step in 0..=8 {
                    let x =
                        Exact::from(low) + (Exact::from(*high) - low.into()) * Exact::of(step, 8);
                    let area = shape.area(&x);
                    let inside = Exact::from(within.low) <= area && area <= within.high.into();
                    assert!(inside, "{shape:?} from {low} to {high}: {within:?}");
                }
            }
        }
    }
}

/// A moment that is off by up to `error` when it comes in: the exact answer
/// at both ends of that, also past the ends of the clock.
#[test]
fn an_error_that_comes_in_goes_through_every_clock() {
    let error = 1e-9;
    let around = |u: WideTime| {
        let shift = |by: i128| Exact::from(u) + Exact::from(error) * Exact::of(by, 1);
        [-1, 0, 1].map(shift)
    };
    for shape in SHAPES {
        let clock = from_zero(shape, wt(8, 1));
        let edge = clock.duration().checked_sub(wt(1, 1 << 60)).unwrap();
        let moments = moments(clock.duration());
        for u in moments.chain([wt(0, 1), edge]) {
            let made = sampled(&clock, off_by(u, error));
            for near in around(u) {
                let what = format!("{shape:?} at {u:?}");
                holds(made.at, truth(shape, &clock, near), 1.7e-8, &what);
            }
        }
    }
    let twice = at_rate(wt(8, 1), ratio(2, 1));
    let made = sampled(&twice, off_by(wt(1, 3), error)).at;
    assert_eq!((made.time, made.error), (wt(2, 3), (2.0 * error).next_up()));
    let third = at_rate(wt(8, 1), ratio(1, 3));
    let made = sampled(&third, off_by(wt(1, 1), error)).at;
    holds(
        made,
        Exact::of(1, 3) + Exact::from(error) / Exact::of(3, 1),
        3.4e-10,
        "a third",
    );
    // Whatever is asked of it, an exact clock adds nothing to nothing.
    for clock in [&twice, &third] {
        assert_eq!(sampled(clock, Moment::exact(wt(1, 7))).at.error, 0.0);
    }
}

/// A clock that is on at its own start is exactly at that of its content.
#[test]
fn a_clock_starts_exactly_where_its_content_does() {
    let start = wt(1, 3);
    for shape in SHAPES {
        let clock = clock(shape, start, wt(7, 3));
        let made = sampled(&clock, Moment::exact(wt(0, 1)));
        assert_eq!((made.at, made.clock_end), (Moment::exact(start), None));
        let scaled = Clock::scale(clock, wt(5, 7)).unwrap();
        assert_eq!(sampled(&scaled, Moment::exact(wt(0, 1))), made);
        // The fastest it runs, once for the error that came in.
        let off = sampled(&scaled, off_by(wt(0, 1), 1e-9)).at;
        assert_eq!(off.time, start);
        assert!(off.error >= 1e-9 * 0.0625 && off.error < 1e-7, "{off:?}");
    }
}

/// `last` is the decimal of a binary64, and that of the next is not below
/// `length`.
fn last_below(length: WideTime, last: WideTime) {
    let rounded = last.to_f64_rn().unwrap();
    assert_eq!(WideTime::from_f64_dec(rounded), Ok(last));
    let next = WideTime::from_f64_dec(rounded.next_up()).unwrap();
    assert!(last < length && length <= next, "{last:?} {length:?}");
}

/// The last binary64 before 3/10^23 takes 39 decimals, which no time has.
#[test]
fn a_moment_that_cannot_be_moved_back_is_refused_and_not_dropped() {
    let clock = from_zero(FLAT, wt(3, 10_i128.pow(23)));
    let u = wt(2, 66_666_666_666_666_666_666_667);
    assert!(u < clock.duration());
    let refused = clock.sample_from(wt(0, 1), Moment::exact(u)).unwrap_err();
    assert_eq!(refused.code(), "numericRepresentability", "{refused}");
}

// spectra-scenario: composition-evaluation / Interior clock sample at rounding
#[test]
fn a_moment_rounded_onto_the_end_is_moved_to_the_last_one_before_it() {
    let doubled = Shape(&[(0.0, 2.0), (1.0, 2.0)], None);
    let cases = [
        (SMOOTH, wt(100, 240), wt(5, 24)),
        (doubled, wt(100, 240), wt(5, 24)),
        (FLAT, wt(16, 240), wt(2, 30)),
        (RAMP, wt(348, 240), wt(29, 30)),
        (FLAT, wt(56, 240), wt(7, 30)),
        // The nearest binary64 is written as the end itself.
        (
            FLAT,
            wt(3, 10),
            wt(299_999_999_999_999_999, 1_000_000_000_000_000_000),
        ),
    ];
    for (shape, length, u) in cases {
        for start in [wt(0, 1), wt(1, 3), wt(-5, 1)] {
            let clock = clock(shape, start, length);
            assert!(u < clock.duration(), "{shape:?}: still inside");
            let made = sampled(&clock, Moment::exact(u));
            let offset = made.at.time.checked_sub(start).unwrap();
            last_below(length, offset);
            let raw = clock.forward(u).unwrap().checked_sub(start).unwrap();
            assert!(raw >= length, "{raw:?} is not over {length:?}");
            let moved = made.clock_end.expect("moved back");
            assert_eq!(Ok(moved), raw.checked_sub(offset));
            assert!(Exact::from(moved) <= made.at.error.into(), "{made:?}");
            let at = Moment {
                time: offset,
                ..made.at
            };
            holds(at, truth(shape, &clock, u.into()), 1e-14, "moved");
            // At the end itself it is off, and nothing is moved.
            for u in [clock.duration(), clock.duration().checked_add(u).unwrap()] {
                assert_eq!(clock.sample_from(wt(0, 1), Moment::exact(u)), Ok(None));
            }
        }
    }
    // A sample in the middle is where it was, and says it was not moved.
    let clock = from_zero(SMOOTH, wt(8, 1));
    let made = sampled(&clock, Moment::exact(wt(2, 1)));
    assert_eq!((made.at.time, made.clock_end), (wt(11, 4), None));
    assert!(made.at.error > 0.0, "a curve is never proven to be exact");
}

#[test]
fn a_sample_follows_the_wide_operation_order_and_not_the_absolute_one() {
    let clock = from_zero(SMOOTH, wt(7, 3));
    let made = sampled(&clock, Moment::exact(wt(3, 11))).at;
    assert_eq!(
        made.time,
        wt(29_905_057_147_118_513, 100_000_000_000_000_000)
    );
    // Each time rounded first, as pure-time-v1 did.
    let curve = SpeedCurve::with_slopes(SMOOTH.0, SMOOTH.1).unwrap();
    let duration = (7.0_f64 / 3.0) / curve.mean();
    let absolute = duration * curve.consumed((3.0 / 11.0) / duration);
    let absolute = WideTime::from_f64_dec(absolute).unwrap();
    assert_eq!(absolute, wt(299_050_571_471_185, 1_000_000_000_000_000));
    assert_ne!(made.time, absolute);
}

// spectra-scenario: composition-evaluation / Numerically unresolvable domain
#[test]
fn a_far_start_costs_no_precision_and_a_near_knot_little() {
    let length = wt(1, 240);
    let far = wt(1_000_000_000_000_000_000, 1);
    let u = wt(1, 500);
    let near = from_zero(SMOOTH, length);
    let [here, there] = [near.clone(), clock(SMOOTH, far, length)]
        .map(|clock| sampled(&clock, Moment::exact(u)).at);
    assert!(here.error > 0.0);
    assert_eq!(here.error, there.error);
    assert_eq!(Ok(there.time), far.checked_add(here.time));

    let edge = from_zero(EDGE, wt(8, 1));
    let half = edge.duration().checked_mul_ratio(ratio(1, 2)).unwrap();
    let made = sampled(&edge, Moment::exact(half)).at;
    holds(made, truth(EDGE, &edge, half.into()), 1e-14, "at the knot");
}

/// The error is brought to the length of the clock below before that adds
/// to it.
#[test]
fn a_scale_scales_the_error_it_is_given() {
    let error = 1e-10;
    let curve = from_zero(SMOOTH, wt(8, 1));
    let scaled = Clock::scale(curve.clone(), wt(1, 2)).unwrap();
    let twice = Clock::scale(scaled.clone(), wt(5, 7)).unwrap();
    // 4 s in a half, so 8 times as far off, and 3 is its greatest speed.
    let own = sampled(&curve, Moment::exact(wt(2, 1))).at;
    let made = sampled(&scaled, off_by(wt(1, 4), error)).at;
    assert_eq!(made.time, own.time);
    let expected = own.error + 3.0 * 8.0 * error;
    assert!(made.error >= expected && made.error < expected * (1.0 + 1e-14));
    for (clock, u) in [(&scaled, wt(1, 4)), (&twice, wt(5, 14))] {
        let made = sampled(clock, off_by(u, error)).at;
        let by = Exact::from(curve.duration()) / clock.duration().into();
        for off in [-1, 1] {
            let near = Exact::from(u) + Exact::from(error) * Exact::of(off, 1);
            let exact = truth(SMOOTH, &curve, near * by.clone());
            holds(made, exact, 2.5e-9, "scaled");
        }
    }
    // A scale of a rate is as exact as the rate.
    let exact = Clock::scale(at_rate(wt(8, 1), ratio(2, 1)), wt(5, 7)).unwrap();
    assert_eq!(sampled(&exact, Moment::exact(wt(1, 7))).at.error, 0.0);
}

/// It is on by its own time alone, however far off that may be.
// spectra-scenario: composition-evaluation / Nested leaf input boundary
#[test]
fn an_error_turns_no_clock_on_or_off() {
    let clock = at_rate(wt(1, 1), ratio(1, 1));
    let start = wt(1, 3);
    let least = wt(1, 1_000_000_000_000_000_000_000_000_000_000);
    let before = start.checked_sub(least).unwrap();
    let end = wt(4, 3);
    for error in [0.0, 1e-7] {
        let on = |time| {
            let found = clock.sample_from(start, off_by(time, error));
            found.unwrap().map(|found| found.at.time)
        };
        assert_eq!(on(start), Some(wt(0, 1)));
        assert_eq!([before, end].map(on), [None, None]);
        let last = end.checked_sub(least).unwrap();
        assert_eq!(on(last), wt(1, 1).checked_sub(least).ok());
    }
    let refused = clock.sample_from(wt(WideTime::MAX, 1), Moment::exact(start));
    assert_eq!(
        refused.map_err(|e| e.code()),
        Err("numericRepresentability")
    );
}

#[test]
fn an_error_that_is_no_number_is_refused() {
    let code = |made: Result<Moment, VisualError>| made.map_err(|e| e.code());
    for error in [f64::NAN, f64::INFINITY, -1e-9] {
        let made = Moment::new(wt(1, 1), error);
        assert_eq!(code(made), Err("numericPrecisionLimit"), "{error}");
    }
    let huge = off_by(wt(1, 1), 1e308);
    for clock in [at_rate(wt(20, 1), ratio(16, 1)), from_zero(PEAK, wt(20, 1))] {
        let made = clock.sample_from(wt(0, 1), huge);
        assert_eq!(made.map_err(|e| e.code()), Err("numericPrecisionLimit"));
    }
    let slow = at_rate(wt(1, 1), ratio(1, 16));
    let back = slow.inverse_from(wt(0, 1), huge);
    assert_eq!(code(back), Err("numericPrecisionLimit"));
}

#[test]
fn an_inverse_says_how_far_off_it_is() {
    for shape in SHAPES {
        for length in [wt(8, 1), wt(7, 3), wt(100, 240)] {
            let clock = clock(shape, wt(1, 3), length);
            for k in 1..24 {
                let into = length.checked_mul_ratio(ratio(k, 24)).unwrap();
                let content = wt(1, 3).checked_add(into).unwrap();
                for error in [0.0, 1e-9] {
                    let made = clock
                        .inverse_from(wt(5, 1), off_by(content, error))
                        .unwrap();
                    let u = made.time.checked_sub(wt(5, 1)).unwrap();
                    assert_eq!(Ok(u), clock.inverse(content), "the value is that one");
                    // The exact answer is no rational, but on either side of
                    // it the clock is short of what is asked and past it.
                    let what = format!("{shape:?}, {length:?} long, {k}/24 off by {error}");
                    let played = |by: f64| truth(shape, &clock, Exact::from(u) + by.into());
                    let asked = |by: f64| Exact::from(into) + by.into();
                    assert!(played(-made.error) <= asked(-error), "{what}: {made:?}");
                    assert!(played(made.error) >= asked(error), "{what}: {made:?}");
                    assert!(made.error <= 1e-12 + 16.1 * error, "{what}: {made:?}");
                }
            }
        }
    }
    let clock = from_zero(SMOOTH, wt(8, 1));
    let made = clock
        .inverse_from(wt(0, 1), Moment::exact(wt(11, 4)))
        .unwrap();
    holds(made, Exact::of(2, 1), 2e-14, "half way");
    let made = at_rate(wt(8, 1), ratio(2, 1))
        .inverse_from(wt(1, 2), off_by(wt(2, 1), 1e-9))
        .unwrap();
    assert_eq!(made.time, wt(3, 2));
    assert!(
        made.error >= 5e-10 && made.error < 5.000_001e-10,
        "{made:?}"
    );
}

/// Its two ends are exact, unless what is asked for is not.
#[test]
fn an_inverse_is_exact_at_both_ends() {
    let length = wt(16, 240);
    for shape in SHAPES {
        let clock = from_zero(shape, length);
        let scaled = Clock::scale(clock.clone(), wt(5, 7)).unwrap();
        for clock in [&clock, &scaled] {
            let back = |content, error| clock.inverse_from(wt(0, 1), off_by(content, error));
            assert_eq!(back(wt(0, 1), 0.0), Ok(Moment::exact(wt(0, 1))));
            assert_eq!(back(length, 0.0), Ok(Moment::exact(clock.duration())));
            let error = 1e-18;
            let made = back(length, error).unwrap();
            assert_eq!(made.time, clock.duration());
            let by = Exact::from(clock.duration()) / from_zero(shape, length).duration().into();
            // Going on past the end at the speed there.
            for off in [-1, 1] {
                let asked = Exact::from(length) + Exact::from(error) * Exact::of(off, 1);
                let far = Exact::from(made.error) * Exact::of(off, 1);
                let u = (Exact::from(clock.duration()) + far) / by.clone();
                let played = truth(shape, &from_zero(shape, length), u);
                assert!(
                    if off < 0 {
                        played <= asked
                    } else {
                        played >= asked
                    },
                    "{shape:?}"
                );
            }
            let made = back(wt(0, 1), error).unwrap();
            assert_eq!(made.time, wt(0, 1));
            assert!(made.error > 0.0 && made.error < 2e-15, "{made:?}");
        }
        let past = length.checked_add(wt(1, 1 << 80)).unwrap();
        let refused = clock.inverse_from(wt(0, 1), off_by(past, 1e-9));
        assert_eq!(refused.map_err(|e| e.code()), Err("coverage"));
    }
}

#[test]
fn a_nested_inverse_takes_the_end_it_lands_a_rounding_past() {
    let length = wt(7, 30);
    let least = wt(1, 100_000_000_000_000_000_000);
    let child = from_zero(FLAT, length);
    // The very end of the child, which is exact, and just before it.
    let before = length.checked_sub(least).unwrap();
    for content in [length, before].map(Moment::exact) {
        let own = child.inverse_from(wt(0, 1), content).unwrap();
        assert_eq!(own.error == 0.0, content.time == length);
        let over = own.time.checked_sub(length).unwrap();
        assert!(over > wt(0, 1), "it lands past the end of its caller");
        for parent in [at_rate(length, ratio(1, 1)), from_zero(FLAT, length)] {
            let calls = [(wt(2, 1), &parent), (wt(0, 1), &child)];
            let made = inverse_through(&calls, content).unwrap();
            assert_eq!(Ok(made.time), wt(2, 1).checked_add(parent.duration()));
            let added = Exact::from(own.error) + over.into();
            assert!(Exact::from(made.error) >= added, "{made:?}");
            assert!(made.error < 1e-15, "{made:?}");
        }
    }
    // Before the start of its caller.
    let parent = at_rate(length, ratio(1, 1));
    let back = |start: WideTime, error: f64| {
        let calls = [(wt(0, 1), &parent), (start, &parent)];
        inverse_through(&calls, off_by(wt(0, 1), error))
    };
    let error = 1.0 / f64::from(1 << 30);
    let start = wt(-1, 1 << 30);
    assert_eq!(back(start, error).map(|at| at.time), Ok(wt(0, 1)));
    // Through a rate of 1 each time, and that much more in between.
    let there = (error.next_up() + error).next_up();
    assert_eq!(back(start, error).unwrap().error, there.next_up());
    // With its error, by just under a millionth of a second and just over.
    for (picos, error, taken) in [
        (999_999, 0.0, true),
        // No binary64 is a millionth, and the next one up is over it.
        (1_000_000, 0.0, false),
        (1_000_001, 0.0, false),
        (999_000, error, true),
        (999_500, error, false),
    ] {
        let made = back(wt(-picos, 1_000_000_000_000), error);
        let expected = if taken { Ok(wt(0, 1)) } else { Err("coverage") };
        let made = made.map(|at| at.time).map_err(|e| e.code());
        assert_eq!(made, expected, "{picos} {error}");
    }
    // So far that how far has no number.
    let far = back(wt(-WideTime::MAX, 1), error);
    assert_eq!(far.map_err(|e| e.code()), Err("coverage"));
}

/// Each clock played slowly makes the error of its caller greater, and that
/// of no caller may be above a millionth of a second.
#[test]
fn a_nested_inverse_is_refused_once_it_may_be_off_by_too_much() {
    let code = |made: Result<Moment, VisualError>| made.map(|_| ()).map_err(|e| e.code());
    let slow = at_rate(wt(1, 1), ratio(1, 16));
    let half = |error: f64| off_by(wt(1, 2), error);
    let one = |error| code(inverse_through(&[(wt(0, 1), &slow)], half(error)));
    assert_eq!(one(6e-8), Ok(()));
    assert_eq!(one(7e-8), Err("numericPrecisionLimit"));
    // Within it in the innermost, and past it a clock further out.
    let outer = at_rate(wt(16, 1), ratio(1, 16));
    let two = |error| {
        let calls = [(wt(0, 1), &outer), (wt(0, 1), &slow)];
        code(inverse_through(&calls, half(error)))
    };
    assert_eq!(two(3e-9), Ok(()));
    assert_eq!(two(4e-9), Err("numericPrecisionLimit"));
    let calls = [(wt(0, 1), &outer), (wt(0, 1), &slow)];
    for (error, out) in [(7e-8, 1), (4e-9, 2)] {
        let why = inverse_through(&calls, half(error))
            .unwrap_err()
            .to_string();
        assert!(why.contains(&format!("{out} calls out")), "{why}");
    }
    // What it lands past the end by counts as well: 0.9 of a millionth.
    let child = at_rate(wt(1, 1), ratio(1, 1));
    let calls = [(wt(0, 1), &slow), (wt(9, 10_000_000), &child)];
    let made = inverse_through(&calls, Moment::exact(wt(1, 1)));
    assert_eq!(code(made), Err("numericPrecisionLimit"));
    // And it is told alike at the end of a child and just before it.
    let length = wt(7, 30);
    let (parent, child) = (
        at_rate(length.checked_mul_ratio(ratio(16, 1)).unwrap(), ratio(1, 1)),
        Clock::curve_strict(
            Interval::new(wt(0, 1), length).unwrap(),
            &[(0.0, 0.0625), (1.0, 0.0625)],
            None,
        )
        .unwrap(),
    );
    let before = length.checked_sub(wt(1, 1_000_000_000_000_000)).unwrap();
    for content in [length, before] {
        let calls = [(wt(0, 1), &parent), (wt(0, 1), &child)];
        let made = inverse_through(&calls, off_by(content, 7e-8));
        assert_eq!(code(made), Err("numericPrecisionLimit"), "{content:?}");
    }
}

// spectra-scenario: composition-evaluation / Nested order and exclusive end
#[test]
fn exact_clocks_nest_exactly_both_ways() {
    let parent = at_rate(wt(16, 1), ratio(2, 1));
    let child = at_rate(wt(8, 1), ratio(1, 2));
    // Root 3 is 6 in the parent, 4 into the child and 2 in what it plays.
    let outer = sampled(&parent, Moment::exact(wt(3, 1))).at;
    let inner = child.sample_from(wt(2, 1), outer).unwrap().unwrap();
    assert_eq!((inner.at, inner.clock_end), (Moment::exact(wt(2, 1)), None));
    let calls = [(wt(0, 1), &parent), (wt(2, 1), &child)];
    assert_eq!(
        inverse_through(&calls, inner.at),
        Ok(Moment::exact(wt(3, 1)))
    );
    let double = at_rate(wt(8, 1), ratio(2, 1));
    assert_eq!(double.duration(), wt(4, 1));
    let back = double.inverse_from(wt(0, 1), Moment::exact(wt(2, 1)));
    assert_eq!(back, Ok(Moment::exact(wt(1, 1))));
}
