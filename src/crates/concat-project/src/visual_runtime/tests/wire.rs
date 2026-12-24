//! The JSON form of wide time.

use super::*;

const MAX_TEXT: &str = "170141183460469231731687303715884105727";

// spectra-scenario: composition-evaluation / Wide final placement
#[test]
fn time_and_ratio_share_one_canonical_object() {
    for (json, num, den) in [
        (r#"{"num":"1","den":"3"}"#.to_owned(), 1, 3),
        (r#"{"num":"-7","den":"3"}"#.to_owned(), -7, 3),
        (r#"{"num":"0","den":"1"}"#.to_owned(), 0, 1),
        (
            format!(r#"{{"num":"-{MAX_TEXT}","den":"1"}}"#),
            -i128::MAX,
            1,
        ),
        (format!(r#"{{"num":"1","den":"{MAX_TEXT}"}}"#), 1, i128::MAX),
    ] {
        let time: WireTime = serde_json::from_str(&json).unwrap();
        let rate: WireRatio = serde_json::from_str(&json).unwrap();
        assert_eq!(
            (time, rate),
            (WireTime(wt(num, den)), WireRatio(ratio(num, den)))
        );
        assert_eq!(serde_json::to_string(&time).unwrap(), json);
        assert_eq!(serde_json::to_string(&rate).unwrap(), json);
    }
}

#[test]
fn anything_but_the_canonical_object_is_refused() {
    let accepted: Vec<&str> = [
        r#"{"num":"+1","den":"3"}"#,
        r#"{"num":" 1","den":"3"}"#,
        r#"{"num":"1","den":"3 "}"#,
        r#"{"num":"01","den":"3"}"#,
        r#"{"num":"1","den":"03"}"#,
        r#"{"num":"1e3","den":"3"}"#,
        r#"{"num":"-0","den":"1"}"#,
        r#"{"num":"0","den":"3"}"#,
        r#"{"num":"2","den":"4"}"#,
        r#"{"num":"1","den":"0"}"#,
        r#"{"num":"1","den":"-3"}"#,
        r#"{"num":"","den":"3"}"#,
        r#"{"num":"170141183460469231731687303715884105728","den":"1"}"#,
        r#"{"num":"1","den":"170141183460469231731687303715884105728"}"#,
        r#"{"num":"-170141183460469231731687303715884105728","den":"1"}"#,
        r#"{"num":1,"den":"3"}"#,
        r#"{"num":"1","den":3}"#,
        r#"{"num":null,"den":"3"}"#,
        r#"{"num":"1"}"#,
        r#"{"den":"3"}"#,
        r#"{"num":"1","den":"3","unit":"s"}"#,
        r#"{"num":"1","num":"1","den":"3"}"#,
        r#"{"num":"1","den":"3","den":"3"}"#,
        r#""1/3""#,
        r#"["1","3"]"#,
        "0.5",
        "null",
    ]
    .into_iter()
    .filter(|json| {
        serde_json::from_str::<WireTime>(json).is_ok()
            || serde_json::from_str::<WireRatio>(json).is_ok()
    })
    .collect();
    assert!(accepted.is_empty(), "wrongly accepted: {accepted:?}");
}

#[test]
fn a_refusal_quotes_only_the_start_of_long_input() {
    let long = "9".repeat(100_000);
    for json in [
        format!(r#""{long}""#),
        format!(r#"{{"{long}":"1"}}"#),
        format!(r#"{{"num":"{long}","den":"1"}}"#),
        format!(r#"{{"num":["{long}"],"den":"1"}}"#),
        format!(r#"{{"num":{{"{long}":1}},"den":"1"}}"#),
    ] {
        let refused = serde_json::from_str::<WireTime>(&json).unwrap_err();
        let message = refused.to_string();
        assert!(message.len() < 200, "{} bytes", message.len());
    }
    let unknown = serde_json::from_str::<WireTime>(r#"{"nmu":"1","den":"1"}"#).unwrap_err();
    assert!(unknown.to_string().contains("nmu"), "{unknown}");
}
