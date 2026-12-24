// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Checked 128-bit rational time for module clocks.
//!
//! [`Time128`] is exact seconds and [`Ratio128`] an exact unitless ratio,
//! both within `±(2^127 - 1)`. Unlike [`crate::Rational`], every operation
//! that leaves that domain is an error: nothing panics, wraps or rounds
//! silently. Ordinary clips and the timeline keep using `Rational`.
//!
//! ```
//! use concat_core::{Ratio128, Time128};
//!
//! let length = Time128::new(1, 240).unwrap();
//! let double = Ratio128::new(2, 1).unwrap();
//! assert_eq!(length.checked_div_ratio(double), Time128::new(1, 480));
//! ```

use std::cmp::Ordering;
use std::fmt;

use crate::Enclosure;

/// Why a wide-time operation was refused; the message says where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WideTimeError {
    /// A value is not in canonical form.
    NonCanonical(String),
    /// A checked operation left the supported domain.
    NumericRepresentability(String),
    /// A value is outside its declared domain.
    InvalidValue(String),
}

impl fmt::Display for WideTimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WideTimeError::NonCanonical(m)
            | WideTimeError::NumericRepresentability(m)
            | WideTimeError::InvalidValue(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for WideTimeError {}

fn invalid(message: impl Into<String>) -> WideTimeError {
    WideTimeError::InvalidValue(message.into())
}
fn representability(message: impl Into<String>) -> WideTimeError {
    WideTimeError::NumericRepresentability(message.into())
}

fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

/// The number under [`Time128`] and [`Ratio128`]: `num/den`, `den > 0`,
/// `gcd(|num|, den) == 1`, zero is `0/1`, `|num|, den <= 2^127 - 1`. It has
/// no unit, so it stays private: what the two types may do with each other
/// is decided by their own methods.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Rational128 {
    num: i128,
    den: i128,
}

impl Rational128 {
    /// Canonical zero.
    const ZERO: Rational128 = Rational128 { num: 0, den: 1 };

    fn new(num: i128, den: i128) -> Result<Self, WideTimeError> {
        if den == 0 {
            return Err(WideTimeError::NonCanonical("zero denominator".into()));
        }
        if num == 0 {
            return Ok(Rational128::ZERO);
        }
        if num == i128::MIN || den == i128::MIN {
            return Err(representability("magnitude past 2^127-1 is unsupported"));
        }
        let (mut n, mut d) = (num, den);
        if d < 0 {
            n = -n;
            d = -d;
        }
        let g = gcd_u128(n.unsigned_abs(), d.unsigned_abs()) as i128;
        Ok(Rational128 {
            num: n / g,
            den: d / g,
        })
    }

    fn is_zero(&self) -> bool {
        self.num == 0
    }

    fn from_canonical(num: &str, den: &str) -> Result<Self, WideTimeError> {
        let refuse = |why: &str| {
            let (num, den) = (excerpt(num), excerpt(den));
            WideTimeError::NonCanonical(format!("{num}/{den}: {why}"))
        };
        let n = parse_canonical_int(num, true).ok_or_else(|| refuse("non-canonical numerator"))?;
        let d =
            parse_canonical_int(den, false).ok_or_else(|| refuse("non-canonical denominator"))?;
        if d <= 0 {
            return Err(refuse("denominator must be positive"));
        }
        let value = Rational128::new(n, d)?;
        if value.num != n || value.den != d {
            return Err(refuse("not reduced to canonical form"));
        }
        Ok(value)
    }

    /// Checked negation.
    fn checked_neg(self) -> Result<Self, WideTimeError> {
        self.num
            .checked_neg()
            .map(|num| Rational128 { num, den: self.den })
            .ok_or_else(|| representability("negation overflow"))
    }

    /// Checked add via the gcd-reduced common denominator.
    fn checked_add(self, rhs: Rational128) -> Result<Self, WideTimeError> {
        let g = gcd_u128(self.den as u128, rhs.den as u128) as i128;
        let (a, b) = (self.den / g, rhs.den / g);
        let n1 = self
            .num
            .checked_mul(b)
            .ok_or_else(|| representability("add numerator overflow"))?;
        let n2 = rhs
            .num
            .checked_mul(a)
            .ok_or_else(|| representability("add numerator overflow"))?;
        let num = n1
            .checked_add(n2)
            .ok_or_else(|| representability("add numerator overflow"))?;
        let den = a
            .checked_mul(rhs.den)
            .ok_or_else(|| representability("add denominator overflow"))?;
        Rational128::new(num, den)
    }

