use super::*;

fn sample(id: &str) -> Sample {
    Sample {
        version: REVISION,
        id: id.to_owned(),
        format: Format::SingleVideo,
        channel: Channel::Platform,
        release: Some(7),
        operation: Some("hook".to_owned()),
        expected: Some(100),
        actual: Some(120),
        predicted: None,
        baseline: None,
        holdout: false,
        assigned: false,
        registered: false,
        consented: false,
    }
}

fn stratum(review: &Review, format: Format, channel: Channel) -> &Stratum {
    review
        .strata
        .iter()
        .find(|item| item.format == format && item.channel == channel)
        .unwrap_or_else(|| panic!("no stratum for {format:?}/{channel:?}"))
}

// spectra-scenario: outcome-reviews / No prediction fabricates an expected value
// spectra-scenario: outcome-reviews / No registered prediction, no expected value
#[test]
fn no_prediction_does_not_invent_expected() {
    let mut missing = sample("no-pred");
    missing.expected = None;
    missing.actual = Some(500);
    let mut reviews = OutcomeReviews::new();
    assert_eq!(reviews.add(&missing), Ok(true));
    let review = reviews.review();
    let item = stratum(&review, Format::SingleVideo, Channel::Platform);
    assert_eq!(item.n, 1);
    assert_eq!(item.missing_expected, 1);
    assert_eq!(item.missing_actual, 0);
    assert!(
        item.pairs.is_empty(),
        "no expected/actual pair may be fabricated: {:?}",
        item.pairs
    );
    assert_eq!(item.prediction, None);
    assert_eq!(
        item.rows,
        vec![OutcomeRow {
            sample_id: "no-pred".to_owned(),
            expected: None,
            actual: Some(500),
        }],
        "the actual outcome stays visible even with no prediction"
    );
}

// spectra-scenario: outcome-reviews / A single viral post is descriptive only
// spectra-scenario: outcome-reviews / One viral post is described
#[test]
fn single_viral_sample_is_descriptive_only() {
    let mut viral = sample("viral");
    viral.actual = Some(1_000_000);
    viral.expected = Some(10);
    viral.registered = true;
    viral.assigned = true;
    let mut reviews = OutcomeReviews::new();
    reviews.add(&viral).unwrap();
    let review = reviews.review();
    let item = stratum(&review, Format::SingleVideo, Channel::Platform);
    assert_eq!(item.pairs, vec![(10, 1_000_000)]);
    assert_eq!(item.wording, Wording::Descriptive);
    assert_eq!(review.conclusions.len(), 1);
    assert_eq!(review.conclusions[0].wording, Wording::Descriptive);
}

// spectra-scenario: outcome-reviews / High engagement without an operation is no professional rule
// spectra-scenario: outcome-reviews / Engagement is not craft
#[test]
fn high_engagement_with_missing_operation_makes_no_professional_rule() {
    let mut reviews = OutcomeReviews::new();
    for (id, actual) in [("hot-a", 900_000), ("hot-b", 800_000)] {
        let mut item = sample(id);
        item.operation = None;
        item.actual = Some(actual);
        reviews.add(&item).unwrap();
    }
    let review = reviews.review();
    assert!(
        review.professional_rules.is_empty(),
        "high engagement alone must not become a professional rule: {:?}",
        review.professional_rules
    );
    let item = stratum(&review, Format::SingleVideo, Channel::Platform);
    assert_eq!(item.missing_operation, 2);
    assert_eq!(item.wording, Wording::Descriptive);
}

#[test]
fn causal_needs_registered_assigned_multi_sample_and_otherwise_correlated() {
    let mut causal = OutcomeReviews::new();
    for (id, actual) in [("a", 120), ("b", 140)] {
        let mut item = sample(id);
        item.channel = Channel::Professional;
        item.registered = true;
        item.assigned = true;
        item.actual = Some(actual);
        causal.add(&item).unwrap();
    }
    let review = causal.review();
    let item = stratum(&review, Format::SingleVideo, Channel::Professional);
    assert_eq!(item.wording, Wording::Causal);

    let mut correlated = OutcomeReviews::new();
    for (id, actual) in [("a", 120), ("b", 140)] {
        let mut item = sample(id);
        item.channel = Channel::Professional;
        item.actual = Some(actual);
        correlated.add(&item).unwrap();
    }
    let review = correlated.review();
    let item = stratum(&review, Format::SingleVideo, Channel::Professional);
    assert_eq!(item.wording, Wording::Correlated);
    assert_eq!(item.pairs, vec![(100, 120), (100, 140)]);
}

