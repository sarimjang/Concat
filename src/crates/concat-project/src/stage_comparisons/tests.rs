use super::*;
use crate::release_identity::Stage;
use crate::render_checks::Status;

fn digest(value: u8) -> Digest {
    [value; 32]
}

fn release(project: u64, artifact: u8) -> Release {
    Release {
        parent: None,
        stage: Stage::Delivery,
        project,
        snapshot: digest(1),
        media: digest(2),
        transcripts: None,
        goal: None,
        strategy: None,
        settings: digest(3),
        artifact: digest(artifact),
    }
}

fn stage(key: u64, rel: Release) -> StageInput {
    StageInput {
        key,
        release: rel,
        verified: true,
        blind_votes: None,
        technical: None,
        cost_seconds: None,
        cost_bytes: None,
        environment: None,
        failures: Vec::new(),
        order: Vec::new(),
        length_seconds: None,
        causal_evidence: Vec::new(),
    }
}

fn registry_with(entries: &[(u64, Release)]) -> Registry {
    let mut registry = Registry::default();
    for (key, rel) in entries {
        registry.register(*key, *rel).unwrap();
    }
    registry
}

// spectra-scenario: edit-stage-comparisons / Same artifact is not a preference
#[test]
fn same_artifact_digest_compares_empty_without_preference() {
    let a = stage(10, release(7, 5));
    let mut b = stage(11, release(7, 5));
    b.blind_votes = Some(9);
    let registry = registry_with(&[(10, a.release), (11, b.release)]);
    let comparison = compare(&registry, &a, &b).unwrap();
    assert!(comparison.empty, "same digest must compare empty");
    assert_eq!(comparison.preference.more_preferred_key, None);
    assert_eq!(comparison.preference.first, None);
    assert_eq!(comparison.preference.second, None);
    assert!(comparison.differences.is_empty());
    assert!(!comparison.publishable());
}

// spectra-scenario: edit-stage-comparisons / Another project is refused
#[test]
fn stage_from_another_project_is_refused() {
    let a = stage(10, release(7, 5));
    let b = stage(11, release(8, 6));
    let registry = registry_with(&[(10, a.release), (11, b.release)]);
    assert_eq!(compare(&registry, &a, &b), Err(Error::DifferentProject));
    assert_eq!(compare(&registry, &b, &a), Err(Error::DifferentProject));
}

#[test]
fn unverified_or_unregistered_stage_is_refused() {
    let a = stage(10, release(7, 5));
    let mut unverified = stage(11, release(7, 6));
    unverified.verified = false;
    let registry = registry_with(&[(10, a.release), (11, unverified.release)]);
    assert_eq!(compare(&registry, &a, &unverified), Err(Error::Unverified));

    let unknown = stage(12, release(7, 7));
    assert_eq!(compare(&registry, &a, &unknown), Err(Error::UnknownRelease));

    let mut forged = stage(11, release(7, 9));
    forged.verified = true;
    assert_eq!(
        compare(&registry, &a, &forged),
        Err(Error::IdentityMismatch)
    );
}

// spectra-scenario: edit-stage-comparisons / A technical block is not a winner
#[test]
fn technical_block_with_higher_preference_declares_no_single_winner() {
    let mut a = stage(10, release(7, 5));
    a.technical = Some(Status::Blocked);
    a.blind_votes = Some(12);
    let mut b = stage(11, release(7, 6));
    b.technical = Some(Status::Matched);
    b.blind_votes = Some(3);
    let registry = registry_with(&[(10, a.release), (11, b.release)]);
    let comparison = compare(&registry, &a, &b).unwrap();
    // Preference stays only inside its own part.
    assert_eq!(comparison.preference.more_preferred_key, Some(10));
    // The technical block is still reported, undiluted by preference.
    assert_eq!(comparison.technical.first, Some(Status::Blocked));
    assert_eq!(comparison.technical.second, Some(Status::Matched));
    // And nothing here declares a single winner or publishable stage.
    assert!(!comparison.publishable());
    assert!(!comparison.empty);
}

