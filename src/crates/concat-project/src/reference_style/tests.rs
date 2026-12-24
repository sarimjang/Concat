use super::*;

fn access() -> ReferenceAccess<'static> {
    ReferenceAccess {
        source: "licensed-sample-reel-7",
        rights: "owner licence: study aggregates only",
    }
}

fn material<'a>(
    series: &'a [MeasuredSeries<'a>],
    transitions: &'a [TransitionObservation],
    inferences: &'a [Inference<'a>],
) -> ReferenceMaterial<'a> {
    ReferenceMaterial {
        access: access(),
        series,
        transitions,
        inferences,
        limitations: &["one reference"],
        counterexamples: &["a nine-second opening shot"],
    }
}

const NO_SERIES: &[MeasuredSeries<'_>] = &[];
const NO_TRANSITIONS: &[TransitionObservation] = &[];
const NO_INFERENCES: &[Inference<'_>] = &[];

// spectra-scenario: reference-style-profiles / No rights, no study
#[test]
fn no_rights_no_study() {
    let mut rightsless = access();
    rightsless.rights = "  ";
    let refused = ReferenceMaterial {
        access: rightsless,
        ..material(NO_SERIES, NO_TRANSITIONS, NO_INFERENCES)
    };
    assert_eq!(summarise(&refused), Err(StyleError::MissingRights));

    let mut sourceless = access();
    sourceless.source = "";
    let refused = ReferenceMaterial {
        access: sourceless,
        ..material(NO_SERIES, NO_TRANSITIONS, NO_INFERENCES)
    };
    assert_eq!(summarise(&refused), Err(StyleError::MissingSource));
}

// spectra-scenario: reference-style-profiles / A transition that is only guessed
#[test]
fn unobservable_transition_is_not_measured() {
    let transitions = [TransitionObservation {
        kind: None,
        observed: false,
    }];
    let profile =
        summarise(&material(NO_SERIES, &transitions, NO_INFERENCES)).expect("authorised study");
    let transition = profile
        .feature(FeatureKind::Transition)
        .expect("transition feature");
    assert_ne!(transition.basis, Basis::Measured);
    assert_eq!(transition.basis, Basis::Unknown);
    assert_eq!(transition.sample_count, 0);
    assert_eq!(transition.unknown_count, 1);
    assert!(transition.transition_counts.is_empty());
    assert_eq!(transition.median, None, "missing is never zero");
}

// spectra-scenario: reference-style-profiles / A transition that is only guessed
#[test]
fn guessed_transition_stays_inferred_next_to_unknown() {
    let transitions = [TransitionObservation {
        kind: None,
        observed: false,
    }];
    let inferences = [Inference {
        kind: FeatureKind::Transition,
        label: "soft dissolve",
        reason: "brightness ramps across the cut in the caller's notes",
        confidence: 0.4,
    }];
    let profile =
        summarise(&material(NO_SERIES, &transitions, &inferences)).expect("authorised study");
    assert_eq!(
        profile
            .feature(FeatureKind::Transition)
            .expect("feature")
            .basis,
        Basis::Unknown
    );
    let guess = profile
        .features()
        .iter()
        .find(|feature| feature.kind == FeatureKind::Transition && feature.basis == Basis::Inferred)
        .expect("the guess stays a transition feature, inferred");
    assert_eq!(guess.basis, Basis::Inferred);
    assert_eq!(guess.label.as_deref(), Some("soft dissolve"));
    assert_eq!(guess.confidence, Some(0.4));
}

// spectra-scenario: reference-style-profiles / Ten shots are ten shots
// spectra-scenario: reference-style-profiles / Ten shots are ten shots / A median from ten shots
#[test]
fn ten_shots_report_their_distribution_and_nothing_more() {
    let lengths = [1.0, 1.0, 2.0, 2.0, 1.0, 1.0, 2.0, 2.0, 1.0, 2.0];
    let series = [MeasuredSeries {
        kind: FeatureKind::ShotLength,
        unit: "seconds",
        samples: &lengths,
    }];
    let profile =
        summarise(&material(&series, NO_TRANSITIONS, NO_INFERENCES)).expect("authorised study");
    let shots = profile
        .feature(FeatureKind::ShotLength)
        .expect("shot-length feature");
    assert_eq!(shots.basis, Basis::Measured);
    assert_eq!(shots.sample_count, 10);
    assert_eq!(shots.min, Some(1.0));
    assert_eq!(shots.median, Some(1.5));
    assert_eq!(shots.max, Some(2.0));
    assert_eq!(profile.scope(), ReferenceScope::SingleReference);
    assert_eq!(profile.reference_count(), 1);
    assert!(!profile.claims_general_style());
    assert!(!profile.claims_audience_preference());
}

// spectra-scenario: reference-style-profiles / No sequence is returned
#[test]
fn the_profile_is_not_a_template() {
    let lengths = [2.0, 1.0, 2.0, 1.0];
    let series = [MeasuredSeries {
        kind: FeatureKind::ShotLength,
        unit: "seconds",
        samples: &lengths,
    }];
    let forward =
        summarise(&material(&series, NO_TRANSITIONS, NO_INFERENCES)).expect("authorised study");
    let shuffled_lengths = [1.0, 2.0, 1.0, 2.0];
    let shuffled_series = [MeasuredSeries {
        kind: FeatureKind::ShotLength,
        unit: "seconds",
        samples: &shuffled_lengths,
    }];
    let shuffled = summarise(&material(&shuffled_series, NO_TRANSITIONS, NO_INFERENCES))
        .expect("authorised study");
    // Only the distribution survives: input order cannot be replayed.
    assert_eq!(forward, shuffled);
    let shots = forward
        .feature(FeatureKind::ShotLength)
        .expect("shot-length feature");
    assert_eq!(shots.sample_count, 4);
    assert_eq!(shots.max, Some(2.0));
}

// spectra-scenario: reference-style-profiles / Measured and inferred are separate
#[test]
fn missing_series_are_unknown_never_zero() {
    let profile =
        summarise(&material(NO_SERIES, NO_TRANSITIONS, NO_INFERENCES)).expect("authorised study");
    for kind in [
        FeatureKind::ShotLength,
        FeatureKind::Rhythm,
        FeatureKind::Motion,
        FeatureKind::Composition,
        FeatureKind::Colour,
        FeatureKind::Sound,
        FeatureKind::Transition,
    ] {
        let feature = profile.feature(kind).expect("every kind is reported");
        assert_eq!(feature.basis, Basis::Unknown, "{kind:?}");
        assert_eq!(feature.sample_count, 0, "{kind:?}");
        assert_eq!(feature.min, None, "{kind:?}");
        assert_eq!(feature.median, None, "{kind:?}");
        assert_eq!(feature.max, None, "{kind:?}");
    }
    assert_eq!(profile.source(), "licensed-sample-reel-7");
    assert_eq!(profile.rights(), "owner licence: study aggregates only");
    assert_eq!(profile.limitations(), ["one reference"]);
    assert_eq!(profile.counterexamples(), ["a nine-second opening shot"]);
}

// spectra-scenario: reference-style-profiles / An old profile is not reused
#[test]
fn same_input_same_profile_and_old_versions_refused() {
    let lengths = [1.0, 2.0, 3.0];
    let series = [MeasuredSeries {
        kind: FeatureKind::ShotLength,
        unit: "seconds",
        samples: &lengths,
    }];
    let first =
        summarise(&material(&series, NO_TRANSITIONS, NO_INFERENCES)).expect("authorised study");
    let second =
        summarise(&material(&series, NO_TRANSITIONS, NO_INFERENCES)).expect("authorised study");
    assert_eq!(first, second);
    assert_eq!(first.version(), PROFILE_VERSION);
    assert_eq!(ensure_current(&first), Ok(()));

    assert_eq!(
        summarise_versioned(&material(&series, NO_TRANSITIONS, NO_INFERENCES), 0),
        Err(StyleError::VersionMismatch {
            expected: PROFILE_VERSION,
            found: 0,
        })
    );

    let mut stale = first.clone();
    stale.version = 0;
    assert_eq!(
        ensure_current(&stale),
        Err(StyleError::VersionMismatch {
            expected: PROFILE_VERSION,
            found: 0,
        })
    );
}

#[test]
fn measured_transitions_are_counted_and_unknowns_kept_apart() {
    let transitions = [
        TransitionObservation {
            kind: Some(TransitionKind::Cut),
            observed: true,
        },
        TransitionObservation {
            kind: Some(TransitionKind::CrossFade),
            observed: true,
        },
        TransitionObservation {
            kind: Some(TransitionKind::Cut),
            observed: true,
        },
        TransitionObservation {
            kind: None,
            observed: false,
        },
    ];
    let profile =
        summarise(&material(NO_SERIES, &transitions, NO_INFERENCES)).expect("authorised study");
    let transition = profile
        .feature(FeatureKind::Transition)
        .expect("transition feature");
    assert_eq!(transition.basis, Basis::Measured);
    assert_eq!(transition.sample_count, 3);
    assert_eq!(transition.unknown_count, 1);
    assert_eq!(
        transition.transition_counts,
        vec![(TransitionKind::Cut, 2), (TransitionKind::CrossFade, 1),]
    );
}

#[test]
fn median_of_extreme_samples_stays_finite() {
    let extremes = [f64::MAX, f64::MAX];
    let series = [MeasuredSeries {
        kind: FeatureKind::Colour,
        unit: "caller units",
        samples: &extremes,
    }];
    let profile =
        summarise(&material(&series, NO_TRANSITIONS, NO_INFERENCES)).expect("authorised study");
    let colour = profile
        .feature(FeatureKind::Colour)
        .expect("colour feature");
    assert_eq!(colour.median, Some(f64::MAX));

    let opposed = [f64::MIN, f64::MAX];
    let series = [MeasuredSeries {
        kind: FeatureKind::Colour,
        unit: "caller units",
        samples: &opposed,
    }];
    let profile =
        summarise(&material(&series, NO_TRANSITIONS, NO_INFERENCES)).expect("authorised study");
    let colour = profile
        .feature(FeatureKind::Colour)
        .expect("colour feature");
    assert_eq!(colour.median, Some(0.0));
}

#[test]
fn invalid_samples_and_inferences_are_refused() {
    let bad_lengths = [1.0, f64::NAN];
    let series = [MeasuredSeries {
        kind: FeatureKind::ShotLength,
        unit: "seconds",
        samples: &bad_lengths,
    }];
    assert_eq!(
        summarise(&material(&series, NO_TRANSITIONS, NO_INFERENCES)),
        Err(StyleError::InvalidSample {
            kind: FeatureKind::ShotLength,
        })
    );
    let zero_length = [0.0];
    let series = [MeasuredSeries {
        kind: FeatureKind::ShotLength,
        unit: "seconds",
        samples: &zero_length,
    }];
    assert!(summarise(&material(&series, NO_TRANSITIONS, NO_INFERENCES)).is_err());

    let inferences = [Inference {
        kind: FeatureKind::StyleIntent,
        label: "brisk",
        reason: "   ",
        confidence: 0.5,
    }];
    assert_eq!(
        summarise(&material(NO_SERIES, NO_TRANSITIONS, &inferences)),
        Err(StyleError::InvalidInference)
    );
    let inferences = [Inference {
        kind: FeatureKind::StyleIntent,
        label: "brisk",
        reason: "short median shot",
        confidence: 1.5,
    }];
    assert_eq!(
        summarise(&material(NO_SERIES, NO_TRANSITIONS, &inferences)),
        Err(StyleError::InvalidInference)
    );
}