#[test]
fn identical_repeats_without_variation_stay_descriptive() {
    let mut reviews = OutcomeReviews::new();
    for id in ["a", "b"] {
        let mut item = sample(id);
        item.registered = true;
        item.assigned = true;
        reviews.add(&item).unwrap();
    }
    let review = reviews.review();
    assert_eq!(
        stratum(&review, Format::SingleVideo, Channel::Platform).wording,
        Wording::Descriptive,
        "two identical observations show no covariation"
    );
}

#[test]
fn professional_rules_come_only_from_repeated_professional_operations() {
    let mut reviews = OutcomeReviews::new();
    for id in ["p-a", "p-b"] {
        let mut item = sample(id);
        item.channel = Channel::Professional;
        reviews.add(&item).unwrap();
    }
    // Repeated platform samples with the same operation stay platform-only.
    for id in ["x-a", "x-b"] {
        let mut item = sample(id);
        item.operation = Some("viral-hook".to_owned());
        item.actual = Some(500_000);
        reviews.add(&item).unwrap();
    }
    let review = reviews.review();
    assert_eq!(
        review.professional_rules,
        vec![RuleProposal {
            format: Format::SingleVideo,
            operation: "hook".to_owned(),
            n: 2,
        }]
    );
}

#[test]
fn strata_are_grouped_by_format_and_channel_in_fixed_order() {
    let mut reviews = OutcomeReviews::new();
    let mut mixed = sample("mixed");
    mixed.format = Format::Mixed;
    mixed.channel = Channel::Preference;
    mixed.consented = true;
    let mut text = sample("text");
    text.format = Format::Text;
    let mut image = sample("image");
    image.format = Format::Image;
    image.channel = Channel::Professional;
    for item in [&mixed, &text, &image, &sample("video")] {
        reviews.add(item).unwrap();
    }
    let review = reviews.review();
    let keys: Vec<(Format, Channel)> = review
        .strata
        .iter()
        .map(|item| (item.format, item.channel))
        .collect();
    assert_eq!(
        keys,
        vec![
            (Format::Text, Channel::Platform),
            (Format::Image, Channel::Professional),
            (Format::SingleVideo, Channel::Platform),
            (Format::Mixed, Channel::Preference),
        ]
    );
    assert_eq!(review.conclusions.len(), 4);
}

// spectra-scenario: outcome-reviews / A replay is equal
#[test]
fn same_input_in_any_order_reviews_equal_and_replay_is_one() {
    let items = [sample("a"), sample("b"), sample("c")];
    let mut forward = OutcomeReviews::new();
    for item in &items {
        assert_eq!(forward.add(item), Ok(true));
    }
    let mut reversed = OutcomeReviews::new();
    for item in items.iter().rev() {
        assert_eq!(reversed.add(item), Ok(true));
    }
    assert_eq!(forward.review(), reversed.review());
    assert_eq!(forward.add(&items[0]), Ok(false));
    assert_eq!(forward.len(), 3);
    assert_eq!(forward.review(), reversed.review());
}

#[test]
fn old_or_unknown_version_is_refused_and_records_nothing() {
    let mut reviews = OutcomeReviews::new();
    for version in [REVISION - 1, REVISION + 1, 99] {
        let mut item = sample("stale");
        item.version = version;
        assert_eq!(reviews.add(&item), Err(Refused::StaleVersion));
    }
    assert!(reviews.is_empty());
}

#[test]
fn malformed_identity_is_refused_atomically() {
    let mut reviews = OutcomeReviews::new();
    let mut blank = sample(" ");
    assert_eq!(reviews.add(&blank), Err(Refused::BlankId));
    let mut item = sample("x");
    item.operation = Some(" ".to_owned());
    assert_eq!(reviews.add(&item), Err(Refused::BadOperation));
    let mut item = sample("y");
    item.release = Some(0);
    assert_eq!(reviews.add(&item), Err(Refused::BadRelease));
    let mut item = sample("dup");
    reviews.add(&item).unwrap();
    item.actual = Some(999);
    assert_eq!(reviews.add(&item), Err(Refused::DuplicateId));
    assert_eq!(reviews.len(), 1);
    blank.id = "ok".to_owned();
    assert_eq!(reviews.add(&blank), Ok(true));
}

