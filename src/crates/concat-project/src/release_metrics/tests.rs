use super::*;

const T1: i64 = 1_723_000_000;
const T2: i64 = 1_723_003_600;

fn window_24h() -> MetricWindow {
    MetricWindow {
        span: Window::Hours(24),
        denominator: Denominator::Views,
        traffic: Traffic::Organic,
    }
}

fn report() -> Report {
    Report {
        authorised: true,
        release: Some(7),
        account: "acct-a".to_owned(),
        post: "42".to_owned(),
        window: window_24h(),
        captured_at: T1,
        source: "platform".to_owned(),
        values: vec![(Metric::Views, ReportValue::Reported(1_000))],
        whole_video_average: None,
        retention_curve: None,
    }
}

fn likes(value: u64) -> Vec<(Metric, ReportValue)> {
    vec![(Metric::Likes, ReportValue::Reported(value))]
}

// spectra-scenario: release-metrics / The same snapshot twice is one
#[test]
fn the_same_snapshot_twice_is_one() {
    let mut metrics = ReleaseMetrics::default();
    assert_eq!(metrics.import(&report()), Ok(true));
    assert_eq!(metrics.import(&report()), Ok(false));
    assert_eq!(metrics.len(), 1);
    assert_eq!(
        metrics.snapshots()[0].value(Metric::Views),
        MetricState::Known(1_000)
    );
}

// spectra-scenario: release-metrics / Only an authorised report is imported, keyed and deduplicated
#[test]
fn an_unauthorised_report_is_refused_and_records_nothing() {
    let mut metrics = ReleaseMetrics::default();
    let unauthorised = Report {
        authorised: false,
        ..report()
    };
    assert_eq!(metrics.import(&unauthorised), Err(Refused::Unauthorised));
    assert!(metrics.is_empty());
    let mut broken = report();
    broken.source = " ".to_owned();
    assert_eq!(metrics.import(&broken), Err(Refused::BlankSource));
    let mut broken = report();
    broken.window.span = Window::Hours(0);
    assert_eq!(metrics.import(&broken), Err(Refused::BadWindow));
    let mut broken = report();
    broken.captured_at = 0;
    assert_eq!(metrics.import(&broken), Err(Refused::BadCaptureTime));
    let mut broken = report();
    broken.release = Some(0);
    assert_eq!(metrics.import(&broken), Err(Refused::BadRelease));
    assert!(metrics.is_empty(), "every refusal is atomic");
}

// spectra-scenario: release-metrics / A revision keeps the old one
#[test]
fn a_revision_keeps_the_old_snapshot_and_marks_the_later_latest() {
    let mut metrics = ReleaseMetrics::default();
    for (value, at) in [(12, T1), (15, T2)] {
        let mut item = report();
        item.values = likes(value);
        item.captured_at = at;
        assert_eq!(metrics.import(&item), Ok(true));
    }
    assert_eq!(
        metrics.len(),
        2,
        "the revision must not erase the earlier snapshot"
    );
    let snapshots = metrics.snapshots();
    assert_eq!(snapshots[0].value(Metric::Likes), MetricState::Known(12));
    assert!(
        !snapshots[0].latest,
        "the earlier capture is kept as it was"
    );
    assert_eq!(snapshots[1].value(Metric::Likes), MetricState::Known(15));
    assert!(snapshots[1].latest);
    assert_eq!(snapshots[1].source, "platform", "provenance is kept");
    assert_eq!(
        metrics.value(Some(7), &window_24h(), Metric::Likes),
        MetricState::Known(15)
    );
}

// spectra-scenario: release-metrics / A 24-hour and a 7-day value are not averaged
#[test]
fn a_24_hour_and_a_7_day_value_are_not_averaged() {
    let mut metrics = ReleaseMetrics::default();
    let mut day = report();
    day.values = likes(10);
    metrics.import(&day).unwrap();
    let mut week = report();
    week.window.span = Window::Hours(168);
    week.values = likes(70);
    week.captured_at = T2;
    metrics.import(&week).unwrap();
    let both: Vec<&Snapshot> = metrics.snapshots().iter().collect();
    let refused = average_of(&both, Metric::Likes);
    assert_eq!(refused, Err(Refused::DifferentWindow));
    assert!(
        format!("{refused:?}").contains("Window"),
        "the refusal names the window: {refused:?}"
    );
    // Each window keeps its own latest value; neither fills the other.
    assert_eq!(
        metrics.value(Some(7), &window_24h(), Metric::Likes),
        MetricState::Known(10)
    );
    assert_eq!(
        metrics.value(
            Some(7),
            &MetricWindow {
                span: Window::Hours(168),
                ..window_24h()
            },
            Metric::Likes,
        ),
        MetricState::Known(70)
    );
}

