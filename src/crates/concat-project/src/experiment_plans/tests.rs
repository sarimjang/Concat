use super::*;

/// The Example registration from the spec: result-first opening, original
/// control, 72-hour window, two posts.
fn registered() -> Experiment {
    Experiment {
        version: REVISION,
        project: 8,
        hypothesis: "result first raises first-3s retention".into(),
        variable: Facet::Opening,
        control: "original".into(),
        success: "treatment first-3s retention above control".into(),
        failure: "treatment first-3s retention at or below control".into(),
        samples: 2,
        window_hours: 72,
        registered_at: 1_723_000_000,
        release: 10,
        artifact: [5; 32],
    }
}

fn outcome(source: Source) -> Outcome {
    Outcome {
        project: 8,
        metric: Metric::Views,
        source,
        window_hours: 72,
        assigned: true,
    }
}

fn not_evaluable(value: MetricValue) -> NotEvaluable {
    match value {
        MetricValue::NotEvaluable(note) => {
            assert!(!note.why.is_empty(), "an abstention names its reason");
            note
        }
        other => panic!("expected NotEvaluable, got {other:?}"),
    }
}

// spectra-scenario: experiment-plans / An incomplete registration is refused
#[test]
fn a_registration_without_a_control_is_refused() {
    let missing = Experiment {
        control: String::new(),
        ..registered()
    };
    assert_eq!(register(&missing), Err(Refused::MissingControl));
    assert_eq!(register(&registered()), Ok(()));
}

// spectra-scenario: experiment-plans / An incomplete registration is refused
#[test]
fn every_missing_registration_field_is_refused() {
    let base = registered();
    for (broken, reason) in [
        (
            Experiment {
                hypothesis: String::new(),
                ..base.clone()
            },
            Refused::MissingHypothesis,
        ),
        (
            Experiment {
                control: "  ".into(),
                ..base.clone()
            },
            Refused::MissingControl,
        ),
        (
            Experiment {
                success: String::new(),
                ..base.clone()
            },
            Refused::MissingSuccess,
        ),
        (
            Experiment {
                failure: String::new(),
                ..base.clone()
            },
            Refused::MissingFailure,
        ),
        (
            Experiment {
                samples: 0,
                ..base.clone()
            },
            Refused::MissingSample,
        ),
        (
            Experiment {
                window_hours: 0,
                ..base.clone()
            },
            Refused::MissingWindow,
        ),
        (
            Experiment {
                registered_at: 0,
                ..base.clone()
            },
            Refused::MissingRegistrationTime,
        ),
        (
            Experiment {
                registered_at: -1,
                ..base.clone()
            },
            Refused::MissingRegistrationTime,
        ),
        (
            Experiment {
                project: 0,
                ..base.clone()
            },
            Refused::MissingIdentity,
        ),
        (
            Experiment {
                release: 0,
                ..base.clone()
            },
            Refused::MissingIdentity,
        ),
        (
            Experiment {
                artifact: [0; 32],
                ..base.clone()
            },
            Refused::MissingIdentity,
        ),
    ] {
        assert_eq!(register(&broken), Err(reason), "{broken:?}");
    }
    assert_eq!(register(&base), Ok(()));
}

// spectra-scenario: experiment-plans / Music changed after registering an opening test
// spectra-scenario: experiment-plans / Music changed after registering an opening test / One variable only
#[test]
fn music_changed_after_registering_an_opening_test_needs_reregistration() {
    let experiment = registered();
    assert_eq!(experiment.variable, Facet::Opening);
    assert_eq!((experiment.window_hours, experiment.samples), (72, 2));
    assert_eq!(
        continue_with(&experiment, &[Facet::Opening, Facet::Music]),
        Err(Refused::MoreThanOneVariable)
    );
    assert_eq!(
        continue_with(&experiment, &[Facet::Music]),
        Err(Refused::MoreThanOneVariable)
    );
    assert_eq!(
        continue_with(&experiment, &[Facet::Length]),
        Err(Refused::MoreThanOneVariable)
    );
    assert_eq!(continue_with(&experiment, &[Facet::Opening]), Ok(()));
    assert_eq!(continue_with(&experiment, &[]), Ok(()));
    assert_eq!(
        continue_with(&experiment, &[Facet::Opening, Facet::Opening]),
        Ok(())
    );
}

