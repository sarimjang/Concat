use super::*;
use crate::release_identity::Stage;

fn release() -> Release {
    Release {
        parent: None,
        stage: Stage::Rough,
        project: 7,
        snapshot: [1; 32],
        media: [2; 32],
        transcripts: Some([3; 32]),
        goal: Some(9),
        strategy: None,
        settings: [4; 32],
        artifact: [5; 32],
    }
}

fn registry() -> Registry {
    let mut registry = Registry::default();
    assert_eq!(registry.register(42, release()), Ok(true));
    registry
}

fn assignment(field: Field, value: &str) -> Assignment {
    Assignment {
        field,
        value: value.into(),
    }
}

fn candidate() -> OccurrenceCandidate {
    OccurrenceCandidate {
        id: "occ-a".into(),
        name: "kitchen-closeup".into(),
        state: vec![
            assignment(Field::Camera, "locked-off"),
            assignment(Field::Captions, "on"),
            assignment(Field::CutPoints, "at-10s"),
            assignment(Field::Lighting, "warm-main"),
            assignment(Field::OverlayText, "5x"),
            assignment(Field::Speed, "5x"),
            assignment(Field::Voice, "host"),
        ],
    }
}

fn request() -> Request {
    Request {
        parent_key: 42,
        parent_expected: release(),
        authorized: true,
        target: Target::Name("kitchen-closeup".into()),
        changes: vec![assignment(Field::Lighting, "cold-side")],
        preserved: vec![
            Field::CutPoints,
            Field::Captions,
            Field::Voice,
            Field::Camera,
        ],
    }
}

// spectra-scenario: revision-intents / A missing preserved set is refused
#[test]
fn missing_preserved_fields_are_refused() {
    let mut incomplete = request();
    incomplete.preserved = Vec::new();
    assert_eq!(
        propose(&registry(), &[candidate()], &incomplete),
        Err(Refusal::Incomplete)
    );
}

// spectra-scenario: revision-intents / Asking twice
#[test]
fn repeated_request_yields_empty_diff() {
    let mut repeated = request();
    repeated.changes = vec![assignment(Field::Lighting, "warm-main")];
    let proposal =
        propose(&registry(), &[candidate()], &repeated).expect("a repeated request still proposes");
    assert!(proposal.diff.is_empty());
    assert!(proposal.affected.is_empty());
    assert!(proposal.recheck.is_empty());
    assert_eq!(proposal.unchanged, ALL_DEPENDENCIES.to_vec());
    // Repeating the same request again yields the same empty-diff proposal.
    assert_eq!(
        propose(&registry(), &[candidate()], &repeated),
        Ok(proposal)
    );
}

// spectra-scenario: revision-intents / An ambiguous name is not the first match
#[test]
fn same_name_ambiguity_never_takes_the_first_candidate() {
    let first = candidate();
    let mut second = candidate();
    second.id = "occ-b".into();
    second.state = vec![assignment(Field::Lighting, "warm-main")];
    assert_eq!(
        propose(&registry(), &[first, second], &request()),
        Err(Refusal::Ambiguous)
    );
}

// spectra-scenario: revision-intents / Hidden instance
#[test]
fn unauthorised_is_indistinguishable_from_missing_parent() {
    let mut unauthorised = request();
    unauthorised.authorized = false;
    let mut missing_parent = request();
    missing_parent.parent_key = 999;
    missing_parent.parent_expected = release();
    let candidates = [candidate()];
    assert_eq!(
        propose(&registry(), &candidates, &unauthorised),
        Err(Refusal::Unknown)
    );
    assert_eq!(
        propose(&registry(), &candidates, &unauthorised),
        propose(&registry(), &candidates, &missing_parent)
    );
    // An unknown parent and an unknown occurrence read the same way.
    let mut missing_occurrence = request();
    missing_occurrence.target = Target::Id("occ-z".into());
    assert_eq!(
        propose(&registry(), &candidates, &missing_occurrence),
        Err(Refusal::Unknown)
    );
}

// spectra-scenario: revision-intents / One bad item refuses the batch
// spectra-scenario: revision-intents / A changed parent is recomputed
#[test]
fn stale_parent_version_refuses_the_whole_batch() {
    let mut stale = request();
    stale.parent_expected = Release {
        project: 8,
        ..release()
    };
    stale.changes = vec![
        assignment(Field::Lighting, "cold-side"),
        assignment(Field::Speed, "3x"),
        assignment(Field::OverlayText, "3x"),
    ];
    assert_eq!(
        propose(&registry(), &[candidate()], &stale),
        Err(Refusal::VersionMismatch)
    );
}