#[test]
fn different_denominators_and_traffic_are_not_mixed() {
    let organic = {
        let mut item = report();
        item.values = likes(10);
        item
    };
    let paid = {
        let mut item = report();
        item.window.traffic = Traffic::Paid;
        item.values = likes(20);
        item.captured_at = T2;
        item
    };
    let mut metrics = ReleaseMetrics::default();
    metrics.import(&organic).unwrap();
    metrics.import(&paid).unwrap();
    let both: Vec<&Snapshot> = metrics.snapshots().iter().collect();
    assert_eq!(
        average_of(&both, Metric::Likes),
        Err(Refused::DifferentTraffic)
    );

    let mut other = ReleaseMetrics::default();
    let by_reach = {
        let mut item = report();
        item.window.denominator = Denominator::Reach;
        item.values = likes(30);
        item.captured_at = T2;
        item
    };
    other.import(&organic).unwrap();
    other.import(&by_reach).unwrap();
    let both: Vec<&Snapshot> = other.snapshots().iter().collect();
    assert_eq!(
        average_of(&both, Metric::Likes),
        Err(Refused::DifferentDenominator)
    );
}

// spectra-scenario: release-metrics / Completion is unknown
#[test]
fn views_only_completion_and_shares_are_unknown_not_zero() {
    let mut metrics = ReleaseMetrics::default();
    metrics.import(&report()).unwrap();
    let snapshot = &metrics.snapshots()[0];
    assert_eq!(snapshot.value(Metric::Views), MetricState::Known(1_000));
    assert_eq!(
        snapshot.value(Metric::Completion),
        MetricState::Unknown,
        "views are plays or displays, never completions"
    );
    assert_eq!(snapshot.value(Metric::Shares), MetricState::Unknown);
    assert_ne!(snapshot.value(Metric::Shares), MetricState::Known(0));
    assert_eq!(
        metrics.value(Some(7), &window_24h(), Metric::Completion),
        MetricState::Unknown
    );
}

#[test]
fn a_prefilled_zero_is_unknown_but_a_reported_zero_is_known() {
    let mut metrics = ReleaseMetrics::default();
    let prefilled = {
        let mut item = report();
        item.values = vec![(Metric::Shares, ReportValue::Prefilled(0))];
        item
    };
    metrics.import(&prefilled).unwrap();
    assert_eq!(
        metrics.snapshots()[0].value(Metric::Shares),
        MetricState::Unknown
    );
    let reported = {
        let mut item = report();
        item.values = vec![(Metric::Shares, ReportValue::Reported(0))];
        item.captured_at = T2;
        item
    };
    metrics.import(&reported).unwrap();
    assert_eq!(
        metrics.snapshots()[1].value(Metric::Shares),
        MetricState::Known(0),
        "only a source-reported zero is a real zero"
    );
}

// spectra-scenario: release-metrics / A whole metric is not a curve
#[test]
fn a_whole_video_average_is_not_a_per_second_curve() {
    let mut metrics = ReleaseMetrics::default();
    let whole = {
        let mut item = report();
        item.whole_video_average = Some(42);
        item
    };
    metrics.import(&whole).unwrap();
    assert_eq!(
        per_second_retention(&metrics.snapshots()[0]),
        Err(Refused::WholeVideoOnly)
    );
    let curved = {
        let mut item = report();
        item.retention_curve = Some(vec![100, 80, 55]);
        item.captured_at = T2;
        item
    };
    metrics.import(&curved).unwrap();
    assert_eq!(
        per_second_retention(&metrics.snapshots()[1]),
        Ok([100, 80, 55].as_slice()),
        "only an explicitly supplied per-second curve is a curve"
    );
}