// spectra-scenario: experiment-plans / Views are not completion
#[test]
fn views_are_not_completion() {
    let completion = completion_from_views(1200);
    assert_eq!(
        not_evaluable(completion).field,
        Metric::Completion,
        "1,200 views must not become a completion count"
    );
    assert_ne!(completion, MetricValue::Evaluable(1200));
    assert_ne!(completion, MetricValue::Evaluable(0));
    // The view count itself, measured in the window, stays a view count.
    let views = evaluate(&registered(), &outcome(Source::InWindow(1200))).unwrap();
    assert_eq!(views.value, MetricValue::Evaluable(1200));
    assert_eq!(
        not_evaluable(completion_from_views(1200)).field,
        Metric::Completion
    );
    assert_eq!(
        not_evaluable(completion_from_views(0)).field,
        Metric::Completion,
        "even zero views say nothing about completion"
    );
}

// spectra-scenario: experiment-plans / Lifetime is not a window
#[test]
fn lifetime_totals_do_not_reconstruct_the_registered_window() {
    let evaluated = evaluate(&registered(), &outcome(Source::Lifetime(5_000))).unwrap();
    assert_eq!(not_evaluable(evaluated.value).field, Metric::Views);
    assert_ne!(evaluated.value, MetricValue::Evaluable(5_000));
    assert_eq!(evaluated.wording, Wording::Descriptive);
}

#[test]
fn an_unavailable_metric_is_not_zero_but_a_window_zero_is() {
    let unavailable = evaluate(&registered(), &outcome(Source::Unavailable)).unwrap();
    assert_eq!(not_evaluable(unavailable.value).field, Metric::Views);
    assert_ne!(unavailable.value, MetricValue::Evaluable(0));
    let real_zero = evaluate(&registered(), &outcome(Source::InWindow(0))).unwrap();
    assert_eq!(real_zero.value, MetricValue::Evaluable(0));
}

// spectra-scenario: experiment-plans / An unregistered comparison is descriptive
#[test]
fn causal_wording_needs_a_registered_assigned_comparison() {
    assert_eq!(wording_for(None, true), Ok(Wording::Descriptive));
    assert_eq!(wording_for(None, false), Ok(Wording::Descriptive));
    assert_eq!(
        wording_for(Some(&registered()), false),
        Ok(Wording::Descriptive)
    );
    assert_eq!(wording_for(Some(&registered()), true), Ok(Wording::Causal));
    // An assigned but not evaluable arm describes; it does not claim a cause.
    let lifetime = evaluate(&registered(), &outcome(Source::Lifetime(42))).unwrap();
    assert_eq!(lifetime.wording, Wording::Descriptive);
    let assigned = evaluate(&registered(), &outcome(Source::InWindow(42))).unwrap();
    assert_eq!(assigned.wording, Wording::Causal);
}

#[test]
fn a_different_observation_window_is_not_the_registered_window() {
    let mut other_window = outcome(Source::InWindow(300));
    other_window.window_hours = 24;
    let evaluated = evaluate(&registered(), &other_window).unwrap();
    assert_eq!(not_evaluable(evaluated.value).field, Metric::Views);
    assert_eq!(evaluated.wording, Wording::Descriptive);
}

// spectra-scenario: experiment-plans / Another project is refused
#[test]
fn another_projects_result_is_refused() {
    let mut foreign = outcome(Source::InWindow(300));
    foreign.project = 9;
    assert_eq!(
        evaluate(&registered(), &foreign),
        Err(Refused::DifferentProject)
    );
}

#[test]
fn same_input_gives_the_same_result_and_an_old_version_is_refused() {
    let experiment = registered();
    assert_eq!(register(&experiment), register(&experiment.clone()));
    let first = evaluate(&experiment, &outcome(Source::InWindow(300)));
    let second = evaluate(&experiment.clone(), &outcome(Source::InWindow(300)));
    assert_eq!(first, second);
    for stale in [
        Experiment {
            version: 0,
            ..registered()
        },
        Experiment {
            version: REVISION - 1,
            ..registered()
        },
    ] {
        assert_eq!(register(&stale), Err(Refused::StaleVersion), "{stale:?}");
        assert_eq!(wording_for(Some(&stale), true), Err(Refused::StaleVersion));
    }
}
