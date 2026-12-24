// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Numbers known only to lie between two others.

use std::ops::{Add, Div, Mul, Sub};

/// The numbers from `low` to `high`. What one operation makes of two of them
/// holds the exact result for every number in the one and in the other: each
/// end is rounded as usual, and then moved outward to the next binary64.
///
/// Past the finite numbers, or divided by what may be 0, both ends are NaN,
/// and so are those of all that is made of it.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct Enclosure {
    /// The least of them.
    pub low: f64,
    /// The greatest of them.
    pub high: f64,
}

impl Enclosure {
    /// From the least to the greatest of `ends`.
    pub fn around(ends: &[f64]) -> Self {
        // `min` and `max` pass over a NaN.
        let sound = ends.iter().all(|end| end.is_finite());
        let ends = if sound { ends } else { &[f64::NAN] };
        let furthest = |of: fn(f64, f64) -> f64| ends.iter().copied().fold(f64::NAN, of);
        let (low, high) = (furthest(f64::min), furthest(f64::max));
        Enclosure { low, high }
    }
    fn outward(ends: &[f64]) -> Self {
        let Enclosure { low, high } = Self::around(ends);
        Self::around(&[low.next_down(), high.next_up()])
    }
    fn corners(self, by: Self, of: fn(f64, f64) -> f64) -> Self {
        let [low, high] = [self.low, self.high].map(|end| [of(end, by.low), of(end, by.high)]);
        Self::outward(&[low[0], low[1], high[0], high[1]])
    }
    /// How far from 0 the furthest of them is.
    pub fn reach(self) -> f64 {
        self.low.abs().max(self.high.abs())
    }
}

impl From<f64> for Enclosure {
    fn from(value: f64) -> Self {
        Enclosure::around(&[value])
    }
}

impl Add for Enclosure {
    type Output = Self;
    fn add(self, by: Self) -> Self {
        Self::outward(&[self.low + by.low, self.high + by.high])
    }
}

impl Sub for Enclosure {
    type Output = Self;
    fn sub(self, by: Self) -> Self {
        Self::outward(&[self.low - by.high, self.high - by.low])
    }
}

impl Mul for Enclosure {
    type Output = Self;
    fn mul(self, by: Self) -> Self {
        self.corners(by, |a, b| a * b)
    }
}