// spectra-scenario: release-metrics / Two sources disagree
#[test]
fn two_sources_disagreeing_in_one_window_are_both_kept_for_review() {
    let mut metrics = ReleaseMetrics::default();
    for (source, value) in [("platform", 12), ("local-report", 15)] {
        let mut item = report();
        item.source = source.to_owned();
        item.values = likes(value);
        metrics.import(&item).unwrap();
    }
    assert_eq!(metrics.len(), 2, "neither source is silently chosen");
    let snapshots = metrics.snapshots();
    let kept: Vec<(&str, MetricState)> = snapshots
        .iter()
        .map(|s| (s.source.as_str(), s.value(Metric::Likes)))
        .collect();
    assert_eq!(
        kept,
        vec![
            ("local-report", MetricState::Known(15)),
            ("platform", MetricState::Known(12)),
        ],
        "both sources and values survive, in source order"
    );
    assert!(snapshots.iter().all(|s| s.needs_review));
    assert_eq!(
        metrics.value(Some(7), &window_24h(), Metric::Likes),
        MetricState::Unknown,
        "a conflicted window has no chosen current value"
    );
}

// spectra-scenario: release-metrics / Removal is reported
#[test]
fn removing_an_account_is_reported_and_keeps_the_rest() {
    let mut metrics = ReleaseMetrics::default();
    for at in [T1, T2] {
        let mut item = report();
        item.values = vec![
            (Metric::Views, ReportValue::Reported(100)),
            (Metric::Likes, ReportValue::Reported(10)),
        ];
        item.captured_at = at;
        metrics.import(&item).unwrap();
    }
    let mut kept_item = report();
    kept_item.account = "acct-b".to_owned();
    metrics.import(&kept_item).unwrap();

    let removed = metrics.remove_account("acct-a").unwrap();
    assert_eq!(removed.account, "acct-a");
    assert_eq!(removed.removed_snapshots, 2);
    assert_eq!(
        removed.removed_derived_samples, 4,
        "two known values from each of the two removed snapshots"
    );
    assert_eq!(removed.kept_snapshots, 1);
    assert_eq!(removed.kept_accounts, vec!["acct-b".to_owned()]);
    assert_eq!(metrics.len(), 1);
    assert_eq!(metrics.snapshots()[0].account, "acct-b");
    assert_eq!(
        metrics.value(Some(7), &window_24h(), Metric::Views),
        MetricState::Known(1_000)
    );

    let again = metrics.remove_account("acct-a").unwrap();
    assert_eq!(again.removed_snapshots, 0);
    assert_eq!(again.kept_snapshots, 1);
    assert_eq!(metrics.remove_account(" "), Err(Refused::BlankAccount));
}

// spectra-scenario: release-metrics / No bound artifact, no edit result
#[test]
fn an_unbound_post_is_for_a_topic_not_for_an_edit_result() {
    let mut metrics = ReleaseMetrics::default();
    let unbound = {
        let mut item = report();
        item.release = None;
        item
    };
    metrics.import(&unbound).unwrap();
    assert!(!metrics.snapshots()[0].is_bound());
    assert!(metrics.edit_results().is_empty());
    assert_eq!(metrics.topic_pool().len(), 1);
    assert_eq!(metrics.topic_pool()[0].post, "42");

    metrics.import(&report()).unwrap();
    assert_eq!(metrics.edit_results().len(), 1);
    assert!(metrics.edit_results()[0].is_bound());
    assert_eq!(
        metrics.topic_pool().len(),
        1,
        "the bound post joins no topic pool"
    );
}

// spectra-scenario: release-metrics / A replay is equal
#[test]
fn a_replay_is_equal_regardless_of_import_order() {
    let mut second = report();
    second.values = likes(15);
    second.captured_at = T2;
    let mut other_account = report();
    other_account.account = "acct-b".to_owned();
    let items = [report(), second, other_account];

    let mut forward = ReleaseMetrics::default();
    for item in &items {
        assert_eq!(forward.import(item), Ok(true));
    }
    let mut reversed = ReleaseMetrics::default();
    for item in items.iter().rev() {
        assert_eq!(reversed.import(item), Ok(true));
    }
    assert_eq!(
        forward, reversed,
        "the same reports imported twice are equal"
    );
    assert_eq!(forward.import(&items[0]), Ok(false));
    assert_eq!(forward, reversed);
    // Fixed order: release, window, capture time, source.
    let order: Vec<(u64, i64, &str)> = forward
        .snapshots()
        .iter()
        .map(|s| (s.release.unwrap_or(0), s.captured_at, s.source.as_str()))
        .collect();
    assert_eq!(
        order,
        vec![
            (7, T1, "platform"),
            (7, T1, "platform"),
            (7, T2, "platform")
        ]
    );
    let accounts: Vec<&str> = forward
        .snapshots()
        .iter()
        .map(|s| s.account.as_str())
        .collect();
    assert_eq!(accounts, vec!["acct-a", "acct-b", "acct-a"]);
}