// spectra-scenario: revision-intents / A change that moves a preserved caption
#[test]
fn changing_a_preserved_field_refuses_the_whole_batch() {
    let mut conflicting = request();
    conflicting.changes = vec![
        assignment(Field::Lighting, "cold-side"),
        assignment(Field::CutPoints, "at-12s"),
    ];
    let candidates = [candidate()];
    let before = candidates[0].clone();
    assert_eq!(
        propose(&registry(), &candidates, &conflicting),
        Err(Refusal::Conflict)
    );
    assert_eq!(candidates[0], before);
}

#[test]
fn setting_one_field_twice_conflicts_but_exact_duplicates_dedupe() {
    let mut conflicting = request();
    conflicting.changes = vec![
        assignment(Field::Speed, "3x"),
        assignment(Field::Speed, "2x"),
    ];
    assert_eq!(
        propose(&registry(), &[candidate()], &conflicting),
        Err(Refusal::Conflict)
    );

    let mut duplicated = request();
    duplicated.changes = vec![
        assignment(Field::Speed, "3x"),
        assignment(Field::Speed, "3x"),
    ];
    let proposal = propose(&registry(), &[candidate()], &duplicated).expect("dedupe");
    assert_eq!(proposal.diff.len(), 1);
    assert_eq!(proposal.changes, vec![assignment(Field::Speed, "3x")]);
}

// spectra-scenario: revision-intents / A change that moves a preserved caption / Light does not move the cut
#[test]
fn only_the_affected_dependencies_are_listed() {
    let mut speed_only = request();
    speed_only.changes = vec![assignment(Field::Speed, "3x")];
    let proposal = propose(&registry(), &[candidate()], &speed_only).expect("proposal");
    assert_eq!(proposal.parent_key, 42);
    assert_eq!(proposal.parent, release());
    assert_eq!(proposal.occurrence, "occ-a");
    assert_eq!(
        proposal.diff,
        vec![DiffEntry {
            field: Field::Speed,
            from: Some("5x".into()),
            to: "3x".into(),
        }]
    );
    assert_eq!(
        proposal.affected,
        vec![
            Dependency::RenderCheck,
            Dependency::SpeedLabel,
            Dependency::Timing,
        ]
    );
    assert_eq!(proposal.recheck, proposal.affected);
    assert_eq!(
        proposal.unchanged,
        vec![Dependency::Captions, Dependency::Voice]
    );
    assert_eq!(
        proposal.preserved,
        vec![
            Field::Camera,
            Field::Captions,
            Field::CutPoints,
            Field::Voice
        ]
    );
    for field in &proposal.preserved {
        assert!(!proposal.diff.iter().any(|entry| entry.field == *field));
    }
}

#[test]
fn an_id_target_distinguishes_instances_sharing_a_name() {
    let mut sibling = candidate();
    sibling.id = "occ-b".into();
    let mut by_id = request();
    by_id.target = Target::Id("occ-b".into());
    let proposal = propose(&registry(), &[candidate(), sibling], &by_id).expect("proposal");
    assert_eq!(proposal.occurrence, "occ-b");
    assert_eq!(proposal.diff.len(), 1);
    assert_eq!(proposal.diff[0].field, Field::Lighting);
}

#[test]
fn preserved_field_the_occurrence_does_not_hold_is_incomplete() {
    let mut bare = candidate();
    bare.state = vec![assignment(Field::Lighting, "warm-main")];
    assert_eq!(
        propose(&registry(), &[bare], &request()),
        Err(Refusal::Incomplete)
    );
}

#[test]
fn empty_changes_are_incomplete() {
    let mut no_changes = request();
    no_changes.changes = Vec::new();
    assert_eq!(
        propose(&registry(), &[candidate()], &no_changes),
        Err(Refusal::Incomplete)
    );
}

#[test]
fn order_of_inputs_does_not_change_the_proposal() {
    let mut shuffled = request();
    shuffled.changes = vec![
        assignment(Field::Speed, "3x"),
        assignment(Field::Lighting, "cold-side"),
    ];
    shuffled.preserved = vec![
        Field::Voice,
        Field::Camera,
        Field::Captions,
        Field::CutPoints,
    ];
    let mut ordered = request();
    ordered.changes = vec![
        assignment(Field::Lighting, "cold-side"),
        assignment(Field::Speed, "3x"),
    ];
    let mut other_candidate = candidate();
    other_candidate.state.reverse();
    assert_eq!(
        propose(&registry(), &[candidate()], &ordered),
        propose(&registry(), &[other_candidate], &shuffled)
    );
}

#[test]
fn proposing_changes_nothing() {
    let candidates = [candidate()];
    let registry = registry();
    let before_candidates = candidates.clone();
    let before_release = registry.get(42).copied();
    propose(&registry, &candidates, &request()).expect("proposal");
    assert_eq!(candidates, before_candidates);
    assert_eq!(registry.get(42).copied(), before_release);
}
