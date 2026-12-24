//! That a value worked out at a sample is held to what its input takes.
//! Validation proves that every one fits, so none of this is reached by a
//! definition that was accepted.

use super::*;
use crate::modules::{Numbers, parse_definition, scalar_inputs};
use crate::visual_runtime::evaluate::fits;
use crate::visual_runtime::prepare::Does;
use serde_json::json;

fn taken(kind: &str, input: &str) -> Numbers {
    let found = scalar_inputs(kind).find(|(name, _)| *name == input);
    found.unwrap_or_else(|| panic!("{kind} takes no {input}")).1
}

#[test]
fn each_bound_of_an_input_is_checked_beside_the_value_that_meets_it() {
    let below = |value: f64| value.next_down();
    let above = |value: f64| value.next_up();
    let cases = [
        // At least 2, and at most 60.
        ("effect.motionBlur", "length", 2.0, below(2.0), "2 or more"),
        (
            "effect.motionBlur",
            "length",
            60.0,
            above(60.0),
            "60 or less",
        ),
        // Above 0, which 0 is not.
        ("picture.shapeMask", "width", above(0.0), 0.0, "above 0"),
        ("picture.shapeMask", "width", 1.0, -1.0, "above 0"),
        ("phase.stagger", "index", 2.0, 2.5, "a whole number"),
        ("phase.stagger", "index", 0.0, -1.0, "0 or more"),
    ];
    for (kind, input, fine, wrong, why) in cases {
        let numbers = taken(kind, input);
        assert_eq!(fits(fine, &numbers), Ok(fine), "{kind} {input}");
        let refused = fits(wrong, &numbers).unwrap_err();
        assert_eq!(refused.code(), "invalidValue", "{refused}");
        let message = refused.to_string();
        assert!(
            message.starts_with(&format!("{wrong:?} is not ")),
            "{message}"
        );
        assert!(message.contains(why), "{message}");
    }
    // Whatever an input takes, it is a number: here any is, or a whole one.
    for (kind, input) in [("picture.place", "positionX"), ("phase.stagger", "index")] {
        let numbers = taken(kind, input);
        assert_eq!(fits(1e300, &numbers), Ok(1e300));
        for wrong in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let refused = fits(wrong, &numbers).unwrap_err();
            assert_eq!(refused.code(), "numericRepresentability", "{refused}");
        }
    }
}

/// Content `[0, 1)` at normal speed.
fn one_second() -> Envelope2 {
    let [start, end] = [wt(0, 1), wt(1, 1)].map(WireTime);
    let record = ClockRecord {
        record_version: 2,
        numeric_version: NUMERIC_VERSION.to_owned(),
        content_span: WireInterval { start, end },
        duration: end,
        map: ClockMap::RateRational {
            rate: WireRatio(ratio(1, 1)),
        },
    };
    let digest = record.digest();
    Envelope2 {
        format_version: 2,
        root_ref: RecordRef {
            record_version: 2,
            digest: digest.clone(),
        },
        legacy_records: serde_json::Map::new(),
        records128: BTreeMap::from([(digest, record)]),
    }
}

/// A picture that fades in, whose curve is swapped, once it is prepared, for
/// one that goes on to `most`.
fn fading_to(most: f64) -> Prepared {
    let out = |node: &str| json!({"kind": "nodeOutput", "node": node, "port": "value"});
    let px = |value: f64| json!({"kind": "literalScalar", "value": value, "unit": "px"});
    let key = |at: f64| json!({"at": at, "value": at, "ease": {"tag": "linear"}});
    let side = json!({"kind": "literal", "value": 10});
    let root = json!({"schemaVersion": 1, "surfaces": [{"id": "s", "width": side, "height": side}],
        "nodes": [
            {"kind": "surface.input", "id": "surf", "version": 1, "surfaceId": "s"},
            {"kind": "shape.rectangle", "id": "rect", "version": 1, "surfaceId": "s", "inputs": {
                "surface": out("surf"), "x": px(0.0), "y": px(0.0), "width": px(9.0), "height": px(9.0),
                "fill": {"kind": "literalColor", "rgba": [1, 0, 0, 1]}}},
            {"kind": "scalar.curve", "id": "fade", "version": 2, "unit": "unitless",
                "keys": [key(0.0), key(1.0)], "inputs": {}},
            {"kind": "picture.opacity", "id": "dim", "version": 1, "inputs": {
                "picture": out("rect"), "amount": out("fade")}}],
        "outputs": [{"id": "pic", "node": "dim", "port": "value",
            "ty": {"kind": "picture", "surfaceId": "s"}}]});
    let context = SampleContext {
        profile: PROFILE_V3.to_owned(),
        output: "pic".to_owned(),
        bindings: BTreeMap::new(),
        seed: 0,
        caller_placement: wt(0, 1),
        playback_map: one_second(),
        output_rate: ratio(4, 1),
        max_temporal_error: default_temporal_error(),
        extent: [10, 10],
    };
    let limits = Limits::default();
    let root = parse_definition(&root.to_string(), &limits).unwrap();
    let mut made = Prepared::new(context, &root, &BTreeMap::new(), Vec::new(), &limits).unwrap();
    for step in made.steps.iter_mut().flatten() {
        if let Does::Curve(curve) = &mut step.does {
            let mut other = ResolvedCurve::clone(curve);
            other.keys[1].value = most;
            *curve = Arc::new(other);
        }
    }
    made
}

#[test]
fn a_value_that_does_not_fit_is_refused_where_it_is_used() {
    let shown = |most, n| {
        let made = fading_to(most).sample(n);
        made.map(|sample| sample.unwrap().evaluated.len())
            .map_err(|e| (e.code(), e.to_string()))
    };
    // At frame 2, half way, the curve is at half of what it goes to.
    assert_eq!(shown(1.0, 2), Ok(3));
    assert_eq!(
        shown(3.0, 0),
        Ok(3),
        "what it is at another frame does not matter"
    );
    let (code, message) = shown(3.0, 2).unwrap_err();
    assert_eq!(code, "invalidValue");
    assert_eq!(
        message,
        "sample 2: node dim: input amount: 1.5 is not a value proven to be 1 or less"
    );
    let (code, message) = shown(f64::INFINITY, 3).unwrap_err();
    assert_eq!(
        code, "invalidValue",
        "the key table is checked before: {message}"
    );
    assert!(
        message.starts_with("sample 3: node fade: inputs phase 0.75: "),
        "{message}"
    );
}
