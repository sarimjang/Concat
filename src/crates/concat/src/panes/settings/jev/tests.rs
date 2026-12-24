// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;
use concat_host::{dirs::AppDirs, jev::desktop::DesktopPolicy};
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

struct Fixture {
    root: PathBuf,
    control: Arc<DesktopControl>,
    state: State,
}
impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "concat-jev-pane-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        fs::write(root.join("settings.json"), b"general sentinel").unwrap();
        fs::write(
            root.join("secrets.json"),
            br#"{"other":"fake-other","jevApiKey":"fake-old"}"#,
        )
        .unwrap();
        let dirs = AppDirs {
            config: root.clone(),
            data: root.clone(),
        };
        let control = Arc::new(DesktopControl::load(&dirs));
        let state = State::new(control.snapshot());
        Self {
            root,
            control,
            state,
        }
    }
    fn open(&mut self) -> ReadStamp {
        self.state.open(self.control.snapshot())
    }
    fn event(&mut self, event: Event) {
        self.state.event(event, self.control.snapshot());
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn explicit_check_while_disabled_ignores_zero_budget_but_not_draft_or_mutation() {
    let mut f = Fixture::new();
    f.control
        .save_policy(DesktopPolicy {
            enabled: false,
            monthly_budget_usd: 0.0,
        })
        .unwrap();
    f.open();
    assert!(f.state.check_enabled(&f.control));
    f.event(Event::DraftPresent(true));
    assert!(!f.state.check_enabled(&f.control));
    assert!(f.state.begin_check(&f.control).is_none());
    f.event(Event::DraftPresent(false));
    let (_op, mutation) = f.state.begin_enabled(&f.control, false).unwrap();
    assert!(!f.state.check_enabled(&f.control));
    assert!(f.state.begin_check(&f.control).is_none());
    drop(mutation);
}

#[test]
fn check_pending_survives_close_reopen_and_ends_only_on_matching_completion() {
    let mut f = Fixture::new();
    f.open();
    let (stamp, _capture, work) = f
        .state
        .begin_check(&f.control)
        .expect("explicit check accepted");
    assert!(f.state.view().pending.is_none(), "check is not a mutation");
    assert_eq!(f.state.view().check_pending, Some(stamp));
    f.state.close();
    f.open();
    assert!(!f.state.check_enabled(&f.control));
    assert!(f.state.begin_check(&f.control).is_none());
    f.event(Event::CheckFinished(stamp, CheckOutcome::Success));
    assert!(f.state.view().check_pending.is_none());
    assert!(
        f.state.view().check_outcome.is_none(),
        "closed epoch must not publish"
    );
    assert!(
        f.control.capture().unwrap().reserve_check().is_err(),
        "publication still owns work"
    );
    assert!(
        f.state.check_enabled(&f.control),
        "completion publication must not leave button stuck disabled"
    );
    assert!(
        f.state.begin_check(&f.control).is_none(),
        "global slot still rejects work during publication"
    );
    drop(work);
    let (new_stamp, _, _new_work) = f.state.begin_check(&f.control).unwrap();
    f.event(Event::CheckFinished(stamp, CheckOutcome::Offline));
    assert_eq!(f.state.view().check_pending, Some(new_stamp));
    f.event(Event::CheckFinished(new_stamp, CheckOutcome::Success));
    assert_eq!(f.state.view().check_outcome, Some(CheckOutcome::Success));
    f.event(Event::CheckFinished(stamp, CheckOutcome::Offline));
    assert_eq!(f.state.view().check_outcome, Some(CheckOutcome::Success));
}

#[test]
fn key_rotation_invalidates_check_without_treating_check_as_mutation_busy() {
    let mut f = Fixture::new();
    f.open();
    let (stamp, _, _work) = f.state.begin_check(&f.control).unwrap();
    let (op, ticket) = f
        .state
        .begin_clear(&f.control)
        .expect("mutation may invalidate check");
    ticket.run(|| Ok(())).unwrap();
    f.event(Event::Finished(op, Ok(())));
    let before = f.control.snapshot();
    f.event(Event::CheckFinished(stamp, CheckOutcome::Success));
    assert!(f.state.view().check_outcome.is_none());
    assert_eq!(f.control.snapshot(), before);
    assert!(!before.failure_latched);
}

#[test]
fn check_failure_never_latches_or_changes_policy() {
    let mut f = Fixture::new();
    f.open();
    let (stamp, _, _work) = f.state.begin_check(&f.control).unwrap();
    let before = f.control.snapshot();
    f.event(Event::CheckFinished(stamp, CheckOutcome::KeyUnreadable));
    assert_eq!(
        f.state.view().check_outcome,
        Some(CheckOutcome::KeyUnreadable)
    );
    assert_eq!(f.control.snapshot(), before);
    assert!(f.state.view().problem.is_none());
}

#[test]
fn invalid_key_submission_fails_closed_without_io_and_resets_draft() {
    let mut f = Fixture::new();
    f.control
        .save_policy(DesktopPolicy {
            enabled: true,
            monthly_budget_usd: 1.0,
        })
        .unwrap();
    f.open();
    f.event(Event::DraftPresent(true));
    let before = f.control.snapshot();
    let reset = f.state.view().draft_reset;
    let secrets = fs::read(f.root.join("secrets.json")).unwrap();
    let policy = fs::read(f.root.join("jev-policy.json")).unwrap();
    assert!(matches!(
        accept_key(&mut f.state, &f.control, "invalid key"),
        Err(Problem::InvalidKey)
    ));
    assert!(f.control.snapshot().generation > before.generation);
    assert!(f.control.snapshot().failure_latched);
    assert!(!f.control.snapshot().policy.enabled);
    let view = f.state.view();
    assert_eq!(view.pending, None);
    assert_eq!(view.problem, Some(Problem::InvalidKey));
    assert_eq!(view.outcome, Some(Outcome::Failed(Problem::InvalidKey)));
    assert!(!view.key_draft_present);
    assert!(view.draft_reset > reset);
    assert_eq!(fs::read(f.root.join("secrets.json")).unwrap(), secrets);
    assert_eq!(fs::read(f.root.join("jev-policy.json")).unwrap(), policy);
}

#[test]
fn busy_key_refusal_preserves_existing_operation_but_discards_secret_draft() {
    let mut f = Fixture::new();
    f.open();
    let (op, ticket) = f.state.begin_enabled(&f.control, true).unwrap();
    f.event(Event::DraftPresent(true));
    let mut before = f.state.view();
    let snapshot = f.control.snapshot();
    assert!(matches!(
        accept_key(&mut f.state, &f.control, "invalid key"),
        Err(Problem::Busy)
    ));
    before.key_draft_present = false;
    before.draft_reset += 1;
    assert_eq!(f.state.view(), before);
    assert_eq!(f.control.snapshot(), snapshot);
    ticket.run().unwrap();
    f.event(Event::Finished(op, Ok(())));
}

#[test]
fn input_error_reports_validation_without_committing_budget() {
    let mut f = Fixture::new();
    f.open();
    let snapshot = f.control.snapshot();
    let budget = f.state.view().budget_draft;
    f.event(Event::InputError(Problem::InvalidBudget));
    assert_eq!(f.state.view().problem, Some(Problem::InvalidBudget));
    assert_eq!(f.state.view().budget_draft, budget);
    assert_eq!(f.control.snapshot(), snapshot);
}

#[test]
fn descriptors_distinguish_unknown_absent_present_and_read_failure() {
    let mut f = Fixture::new();
    assert_eq!(f.state.view().presence, Presence::Unknown);
    f.control
        .save_policy(DesktopPolicy {
            enabled: true,
            monthly_budget_usd: 1.0,
        })
        .unwrap();
    let stamp = f.open();
    assert!(f.state.view().open);
    f.event(Event::ReadFinished(stamp, Ok(Presence::Absent)));
    assert_eq!(f.state.view().presence, Presence::Absent);
    f.event(Event::ReadFinished(stamp, Ok(Presence::Present)));
    assert_eq!(f.state.view().presence, Presence::Present);
    let before = f.control.snapshot();
    f.event(Event::ReadFinished(stamp, Err(Problem::Read)));
    assert_eq!(f.state.view().presence, Presence::Unknown);
    assert_eq!(f.state.view().problem, Some(Problem::Read));
    assert_eq!(
        f.control.snapshot(),
        before,
        "readonly failures must not mutate policy"
    );
    assert!(
        f.state.view().enabled,
        "readonly failure must not disable the UI policy"
    );
}

#[test]
fn presence_refresh_does_not_erase_new_input_error() {
    let mut f = Fixture::new();
    let stamp = f.open();
    f.event(Event::InputError(Problem::InvalidBudget));
    f.event(Event::ReadFinished(stamp, Ok(Presence::Present)));
    assert_eq!(f.state.view().presence, Presence::Present);
    assert_eq!(f.state.view().problem, Some(Problem::InvalidBudget));
    f.event(Event::ReadFinished(stamp, Err(Problem::Read)));
    assert_eq!(f.state.view().presence, Presence::Unknown);
    assert_eq!(f.state.view().problem, Some(Problem::InvalidBudget));
}

#[test]
fn invalid_budget_leaves_entire_state_unchanged() {
    let mut f = Fixture::new();
    f.open();
    f.state.edit_budget(2.5).unwrap();
    for value in [-1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let before = f.state.view();
        let policy = f.control.snapshot();
        assert_eq!(f.state.edit_budget(value), Err(Problem::InvalidBudget));
        assert_eq!(f.state.view(), before);
        assert_eq!(f.control.snapshot(), policy);
    }
}

#[test]
fn toggle_uses_saved_budget_not_draft_and_preserves_unrelated_files() {
    let mut f = Fixture::new();
    f.open();
    f.state.edit_budget(19.0).unwrap();
    let secrets = fs::read(f.root.join("secrets.json")).unwrap();
    let (op, ticket) = f.state.begin_enabled(&f.control, true).unwrap();
    assert_eq!(op.generation, ticket.generation());
    assert_eq!(f.state.view().pending, Some(op));
    assert!(!f.control.snapshot().policy.enabled);
    ticket.run().unwrap();
    f.event(Event::Finished(op, Ok(())));
    assert_eq!(
        f.control.snapshot().policy,
        DesktopPolicy {
            enabled: true,
            monthly_budget_usd: 1.0
        }
    );
    assert_eq!(f.state.view().budget_draft, 19.0);
    assert_eq!(
        fs::read(f.root.join("settings.json")).unwrap(),
        b"general sentinel"
    );
    assert_eq!(fs::read(f.root.join("secrets.json")).unwrap(), secrets);
}

#[test]
fn accepted_operation_survives_close_reopen_busy_clears_by_id_not_epoch() {
    let mut f = Fixture::new();
    let first = f.open();
    let (op, ticket) = f.state.begin_enabled(&f.control, true).unwrap();
    f.state.close();
    let second = f.open();
    assert_ne!(first.epoch, second.epoch);
    assert_eq!(f.state.view().pending, Some(op));
    assert!(matches!(
        f.state.begin_clear(&f.control),
        Err(Problem::Busy)
    ));
    f.event(Event::DraftPresent(true));
    let reset = f.state.view().draft_reset;
    ticket.run().unwrap();
    f.event(Event::Finished(op, Ok(())));
    assert!(
        f.state.view().key_draft_present,
        "old completion must preserve new sheet draft"
    );
    assert_eq!(f.state.view().draft_reset, reset);
    assert_eq!(f.state.view().pending, None);
    assert_eq!(
        f.state.view().outcome,
        None,
        "old sheet must not receive result text"
    );
    assert!(f.state.view().enabled);
    let (next, ticket) = f.state.begin_clear(&f.control).unwrap();
    assert_ne!(op.id, next.id);
    f.event(Event::Finished(op, Err(Problem::PolicyWrite)));
    assert_eq!(f.state.view().pending, Some(next));
    drop(ticket);
}

#[test]
fn stale_read_error_cannot_replace_new_save_or_reopened_sheet() {
    let mut f = Fixture::new();
    let old = f.open();
    let (op, ticket) = f.state.begin_enabled(&f.control, true).unwrap();
    ticket.run().unwrap();
    f.event(Event::Finished(op, Ok(())));
    let before = f.state.view();
    f.event(Event::ReadFinished(old, Err(Problem::Read)));
    assert_eq!(f.state.view(), before);
    let stale = f.open();
    f.state.close();
    f.open();
    let before = f.state.view();
    f.event(Event::ReadFinished(stale, Ok(Presence::Present)));
    assert_eq!(f.state.view(), before);
}

#[test]
fn key_callback_errors_sanitized_reset_draft_and_do_not_commit_budget() {
    let mut f = Fixture::new();
    f.open();
    f.state.edit_budget(9.0).unwrap();
    f.event(Event::DraftPresent(true));
    let reset = f.state.view().draft_reset;
    let (op, ticket, secret) =
        accept_key(&mut f.state, &f.control, "fake-sensitive-replacement").unwrap();
    let result = run_key(ticket, || -> Result<(), String> {
        let _owned = secret;
        Err("fake-sensitive-replacement private path".into())
    });
    assert_eq!(result, Err(Problem::KeyWrite));
    f.event(Event::Finished(op, result));
    let view = f.state.view();
    assert!(!view.key_draft_present);
    assert!(view.draft_reset > reset);
    assert_eq!(view.outcome, Some(Outcome::Failed(Problem::KeyWrite)));
    assert!(view.failure_latched);
    assert_eq!(view.budget_draft, 9.0);
    assert_eq!(f.control.snapshot().policy.monthly_budget_usd, 1.0);
    for text in [
        format!("{view:?}"),
        serde_json::to_string(&view).unwrap(),
        format!("{:?}", Event::Finished(op, result)),
    ] {
        assert!(!text.contains("fake-sensitive"));
        assert!(!text.contains("private path"));
    }
}

#[test]
fn dispatch_failure_drops_owned_ticket_fail_closed_and_budget_recovery_stays_off() {
    let mut f = Fixture::new();
    f.control
        .save_policy(DesktopPolicy {
            enabled: true,
            monthly_budget_usd: 1.0,
        })
        .unwrap();
    f.open();
    let (op, ticket) = f.state.begin_clear(&f.control).unwrap();
    drop(ticket); // Models failure to enqueue/spawn an already accepted worker.
    f.event(Event::Finished(op, Err(Problem::KeyWrite)));
    assert!(f.control.snapshot().failure_latched);
    assert!(!f.control.snapshot().policy.enabled);
    assert_eq!(f.state.view().pending, None);
    f.state.edit_budget(3.0).unwrap();
    let (op, ticket) = f.state.begin_budget(&f.control).unwrap();
    ticket.run().unwrap();
    f.event(Event::Finished(op, Ok(())));
    assert!(
        !f.control.snapshot().policy.enabled,
        "budget recovery must not resurrect saved true"
    );
    assert!(!f.control.snapshot().failure_latched);
}

#[test]
fn saved_key_never_returned_to_ui_and_does_not_commit_budget() {
    let mut f = Fixture::new();
    f.open();
    f.state.edit_budget(7.0).unwrap();
    f.event(Event::DraftPresent(true));
    let reset = f.state.view().draft_reset;
    let (op, ticket, secret) = accept_key(&mut f.state, &f.control, "fake-new-key").unwrap();
    let dirs = AppDirs {
        config: f.root.clone(),
        data: f.root.clone(),
    };
    let result = run_key(ticket, || {
        concat_host::secrets::save_jev_key(&dirs, &secret)
    });
    assert_eq!(result, Ok(()));
    f.event(Event::Finished(op, result));
    let view = f.state.view();
    assert_eq!(view.presence, Presence::Present);
    assert_eq!(view.budget_draft, 7.0);
    assert!(!view.key_draft_present);
    assert!(view.draft_reset > reset);
    assert_eq!(view.budget, 1.0);
    assert!(!f.root.join("jev-policy.json").exists());
    let saved: serde_json::Value =
        serde_json::from_slice(&fs::read(f.root.join("secrets.json")).unwrap()).unwrap();
    assert_eq!(saved["jevApiKey"], "fake-new-key");
    assert_eq!(saved["other"], "fake-other");
    for text in [format!("{view:?}"), serde_json::to_string(&view).unwrap()] {
        assert!(!text.contains("fake-new-key"));
        assert!(!text.contains("fake-old"));
    }
}

#[test]
// spectra-scenario: jev-settings / Distinct saves and restart warning
// Shared-latch/restart disclosure additionally exercised by the real widget's
// save/clear-error captures and restart_notice_shipped_copy_matches_the_visible_settings_binding.
fn key_save_then_failed_policy_save_preserves_distinct_disk_results() {
    let mut f = Fixture::new();
    f.control
        .save_policy(DesktopPolicy {
            enabled: true,
            monthly_budget_usd: 2.0,
        })
        .unwrap();
    f.open();
    f.state.edit_budget(17.0).unwrap();
    let policy = fs::read(f.root.join("jev-policy.json")).unwrap();
    let dirs = AppDirs {
        config: f.root.clone(),
        data: f.root.clone(),
    };
    let (key_op, ticket, secret) =
        accept_key(&mut f.state, &f.control, "fake-distinct-save").unwrap();
    let result = run_key(ticket, || {
        concat_host::secrets::save_jev_key(&dirs, &secret)
    });
    assert_eq!(result, Ok(()));
    f.event(Event::Finished(key_op, result));
    assert_eq!(f.state.view().outcome, Some(Outcome::Saved));
    assert_eq!(f.state.view().budget_draft, 17.0);
    assert_eq!(fs::read(f.root.join("jev-policy.json")).unwrap(), policy);
    let secrets = fs::read(f.root.join("secrets.json")).unwrap();
    let saved: serde_json::Value = serde_json::from_slice(&secrets).unwrap();
    assert_eq!(saved["jevApiKey"], "fake-distinct-save");
    assert_eq!(saved["other"], "fake-other");

    // Accepted writer dispatch failure is deterministic and preserves the real
    // on-disk policy (unlike replacing its pathname with a directory).
    let (policy_op, ticket) = f.state.begin_budget(&f.control).unwrap();
    assert_ne!(key_op.id, policy_op.id);
    drop(ticket);
    f.event(Event::Finished(policy_op, Err(Problem::PolicyWrite)));
    let failed = f.state.view();
    assert_eq!(failed.outcome, Some(Outcome::Failed(Problem::PolicyWrite)));
    assert_eq!(failed.problem, Some(Problem::PolicyWrite));
    assert!(failed.failure_latched);
    assert!(!failed.enabled);
    assert_eq!(failed.budget_draft, 17.0);
    assert_eq!(fs::read(f.root.join("secrets.json")).unwrap(), secrets);
    assert_eq!(fs::read(f.root.join("jev-policy.json")).unwrap(), policy);
    assert_eq!(
        fs::read(f.root.join("settings.json")).unwrap(),
        b"general sentinel"
    );
    let restarted = DesktopControl::load(&dirs);
    assert_eq!(
        restarted.snapshot().policy,
        DesktopPolicy {
            enabled: true,
            monthly_budget_usd: 2.0
        }
    );
    assert!(!restarted.snapshot().failure_latched);
    assert!(
        f.control.snapshot().failure_latched,
        "reload does not heal the old process"
    );
    // Do not annotate the full scenario here: rendered restart warning is a
    // separate widget/native responsibility, not established by this state test.
}

#[test]
fn damaged_secrets_refused_without_overwrite_or_general_preferences_change() {
    let mut f = Fixture::new();
    f.open();
    fs::write(f.root.join("secrets.json"), b"[]").unwrap();
    let (op, ticket, secret) = accept_key(&mut f.state, &f.control, "fake-replacement").unwrap();
    let dirs = AppDirs {
        config: f.root.clone(),
        data: f.root.clone(),
    };
    let result = run_key(ticket, || {
        concat_host::secrets::save_jev_key(&dirs, &secret)
    });
    assert_eq!(result, Err(Problem::KeyWrite));
    f.event(Event::Finished(op, result));
    assert_eq!(fs::read(f.root.join("secrets.json")).unwrap(), b"[]");
    assert_eq!(
        fs::read(f.root.join("settings.json")).unwrap(),
        b"general sentinel"
    );
    assert!(f.state.view().failure_latched);
    assert!(!f.state.view().key_draft_present);
}

#[test]
fn non_object_secrets_clear_fails_closed_preserves_disk_and_recovers_via_policy_save() {
    let mut f = Fixture::new();
    f.control
        .save_policy(DesktopPolicy {
            enabled: true,
            monthly_budget_usd: 1.0,
        })
        .unwrap();
    f.open();
    f.event(Event::DraftPresent(true));
    fs::write(f.root.join("secrets.json"), b"[]").unwrap();
    let policy = fs::read(f.root.join("jev-policy.json")).unwrap();
    let reset = f.state.view().draft_reset;
    let (op, ticket) = f.state.begin_clear(&f.control).unwrap();
    assert_eq!(f.state.view().pending, Some(op));
    let dirs = AppDirs {
        config: f.root.clone(),
        data: f.root.clone(),
    };
    let result = run_key(ticket, || concat_host::secrets::forget_jev_key(&dirs));
    assert_eq!(result, Err(Problem::KeyWrite));
    f.event(Event::Finished(op, result));
    let view = f.state.view();
    assert_eq!(view.pending, None);
    assert_eq!(view.problem, Some(Problem::KeyWrite));
    assert_eq!(view.outcome, Some(Outcome::Failed(Problem::KeyWrite)));
    assert!(view.failure_latched);
    assert!(!view.enabled);
    assert!(!view.key_draft_present);
    assert!(view.draft_reset > reset);
    assert_eq!(fs::read(f.root.join("secrets.json")).unwrap(), b"[]");
    assert_eq!(
        fs::read(f.root.join("settings.json")).unwrap(),
        b"general sentinel"
    );
    assert_eq!(fs::read(f.root.join("jev-policy.json")).unwrap(), policy);
    // The latch belongs to this process; reload may restore saved enabled.
    let restarted = DesktopControl::load(&dirs);
    assert!(restarted.snapshot().policy.enabled);
    assert!(!restarted.snapshot().failure_latched);
    assert!(f.control.snapshot().failure_latched);
    f.state.edit_budget(3.0).unwrap();
    let (op, ticket) = f.state.begin_budget(&f.control).unwrap();
    ticket.run().unwrap();
    f.event(Event::Finished(op, Ok(())));
    assert!(!f.state.view().failure_latched);
    assert!(
        !f.state.view().enabled,
        "budget recovery retains this process's disabled policy"
    );
    assert_eq!(fs::read(f.root.join("secrets.json")).unwrap(), b"[]");
}

#[test]
fn clear_only_jev_entry_close_and_success_emit_fresh_reset_markers() {
    let mut f = Fixture::new();
    f.open();
    f.event(Event::DraftPresent(true));
    let reset = f.state.view().draft_reset;
    let (op, ticket) = f.state.begin_clear(&f.control).unwrap();
    let dirs = AppDirs {
        config: f.root.clone(),
        data: f.root.clone(),
    };
    let result = run_key(ticket, || concat_host::secrets::forget_jev_key(&dirs));
    assert_eq!(result, Ok(()));
    f.event(Event::Finished(op, result));
    assert_eq!(f.state.view().presence, Presence::Absent);
    assert!(f.state.view().draft_reset > reset);
    let saved: serde_json::Value =
        serde_json::from_slice(&fs::read(f.root.join("secrets.json")).unwrap()).unwrap();
    assert_eq!(saved["other"], "fake-other");
    assert!(saved.get("jevApiKey").is_none());
    f.event(Event::DraftPresent(true));
    let reset = f.state.view().draft_reset;
    f.state.close();
    assert!(!f.state.view().key_draft_present);
    assert!(f.state.view().draft_reset > reset);
    assert!(!f.state.view().open);
}
