use super::*;
use crate::render_checks::{Check, Display, Finding, Lane, Role};
use concat_core::{FrameRate, Rational};

fn plan(version: u32) -> PlanKey {
    PlanKey {
        id: "delivery-check".into(),
        version,
        tolerance: 4,
    }
}

fn report(id: &str, version: u32, findings: Vec<Finding>) -> Report {
    Report {
        id: id.into(),
        version,
        fps: FrameRate::from_int(10),
        duration: Some(Rational::from_int(1)),
        matrix: Some("BT709".into()),
        size: (16, 9),
        expected: 1,
        covered: [1, 1],
        findings,
        display: Display::default(),
        audio: None,
    }
}

fn finding(check: Check, status: Status) -> Finding {
    Finding {
        lane: Lane::Output,
        frame: Some(3),
        check,
        status,
    }
}

fn caption_problem() -> Finding {
    finding(Check::SafeArea, Status::Failed)
}

fn failed_versions(flow: &Flow) -> Vec<&VersionRecord> {
    flow.versions()
        .iter()
        .filter(|record| record.kind == VersionKind::Failed)
        .collect()
}

fn open_flow(id: &str, version: u32, before: &Report) -> Flow {
    Flow::open(id, version, plan(version), before)
}

// spectra-scenario: bounded-repairs / A second repair is refused
// spectra-scenario: bounded-repairs / A second repair is refused / Not reset by a new review
#[test]
fn second_repair_is_refused_even_after_new_review_and_version() {
    let before = report("render-7", 7, vec![caption_problem()]);
    let mut flow = open_flow("flow-1", 7, &before);
    let ticket = flow
        .request_repair(7, &plan(7), &Repair::for_problem(caption_problem()))
        .expect("first repair");
    // The repair does not fix the caption: still failing ends the attempt.
    let after = report("render-7-repaired", 7, vec![caption_problem()]);
    let outcome = flow
        .reverify(&ticket, 7, &plan(7), &after)
        .expect("re-verified");
    assert!(matches!(outcome, Outcome::Failed { .. }));
    assert!(flow.repair_used(), "a failed repair counts as used");

    // A new review at version 8 does not reset the count: the same flow
    // refuses a second repair whatever the latest review says.
    assert_eq!(
        flow.request_repair(8, &plan(8), &Repair::for_problem(caption_problem())),
        Err(Refusal::Exhausted)
    );
    assert_eq!(flow.versions().len(), 2, "refusal adds no version");

    // A different flow key is a different flow and may repair once.
    let mut other = open_flow("flow-2", 8, &before);
    assert!(
        other
            .request_repair(8, &plan(8), &Repair::for_problem(caption_problem()))
            .is_ok()
    );
}

// spectra-scenario: bounded-repairs / Privacy comes first
#[test]
fn privacy_blocked_hands_over_without_repair() {
    let before = report(
        "render-7",
        7,
        vec![finding(Check::Privacy, Status::Blocked), caption_problem()],
    );
    let mut flow = open_flow("flow-1", 7, &before);
    assert_eq!(
        flow.request_repair(7, &plan(7), &Repair::for_problem(caption_problem())),
        Err(Refusal::PrivacyBlocked)
    );
    assert!(!flow.repair_used(), "no repair was made");
    assert!(flow.handed_over());
    assert_eq!(flow.versions().len(), 1, "only the before version is kept");
    assert_eq!(flow.accepted(), None);
    assert!(failed_versions(&flow).is_empty());
}

// spectra-scenario: bounded-repairs / A fix that hides the result is not a fix
#[test]
fn a_fix_covering_the_result_is_not_accepted_and_the_failed_version_is_kept() {
    let before = report("render-7", 7, vec![caption_problem()]);
    let mut flow = open_flow("flow-1", 7, &before);
    let ticket = flow
        .request_repair(7, &plan(7), &Repair::for_problem(caption_problem()))
        .expect("repair issued");
    // The caption moved out of the caption problem but now covers the
    // operation result: a new failure where the result must be seen.
    let covering = finding(Check::Region(Role::Result), Status::Failed);
    let after = report("render-7-repaired", 7, vec![covering]);
    let outcome = flow
        .reverify(&ticket, 7, &plan(7), &after)
        .expect("re-verified");
    assert_eq!(
        outcome,
        Outcome::Failed {
            report_id: "render-7-repaired".into(),
            original_remains: false,
            new_findings: vec![covering],
        }
    );
    assert_eq!(flow.accepted(), None, "failure is never accepted");
    let failed = failed_versions(&flow);
    assert_eq!(failed.len(), 1, "the failed version is kept");
    assert_eq!(failed[0].snapshot.findings, vec![covering]);
    assert_eq!(failed[0].snapshot.report_id, "render-7-repaired");
    assert!(flow.handed_over());
    assert_eq!(
        flow.before().findings,
        vec![caption_problem()],
        "the before report is unchanged"
    );
    assert_eq!(
        flow.request_repair(7, &plan(7), &Repair::for_problem(caption_problem())),
        Err(Refusal::Exhausted),
        "no second repair follows a failed one"
    );
}

