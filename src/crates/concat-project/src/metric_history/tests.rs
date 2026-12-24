use super::*;

const T1: i64 = 1_723_000_000;
const T2: i64 = 1_723_003_600;

fn field(name: &str, value: InputValue) -> FieldInput {
    FieldInput {
        name: name.to_owned(),
        value,
    }
}

fn capture(
    account: &str,
    post: &str,
    window: Window,
    source: &str,
    captured_at: Option<i64>,
    fields: Vec<FieldInput>,
) -> Capture {
    Capture {
        account: account.to_owned(),
        post: post.to_owned(),
        window,
        source: source.to_owned(),
        captured_at,
        fields,
    }
}

fn missing_why(state: &State) -> &'static str {
    match state {
        State::Missing(missing) => {
            assert!(!missing.why.is_empty(), "a missing value names its reason");
            missing.why
        }
        other => panic!("expected Missing, got {other:?}"),
    }
}

fn observed(state: &State) -> Observed {
    match state {
        State::Observed(value) => value.clone(),
        other => panic!("expected Observed, got {other:?}"),
    }
}

// spectra-scenario: metric-history / A prefilled share is missing
#[test]
fn a_prefilled_share_is_missing_not_observed_zero() {
    let mut history = History::default();
    let changed = history
        .import(&capture(
            "acct-a",
            "42",
            Window::Lifetime,
            "ak-export",
            Some(T1),
            vec![field("shares", InputValue::Prefilled(0))],
        ))
        .unwrap();
    assert!(changed);
    let series = history
        .series("acct-a", "42", Metric::Shares, Window::Lifetime)
        .expect("the prefilled share still records a series");
    assert_eq!(series.entries().len(), 1);
    let state = &series.entries()[0].state;
    missing_why(state);
    assert_ne!(
        *state,
        State::Observed(Observed {
            value: 0,
            source: "ak-export".into(),
            captured_at: T1,
        }),
        "a prefilled 0 must not read as a real zero"
    );
    assert_eq!(series.current_value(), None);
    assert_eq!(series.values(), Vec::<u64>::new());
}

#[test]
fn an_absent_field_is_missing_not_zero() {
    let mut history = History::default();
    history
        .import(&capture(
            "acct-a",
            "42",
            Window::Lifetime,
            "ak-export",
            Some(T1),
            vec![field("shares", InputValue::Absent)],
        ))
        .unwrap();
    let series = history
        .series("acct-a", "42", Metric::Shares, Window::Lifetime)
        .expect("an absent field records its series");
    missing_why(&series.entries()[0].state);
    assert_eq!(series.current_value(), None);
}

// spectra-scenario: metric-history / A real zero is observed
#[test]
fn a_platform_zero_is_observed() {
    let mut history = History::default();
    history
        .import(&capture(
            "acct-a",
            "42",
            Window::Lifetime,
            "platform",
            Some(T1),
            vec![field("shares", InputValue::Reported(0))],
        ))
        .unwrap();
    let series = history
        .series("acct-a", "42", Metric::Shares, Window::Lifetime)
        .expect("the reported zero records a series");
    assert_eq!(
        observed(&series.entries()[0].state),
        Observed {
            value: 0,
            source: "platform".into(),
            captured_at: T1,
        }
    );
    assert_eq!(series.current_value(), Some(0));
    assert_eq!(series.values(), vec![0]);
}

// spectra-scenario: metric-history / Two captures are both kept
// spectra-scenario: metric-history / Two captures are both kept / A correction
#[test]
fn two_captures_are_both_kept_and_the_latest_is_15() {
    let mut history = History::default();
    for (value, at) in [(12, T1), (15, T2)] {
        assert!(
            history
                .import(&capture(
                    "acct-a",
                    "42",
                    Window::Hours(72),
                    "platform",
                    Some(at),
                    vec![field("likes", InputValue::Reported(value))],
                ))
                .unwrap()
        );
    }
    let series = history
        .series("acct-a", "42", Metric::Likes, Window::Hours(72))
        .expect("both captures record one series");
    assert_eq!(
        series.entries().len(),
        2,
        "the later capture must not erase the earlier"
    );
    assert_eq!(series.values(), vec![12, 15]);
    assert_eq!(series.current_value(), Some(15));
    let latest = series.latest().expect("a latest capture");
    assert_eq!(observed(&latest.state).value, 15);
    assert_eq!(observed(&latest.state).captured_at, T2);
    assert_eq!(
        observed(&series.entries()[0].state).value,
        12,
        "the first capture is kept as it was"
    );
    assert_eq!(
        history.window_state("acct-a", "42", Metric::Likes, Window::Hours(72)),
        State::Observed(Observed {
            value: 15,
            source: "platform".into(),
            captured_at: T2,
        })
    );
}