// spectra-scenario: outcome-reviews / A preference needs consent
#[test]
fn preference_needs_consent_and_never_enters_professional_lane() {
    let mut reviews = OutcomeReviews::new();
    let mut pro = sample("pro");
    pro.channel = Channel::Professional;
    reviews.add(&pro).unwrap();
    let mut shy = sample("pref-shy");
    shy.channel = Channel::Preference;
    assert_eq!(
        reviews.add(&shy),
        Err(Refused::MissingConsent),
        "an unconsented preference is refused at the saving boundary"
    );
    assert_eq!(reviews.len(), 1);
    let review = reviews.review();
    assert!(review.saved_preferences.is_empty());
    assert_eq!(
        stratum(&review, Format::SingleVideo, Channel::Professional).n,
        1,
        "a preference never rewrites the professional assessment"
    );

    let mut consented = sample("pref-ok");
    consented.channel = Channel::Preference;
    consented.consented = true;
    consented.operation = Some("calm-colors".to_owned());
    reviews.add(&consented).unwrap();
    let review = reviews.review();
    assert_eq!(
        review.saved_preferences,
        vec![SavedPreference {
            sample_id: "pref-ok".to_owned(),
            format: Format::SingleVideo,
            operation: Some("calm-colors".to_owned()),
        }]
    );
    assert_eq!(
        stratum(&review, Format::SingleVideo, Channel::Professional).n,
        1
    );
}

// spectra-scenario: outcome-reviews / No improvement, no prediction
#[test]
fn prediction_shows_only_when_holdout_beats_the_explicit_baseline() {
    let mut winning = OutcomeReviews::new();
    let mut item = sample("h1");
    item.holdout = true;
    item.actual = Some(100);
    item.predicted = Some(90);
    item.baseline = Some(50);
    winning.add(&item).unwrap();
    assert_eq!(
        stratum(&winning.review(), Format::SingleVideo, Channel::Platform).prediction,
        Some(PredictionSummary {
            holdout_n: 1,
            predicted_error: 10,
            baseline_error: 50,
        })
    );

    let mut losing = OutcomeReviews::new();
    let mut item = sample("h2");
    item.holdout = true;
    item.actual = Some(100);
    item.predicted = Some(10);
    item.baseline = Some(95);
    losing.add(&item).unwrap();
    assert_eq!(
        stratum(&losing.review(), Format::SingleVideo, Channel::Platform).prediction,
        None,
        "a prediction that does not beat the baseline is hidden"
    );

    let mut baseless = OutcomeReviews::new();
    let mut item = sample("h3");
    item.holdout = true;
    item.actual = Some(100);
    item.predicted = Some(99);
    baseless.add(&item).unwrap();
    assert_eq!(
        stratum(&baseless.review(), Format::SingleVideo, Channel::Platform).prediction,
        None,
        "no explicit baseline, no prediction shown"
    );
}

#[test]
fn unbound_single_video_never_enters_video_calibration() {
    let mut reviews = OutcomeReviews::new();
    for id in ["u-a", "u-b"] {
        let mut item = sample(id);
        item.release = None;
        reviews.add(&item).unwrap();
    }
    assert!(reviews.propose_calibration().is_empty());
    assert!(reviews.review().candidates.is_empty());
    assert_eq!(
        stratum(&reviews.review(), Format::SingleVideo, Channel::Platform).video_evidence,
        VideoEvidence::Insufficient
    );
}