    /// Checked subtraction.
    fn checked_sub(self, rhs: Rational128) -> Result<Self, WideTimeError> {
        self.checked_add(rhs.checked_neg()?)
    }

    /// Checked multiply with cross-cancellation first.
    fn checked_mul(self, rhs: Rational128) -> Result<Self, WideTimeError> {
        if self.is_zero() || rhs.is_zero() {
            return Ok(Rational128::ZERO);
        }
        let g1 = gcd_u128(self.num.unsigned_abs(), rhs.den as u128) as i128;
        let g2 = gcd_u128(rhs.num.unsigned_abs(), self.den as u128) as i128;
        let num = (self.num / g1)
            .checked_mul(rhs.num / g2)
            .ok_or_else(|| representability("multiply numerator overflow"))?;
        let den = (self.den / g2)
            .checked_mul(rhs.den / g1)
            .ok_or_else(|| representability("multiply denominator overflow"))?;
        Rational128::new(num, den)
    }

    /// Checked division; a zero divisor refuses.
    fn checked_div(self, rhs: Rational128) -> Result<Self, WideTimeError> {
        if rhs.is_zero() {
            return Err(invalid("division by zero"));
        }
        let reciprocal = Rational128::new(rhs.den, rhs.num)?;
        self.checked_mul(reciprocal)
    }
}

/// `text` quoted for a message. What was refused may be any length, so only
/// as much is shown as the longest canonical number has, sign included, and
/// no more than 128 bytes.
pub fn excerpt(text: &str) -> String {
    let ends = text.char_indices().map(|(at, c)| at + c.len_utf8());
    let shown = ends.take(40).take_while(|end| *end <= 128).last();
    let (shown, rest) = text.split_at(shown.unwrap_or(0));
    format!("{shown:?}{}", if rest.is_empty() { "" } else { "..." })
}

fn parse_canonical_int(text: &str, allow_negative: bool) -> Option<i128> {
    if text.is_empty() {
        return None;
    }
    let (negative, digits) = match text.strip_prefix('-') {
        Some(rest) => {
            if !allow_negative {
                return None;
            }
            (true, rest)
        }
        None => (false, text),
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if digits.len() > 1 && digits.starts_with('0') {
        return None;
    }
    if negative && digits == "0" {
        return None;
    }
    // Accumulate ourselves: std parsing would accept a leading '+'.
    let mut value: i128 = 0;
    for b in digits.bytes() {
        value = value.checked_mul(10)?.checked_add(i128::from(b - b'0'))?;
    }
    Some(if negative { -value } else { value })
}

fn cmp_positive(a_num: u128, a_den: u128, b_num: u128, b_den: u128) -> Ordering {
    // Continued-fraction comparison of positive rationals: no products.
    let (mut an, mut ad, mut bn, mut bd) = (a_num, a_den, b_num, b_den);
    let mut inverted = false;
    loop {
        if an == 0 || bn == 0 {
            let ord = an.cmp(&bn);
            return if inverted { ord.reverse() } else { ord };
        }
        let (qa, qb) = (an / ad, bn / bd);
        if qa != qb {
            let ord = qa.cmp(&qb);
            return if inverted { ord.reverse() } else { ord };
        }
        let (ra, rb) = (an % ad, bn % bd);
        if ra == 0 && rb == 0 {
            return Ordering::Equal;
        }
        if ra == 0 {
            return if inverted {
                Ordering::Greater
            } else {
                Ordering::Less
            };
        }
        if rb == 0 {
            return if inverted {
                Ordering::Less
            } else {
                Ordering::Greater
            };
        }
        an = ad;
        ad = ra;
        bn = bd;
        bd = rb;
        inverted = !inverted;
    }
}

impl Ord for Rational128 {
    fn cmp(&self, other: &Self) -> Ordering {
        let (sa, sb) = (self.num.signum(), other.num.signum());
        if sa != sb {
            return sa.cmp(&sb);
        }
        if sa == 0 {
            return Ordering::Equal;
        }
        let ord = cmp_positive(
            self.num.unsigned_abs(),
            self.den as u128,
            other.num.unsigned_abs(),
            other.den as u128,
        );
        if sa < 0 { ord.reverse() } else { ord }
    }
}

impl PartialOrd for Rational128 {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Debug for Rational128 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.num, self.den)
    }
}

// --- binary64 conversions -------------------------------------------

/// Minimal unsigned big integer (little-endian limbs) for the bounded
/// correctly-rounded conversion; inputs are at most 127-bit plus a
/// bounded power-of-two scale.
#[derive(Clone, PartialEq, Eq)]
struct BigUint {
    limbs: Vec<u64>,
}