// spectra-scenario: metric-history / An unknown field survives
#[test]
fn an_unknown_field_survives_with_its_value() {
    // The documented old-name table is exactly the platform field set.
    for (name, metric) in [
        ("views", Metric::Views),
        ("likes", Metric::Likes),
        ("replies", Metric::Replies),
        ("reposts", Metric::Reposts),
        ("quotes", Metric::Quotes),
        ("shares", Metric::Shares),
    ] {
        assert_eq!(Metric::from_old_name(name), Some(metric), "{name}");
        assert_eq!(metric.old_name(), name);
    }
    assert_eq!(Metric::from_old_name("futureCount"), None);
    assert_eq!(Metric::from_old_name("likeCount"), None);

    let mut history = History::default();
    history
        .import(&capture(
            "acct-a",
            "42",
            Window::Lifetime,
            "ak-export",
            Some(T1),
            vec![
                field("likes", InputValue::Reported(3)),
                field("futureCount", InputValue::Reported(7)),
                field("note", InputValue::Text("pinned".into())),
            ],
        ))
        .unwrap();
    let residual = history.residual("acct-a", "42");
    let kept: Vec<(&str, &ResidualValue)> = residual
        .iter()
        .map(|(key, value)| (key.field.as_str(), *value))
        .collect();
    assert_eq!(
        kept,
        vec![
            ("futureCount", &ResidualValue::Count(7)),
            ("note", &ResidualValue::Text("pinned".to_owned())),
        ],
        "unknown fields are kept, in deterministic order, never dropped"
    );
    assert_eq!(
        history
            .series("acct-a", "42", Metric::Likes, Window::Lifetime)
            .expect("the known field still records")
            .current_value(),
        Some(3)
    );
}

// spectra-scenario: metric-history / Same post id, two accounts
#[test]
fn same_post_id_under_two_accounts_is_two_histories() {
    let mut history = History::default();
    for (account, value) in [("acct-a", 12), ("acct-b", 99)] {
        assert!(
            history
                .import(&capture(
                    account,
                    "42",
                    Window::Lifetime,
                    "platform",
                    Some(T1),
                    vec![field("likes", InputValue::Reported(value))],
                ))
                .unwrap()
        );
    }
    assert_eq!(history.len(), 2);
    assert_eq!(
        history
            .series("acct-a", "42", Metric::Likes, Window::Lifetime)
            .expect("account A's history")
            .current_value(),
        Some(12)
    );
    assert_eq!(
        history
            .series("acct-b", "42", Metric::Likes, Window::Lifetime)
            .expect("account B's history")
            .current_value(),
        Some(99)
    );
}

// spectra-scenario: metric-history / Lifetime is not a window
#[test]
fn a_lifetime_total_does_not_fill_a_window() {
    let mut history = History::default();
    history
        .import(&capture(
            "acct-a",
            "42",
            Window::Lifetime,
            "platform",
            Some(T1),
            vec![field("likes", InputValue::Reported(5_000))],
        ))
        .unwrap();
    // The lifetime value is kept where it belongs...
    assert_eq!(
        history
            .series("acct-a", "42", Metric::Likes, Window::Lifetime)
            .expect("the lifetime series")
            .current_value(),
        Some(5_000)
    );
    // ...and never placed in the 72-hour window.
    assert!(
        history
            .series("acct-a", "42", Metric::Likes, Window::Hours(72))
            .is_none()
    );
    missing_why(&history.window_state("acct-a", "42", Metric::Likes, Window::Hours(72)));
}

#[test]
fn a_window_value_without_a_capture_time_is_missing() {
    let mut history = History::default();
    history
        .import(&capture(
            "acct-a",
            "42",
            Window::Hours(72),
            "ak-export",
            None,
            vec![field("likes", InputValue::Reported(10))],
        ))
        .unwrap();
    let series = history
        .series("acct-a", "42", Metric::Likes, Window::Hours(72))
        .expect("the timeless window capture records its series");
    missing_why(&series.entries()[0].state);
    assert_eq!(series.current_value(), None);
    assert_eq!(series.values(), Vec::<u64>::new());
}