// spectra-scenario: release-metrics / Two sources disagree
#[test]
fn sources_disagreeing_at_different_capture_times_still_conflict() {
    let mut metrics = ReleaseMetrics::default();
    for (source, value, at) in [("platform", 12, T1), ("local-report", 15, T2)] {
        let mut item = report();
        item.source = source.to_owned();
        item.values = likes(value);
        item.captured_at = at;
        metrics.import(&item).unwrap();
    }
    assert_eq!(metrics.len(), 2, "both sources are kept");
    assert!(
        metrics.snapshots().iter().all(|s| s.needs_review),
        "conflict scope is release + window, not one capture time"
    );
    assert_eq!(
        metrics.value(Some(7), &window_24h(), Metric::Likes),
        MetricState::Unknown,
        "the later source must not be silently chosen"
    );
    let kept: Vec<MetricState> = metrics
        .snapshots()
        .iter()
        .map(|s| s.value(Metric::Likes))
        .collect();
    assert_eq!(kept, vec![MetricState::Known(12), MetricState::Known(15)]);
    let both: Vec<&Snapshot> = metrics.snapshots().iter().collect();
    assert_eq!(average_of(&both, Metric::Likes), Err(Refused::Conflicting));
}

#[test]
fn conflict_detection_is_symmetric_and_missing_is_not_a_disagreement() {
    // Disjoint metrics from two sources: neither disagrees with the other.
    let mut metrics = ReleaseMetrics::default();
    let mut by_likes = report();
    by_likes.values = likes(12);
    metrics.import(&by_likes).unwrap();
    let mut by_views = report();
    by_views.source = "local-report".to_owned();
    metrics.import(&by_views).unwrap();
    assert!(
        metrics.snapshots().iter().all(|s| !s.needs_review),
        "a metric one source lacks is not a conflicting value"
    );

    // A shared metric that differs flags both sides, whichever is checked.
    let mut metrics = ReleaseMetrics::default();
    let mut lower = report();
    lower.values = vec![
        (Metric::Views, ReportValue::Reported(100)),
        (Metric::Likes, ReportValue::Reported(12)),
    ];
    metrics.import(&lower).unwrap();
    let mut higher = report();
    higher.source = "local-report".to_owned();
    higher.values = vec![(Metric::Views, ReportValue::Reported(200))];
    metrics.import(&higher).unwrap();
    assert_eq!(metrics.snapshots().len(), 2);
    assert!(
        metrics.snapshots().iter().all(|s| s.needs_review),
        "both snapshots are marked, in both directions"
    );
}

#[test]
fn average_uses_only_the_latest_snapshot_per_key() {
    let mut metrics = ReleaseMetrics::default();
    for (post, value, at) in [("42", 10, T1), ("42", 20, T2), ("43", 40, T1)] {
        let mut item = report();
        item.post = post.to_owned();
        item.values = likes(value);
        item.captured_at = at;
        metrics.import(&item).unwrap();
    }
    let all: Vec<&Snapshot> = metrics.snapshots().iter().collect();
    assert_eq!(
        average_of(&all, Metric::Likes),
        Ok(30),
        "the superseded T1 revision of post 42 is not averaged again"
    );
    let latest42 = metrics
        .snapshots()
        .iter()
        .filter(|s| s.post == "42" && s.latest)
        .collect::<Vec<_>>();
    assert_eq!(average_of(&latest42, Metric::Likes), Ok(20));
    // The same reference twice is one sample, not two.
    let doubled = vec![latest42[0], latest42[0]];
    assert_eq!(average_of(&doubled, Metric::Likes), Ok(20));
}

#[test]
fn average_refusals_and_bad_retention_curve_are_exercised() {
    assert_eq!(average_of(&[], Metric::Likes), Err(Refused::Empty));

    let mut metrics = ReleaseMetrics::default();
    metrics.import(&report()).unwrap();
    let views_only: Vec<&Snapshot> = metrics.snapshots().iter().collect();
    assert_eq!(
        average_of(&views_only, Metric::Likes),
        Err(Refused::UnknownMetric),
        "an unprovided metric is refused, never averaged as zero"
    );

    let mut broken = report();
    broken.retention_curve = Some(Vec::new());
    broken.captured_at = T2;
    assert_eq!(metrics.import(&broken), Err(Refused::BadRetentionCurve));
    assert_eq!(metrics.len(), 1, "the refused curve records nothing");
}