impl BigUint {
    fn from_u128(value: u128) -> Self {
        let mut limbs = vec![value as u64, (value >> 64) as u64];
        while limbs.last() == Some(&0) {
            limbs.pop();
        }
        BigUint { limbs }
    }
    fn zero() -> Self {
        BigUint { limbs: Vec::new() }
    }
    fn bit_len(&self) -> usize {
        match self.limbs.last() {
            None => 0,
            Some(&top) => (self.limbs.len() - 1) * 64 + (64 - top.leading_zeros() as usize),
        }
    }
    fn bit(&self, index: usize) -> bool {
        let limb = index / 64;
        limb < self.limbs.len() && (self.limbs[limb] >> (index % 64)) & 1 == 1
    }
    fn set_bit(&mut self, index: usize) {
        let limb = index / 64;
        if self.limbs.len() <= limb {
            self.limbs.resize(limb + 1, 0);
        }
        self.limbs[limb] |= 1u64 << (index % 64);
    }
    fn shl(&self, bits: usize) -> Self {
        if self.limbs.is_empty() {
            return BigUint::zero();
        }
        let limb_shift = bits / 64;
        let bit_shift = bits % 64;
        let mut out = vec![0u64; limb_shift];
        let mut carry = 0u64;
        for &limb in &self.limbs {
            let value = (limb << bit_shift) | carry;
            out.push(value);
            carry = if bit_shift == 0 {
                0
            } else {
                limb >> (64 - bit_shift)
            };
        }
        if carry != 0 {
            out.push(carry);
        }
        BigUint { limbs: out }
    }
    fn cmp_abs(&self, other: &BigUint) -> Ordering {
        if self.limbs.len() != other.limbs.len() {
            return self.limbs.len().cmp(&other.limbs.len());
        }
        for i in (0..self.limbs.len()).rev() {
            if self.limbs[i] != other.limbs[i] {
                return self.limbs[i].cmp(&other.limbs[i]);
            }
        }
        Ordering::Equal
    }
    /// `self -= other`; requires `self >= other`.
    fn sub_assign(&mut self, other: &BigUint) {
        let mut borrow = 0u64;
        for i in 0..self.limbs.len() {
            let subtrahend = if i < other.limbs.len() {
                other.limbs[i]
            } else {
                0
            };
            let (value, b1) = self.limbs[i].overflowing_sub(subtrahend);
            let (value, b2) = value.overflowing_sub(borrow);
            self.limbs[i] = value;
            borrow = u64::from(b1 || b2);
        }
        while self.limbs.last() == Some(&0) {
            self.limbs.pop();
        }
    }
    fn divmod(&self, divisor: &BigUint) -> (BigUint, BigUint) {
        let mut quotient = BigUint::zero();
        let mut remainder = BigUint::zero();
        for index in (0..self.bit_len()).rev() {
            remainder = remainder.shl(1);
            if self.bit(index) {
                if remainder.limbs.is_empty() {
                    remainder.limbs.push(1);
                } else {
                    remainder.limbs[0] |= 1;
                }
            }
            if remainder.cmp_abs(divisor) != Ordering::Less {
                remainder.sub_assign(divisor);
                quotient.set_bit(index);
            }
        }
        (quotient, remainder)
    }
    fn to_u128(&self) -> u128 {
        let mut value = 0u128;
        for i in (0..self.limbs.len().min(2)).rev() {
            value = (value << 64) | u128::from(self.limbs[i]);
        }
        value
    }
}

impl Rational128 {
    fn to_f64_rn(self) -> Result<f64, WideTimeError> {
        self.rounded().map(|[near, _]| near)
    }

    fn enclosure(self) -> Enclosure {
        Enclosure::around(&self.rounded().unwrap_or([f64::NAN; 2]))
    }