#[test]
fn a_carried_value_is_not_a_fresh_observation() {
    let mut history = History::default();
    history
        .import(&capture(
            "acct-a",
            "42",
            Window::Lifetime,
            "platform",
            Some(T1),
            vec![field("likes", InputValue::Reported(12))],
        ))
        .unwrap();
    let from = history
        .series("acct-a", "42", Metric::Likes, Window::Lifetime)
        .expect("the observed series")
        .entries()[0]
        .capture_ref()
        .expect("an observed entry names its capture");
    assert_eq!(
        from,
        CaptureRef {
            account: "acct-a".into(),
            post: "42".into(),
            metric: Metric::Likes,
            window: Window::Lifetime,
            source: "platform".into(),
            captured_at: T1,
        }
    );
    history
        .import(&capture(
            "acct-a",
            "42",
            Window::Lifetime,
            "ak-export",
            Some(T2),
            vec![field("likes", InputValue::CarriedFrom(from.clone()))],
        ))
        .unwrap();
    let series = history
        .series("acct-a", "42", Metric::Likes, Window::Lifetime)
        .expect("the carried capture records in the same series");
    assert_eq!(series.entries().len(), 2);
    assert_eq!(
        series.entries()[1].state,
        State::Carried(Carried { from }),
        "the carried capture points at the entry it came from"
    );
    assert_eq!(series.values(), vec![12], "carried is not re-observed");
    assert_eq!(
        series.current_value(),
        None,
        "a carried latest is not a fresh current value"
    );
}

// spectra-scenario: metric-history / A replay is equal
#[test]
fn a_replay_is_equal_regardless_of_import_order() {
    let captures = vec![
        capture(
            "acct-a",
            "42",
            Window::Hours(72),
            "platform",
            Some(T2),
            vec![
                field("likes", InputValue::Reported(15)),
                field("futureCount", InputValue::Reported(7)),
            ],
        ),
        capture(
            "acct-a",
            "42",
            Window::Hours(72),
            "platform",
            Some(T1),
            vec![field("likes", InputValue::Reported(12))],
        ),
        capture(
            "acct-b",
            "42",
            Window::Lifetime,
            "ak-export",
            None,
            vec![field("shares", InputValue::Prefilled(0))],
        ),
    ];
    let mut forward = History::default();
    for item in &captures {
        assert!(forward.import(item).unwrap());
    }
    let mut reversed = History::default();
    for item in captures.iter().rev() {
        assert!(reversed.import(item).unwrap());
    }
    assert_eq!(forward, reversed, "the same export read twice is equal");
    // Entries are ordered by time, not by arrival.
    let series = forward
        .series("acct-a", "42", Metric::Likes, Window::Hours(72))
        .expect("the likes series");
    assert_eq!(series.values(), vec![12, 15]);
    // An exact replay changes nothing.
    assert_eq!(forward.import(&captures[0]), Ok(false));
    assert_eq!(forward, reversed);
}

#[test]
fn an_invalid_capture_is_refused_before_anything_is_recorded() {
    let mut history = History::default();
    let cases: Vec<(Capture, Refused)> = vec![
        (
            capture(
                "  ",
                "42",
                Window::Lifetime,
                "platform",
                Some(T1),
                vec![field("likes", InputValue::Reported(1))],
            ),
            Refused::BlankAccount,
        ),
        (
            capture(
                "acct-a",
                "",
                Window::Lifetime,
                "platform",
                Some(T1),
                vec![field("likes", InputValue::Reported(1))],
            ),
            Refused::BlankPost,
        ),
        (
            capture(
                "acct-a",
                "42",
                Window::Lifetime,
                " ",
                Some(T1),
                vec![field("likes", InputValue::Reported(1))],
            ),
            Refused::BlankSource,
        ),
        (
            capture(
                "acct-a",
                "42",
                Window::Lifetime,
                "platform",
                Some(0),
                vec![field("likes", InputValue::Reported(1))],
            ),
            Refused::BadCaptureTime,
        ),
        (
            capture(
                "acct-a",
                "42",
                Window::Lifetime,
                "platform",
                Some(-1),
                vec![field("likes", InputValue::Reported(1))],
            ),
            Refused::BadCaptureTime,
        ),
        (
            capture(
                "acct-a",
                "42",
                Window::Hours(0),
                "platform",
                Some(T1),
                vec![field("likes", InputValue::Reported(1))],
            ),
            Refused::BadWindow,
        ),
        (
            capture(
                "acct-a",
                "42",
                Window::Lifetime,
                "platform",
                Some(T1),
                vec![field("", InputValue::Reported(1))],
            ),
            Refused::BlankFieldName,
        ),
        (
            capture(
                "acct-a",
                "42",
                Window::Lifetime,
                "platform",
                Some(T1),
                vec![field(
                    "likes",
                    InputValue::CarriedFrom(CaptureRef {
                        account: " ".into(),
                        post: "42".into(),
                        metric: Metric::Likes,
                        window: Window::Lifetime,
                        source: "platform".into(),
                        captured_at: 0,
                    }),
                )],
            ),
            Refused::BadCarriedFrom,
        ),
    ];
    for (broken, reason) in cases {
        assert_eq!(history.import(&broken), Err(reason), "{broken:?}");
        assert!(history.is_empty(), "a refused capture records nothing");
    }
    assert_eq!(history.len(), 0);
}
