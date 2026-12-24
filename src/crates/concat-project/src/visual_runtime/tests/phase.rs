//! `phase.module` and `phase.stagger` against exact fractions.

use super::*;
use crate::modules::sha256_hex;

const JUST_BELOW_1: f64 = 1.0 - f64::EPSILON / 2.0;

// spectra-scenario: composition-evaluation / Interior terminal sample
#[test]
fn a_module_phase_reaches_1_only_at_the_end() {
    let content = Interval::new(wt(5, 1), wt(8, 1)).unwrap();
    let at = |num, den| module_phase(wt(num, den), content);
    assert_eq!(
        [at(5, 1), at(13, 2), at(23, 4), at(8, 1)],
        [Ok(0.0), Ok(0.5), Ok(0.25), Ok(1.0)]
    );
    assert_eq!(at(16, 3), Ok(1.0 / 9.0));
    for outside in [at(49, 10), at(81, 10), at(0, 1)] {
        assert_eq!(outside.map_err(|e| e.code()), Err("coverage"));
    }
    // 1 - 1e-20 of the way, which is nearer to 1 than to any other number.
    let tiny = 100_000_000_000_000_000_000i128;
    let long = Interval::new(wt(5, 1), wt(6, 1)).unwrap();
    let last = wt(6 * tiny - 1, tiny);
    assert_eq!(wt(tiny - 1, tiny).to_f64_rn(), Ok(1.0));
    assert_eq!(module_phase(last, long), Ok(JUST_BELOW_1));
    // Two times whose difference is outside the domain.
    let wide = Interval::new(wt(-1, 1), wt(i128::MAX, 1)).unwrap();
    let refused = module_phase(wt(0, 1), wide).map_err(|e| e.code());
    assert_eq!(refused, Err("numericRepresentability"));
}

// spectra-scenario: composition-evaluation / Decimal addition and repeated transport
#[test]
fn a_stagger_begins_and_ends_on_the_frame_it_names() {
    let frame =
        |at: f64, index, delay, span| stagger_phase(at / 300.0, index, delay, span).unwrap();
    assert_eq!(frame(90.0, 3.0, 0.1, 0.7), 0.0);
    // In binary64 the same sum is still below 0 there: a frame late.
    let naive = |at: f64| (at / 300.0 - 3.0 * 0.1) / 0.7;
    assert!(naive(90.0) < 0.0);
    let edge = [89.0, 91.0].map(|at| frame(at, 3.0, 0.1, 0.7));
    assert!(edge[0] < 0.0 && edge[1] > 0.0, "{edge:?}");
    // The last sample of the module is before the end of the last stagger.
    assert!(frame(299.0, 1.0, 0.3, 0.7) < 1.0);
    let last = stagger_phase(JUST_BELOW_1, 1.0, 0.3, 0.7).unwrap();
    assert!(last < 1.0, "{last}");
    assert_eq!(stagger_phase(1.0, 1.0, 0.3, 0.7), Ok(1.0));
    // 1 - 1e-20 rounds to 1 but is not there yet.
    assert_eq!(stagger_phase(1.0, 1.0, 1e-20, 1.0), Ok(JUST_BELOW_1));
    let refused = |delay, span| stagger_phase(0.5, 1.0, delay, span).map_err(|e| e.code());
    assert_eq!(refused(0.1, 1e-39), Err("numericRepresentability"));
    assert_eq!(refused(1e39, 1.0), Err("numericRepresentability"));
}

/// The rows of `fixtures/stagger.tsv`, made by `stagger.py` beside it.
#[test]
fn a_stagger_is_the_exact_fraction_at_every_frame() {
    let mut frames = 0;
    let mut wrong = Vec::new();
    for row in include_str!("../fixtures/stagger.tsv").lines() {
        let fields: Vec<&str> = row.split('\t').collect();
        let [length, delay, span, index, begins, ends, digest] = fields[..] else {
            panic!("{row}");
        };
        let number = |text: &str| text.parse::<f64>().unwrap();
        let length: u32 = length.parse().unwrap();
        let values: Vec<f64> = (0..length)
            .map(|at| f64::from(at) / f64::from(length))
            .map(|phase| stagger_phase(phase, number(index), number(delay), number(span)).unwrap())
            .collect();
        frames += values.len();
        let first = |bound: f64| {
            values
                .iter()
                .position(|v| *v >= bound)
                .unwrap_or(values.len())
        };
        let bytes: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
        if [first(0.0), first(1.0)].map(|at| at.to_string()) != [begins, ends]
            || sha256_hex(&bytes) != digest
        {
            wrong.push(row);
        }
    }
    assert_eq!(frames, 4390);
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn the_range_of_a_stagger_is_what_its_corners_give() {
    let range = |phase, index, delay, span| stagger_range([phase, index, delay, span]);
    assert_eq!(
        range([0.0, 1.0], [0.0, 3.0], [0.1, 0.1], [0.7, 0.7]),
        Ok([-3.0 / 7.0, 10.0 / 7.0])
    );
    // A shorter span takes both ends further out.
    assert_eq!(
        range([-1.0, 1.0], [0.0, 0.0], [0.0, 0.0], [0.25, 0.5]),
        Ok([-4.0, 4.0])
    );
    let refused = range([0.0, 1.0], [0.0, 1.0], [0.0, 0.1], [1e-39, 1.0]);
    assert_eq!(
        refused.map_err(|e| e.code()),
        Err("numericRepresentability")
    );
}
