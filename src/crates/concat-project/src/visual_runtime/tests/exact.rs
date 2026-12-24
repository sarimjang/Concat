//! Rationals of any size, and the area under a curve worked out in them:
//! what the clocks are held against. Nothing here calls what is tested.

use super::{Ratio128, WideTime};
use std::cmp::Ordering;
use std::ops::{Add, Div, Mul, Sub};

/// Little end first, with no 0 at the great end.
type Big = Vec<u32>;

fn trim(mut a: Big) -> Big {
    while a.last() == Some(&0) {
        a.pop();
    }
    a
}

fn big(value: u128) -> Big {
    trim((0..4).map(|at| (value >> (32 * at)) as u32).collect())
}

fn order(a: &Big, b: &Big) -> Ordering {
    let digits = || a.iter().rev().cmp(b.iter().rev());
    a.len().cmp(&b.len()).then_with(digits)
}

fn times(a: &Big, b: &Big) -> Big {
    let mut out = vec![0; a.len() + b.len()];
    for (i, x) in a.iter().enumerate() {
        let mut carry = 0;
        for (j, y) in b.iter().enumerate() {
            let sum = u64::from(*x) * u64::from(*y) + u64::from(out[i + j]) + carry;
            out[i + j] = sum as u32;
            carry = sum >> 32;
        }
        out[i + b.len()] = carry as u32;
    }
    trim(out)
}

/// `a + sign * b`, where that is not below 0.
fn sum(a: &Big, sign: i64, b: &Big) -> Big {
    let mut carry = 0;
    let digit = |of: &Big, at: usize| i64::from(of.get(at).copied().unwrap_or(0));
    let digits = (0..=a.len().max(b.len())).map(|at| {
        carry += digit(a, at) + sign * digit(b, at);
        let low = carry as u32;
        carry >>= 32;
        low
    });
    trim(digits.collect())
}

/// Not reduced, but for the powers of two most of them are made of.
#[derive(Debug, Clone)]
pub struct Exact {
    minus: bool,
    num: Big,
    den: Big,
}

impl Exact {
    fn made(minus: bool, num: Big, den: Big) -> Self {
        let twos = |of: &Big| {
            let zeros = of.iter().take_while(|digit| **digit == 0).count();
            32 * zeros
                + of.get(zeros)
                    .map_or(0, |digit| digit.trailing_zeros() as usize)
        };
        let off = twos(&num).min(twos(&den));
        let halved = |of: Big| {
            let digit = |at: usize| u64::from(of.get(at).copied().unwrap_or(0));
            let from = off / 32;
            let digits = from..of.len().max(from);
            let pair = |at: usize| digit(at) | digit(at + 1) << 32;
            trim(digits.map(|at| (pair(at) >> (off % 32)) as u32).collect())
        };
        Exact {
            minus,
            num: halved(num),
            den: halved(den),
        }
    }

    pub fn of(num: i128, den: i128) -> Self {
        let minus = (num < 0) != (den < 0);
        Self::made(minus, big(num.unsigned_abs()), big(den.unsigned_abs()))
    }

    pub fn abs(self) -> Self {
        Exact {
            minus: false,
            ..self
        }
    }
}

impl From<f64> for Exact {
    fn from(value: f64) -> Self {
        let bits = value.abs().to_bits();
        let (field, fraction) = ((bits >> 52) as i32, bits & ((1 << 52) - 1));
        let whole = if field == 0 { 0 } else { 1 << 52 };
        let power = |of: i32| {
            let mut digits = vec![0; of.max(0) as usize / 32];
            digits.push(1 << (of.max(0) % 32));
            digits
        };
        let exponent = field.max(1) - 1075;
        let num = times(&big((fraction | whole).into()), &power(exponent));
        Self::made(value < 0.0, num, power(-exponent))
    }
}

impl From<WideTime> for Exact {
    fn from(time: WideTime) -> Self {
        Self::of(time.num(), time.den())
    }
}

impl From<Ratio128> for Exact {
    fn from(ratio: Ratio128) -> Self {
        Self::of(ratio.num(), ratio.den())
    }
}

impl Add for Exact {
    type Output = Self;
    fn add(self, by: Self) -> Self {
        let (a, b) = (times(&self.num, &by.den), times(&by.num, &self.den));
        let den = times(&self.den, &by.den);
        if self.minus == by.minus {
            return Self::made(self.minus, sum(&a, 1, &b), den);
        }
        match order(&a, &b) {
            Ordering::Less => Self::made(by.minus, sum(&b, -1, &a), den),
            _ => Self::made(self.minus, sum(&a, -1, &b), den),
        }
    }
}

