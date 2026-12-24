use super::*;

fn size(width: u32, height: u32) -> PlaybackSize {
    PlaybackSize { width, height }
}

fn material(role: &str, present: bool) -> MaterialRole {
    MaterialRole {
        role: role.into(),
        present,
    }
}

/// 2 materials × 5 styles × 3 sizes, one fixed duration.
fn request(budget: u64) -> VariantRequest {
    VariantRequest {
        seed: 42,
        materials: vec![material("hero", true), material("broll", true)],
        styles: (0..5).map(|i| format!("style-{i}")).collect(),
        sizes: vec![size(1920, 1080), size(1080, 1920), size(1080, 1080)],
        duration_ms: 5000,
        budget,
        revoked: false,
    }
}

// spectra-scenario: variant-sets / Thirty fits, ten does not
// spectra-scenario: variant-sets / Thirty fits, ten does not / The product
#[test]
fn thirty_fits_and_ten_is_refused_with_zero_candidates() {
    assert_eq!(checked_product(2, 5, 3), Some(30));

    let set = build(&request(30)).expect("30 fits a budget of 30");
    assert_eq!(set.product, 30);
    assert_eq!(set.budget, 30);
    assert_eq!(set.candidates.len(), 30);

    // The refusal reports the numbers and produces no set at all:
    // zero candidates were made and zero work was started.
    assert_eq!(
        build(&request(10)),
        Err(Refusal::OverBudget {
            product: 30,
            budget: 10
        })
    );
    assert_eq!(
        Batch::start(&request(10)).err(),
        Some(Refusal::OverBudget {
            product: 30,
            budget: 10
        })
    );
}

// spectra-scenario: variant-sets / Reordering changes nothing
#[test]
fn reordering_the_input_changes_no_identity() {
    let first = build(&request(30)).expect("fits");

    assert_eq!(first.candidates.len(), 30);
    let mut shuffled = request(30);
    shuffled.materials.reverse();
    shuffled.styles.reverse();
    shuffled.sizes.reverse();
    let second = build(&shuffled).expect("fits");

    assert_eq!(first, second);
    let first_ids: Vec<&str> = first.candidates.iter().map(|c| c.id.as_str()).collect();
    let second_ids: Vec<&str> = second.candidates.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(first_ids, second_ids);
    for candidate in &first.candidates {
        let paired = second
            .candidates
            .iter()
            .find(|other| other.id == candidate.id)
            .expect("each candidate pairs one to one");
        assert_eq!(paired.material_role, candidate.material_role);
        assert_eq!(paired.style, candidate.style);
        assert_eq!(paired.size, candidate.size);
        assert_eq!(paired.duration_ms, candidate.duration_ms);
        assert!(
            candidate.id.starts_with("variant-v1/42/") && !candidate.id.contains(".mp4"),
            "identity is the canonical tuple, no file name: {}",
            candidate.id
        );
    }
}

// spectra-scenario: variant-sets / A cancelled batch delivers nothing
#[test]
fn a_cancelled_batch_delivers_no_late_result() {
    let mut batch = Batch::start(&request(30)).expect("starts");
    batch.cancel();
    assert!(batch.cancelled());
    assert!(
        !batch.resources_returned(),
        "resources are not returned early"
    );
    assert_eq!(batch.finish(), None, "the late result is not delivered");
    assert!(batch.resources_returned(), "drained work returns them now");
    assert_eq!(batch.finish(), None);
}

#[test]
fn a_revoked_batch_after_start_delivers_no_late_result() {
    let mut batch = Batch::start(&request(30)).expect("starts");
    batch.revoke();
    assert!(batch.revoked());
    assert!(!batch.resources_returned());
    assert_eq!(batch.finish(), None);
    assert!(batch.resources_returned());
}