    /// The nearest binary64, ties to even, and the next one on the side of it
    /// where this is.
    fn rounded(self) -> Result<[f64; 2], WideTimeError> {
        if self.is_zero() {
            return Ok([0.0; 2]);
        }
        let negative = self.num < 0;
        let n = BigUint::from_u128(self.num.unsigned_abs());
        let d = BigUint::from_u128(self.den as u128);
        // floor(log2(n/d))
        let mut exponent = n.bit_len() as i64 - d.bit_len() as i64;
        let at_least = if exponent >= 0 {
            n.cmp_abs(&d.shl(exponent as usize)) != Ordering::Less
        } else {
            n.shl((-exponent) as usize).cmp_abs(&d) != Ordering::Less
        };
        if !at_least {
            exponent -= 1;
        }
        let target = exponent.max(-1022);
        let scale = 52 - target;
        let (numerator, denominator) = if scale >= 0 {
            (n.shl(scale as usize), d.clone())
        } else {
            (n.clone(), d.shl((-scale) as usize))
        };
        let (mut mantissa, remainder) = numerator.divmod(&denominator);
        // Round ties-to-even against the remainder.
        let twice = remainder.shl(1);
        let round_up = match twice.cmp_abs(&denominator) {
            Ordering::Greater => true,
            Ordering::Equal => mantissa.bit(0),
            Ordering::Less => false,
        };
        if round_up {
            let mut limbs = mantissa.limbs.clone();
            let mut carry = 1u64;
            for limb in &mut limbs {
                let (value, overflow) = limb.overflowing_add(carry);
                *limb = value;
                carry = u64::from(overflow);
                if carry == 0 {
                    break;
                }
            }
            if carry != 0 {
                limbs.push(carry);
            }
            mantissa = BigUint { limbs };
        }
        let mut m = mantissa.to_u128();
        let mut exp = target;
        if m >= (1u128 << 53) {
            // Rounded up across a binade boundary.
            m >>= 1;
            exp += 1;
        }
        if exp > 1023 {
            return Err(representability("binary64 conversion overflow"));
        }
        let bits: u64 = if m >= (1u128 << 52) {
            (((exp + 1023) as u64) << 52) | ((m - (1u128 << 52)) as u64)
        } else {
            m as u64 // subnormal: exponent field 0
        };
        let next = match round_up {
            _ if remainder.limbs.is_empty() => bits,
            true => bits - 1,
            false => bits + 1,
        };
        Ok([bits, next].map(|bits| f64::from_bits(bits | u64::from(negative) << 63)))
    }

    fn from_f64_dec(value: f64) -> Result<Self, WideTimeError> {
        if !value.is_finite() {
            return Err(invalid("Dec128 requires a finite binary64"));
        }
        if value == 0.0 {
            return Ok(Rational128::ZERO);
        }
        let text = format!("{value:e}");
        let (mantissa_text, exponent_text) = match text.split_once('e') {
            Some((m, e)) => (m, e),
            None => (text.as_str(), "0"),
        };
        let exp_from_text: i64 = exponent_text
            .parse()
            .map_err(|_| invalid("shortest-decimal exponent"))?;
        let (negative, mantissa_text) = match mantissa_text.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, mantissa_text),
        };
        let (int_part, frac_part) = match mantissa_text.split_once('.') {
            Some((i, f)) => (i, f),
            None => (mantissa_text, ""),
        };
        let mut digits: i128 = 0;
        for b in int_part.bytes().chain(frac_part.bytes()) {
            if !b.is_ascii_digit() {
                return Err(invalid("shortest-decimal digits"));
            }
            digits = digits
                .checked_mul(10)
                .and_then(|d| d.checked_add(i128::from(b - b'0')))
                .ok_or_else(|| representability("Dec128 digits overflow"))?;
        }
        let mut power = exp_from_text - frac_part.len() as i64;
        let mut num = even_when_halfway(value, digits, power);
        let mut den: i128 = 1;
        while power > 0 {
            num = num
                .checked_mul(10)
                .ok_or_else(|| representability("Dec128 scale overflow"))?;
            power -= 1;
        }
        while power < 0 {
            den = den
                .checked_mul(10)
                .ok_or_else(|| representability("Dec128 scale overflow"))?;
            power += 1;
        }
        Rational128::new(if negative { -num } else { num }, den)
    }
}

/// The digits of `value`'s shortest decimal at `10^power`, given the ones
/// the formatter chose. Those are as few and as close as can be, but when
/// `value` lies halfway between two such decimals, which one it gives is
/// its own choice. The rule is the even one, if it still reads back.
fn even_when_halfway(value: f64, digits: i128, power: i64) -> i128 {
    // |value| = odd * 2^exponent.
    let bits = value.abs().to_bits();
    let field = (bits >> 52) as i64;
    let fraction = bits & ((1 << 52) - 1);
    let significand = if field == 0 {
        fraction
    } else {
        fraction | (1 << 52)
    };
    let shift = significand.trailing_zeros();
    let odd = i128::from(significand >> shift);
    let exponent = field.max(1) - 1075 + i64::from(shift);
    // Halfway means |value| * 10^-power is some k + 1/2, so that twice it,
    // odd * 2^(exponent + 1 - power) * 5^-power, is an odd integer.
    if power >= 0 || exponent + 1 != power {
        return digits;
    }
    // That integer is about twice a number of at most 17 digits, so the
    // power of five in it is small too.
    let below = (odd * 5i128.pow(power.unsigned_abs() as u32) - 1) / 2;
    let even = below + below % 2;
    if format!("{even}e{power}").parse() == Ok(value.abs()) {
        even
    } else {
        digits
    }
}