impl Sub for Exact {
    type Output = Self;
    fn sub(self, by: Self) -> Self {
        let minus = !by.minus;
        self + Exact { minus, ..by }
    }
}

impl Mul for Exact {
    type Output = Self;
    fn mul(self, by: Self) -> Self {
        let (num, den) = (times(&self.num, &by.num), times(&self.den, &by.den));
        Self::made(self.minus != by.minus, num, den)
    }
}

impl Div for Exact {
    type Output = Self;
    fn div(self, by: Self) -> Self {
        assert!(!by.num.is_empty(), "divided by 0");
        self * Exact {
            minus: by.minus,
            num: by.den,
            den: by.num,
        }
    }
}

impl PartialEq for Exact {
    fn eq(&self, other: &Self) -> bool {
        self.partial_cmp(other) == Some(Ordering::Equal)
    }
}

impl PartialOrd for Exact {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        let gap = self.clone() - other.clone();
        Some(match (gap.num.is_empty(), gap.minus) {
            (true, _) => Ordering::Equal,
            (_, true) => Ordering::Less,
            (_, false) => Ordering::Greater,
        })
    }
}

/// A curve as it is written down.
#[derive(Debug, Clone, Copy)]
pub struct Shape(pub &'static [(f64, f64)], pub Option<&'static [f64]>);

impl Shape {
    /// The integral of the speed from 0 to `x`, which past either end goes
    /// on at the speed there. Each stretch as powers of how far along it is.
    pub fn area(self, x: &Exact) -> Exact {
        let whole = |value: i128| Exact::of(value, 1);
        let (zero, one) = (whole(0), whole(1));
        let last = self.0.len() - 1;
        let mut total = zero.clone();
        if *x < zero {
            return x.clone() * self.0[0].1.into();
        }
        if *x > one {
            total = (x.clone() - one.clone()) * self.0[last].1.into();
        }
        for at in 0..last {
            let [(x0, v0), (x1, v1)] =
                [self.0[at], self.0[at + 1]].map(|(x, v)| (Exact::from(x), Exact::from(v)));
            let width = x1 - x0.clone();
            let along = (x.clone() - x0) / width.clone();
            if along <= zero {
                break;
            }
            let along = if along > one { one.clone() } else { along };
            let rise = v1 - v0.clone();
            let (first, second, third) = match self.1 {
                None => (rise, zero.clone(), zero.clone()),
                Some(slopes) => {
                    let [m0, m1] =
                        [slopes[at], slopes[at + 1]].map(|m| Exact::from(m) * width.clone());
                    let both = m0.clone() + m1;
                    let second = whole(3) * rise.clone() - m0.clone() - both.clone();
                    (m0, second, both - whole(2) * rise)
                }
            };
            let mut sum = third / whole(4);
            for part in [second / whole(3), first / whole(2), v0] {
                sum = part + along.clone() * sum;
            }
            total = total + width * along * sum;
        }
        total
    }
}

/// The arithmetic itself, on numbers small enough to be checked in an i128.
#[test]
fn it_adds_up() {
    let numbers = [
        (0, 1),
        (1, 3),
        (-7, 12),
        (5, 1),
        (-9, 2),
        (1 << 40, 3),
        (6, 1 << 35),
    ];
    for (a, b) in numbers {
        for (c, d) in numbers {
            let (one, two) = (Exact::of(a, b), Exact::of(c, d));
            let is = |made: Exact, num: i128, den: i128| {
                assert!(made == Exact::of(num, den), "{a}/{b} {c}/{d}: {made:?}");
            };
            is(one.clone() + two.clone(), a * d + c * b, b * d);
            is(one.clone() - two.clone(), a * d - c * b, b * d);
            is(one.clone() * two.clone(), a * c, b * d);
            if c != 0 {
                is(one.clone() / two.clone(), a * d, b * c);
            }
            assert_eq!(one.partial_cmp(&two), (a * d).partial_cmp(&(c * b)));
        }
    }
    assert!(Exact::from(0.1) != Exact::of(1, 10) && Exact::from(-0.375) == Exact::of(-3, 8));
    // 1 + 6x^2 - 4x^3 from 0 to 1/2, and past both ends.
    let bend = Shape(&[(0.0, 1.0), (1.0, 3.0)], Some(&[0.0, 0.0]));
    assert!(bend.area(&Exact::of(1, 2)) == Exact::of(11, 16));
    assert!(bend.area(&Exact::of(3, 2)) == Exact::of(7, 2));
    assert!(bend.area(&Exact::of(-1, 2)) == Exact::of(-1, 2));
}