#[test]
fn a_finished_batch_delivers_its_set_once() {
    let mut batch = Batch::start(&request(30)).expect("starts");
    let set = batch.finish().expect("delivered");
    assert_eq!(set.candidates.len(), 30);
    assert_eq!(batch.finish(), None, "nothing is delivered twice");
}

// spectra-scenario: variant-sets / One missing material
#[test]
fn one_missing_material_isolates_only_its_candidates() {
    let mut req = request(30);
    req.materials[1].present = false;

    let set = build(&req).expect("the set is still produced");
    assert_eq!(set.product, 30);
    assert_eq!(set.candidates.len(), 30);

    let missing: Vec<&Candidate> = set.candidates.iter().filter(|c| !c.covered).collect();
    assert_eq!(missing.len(), 15);
    assert!(missing.iter().all(|c| c.material_role == "broll"));
    let kept: Vec<&Candidate> = set.candidates.iter().filter(|c| c.covered).collect();
    assert_eq!(kept.len(), 15);
    assert!(kept.iter().all(|c| c.material_role == "hero"));

    assert_eq!(
        set.exceptions,
        vec![Exception::MissingMaterial {
            role: "broll".into(),
            candidates: 15,
        }]
    );
    // Every style/size group still has its hero representative.
    assert_eq!(set.previews.len(), 15);
    assert!(set.uncovered_groups.is_empty());
}

// spectra-scenario: variant-sets / A preview is not a verification
#[test]
fn a_preview_is_not_a_verification() {
    let set = build(&request(30)).expect("fits");

    assert_eq!(set.previews.len(), 15, "one per style × size");
    for style in (0..5).map(|i| format!("style-{i}")) {
        for size in [size(1920, 1080), size(1080, 1920), size(1080, 1080)] {
            assert_eq!(
                set.previews
                    .iter()
                    .filter(|p| p.style == style && p.size == size)
                    .count(),
                1,
                "one representative for {style} at {size:?}"
            );
        }
    }
    for preview in &set.previews {
        assert!(!preview.verified);
        assert!(
            set.candidates
                .iter()
                .any(|c| c.id == preview.candidate_id && c.covered)
        );
    }
    assert!(
        set.candidates.iter().all(|c| !c.verified),
        "no candidate is reported verified"
    );
}

#[test]
fn groups_without_a_covered_candidate_are_listed_uncovered() {
    let mut req = request(30);
    for material in &mut req.materials {
        material.present = false;
    }

    let set = build(&req).expect("produced, all uncovered");
    assert!(set.previews.is_empty());
    assert_eq!(set.uncovered_groups.len(), 15);
    assert!(set.candidates.iter().all(|c| !c.covered));
    assert_eq!(set.exceptions.len(), 2);
    for group in &set.uncovered_groups {
        assert_eq!(group.candidate_ids.len(), 2);
    }
}

#[test]
fn overflow_and_whole_batch_revocation_start_nothing() {
    assert_eq!(checked_product(usize::MAX, 2, 1), None);
    assert_eq!(checked_product(2, 5, 3), Some(30));

    let mut req = request(30);
    req.revoked = true;
    assert_eq!(
        build(&req),
        Err(Refusal::Revoked {
            product: 30,
            budget: 30
        })
    );
    assert_eq!(
        Batch::start(&req).err(),
        Some(Refusal::Revoked {
            product: 30,
            budget: 30
        })
    );
}

// spectra-scenario: variant-sets / Nothing is submitted
#[test]
fn nothing_is_submitted_and_the_same_input_repeats() {
    let first = build(&request(30)).expect("fits");
    let second = build(&request(30)).expect("fits");
    assert_eq!(first, second, "same input, equal output");

    // The whole answer is candidates plus preview requests; the set
    // carries no project, service or export handle by construction.
    let previews: Vec<&PreviewRequest> = first.previews.iter().collect();
    assert_eq!(previews.len(), 15);
    let mut ids: Vec<&str> = first.candidates.iter().map(|c| c.id.as_str()).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), 30, "identities are unique");
}
