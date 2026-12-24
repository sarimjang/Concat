//! The shortest decimal of a binary64, against the one JSON is written with.

use super::*;

/// SplitMix64: a fixed sequence, so every run sees the same values.
fn next(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// Finite values of every kind: any bit pattern, magnitudes a [`WideTime`]
/// can mostly hold, subnormals, and odd multiples of a small power of two,
/// about half of which lie halfway between two shortest decimals.
fn values() -> Vec<f64> {
    let state = &mut 1;
    let mut values = vec![
        f64::MAX,
        f64::MIN_POSITIVE,
        f64::from_bits(1),
        2f64.powi(127),
        2f64.powi(-24),
        1e38,
        1e39,
        1e-38,
        1e-39,
        // 705175673205.53125, halfway between ...5312 and ...5313.
        22_565_621_542_577.0 / 32.0,
    ];
    for _ in 0..8_000 {
        values.push(f64::from_bits(next(state)));
        let exponent = 1023 - 128 + next(state) % 256;
        values.push(f64::from_bits(exponent << 52 | next(state) >> 12));
        let places = 2 + next(state) % 24;
        // Wide enough to need every digit but the last: 7/3 bits fewer for
        // each binary place more.
        let width = (60 - places * 7 / 3)
            .min(53)
            .saturating_sub(next(state) % 4);
        let odd = next(state) >> (64 - width.max(1)) | 1;
        values.push(odd as f64 * 0.5f64.powi(places as i32));
    }
    values.extend((0..1_000).map(|_| f64::from_bits(next(state) >> 12)));
    values.retain(|value| value.is_finite());
    values
}

/// The digits and power of ten of a JSON number.
fn decimal(text: &str) -> (i128, i32) {
    let (mantissa, exponent) = text.split_once('e').unwrap_or((text, "0"));
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let fraction = fraction.trim_end_matches('0');
    let digits = format!("{whole}{fraction}").parse().unwrap();
    let exponent: i32 = exponent.parse().unwrap();
    (digits, exponent - fraction.len() as i32)
}

/// `digits * 10^power`, if a [`WideTime`] can hold it.
fn exact((digits, power): (i128, i32)) -> Option<WideTime> {
    let scale = 10i128.checked_pow(power.unsigned_abs())?;
    if power < 0 {
        WideTime::new(digits, scale).ok()
    } else {
        WideTime::new(digits.checked_mul(scale)?, 1).ok()
    }
}

/// How many binary places `value` has after the point.
fn binary_places(value: f64) -> i32 {
    let bits = value.to_bits();
    let field = (bits >> 52 & 0x7ff) as i32;
    let fraction = bits & ((1 << 52) - 1);
    let significand = if field == 0 {
        fraction
    } else {
        fraction | 1 << 52
    };
    1075 - field.max(1) - significand.trailing_zeros() as i32
}

#[test]
fn shortest_decimals_are_the_ones_json_writes() {
    let values = values();
    let (mut held, mut halfway) = (0, 0);
    let mut wrong: Vec<String> = Vec::new();
    for &value in &values {
        let text = serde_json::to_string(&value).unwrap();
        let written = decimal(&text);
        let expected = exact(written).ok_or("numericRepresentability");
        let read = WideTime::from_f64_dec(value).map_err(|e| VisualError::from(e).code());
        held += usize::from(expected.is_ok());
        // One binary place more than decimal ones: the next decimal digit
        // would be a final 5, halfway between two candidates.
        halfway += usize::from(written.1 < 0 && binary_places(value) == 1 - written.1);
        if read != expected {
            wrong.push(format!("{text} read as {read:?}"));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} of {} differ, first {:?}",
        wrong.len(),
        values.len(),
        &wrong[..wrong.len().min(3)]
    );
    assert!(
        values.len() > 20_000 && held > 10_000 && halfway > 2_000,
        "{} values, {held} held, {halfway} halfway",
        values.len()
    );
}