// spectra-scenario: bounded-repairs / Still failing ends the attempt
#[test]
fn still_failing_ends_the_attempt() {
    let before = report("render-7", 7, vec![caption_problem()]);
    let mut flow = open_flow("flow-1", 7, &before);
    let ticket = flow
        .request_repair(7, &plan(7), &Repair::for_problem(caption_problem()))
        .expect("repair issued");
    let outcome = flow
        .reverify(
            &ticket,
            7,
            &plan(7),
            &report("render-7b", 7, vec![caption_problem()]),
        )
        .expect("re-verified");
    assert_eq!(
        outcome,
        Outcome::Failed {
            report_id: "render-7b".into(),
            original_remains: true,
            new_findings: vec![],
        }
    );
    assert_eq!(flow.accepted(), None);
    assert_eq!(flow.before().report_id, "render-7");
    assert_eq!(failed_versions(&flow).len(), 1);
}

// spectra-scenario: bounded-repairs / Still failing ends the attempt
#[test]
fn a_new_problem_in_reverification_is_not_accepted() {
    let before = report("render-7", 7, vec![caption_problem()]);
    let mut flow = open_flow("flow-1", 7, &before);
    let ticket = flow
        .request_repair(7, &plan(7), &Repair::for_problem(caption_problem()))
        .expect("repair issued");
    // Original gone, but an unchecked timestamp appeared: not a pass.
    let unchecked = finding(Check::Timestamp, Status::Unchecked);
    let outcome = flow
        .reverify(
            &ticket,
            7,
            &plan(7),
            &report("render-7b", 7, vec![unchecked]),
        )
        .expect("re-verified");
    assert_eq!(
        outcome,
        Outcome::Failed {
            report_id: "render-7b".into(),
            original_remains: false,
            new_findings: vec![unchecked],
        }
    );
    assert_eq!(flow.accepted(), None);
    assert_eq!(failed_versions(&flow).len(), 1);
}

#[test]
fn a_clean_reverification_under_the_same_plan_is_accepted_once() {
    let before = report("render-7", 7, vec![caption_problem()]);
    let mut flow = open_flow("flow-1", 7, &before);
    let before_snapshot = flow.before().clone();
    let ticket = flow
        .request_repair(7, &plan(7), &Repair::for_problem(caption_problem()))
        .expect("repair issued");

    // A different plan or thresholds is not the same re-verification.
    let mut other_plan = plan(7);
    other_plan.tolerance = 9;
    assert_eq!(
        flow.reverify(&ticket, 7, &other_plan, &report("render-7b", 7, vec![])),
        Err(Refusal::PlanChanged)
    );
    assert_eq!(flow.accepted(), None);
    assert_eq!(
        flow.versions().len(),
        1,
        "refused re-verification keeps nothing"
    );

    let outcome = flow
        .reverify(&ticket, 7, &plan(7), &report("render-7b", 7, vec![]))
        .expect("re-verified");
    assert_eq!(
        outcome,
        Outcome::Accepted {
            report_id: "render-7b".into()
        }
    );
    assert_eq!(
        flow.accepted()
            .map(|record| record.snapshot.report_id.as_str()),
        Some("render-7b")
    );
    assert_eq!(flow.versions().len(), 2);
    assert_eq!(flow.versions()[0].kind, VersionKind::Before);
    assert_eq!(flow.versions()[1].kind, VersionKind::Accepted);
    assert_eq!(
        flow.before(),
        &before_snapshot,
        "the old report is kept, never recomputed"
    );
    assert!(!flow.handed_over());
}

// spectra-scenario: bounded-repairs / One accepted at most
#[test]
fn a_second_acceptance_is_refused() {
    let before = report("render-7", 7, vec![caption_problem()]);
    let mut flow = open_flow("flow-1", 7, &before);
    let ticket = flow
        .request_repair(7, &plan(7), &Repair::for_problem(caption_problem()))
        .expect("repair issued");
    flow.reverify(&ticket, 7, &plan(7), &report("render-7b", 7, vec![]))
        .expect("accepted");
    assert_eq!(
        flow.reverify(&ticket, 7, &plan(7), &report("render-7c", 7, vec![])),
        Err(Refusal::AlreadyAccepted)
    );
    assert_eq!(
        flow.versions().len(),
        2,
        "the first acceptance stands alone"
    );
    assert_eq!(
        flow.accepted()
            .map(|record| record.snapshot.report_id.as_str()),
        Some("render-7b")
    );
}