/// A canonical wide rational number of seconds: `num/den` in lowest terms
/// with `den > 0`, neither past `2^127 - 1`.
///
/// Times add and subtract; scaled or divided by a [`Ratio128`] they stay
/// times, and one time divided by another is a ratio. Two times have no
/// product.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Time128(Rational128);

impl Time128 {
    /// The largest supported numerator/denominator magnitude (`2^127-1`).
    pub const MAX: i128 = i128::MAX;
    /// Canonical zero.
    pub const ZERO: Time128 = Time128(Rational128::ZERO);

    /// Build from parts, normalizing sign and reducing. Refuses zero
    /// denominators and magnitudes past the supported domain. Note:
    /// normalization here is for *constructed* values; wire input must
    /// arrive canonical and use [`Time128::from_canonical`].
    pub fn new(num: i128, den: i128) -> Result<Self, WideTimeError> {
        Rational128::new(num, den).map(Time128)
    }

    /// An integer number of seconds.
    pub fn from_int(value: i64) -> Self {
        Time128(Rational128 {
            num: i128::from(value),
            den: 1,
        })
    }

    /// Read the canonical decimal numerator and denominator of the wire
    /// form. Non-canonical input (leading zeros, `+`, `-0`, unreduced,
    /// surrounding space, exponents) refuses whole; hashed bytes are
    /// never repaired.
    pub fn from_canonical(num: &str, den: &str) -> Result<Self, WideTimeError> {
        Rational128::from_canonical(num, den).map(Time128)
    }

    /// `Dec128`: the exact rational of a finite binary64's pinned
    /// shortest decimal, the one serde_json writes: the fewest digits that
    /// read back as `value`, the closest of those, and the even one of two
    /// equally close. Non-finite refuses; `-0` normalizes to canonical
    /// zero. This never guesses a frame fraction from a decimal-looking
    /// value.
    pub fn from_f64_dec(value: f64) -> Result<Self, WideTimeError> {
        Rational128::from_f64_dec(value).map(Time128)
    }

    /// Correctly-rounded (ties-to-even) binary64 value of this rational,
    /// computed with bounded integer quotient/remainder — never by
    /// casting numerator and denominator separately. Overflow to a
    /// non-finite binary64 refuses.
    pub fn to_f64_rn(&self) -> Result<f64, WideTimeError> {
        self.0.to_f64_rn()
    }
    /// Exactly this, if a binary64 is, or from the last one below it to the
    /// first above.
    pub fn enclosure(&self) -> Enclosure {
        self.0.enclosure()
    }

    /// The canonical numerator.
    pub fn num(&self) -> i128 {
        self.0.num
    }
    /// The canonical (positive) denominator.
    pub fn den(&self) -> i128 {
        self.0.den
    }
    /// Whether this is exactly zero.
    pub fn is_zero(&self) -> bool {
        self.0.is_zero()
    }

    /// Checked negation.
    pub fn checked_neg(self) -> Result<Self, WideTimeError> {
        self.0.checked_neg().map(Time128)
    }
    /// Checked add via the gcd-reduced common denominator.
    pub fn checked_add(self, rhs: Time128) -> Result<Self, WideTimeError> {
        self.0.checked_add(rhs.0).map(Time128)
    }
    /// Checked subtraction.
    pub fn checked_sub(self, rhs: Time128) -> Result<Self, WideTimeError> {
        self.0.checked_sub(rhs.0).map(Time128)
    }
    /// This time scaled by `ratio`, checked, with cross-cancellation first.
    pub fn checked_mul_ratio(self, ratio: Ratio128) -> Result<Self, WideTimeError> {
        self.0.checked_mul(ratio.0).map(Time128)
    }
    /// This time divided by `ratio`; a zero ratio refuses.
    pub fn checked_div_ratio(self, ratio: Ratio128) -> Result<Self, WideTimeError> {
        self.0.checked_div(ratio.0).map(Time128)
    }