// spectra-scenario: edit-stage-comparisons / A technical block is not a winner / Two stages, two lengths
#[test]
fn cost_example_shows_10_and_8_seconds_with_parts_separate() {
    let mut a = stage(10, release(7, 5));
    a.cost_seconds = Some(10.0);
    a.environment = Some("bench".into());
    a.technical = Some(Status::Failed);
    let mut b = stage(11, release(7, 6));
    b.cost_seconds = Some(8.0);
    b.environment = Some("bench".into());
    b.technical = Some(Status::Matched);
    let registry = registry_with(&[(10, a.release), (11, b.release)]);
    let comparison = compare(&registry, &b, &a).unwrap();
    // Fixed stage order: key 10 first regardless of argument order.
    assert_eq!(comparison.first.key, 10);
    assert_eq!(comparison.cost.first.seconds, Measurement::Measured(10.0));
    assert_eq!(comparison.cost.second.seconds, Measurement::Measured(8.0));
    assert!(comparison.cost.comparable);
    // Preference and technical parts stay separate from cost.
    assert_eq!(comparison.preference.more_preferred_key, None);
    assert_eq!(comparison.technical.first, Some(Status::Failed));
    assert_eq!(comparison.technical.second, Some(Status::Matched));
}

#[test]
fn missing_cost_is_unknown_never_zero() {
    let a = stage(10, release(7, 5));
    let mut b = stage(11, release(7, 6));
    b.cost_bytes = Some(0);
    let registry = registry_with(&[(10, a.release), (11, b.release)]);
    let comparison = compare(&registry, &a, &b).unwrap();
    assert_eq!(comparison.cost.first.seconds, Measurement::Unknown);
    assert_eq!(comparison.cost.first.bytes, Measurement::Unknown);
    assert_eq!(comparison.cost.second.seconds, Measurement::Unknown);
    // A measured zero stays a measured zero, distinct from Unknown.
    assert_eq!(comparison.cost.second.bytes, Measurement::Measured(0));

    // Different recorded environments are not comparable.
    let mut c = stage(10, release(7, 5));
    c.cost_seconds = Some(1.0);
    c.environment = Some("machine-a".into());
    let mut d = stage(11, release(7, 6));
    d.cost_seconds = Some(2.0);
    d.environment = Some("machine-b".into());
    let comparison = compare(&registry, &c, &d).unwrap();
    assert!(!comparison.cost.comparable);
}

// spectra-scenario: edit-stage-comparisons / Order is not cause
#[test]
fn order_and_length_difference_without_causal_evidence_is_only_observed() {
    let mut a = stage(10, release(7, 5));
    a.order = vec!["intro".into(), "body".into()];
    a.length_seconds = Some(12.0);
    let mut b = stage(11, release(7, 6));
    b.order = vec!["body".into(), "intro".into()];
    b.length_seconds = Some(9.0);
    let registry = registry_with(&[(10, a.release), (11, b.release)]);
    let comparison = compare(&registry, &a, &b).unwrap();
    assert_eq!(comparison.differences.len(), 2);
    let order = &comparison.differences[0];
    assert_eq!(order.kind, "order");
    assert_eq!(order.attribution, Attribution::Observed);
    let length = &comparison.differences[1];
    assert_eq!(length.kind, "length");
    assert_eq!(length.first, "12");
    assert_eq!(length.second, "9");
    assert_eq!(
        length.attribution,
        Attribution::Observed,
        "no causal evidence: order must not be claimed to cause length"
    );
}

#[test]
fn difference_with_causal_evidence_may_be_attributed() {
    let mut a = stage(10, release(7, 5));
    a.order = vec!["intro".into()];
    a.length_seconds = Some(12.0);
    let mut b = stage(11, release(7, 6));
    b.order = vec!["body".into()];
    b.length_seconds = Some(9.0);
    b.causal_evidence = vec!["controlled: only order changed".into()];
    let registry = registry_with(&[(10, a.release), (11, b.release)]);
    let comparison = compare(&registry, &a, &b).unwrap();
    assert_eq!(comparison.differences.len(), 2);
    for difference in &comparison.differences {
        assert_eq!(
            difference.attribution,
            Attribution::Attributed("controlled: only order changed".into())
        );
    }
}

// spectra-scenario: edit-stage-comparisons / A replay keeps the failure
#[test]
fn replay_is_equal_and_failed_report_is_kept() {
    let mut a = stage(10, release(7, 5));
    a.failures = vec!["privacy-proof-missing".into()];
    a.technical = Some(Status::Blocked);
    let b = stage(11, release(7, 6));
    let registry = registry_with(&[(10, a.release), (11, b.release)]);
    let first = compare(&registry, &a, &b).unwrap();
    let second = compare(&registry, &a, &b).unwrap();
    assert_eq!(first, second, "same input must give the same result");
    assert_eq!(first, compare(&registry, &b, &a).unwrap());
    // The failed stage's original report is retained verbatim.
    assert_eq!(
        first.first.failures,
        vec!["privacy-proof-missing".to_owned()]
    );
    assert_eq!(
        first.failures.first,
        vec!["privacy-proof-missing".to_owned()]
    );
    assert!(first.failures.second.is_empty());
    assert!(!first.publishable());
}