// spectra-scenario: bounded-repairs / Version changed in between
#[test]
fn a_version_changed_since_diagnosis_is_refused() {
    let before = report("render-7", 7, vec![caption_problem()]);
    let mut flow = open_flow("flow-1", 7, &before);
    assert_eq!(
        flow.request_repair(8, &plan(7), &Repair::for_problem(caption_problem())),
        Err(Refusal::VersionChanged {
            expected: 7,
            found: 8
        })
    );
    assert!(!flow.repair_used());
    assert_eq!(flow.versions().len(), 1);

    let ticket = flow
        .request_repair(7, &plan(7), &Repair::for_problem(caption_problem()))
        .expect("repair at the diagnosed version");
    assert_eq!(
        flow.reverify(&ticket, 8, &plan(7), &report("render-8", 8, vec![])),
        Err(Refusal::VersionChanged {
            expected: 7,
            found: 8
        })
    );
    assert_eq!(flow.accepted(), None);
    assert!(failed_versions(&flow).is_empty());
}

// spectra-scenario: bounded-repairs / A changed version is refused and a replay changes nothing
#[test]
fn a_replay_changes_nothing() {
    let before = report("render-7", 7, vec![caption_problem()]);
    let mut flow = open_flow("flow-1", 7, &before);
    let ticket = flow
        .request_repair(7, &plan(7), &Repair::for_problem(caption_problem()))
        .expect("repair issued");
    let after = report("render-7b", 7, vec![]);
    let first = flow
        .reverify(&ticket, 7, &plan(7), &after)
        .expect("accepted");
    let versions_after_first = flow.versions().to_vec();
    let second = flow
        .reverify(&ticket, 7, &plan(7), &after)
        .expect("replay answers the same");
    assert_eq!(first, second);
    assert_eq!(flow.versions(), versions_after_first.as_slice());

    // A failed re-verification replays the same way.
    let mut flow = open_flow("flow-2", 7, &before);
    let ticket = flow
        .request_repair(7, &plan(7), &Repair::for_problem(caption_problem()))
        .expect("repair issued");
    let failing = report("render-7c", 7, vec![caption_problem()]);
    let first = flow
        .reverify(&ticket, 7, &plan(7), &failing)
        .expect("re-verified");
    let second = flow
        .reverify(&ticket, 7, &plan(7), &failing)
        .expect("replay answers the same");
    assert_eq!(first, second);
    assert_eq!(failed_versions(&flow).len(), 1);
}

#[test]
fn only_a_certain_authorised_problem_is_repaired() {
    let before = report("render-7", 7, vec![caption_problem()]);

    let mut cases: Vec<(Repair, Refusal)> = Vec::new();
    let mut repair = Repair::for_problem(caption_problem());
    repair.authorised = false;
    cases.push((repair, Refusal::NotAuthorised));

    let mut repair = Repair::for_problem(caption_problem());
    repair.diagnostic_guess_only = true;
    cases.push((repair, Refusal::SpeculativeOnly));

    let mut repair = Repair::for_problem(caption_problem());
    repair.equivalent_fixes = 2;
    cases.push((repair, Refusal::AmbiguousFix));

    let mut repair = Repair::for_problem(caption_problem());
    repair.unique = false;
    cases.push((repair, Refusal::AmbiguousFix));

    let mut repair = Repair::for_problem(caption_problem());
    repair.target_ambiguous = true;
    cases.push((repair, Refusal::AmbiguousFix));

    let mut repair = Repair::for_problem(caption_problem());
    repair.deterministic = false;
    cases.push((repair, Refusal::NotCertain));

    let mut repair = Repair::for_problem(caption_problem());
    repair.reproducible = false;
    cases.push((repair, Refusal::NotCertain));

    let mut repair = Repair::for_problem(caption_problem());
    repair.hides_result = true;
    cases.push((repair, Refusal::HidesProtected));

    let mut repair = Repair::for_problem(caption_problem());
    repair.hides_consent = true;
    cases.push((repair, Refusal::HidesProtected));

    let mut repair = Repair::for_problem(caption_problem());
    repair.within_region = false;
    cases.push((repair, Refusal::OutsideRegion));

    for (repair, refusal) in cases {
        let mut flow = open_flow("flow-1", 7, &before);
        assert_eq!(
            flow.request_repair(7, &plan(7), &repair),
            Err(refusal),
            "{repair:?}"
        );
        assert!(!flow.repair_used(), "{repair:?}");
        assert!(flow.handed_over(), "{repair:?}");
        assert_eq!(flow.versions().len(), 1, "{repair:?}");
    }
}

#[test]
fn an_unchecked_or_absent_problem_is_not_repaired() {
    let unchecked = finding(Check::SafeArea, Status::Unchecked);
    let before = report("render-7", 7, vec![unchecked]);
    let mut flow = open_flow("flow-1", 7, &before);
    assert_eq!(
        flow.request_repair(7, &plan(7), &Repair::for_problem(unchecked)),
        Err(Refusal::NotCertain)
    );

    let before = report("render-7", 7, vec![caption_problem()]);
    let mut flow = open_flow("flow-1", 7, &before);
    let absent = finding(Check::Region(Role::Keyword), Status::Failed);
    assert_eq!(
        flow.request_repair(7, &plan(7), &Repair::for_problem(absent)),
        Err(Refusal::NoProblem)
    );
    assert!(!flow.repair_used());
}