// spectra-scenario: outcome-reviews / A retracted candidate is not used
#[test]
fn calibration_candidate_is_revocable_and_not_applied_this_round() {
    let mut reviews = OutcomeReviews::new();
    for id in ["v-a", "v-b"] {
        reviews.add(&sample(id)).unwrap();
    }
    let before = reviews.review();
    let proposed = reviews.propose_calibration();
    assert_eq!(proposed.len(), 1);
    assert_eq!(proposed[0].format, Format::SingleVideo);
    assert_eq!(proposed[0].operation, "hook");
    assert_eq!(proposed[0].n, 2);
    assert_eq!(proposed[0].status, CandidateStatus::Proposed);

    let after = reviews.review();
    assert_eq!(after.strata, before.strata, "proposing writes nothing back");
    assert_eq!(after.calibrations_applied_this_round, 0);
    assert_eq!(after.candidates, proposed);

    let id = proposed[0].id.clone();
    assert_eq!(reviews.revoke_candidate(&id), Ok(true));
    let revoked = reviews.review();
    assert_eq!(revoked.candidates.len(), 1);
    assert_eq!(revoked.candidates[0].status, CandidateStatus::Revoked);
    assert_eq!(revoked.calibrations_applied_this_round, 0);
    assert_eq!(reviews.revoke_candidate(&id), Ok(false));
    assert_eq!(reviews.revoke_candidate("nope"), Ok(false));
    assert!(
        reviews.propose_calibration().is_empty(),
        "a revoked candidate is not resurrected this round"
    );
}

// spectra-scenario: outcome-reviews / Text only is not video evidence
#[test]
fn pure_text_is_topic_observation_only_with_insufficient_video_evidence() {
    let mut reviews = OutcomeReviews::new();
    let mut text = sample("text");
    text.format = Format::Text;
    reviews.add(&text).unwrap();
    reviews.add(&sample("video")).unwrap();
    let review = reviews.review();
    let text_item = stratum(&review, Format::Text, Channel::Platform);
    assert!(text_item.topic_observation_only);
    assert_eq!(text_item.video_evidence, VideoEvidence::Insufficient);
    let video = stratum(&review, Format::SingleVideo, Channel::Platform);
    assert!(!video.topic_observation_only);
    assert_eq!(video.video_evidence, VideoEvidence::Sufficient);
    let text_conclusion = review
        .conclusions
        .iter()
        .find(|item| item.format == Format::Text)
        .unwrap();
    assert!(text_conclusion.topic_observation_only);
    assert_eq!(text_conclusion.video_evidence, VideoEvidence::Insufficient);
}

#[test]
fn pure_text_professional_repeats_make_no_rule() {
    let mut reviews = OutcomeReviews::new();
    for id in ["t-a", "t-b"] {
        let mut item = sample(id);
        item.format = Format::Text;
        item.channel = Channel::Professional;
        reviews.add(&item).unwrap();
    }
    let review = reviews.review();
    assert!(
        review.professional_rules.is_empty(),
        "pure text yields topic observations only, never an editing rule"
    );
}

#[test]
fn candidates_keep_fixed_order_and_refresh_count_across_calls() {
    let mut reviews = OutcomeReviews::new();
    for id in ["z-a", "z-b"] {
        let mut item = sample(id);
        item.operation = Some("z-op".to_owned());
        reviews.add(&item).unwrap();
    }
    assert_eq!(reviews.propose_calibration().len(), 1);
    for id in ["a-a", "a-b"] {
        let mut item = sample(id);
        item.operation = Some("a-op".to_owned());
        reviews.add(&item).unwrap();
    }
    let mut third_z = sample("z-c");
    third_z.operation = Some("z-op".to_owned());
    reviews.add(&third_z).unwrap();
    let proposed = reviews.propose_calibration();
    let ids: Vec<&str> = proposed.iter().map(|item| item.id.as_str()).collect();
    assert_eq!(ids, vec!["single-video:a-op", "single-video:z-op"]);
    assert_eq!(proposed[1].n, 3, "the count refreshes on re-proposal");
}

#[test]
fn missing_actual_is_counted_not_zero_and_forms_no_pair() {
    let mut item = sample("gap");
    item.actual = None;
    let mut reviews = OutcomeReviews::new();
    reviews.add(&item).unwrap();
    let review = reviews.review();
    let item = stratum(&review, Format::SingleVideo, Channel::Platform);
    assert_eq!(item.n, 1);
    assert_eq!(item.missing_actual, 1);
    assert_eq!(item.missing_expected, 0);
    assert!(item.pairs.is_empty());
}