    /// How many times `rhs` goes into this time, checked. That is a ratio,
    /// not seconds; a zero divisor refuses.
    ///
    /// ```
    /// use concat_core::{Interval, Ratio128, Time128};
    /// let (short, long) = (Time128::from_int(2), Time128::from_int(8));
    /// assert_eq!(long.checked_div(short), Ratio128::new(4, 1));
    /// assert!(Interval::new(short, long).is_ok());
    /// ```
    ///
    /// The quotient cannot stand in for the longer time:
    ///
    /// ```compile_fail,E0308
    /// use concat_core::{Interval, Time128};
    /// let (short, long) = (Time128::from_int(2), Time128::from_int(8));
    /// let quotient = long.checked_div(short).unwrap();
    /// let _ = Interval::new(short, quotient);
    /// ```
    pub fn checked_div(self, rhs: Time128) -> Result<Ratio128, WideTimeError> {
        self.0.checked_div(rhs.0).map(Ratio128)
    }
}

/// A canonical wide rational ratio without a unit, such as a playback
/// rate. It shares [`Time128`]'s form and bounds but is its own type, so a
/// ratio is never read as seconds or the other way round:
///
/// ```compile_fail,E0308
/// use concat_core::Time128;
/// let half = Time128::new(1, 2).unwrap();
/// let _ = half.checked_mul_ratio(half);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Ratio128(Rational128);

impl Ratio128 {
    /// Build from parts, normalizing as [`Time128::new`] does.
    pub fn new(num: i128, den: i128) -> Result<Self, WideTimeError> {
        Rational128::new(num, den).map(Ratio128)
    }
    /// Read the canonical wire form, as [`Time128::from_canonical`] does.
    pub fn from_canonical(num: &str, den: &str) -> Result<Self, WideTimeError> {
        Rational128::from_canonical(num, den).map(Ratio128)
    }
    /// The exact shortest decimal of `value`, as [`Time128::from_f64_dec`].
    pub fn from_f64_dec(value: f64) -> Result<Self, WideTimeError> {
        Rational128::from_f64_dec(value).map(Ratio128)
    }
    /// The correctly-rounded binary64 value, as [`Time128::to_f64_rn`].
    pub fn to_f64_rn(&self) -> Result<f64, WideTimeError> {
        self.0.to_f64_rn()
    }
    /// As [`Time128::enclosure`].
    pub fn enclosure(&self) -> Enclosure {
        self.0.enclosure()
    }
    /// The canonical numerator.
    pub fn num(&self) -> i128 {
        self.0.num
    }
    /// The canonical (positive) denominator.
    pub fn den(&self) -> i128 {
        self.0.den
    }
    /// The difference of two ratios, checked.
    pub fn checked_sub(self, rhs: Ratio128) -> Result<Self, WideTimeError> {
        self.0.checked_sub(rhs.0).map(Ratio128)
    }
    /// The product of two ratios, checked.
    pub fn checked_mul(self, rhs: Ratio128) -> Result<Self, WideTimeError> {
        self.0.checked_mul(rhs.0).map(Ratio128)
    }
    /// The quotient of two ratios, checked; a zero divisor refuses.
    pub fn checked_div(self, rhs: Ratio128) -> Result<Self, WideTimeError> {
        self.0.checked_div(rhs.0).map(Ratio128)
    }
}

/// A half-open wide interval `[start, end)` with positive length.
///
/// ```
/// use concat_core::{Interval, Time128};
/// let (start, end) = (Time128::from_int(2), Time128::from_int(8));
/// let span = Interval::new(start, end).unwrap();
/// assert_eq!((span.start(), span.end()), (start, end));
/// ```
///
/// Naming the fields instead would skip the length check:
///
/// ```compile_fail,E0451
/// use concat_core::{Interval, Time128};
/// let (start, end) = (Time128::from_int(2), Time128::from_int(8));
/// let _ = Interval { start, end };
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Interval {
    start: Time128,
    end: Time128,
}