impl Div for Enclosure {
    type Output = Self;
    fn div(self, by: Self) -> Self {
        if by.low <= 0.0 && by.high >= 0.0 {
            return f64::NAN.into();
        }
        self.corners(by, |a, b| a / b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Ratio128, SpeedCurve, Time128};

    fn point(value: f64) -> Enclosure {
        value.into()
    }

    fn ends(of: Enclosure) -> (f64, f64) {
        (of.low, of.high)
    }

    /// `value` in units of 2^-60, of which all these tests use are whole.
    fn fixed(value: f64) -> i128 {
        let scaled = value * f64::from(1 << 30) * f64::from(1 << 30);
        assert_eq!(scaled.fract(), 0.0, "{value}");
        scaled as i128
    }

    /// Each end one binary64 further out than rounding puts it, also where
    /// rounding was exact, and the exact result, in whole numbers, between.
    #[test]
    fn every_operation_moves_each_end_outward_once() {
        let around = |value: f64| (value.next_down(), value.next_up());
        let values = [
            1.0,
            1.1,
            4.0 / 3.0,
            1.5,
            1.9,
            2.0,
            2.3,
            std::f64::consts::PI,
        ];
        for a in values {
            for b in values {
                let (one, two) = (point(a), point(b));
                assert_eq!(ends(one + two), around(a + b), "{a} + {b}");
                assert_eq!(ends(one - two), around(a - b), "{a} - {b}");
                assert_eq!(ends(one * two), around(a * b), "{a} * {b}");
                assert_eq!(ends(one / two), around(a / b), "{a} / {b}");
                let (sum, product) = (one + two, one * two);
                let (exact, a, b) = (fixed(a) + fixed(b), fixed(a), fixed(b));
                assert!(fixed(sum.low) < exact && exact < fixed(sum.high));
                let over = |end: f64| fixed(end) << 44;
                let exact = (a >> 8) * (b >> 8);
                assert!(over(product.low) < exact && exact < over(product.high));
                let quotient = one / two;
                let over = |end: f64| (fixed(end) >> 6) * (b >> 8);
                assert!(over(quotient.low) < a << 46 && a << 46 < over(quotient.high));
            }
        }
    }

    #[test]
    fn the_ends_come_from_whichever_corners_are_furthest_out() {
        let of = |low: f64, high: f64| Enclosure::around(&[high, low]);
        assert_eq!(ends(of(-2.0, 3.0)), (-2.0, 3.0));
        let around = |low: f64, high: f64| (low.next_down(), high.next_up());
        for (a, b, product) in [
            (of(-2.0, 3.0), of(-5.0, 7.0), (-15.0, 21.0)),
            (of(-3.0, 2.0), of(-7.0, 5.0), (-15.0, 21.0)),
            (of(-3.0, -2.0), of(5.0, 7.0), (-21.0, -10.0)),
            (of(-3.0, -2.0), of(-7.0, -5.0), (10.0, 21.0)),
            (of(2.0, 3.0), of(-7.0, 5.0), (-21.0, 15.0)),
        ] {
            assert_eq!(ends(a * b), around(product.0, product.1), "{a:?} {b:?}");
            assert_eq!(ends(b * a), around(product.0, product.1), "{b:?} {a:?}");
        }
        assert_eq!(ends(of(1.0, 2.0) - of(4.0, 8.0)), around(-7.0, -2.0));
        assert_eq!(ends(of(-1.0, 2.0) / of(4.0, 8.0)), around(-0.25, 0.5));
        assert_eq!(ends(of(-1.0, 2.0) / of(-8.0, -4.0)), around(-0.5, 0.25));
        assert_eq!(
            [of(-3.0, 2.0), of(1.0, 4.0)].map(Enclosure::reach),
            [3.0, 4.0]
        );
    }

    /// What is no number stays none, whatever it is then taken with.
    #[test]
    fn past_the_finite_numbers_there_is_no_enclosure() {
        let most = point(f64::MAX);
        for none in [
            most + most,
            most * point(2.0),
            most + point(0.0),
            point(1.0) / point(0.0),
            point(1.0) / Enclosure::around(&[-1.0, 1.0]),
            point(1.0) / Enclosure::around(&[0.0, 1.0]),
            point(f64::NAN),
            Enclosure::around(&[1.0, f64::NAN]),
            Enclosure::around(&[1.0, f64::INFINITY]),
        ] {
            let zero = point(0.0);
            for made in [
                none,
                none * zero,
                zero * none,
                zero / none,
                none - none,
                none + zero,
            ] {
                assert!(made.low.is_nan() && made.high.is_nan(), "{made:?}");
                assert!(made.reach().is_nan(), "{made:?}");
            }
        }
    }

    #[test]
    fn a_rational_is_a_point_or_lies_between_two_neighbours() {
        let odd = (1_i128 << 60) + 1;
        let cases = [
            ((1, 2), (0.5, 0.5)),
            ((0, 1), (0.0, 0.0)),
            ((-3, 4), (-0.75, -0.75)),
            // Rounded down, rounded up, and half ways that go to the even one.
            ((1, 3), (1.0 / 3.0, (1.0_f64 / 3.0).next_up())),
            ((1, 10), (0.1_f64.next_down(), 0.1)),
            (
                ((1 << 53) + 1, 1),
                (9_007_199_254_740_992.0, 9_007_199_254_740_994.0),
            ),
            (
                ((1 << 53) + 3, 1),
                (9_007_199_254_740_994.0, 9_007_199_254_740_996.0),
            ),
            // Below 1 up to it, where the two are not equally far apart.
            ((odd - 2, odd - 1), (1.0_f64.next_down(), 1.0)),
            ((odd, odd - 1), (1.0, 1.0_f64.next_up())),
        ];
        for ((num, den), (low, high)) in cases {
            for (num, (low, high)) in [(num, (low, high)), (-num, (-high, -low))] {
                let time = Time128::new(num, den).unwrap().enclosure();
                assert_eq!(ends(time), (low, high), "{num}/{den}");
                let ratio = Ratio128::new(num, den).unwrap().enclosure();
                assert_eq!(ratio, time);
            }
        }
        for (num, den) in [(1, i128::MAX), (i128::MAX, 1), (i128::MAX, i128::MAX - 1)] {
            let (low, high) = ends(Time128::new(num, den).unwrap().enclosure());
            assert_eq!(low.next_up(), high, "{num}/{den}");
        }
    }

    /// A stretch counts from where the greatest number is past its start;
    /// one of no width never does.
    #[test]
    fn a_stretch_that_is_only_touched_is_not_counted() {
        let step = SpeedCurve::new(&[(0.0, 1.0), (0.5, 1.0), (0.5, 4.0), (1.0, 4.0)]).unwrap();
        let first = SpeedCurve::new(&[(0.0, 1.0), (0.5, 1.0), (1.0, 1.0)]).unwrap();
        let until = Enclosure::around(&[0.25, 0.5]);
        assert_eq!(step.consumed_within(until), first.consumed_within(until));
        let past = Enclosure::around(&[0.25, 0.5_f64.next_up()]);
        assert!(step.consumed_within(past).high > first.consumed_within(past).high);
        assert_eq!(ends(step.consumed_within(point(0.0))), (0.0, 0.0));
        let whole = step.consumed_within(Enclosure::around(&[0.0, 1.0]));
        assert!(whole.low <= 0.0 && whole.high >= 2.5, "{whole:?}");
        assert!(step.consumed_within(point(f64::NAN)).low.is_nan());
    }

    /// What is under a bend may be as steep as its control values and is
    /// never steeper.
    #[test]
    fn the_speeds_reach_over_every_bend() {
        let near = |a: f64, b: f64| (a - b).abs() < 1e-14;
        let line = SpeedCurve::new(&[(0.0, 2.0), (0.4, 0.5), (1.0, 7.0)]).unwrap();
        assert_eq!(ends(line.speeds()), (0.5, 7.0));
        // Control values 1, 1 + 0.5 * 2 / 3, 3 - 0.5 * 9 / 3 and 3, and back.
        let bend = SpeedCurve::with_slopes(
            &[(0.0, 1.0), (0.5, 3.0), (1.0, 1.0)],
            Some(&[2.0, 0.0, -9.0]),
        );
        let (low, high) = ends(bend.unwrap().speeds());
        assert!(low == 1.0 && near(high, 3.0), "{low} {high}");
        let bend = SpeedCurve::with_slopes(&[(0.0, 1.0), (1.0, 1.5)], Some(&[1.4, 0.0])).unwrap();
        assert_eq!(bend.slopes(), Some(&[1.4, 0.0][..]));
        let (low, high) = ends(bend.speeds());
        assert!(low == 1.0 && high >= 1.5 && near(high, 1.5), "{low} {high}");
        // Three times the rise is the most a slope is let be: 1 + 3 / 3.
        let steep = SpeedCurve::with_slopes(&[(0.0, 1.0), (1.0, 2.0)], Some(&[3.0, 0.0])).unwrap();
        let (low, high) = ends(steep.speeds());
        assert!(low == 1.0 && high > 2.0 && near(high, 2.0), "{low} {high}");
    }
}
