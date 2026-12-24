//! The contained envelope policy, and transport onto it.

use super::*;

fn span(start: WideTime, end: WideTime) -> Interval {
    Interval::new(start, end).unwrap()
}

/// `n` or `n/d`, as the fixture writes numbers.
fn fraction(text: &str) -> WideTime {
    let (num, den) = text.split_once('/').unwrap_or((text, "1"));
    WideTime::from_canonical(num, den).unwrap()
}

fn flags(envelope: &Envelope) -> [bool; 3] {
    [
        envelope.floor_applied,
        envelope.parent_cap_applied,
        envelope.start_shifted,
    ]
}

/// One row of `fixtures/envelope_matrix.tsv`; `envelope_matrix.py` beside
/// it rebuilds the file from the research data.
struct Row {
    id: &'static str,
    parent: Interval,
    x: WideTime,
    y: WideTime,
    start: WideTime,
    duration: WideTime,
    /// Floor, cap and shift; absent for the legacy decimal floor.
    flags: Option<[bool; 3]>,
}

fn matrix() -> Vec<Row> {
    include_str!("../fixtures/envelope_matrix.tsv")
        .lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| {
            let cells: Vec<&'static str> = line.split('\t').collect();
            let [id, start, length, x, y, placed, duration, marks] = cells[..] else {
                panic!("not a matrix row: {line}");
            };
            let start = fraction(start);
            Row {
                id,
                parent: span(start, start.checked_add(fraction(length)).unwrap()),
                x: fraction(x),
                y: fraction(y),
                start: fraction(placed),
                duration: fraction(duration),
                flags: (marks != "-").then(|| {
                    let marks = marks.as_bytes();
                    [0, 1, 2].map(|i| marks[i] == b'1')
                }),
            }
        })
        .collect()
}

/// The containment arithmetic alone: how a transport arrives at x and y,
/// its projections and its other flags are not in these rows, and some of
/// them ask for an x or y no endpoint rule would produce.
// spectra-scenario: composition-evaluation / Contained module-main envelope policy
#[test]
fn exact_floor_rows_of_the_research_matrix_are_contained() {
    let nano = wt(1, 1_000_000_000);
    let rows = matrix();
    let mut checked = 0;
    for row in &rows {
        let Some(expected) = row.flags else { continue };
        let envelope = contained_envelope(row.parent, row.x, row.y).unwrap();
        assert_eq!(
            (envelope.start, envelope.duration, flags(&envelope)),
            (row.start, row.duration, expected),
            "{}",
            row.id
        );
        let end = envelope.start.checked_add(envelope.duration).unwrap();
        assert!(end <= row.parent.end(), "{} ends past its parent", row.id);
        let members = [envelope.start, end].map(|edge| {
            let around = [edge.checked_sub(nano), Ok(edge), edge.checked_add(nano)];
            around.map(|t| is_active(envelope.start, envelope.duration, t.unwrap()))
        });
        assert_eq!(
            members,
            [
                [Ok(false), Ok(true), Ok(true)],
                [Ok(true), Ok(false), Ok(false)]
            ],
            "{} membership around its start and end",
            row.id
        );
        checked += 1;
    }
    assert_eq!((checked, rows.len()), (1167, 2332));
}

// spectra-scenario: composition-evaluation / Short main and historical floor
#[test]
fn the_legacy_decimal_floor_is_not_the_exact_one() {
    let rows = matrix();
    let computed: BTreeMap<&str, (WideTime, WideTime)> = rows
        .iter()
        .map(|row| {
            let envelope = contained_envelope(row.parent, row.x, row.y).unwrap();
            (row.id, (envelope.start, envelope.duration))
        })
        .collect();
    let (mut legacy, mut own, mut paired) = (0, 0, 0);
    for row in rows.iter().filter(|row| row.flags.is_none()) {
        let recorded = (row.start, row.duration);
        let twin = row.id.replace("_legacy_decimal_", "_math_");
        legacy += 1;
        own += usize::from(computed[row.id] != recorded);
        paired += usize::from(computed[twin.as_str()] != recorded);
    }
    assert_eq!(
        (legacy, own, paired),
        (1165, 630, 630),
        "legacy rows, those the exact floor changes, and pairs that differ"
    );
}

// spectra-scenario: composition-evaluation / Wide final placement
#[test]
fn an_envelope_past_i64_keeps_its_exact_value() {
    let start = wt(3600, 1);
    let length = wt(5_333_333_333_333_333, 2_000_000_000_000_000);
    let parent = span(start, start.checked_add(length).unwrap());
    let x = wt(21_605_333_333_333_333_333, 6_000_000_000_000_000);
    assert!(x.num() > i128::from(i64::MAX));
    let envelope = contained_envelope(parent, x, x).unwrap();
    assert_eq!((envelope.start, envelope.duration), (x, wt(1, 60)));
}