impl Interval {
    /// Build `[start, end)`; empty or reversed refuses.
    pub fn new(start: Time128, end: Time128) -> Result<Self, WideTimeError> {
        if start >= end {
            return Err(invalid("interval must have positive length"));
        }
        Ok(Interval { start, end })
    }
    /// Inclusive start.
    pub fn start(&self) -> Time128 {
        self.start
    }
    /// Exclusive end.
    pub fn end(&self) -> Time128 {
        self.end
    }
    /// `end - start`, checked.
    pub fn len(&self) -> Result<Time128, WideTimeError> {
        self.end.checked_sub(self.start)
    }
    /// Half-open membership.
    pub fn contains(&self, time: Time128) -> bool {
        time >= self.start && time < self.end
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAX_TEXT: &str = "170141183460469231731687303715884105727";
    const PAST_MAX: &str = "170141183460469231731687303715884105728";

    fn t(num: i128, den: i128) -> Time128 {
        Time128::new(num, den).unwrap()
    }

    fn q(num: i128, den: i128) -> Ratio128 {
        Ratio128::new(num, den).unwrap()
    }

    fn overflows<T: fmt::Debug>(result: Result<T, WideTimeError>) -> bool {
        matches!(result, Err(WideTimeError::NumericRepresentability(_)))
    }

    #[test]
    fn canonical_form_is_reduced_with_one_spelling_of_zero() {
        let refused = [
            ("2", "4"),
            ("0", "5"),
            ("-0", "1"),
            ("1", "0"),
            ("1", "-2"),
            ("", "1"),
            ("-", "1"),
            (PAST_MAX, "1"),
            ("1", PAST_MAX),
            ("-170141183460469231731687303715884105728", "1"),
        ];
        for (num, den) in refused {
            let read = Time128::from_canonical(num, den);
            assert!(
                matches!(read, Err(WideTimeError::NonCanonical(_))),
                "{num:?}/{den:?} gave {read:?}"
            );
            assert_eq!(
                Ratio128::from_canonical(num, den).map(|ratio| ratio.0),
                read.map(|time| time.0)
            );
        }
        assert_eq!(Time128::from_canonical("-1", "2"), Ok(t(-1, 2)));
        assert_eq!(Time128::from_canonical("0", "1"), Ok(Time128::ZERO));
        for (text, value) in [
            (MAX_TEXT.to_owned(), i128::MAX),
            (format!("-{MAX_TEXT}"), -i128::MAX),
        ] {
            assert_eq!(Time128::from_canonical(&text, "1"), Ok(t(value, 1)));
        }
        assert_eq!(Time128::from_canonical("1", MAX_TEXT), Ok(t(1, i128::MAX)));
    }

    #[test]
    fn a_refusal_quotes_only_the_start_of_long_input() {
        let refusal = |num: &str, den: &str| Time128::from_canonical(num, den).unwrap_err();
        assert_eq!(
            refusal("2", "4").to_string(),
            r#""2"/"4": not reduced to canonical form"#
        );
        let long = "\u{e9}".repeat(100_000);
        // Of characters four bytes long, 128 bytes are 32.
        let wide = "\u{1f600}".repeat(33);
        assert_eq!(excerpt(&wide), format!("{:?}...", &wide[..128]));
        assert_eq!(excerpt(&wide[..128]), format!("{:?}", &wide[..128]));
        let start = "\u{e9}".repeat(40);
        assert_eq!(
            refusal(&long, &long).to_string(),
            format!(r#""{start}".../"{start}"...: non-canonical numerator"#)
        );
    }

    #[test]
    fn every_operation_reports_leaving_the_domain() {
        let two_64 = t(1 << 64, 1);
        let least = t(-i128::MAX, 1);
        assert!(overflows(two_64.checked_mul_ratio(q(1 << 64, 1))), "scale");
        assert!(overflows(q(1 << 64, 1).checked_mul(q(1 << 64, 1))));
        assert!(overflows(least.checked_sub(t(1, 1))), "subtract");
        assert!(overflows(t(1, 1 << 64).checked_div(two_64)), "divide");
        assert!(overflows(q(1, 1 << 64).checked_div(q(1 << 64, 1))));
        // Coprime denominators whose product is past the domain, under a
        // numerator that is not: 1/2^64 + 1/(2^64 - 1).
        assert_eq!(
            t(1, 1 << 64).checked_add(t(1, (1 << 64) - 1)),
            Err(representability("add denominator overflow"))
        );
        // -(2^64) * 2^63 fits an i128 as -2^127, which the domain leaves out.
        assert!(overflows(t(-(1 << 64), 1).checked_mul_ratio(q(1 << 63, 1))));
        assert!(overflows(least.checked_add(t(-1, 1))), "add to -2^127");
        assert!(overflows(Time128::new(i128::MIN, 1)));
        assert!(overflows(Time128::new(1, i128::MIN)));
        // Cancelling first keeps a large product that does fit.
        assert_eq!(
            t(i128::MAX, 3).checked_mul_ratio(q(3, i128::MAX)),
            Ok(t(1, 1)),
            "cross-cancelled"
        );
        assert_eq!(least.checked_neg(), Ok(t(i128::MAX, 1)));
    }

    #[test]
    fn a_ratio_scales_time_exactly() {
        let ratio = Ratio128::new(6, 4).unwrap();
        assert_eq!((ratio.num(), ratio.den()), (3, 2));
        assert_eq!(t(1, 3).checked_mul_ratio(ratio), Ok(t(1, 2)));
        assert_eq!(t(1, 2).checked_div_ratio(ratio), Ok(t(1, 3)));
        assert_eq!(t(1, 2).checked_div(t(1, 3)), Ok(ratio));
        assert_eq!(ratio.checked_mul(q(4, 9)), Ok(q(2, 3)));
        assert_eq!(ratio.checked_div(q(9, 4)), Ok(q(2, 3)));
        assert!(Ratio128::new(1, 2).unwrap() < ratio);
        let zero = Ratio128::new(0, 1).unwrap();
        assert!(matches!(
            t(1, 2).checked_div_ratio(zero),
            Err(WideTimeError::InvalidValue(_))
        ));
        let sixteen = Ratio128::new(16, 1).unwrap();
        assert!(overflows(t(i128::MAX, 1).checked_mul_ratio(sixteen)));
    }

    /// Casting numerator and denominator on their own rounds twice; every
    /// quotient here comes out different that way.
    #[test]
    fn binary64_rounds_the_quotient_once_ties_to_even() {
        const TWO_53: i128 = 1 << 53;
        for (num, den, bits) in [
            // 0x1.2492492492493p+50, 0x1.5555555555557p+51,
            // 0x1.5555555555556p+51 and 0x1.ffffffffffffep-1.
            (TWO_53 + 1, 7, 0x4312_4924_9249_2493_u64),
            (TWO_53 + 3, 3, 0x4325_5555_5555_5557),
            (TWO_53 + 1, 3, 0x4325_5555_5555_5556),
            (TWO_53 + 1, TWO_53 + 3, 0x3fef_ffff_ffff_fffe),
        ] {
            let value = t(num, den).to_f64_rn().unwrap();
            assert_eq!(value.to_bits(), bits, "{num}/{den} gave {value:e}");
            assert_ne!(
                (num as f64 / den as f64).to_bits(),
                bits,
                "{num}/{den} no longer tells the two apart"
            );
        }
        // Halfway cases go to the even neighbour, below and above.
        assert_eq!(
            [TWO_53 + 1, TWO_53 + 3, -TWO_53 - 1].map(|n| t(n, 1).to_f64_rn()),
            [
                Ok(9_007_199_254_740_992.0),
                Ok(9_007_199_254_740_996.0),
                Ok(-9_007_199_254_740_992.0)
            ]
        );
    }

    #[test]
    fn a_shortest_decimal_halfway_between_two_takes_the_even_one() {
        for (value, num, den) in [
            // 705175673205.53125 is as far from ...5312 as from ...5313.
            (22_565_621_542_577.0 / 32.0, 7_051_756_732_055_312, 10_000),
            (-22_565_621_542_577.0 / 32.0, -7_051_756_732_055_312, 10_000),
            // The even one is below this value, and above the next.
            (4_938_614_747_253.0 / 64.0, 7_716_585_542_582_812, 100_000),
            (574_497_300_806_063.0 / 8.0, 7_181_216_260_075_788, 100),
            // At 2^-24 the even ...062 reads back as the value below.
            (
                2f64.powi(-24),
                5_960_464_477_539_063,
                100_000_000_000_000_000_000_000,
            ),
        ] {
            assert_eq!(Time128::from_f64_dec(value), Ok(t(num, den)), "{value}");
        }
    }

    #[test]
    fn a_ratio_reads_and_subtracts_shortest_decimals_exactly() {
        let dec = |value: f64| Ratio128::from_f64_dec(value).unwrap();
        // In binary64 this is -7.9e-17 / 0.7.
        assert_eq!(
            dec(0.3).checked_sub(dec(0.1).checked_mul(q(3, 1)).unwrap()),
            Ok(q(0, 1))
        );
        assert_eq!(dec(0.25).checked_sub(dec(0.75)), Ok(q(-1, 2)));
        assert!(overflows(Ratio128::from_f64_dec(1e39)));
        assert!(overflows(q(i128::MAX, 1).checked_sub(q(-1, 1))));
    }

    #[test]
    fn shortest_decimals_outside_the_domain_are_refused() {
        assert_eq!(
            Time128::from_f64_dec(1e38),
            Ok(t(100_000_000_000_000_000_000_000_000_000_000_000_000, 1))
        );
        for value in [1e39, 1e-39, 5e-324, f64::MAX] {
            assert!(overflows(Time128::from_f64_dec(value)), "{value:e}");
        }
    }
}