// spectra-scenario: composition-evaluation / Contained module-main envelope policy
#[test]
fn envelope_flags_tell_floor_cap_and_shift_apart() {
    let seen = |length: WideTime, x: WideTime, y: WideTime| {
        let envelope = contained_envelope(span(wt(0, 1), length), x, y).unwrap();
        (envelope.start, envelope.duration, flags(&envelope))
    };
    assert_eq!(
        [
            // A request around a parent of exactly the floor.
            seen(wt(1, 60), wt(-1, 1), wt(61, 60)),
            // The same length of request from the parent's own start: capped
            // where it stands.
            seen(wt(1, 60), wt(0, 1), wt(1, 30)),
            // One that fits but hangs over the end is only moved.
            seen(wt(1, 1), wt(3, 4), wt(5, 4)),
            // A parent shorter than the floor caps the floor, not the request.
            seen(wt(1, 120), wt(0, 1), wt(0, 1)),
        ],
        [
            (wt(0, 1), wt(1, 60), [false, true, true]),
            (wt(0, 1), wt(1, 60), [false, true, false]),
            (wt(1, 2), wt(1, 2), [false, false, true]),
            (wt(0, 1), wt(1, 120), [true, false, false]),
        ],
        "floor, cap, shift; the floor is held to the parent, so the first two never meet"
    );
}

/// An operand over `[0, length)` whose content starts at 0.
fn affine(length: WideTime, rate: Ratio128) -> AffineOperand {
    AffineOperand::new(span(wt(0, 1), length), wt(0, 1), rate).unwrap()
}

// spectra-scenario: composition-evaluation / Short main and historical floor
#[test]
fn a_main_shrunk_below_the_floor_still_contains_what_it_carries() {
    // The main goes from 1/60 to 1/120 by playing at 2x.
    let (before, after) = (
        affine(wt(1, 60), ratio(1, 1)),
        affine(wt(1, 120), ratio(2, 1)),
    );
    let carried = [wt(1, 60), wt(1, 120)].map(|end| {
        let window = span(wt(0, 1), end);
        let transport = Transport::new(before, after, window, after.domain).unwrap();
        let envelope = transport.envelope();
        assert_eq!(transport.inverse(envelope.duration), Ok(end));
        (envelope.start, envelope.duration, flags(&envelope))
    });
    assert_eq!(
        carried,
        [
            (wt(0, 1), wt(1, 120), [false, false, false]),
            // The half-length one asks for 1/240 and is floored to the main.
            (wt(0, 1), wt(1, 120), [true, false, false]),
        ]
    );
}

// spectra-scenario: composition-evaluation / Complete linked transport handoff
#[test]
fn an_operand_needs_a_positive_rate() {
    let domain = span(wt(0, 1), wt(8, 1));
    assert_eq!(
        [ratio(0, 1), ratio(-2, 1), ratio(1, 2)].map(|rate| {
            AffineOperand::new(domain, wt(0, 1), rate)
                .and_then(|operand| operand.forward(wt(8, 1)))
                .map_err(|e| e.code())
        }),
        [Err("invalidValue"), Err("invalidValue"), Ok(wt(4, 1))]
    );
}

// spectra-scenario: composition-evaluation / Complete linked transport handoff
#[test]
fn transport_normalizes_a_changed_source_coverage() {
    // The main keeps content 0..4 of its old 0..8, at twice the rate.
    let (before, after) = (affine(wt(8, 1), ratio(1, 1)), affine(wt(2, 1), ratio(2, 1)));
    // Half way through the old coverage is half way through the new one,
    // content 2, shown at 1. Unnormalized, content 4 would land on 2.
    assert_eq!(transport_h0(&before, &after, wt(4, 1)), Ok(wt(1, 1)));
    assert_eq!(
        transport_h0_inverse(&before, &after, wt(1, 1)),
        Ok(wt(4, 1))
    );
}

// spectra-scenario: composition-evaluation / Complete linked transport handoff
#[test]
fn the_floor_never_stands_in_for_an_invertible_transport() {
    let (before, after) = (affine(wt(8, 1), ratio(1, 1)), affine(wt(4, 1), ratio(2, 1)));
    let build = |window: Interval| Transport::new(before, after, window, after.domain);
    // However narrow, a positive window keeps q1 past q0: floored to
    // 1/60 it still maps back to its own two ends.
    let end = wt(200_000_000_000_000_000_001, 100_000_000_000_000_000_000);
    let narrow = build(span(wt(2, 1), end)).unwrap();
    assert_eq!(narrow.envelope().duration, wt(1, 60));
    assert_eq!(
        [wt(1, 1), wt(61, 60)].map(|y| narrow.inverse(y)),
        [Ok(wt(2, 1)), Ok(end)]
    );
    // An empty or reversed one never gets as far as the floor.
    let refused = [wt(2, 1), wt(1, 1)]
        .map(|end| Interval::new(wt(2, 1), end).map_err(|e| VisualError::from(e).code()));
    assert_eq!(refused, [Err("invalidValue"); 2]);
}
