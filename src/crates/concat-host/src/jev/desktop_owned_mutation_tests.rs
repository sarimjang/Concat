// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Owned settings mutation contracts, exercised only in isolated AppDirs.
use super::*;
use std::sync::mpsc;
use std::time::Duration;

const _: () = {
    const fn send<T: Send>() {}
    send::<PolicyMutation>();
    send::<KeyMutation>();
};

fn fixture() -> (tempfile::TempDir, AppDirs, Arc<DesktopControl>) {
    let root = tempfile::tempdir().unwrap();
    let dirs = AppDirs::under(root.path());
    let control = Arc::new(DesktopControl::load(&dirs));
    control
        .save_policy(DesktopPolicy {
            enabled: true,
            monthly_budget_usd: 0.04,
        })
        .unwrap();
    fs::write(dirs.config.join("secrets.json"), b"fake-key sentinel").unwrap();
    fs::write(
        dirs.config.join("settings.json"),
        b"general settings sentinel",
    )
    .unwrap();
    (root, dirs, control)
}

fn disk(dirs: &AppDirs) -> Vec<u8> {
    fs::read(dirs.config.join("jev-policy.json")).unwrap()
}

fn wait(rx: &mpsc::Receiver<()>) {
    rx.recv_timeout(Duration::from_secs(5))
        .expect("worker boundary");
}

fn failed(control: &DesktopControl) {
    let state = control.snapshot();
    assert!(!state.policy.enabled);
    assert!(state.failure_latched);
    assert!(!state.mutation_pending);
    assert!(state.error.is_some());
}

#[test]
fn owned_mutation_distinct_private_save_policy_failure_and_restart_boundary() {
    let root = tempfile::tempdir().unwrap();
    let dirs = AppDirs::under(root.path());
    let control = Arc::new(DesktopControl::load(&dirs));
    let saved = DesktopPolicy {
        enabled: true,
        monthly_budget_usd: 0.04,
    };
    control.save_policy(saved).unwrap();
    let policy_before = disk(&dirs);
    let draft = DesktopPolicy {
        enabled: false,
        monthly_budget_usd: 9.25,
    };
    let key = crate::secrets::Secret::new("ts_fake_distinct_save_key").unwrap();
    control
        .begin_key()
        .unwrap()
        .run(|| crate::secrets::save_jev_key(&dirs, &key).map_err(|_| DesktopError::KeyWrite))
        .unwrap();
    let secrets_before = fs::read(dirs.config.join("secrets.json")).unwrap();
    assert_eq!(
        crate::secrets::load_jev_key(&dirs)
            .unwrap()
            .unwrap()
            .expose(),
        key.expose()
    );
    assert_eq!(
        disk(&dirs),
        policy_before,
        "key save must not commit the policy draft"
    );
    assert_eq!(control.snapshot().policy, saved);

    // Force a portable rename failure, without relying on chmod/root behavior.
    let path = dirs.config.join("jev-policy.json");
    fs::remove_file(&path).unwrap();
    fs::create_dir(&path).unwrap();
    let error = control.save_policy(draft).unwrap_err();
    failed(&control);
    assert_eq!(
        fs::read(dirs.config.join("secrets.json")).unwrap(),
        secrets_before
    );
    let message = error.to_string();
    assert!(message.contains("Restart"));
    assert!(!format!("{message} {:?}", control.snapshot()).contains(key.expose()));
    let unreadable_restart = DesktopControl::load(&dirs).snapshot();
    assert!(!unreadable_restart.policy.enabled);
    assert_eq!(unreadable_restart.policy.monthly_budget_usd, 0.0);
    assert!(unreadable_restart.failure_latched);

    // Restore the previously saved bytes explicitly: reload is not latch persistence.
    fs::remove_dir(&path).unwrap();
    fs::write(&path, &policy_before).unwrap();
    assert_eq!(DesktopControl::load(&dirs).snapshot().policy, saved);
    failed(&control);
    control.save_policy(draft).unwrap();
    assert_eq!(DesktopControl::load(&dirs).snapshot().policy, draft);
    assert!(!control.snapshot().failure_latched);
    assert_eq!(
        fs::read(dirs.config.join("secrets.json")).unwrap(),
        secrets_before
    );
    // Component evidence only; visible localized restart warning is a GUI contract.
}

#[test]
fn owned_mutation_real_private_write_failure_sanitizes_and_invalidates() {
    let root = tempfile::tempdir().unwrap();
    let dirs = AppDirs::under(root.path());
    let control = Arc::new(DesktopControl::load(&dirs));
    control
        .save_policy(DesktopPolicy {
            enabled: true,
            monthly_budget_usd: 0.04,
        })
        .unwrap();
    let before = disk(&dirs);
    let old = control.capture().unwrap();
    let generation = old.generation();
    let key = crate::secrets::Secret::new("ts_fake_failed_replacement_secret").unwrap();
    let damaged = br#"["ts_fake_existing_damaged_secret"]"#;
    fs::write(dirs.config.join("secrets.json"), damaged).unwrap();
    let ticket = control.begin_key().unwrap();
    assert_eq!(control.snapshot().generation, generation + 1);
    assert!(old.ensure_current().is_err());
    let error = ticket
        .run(|| crate::secrets::save_jev_key(&dirs, &key).map_err(|_| DesktopError::KeyWrite))
        .unwrap_err();
    failed(&control);
    assert!(old.ensure_current().is_err());
    assert_eq!(disk(&dirs), before);
    assert_eq!(fs::read(dirs.config.join("secrets.json")).unwrap(), damaged);
    let status = super::super::desktop_status(&control, &dirs);
    assert_eq!(
        status.state,
        super::super::JevState::Disabled {
            reason: super::super::Disabled::UserDisabled
        }
    );
    let returned = format!(
        "{error} {error:?} {:?} {}",
        control.snapshot(),
        serde_json::to_string(&status).unwrap()
    );
    for secret in [key.expose(), "ts_fake_existing_damaged_secret"] {
        assert!(!returned.contains(secret));
    }
    assert!(returned.contains("Restart"));
    assert!(DesktopControl::load(&dirs).snapshot().policy.enabled);
    // Consumer ranking/cache invalidation and UI draft clearing remain separate evidence.
}

#[test]
fn owned_mutation_begin_invalidates_synchronously_without_io() {
    let (_root, dirs, control) = fixture();
    let capture = control.capture().unwrap();
    let before = control.snapshot();
    let bytes = disk(&dirs);
    let ticket = control.begin_enabled(false).unwrap();
    let pending = control.snapshot();
    assert_eq!(ticket.generation(), before.generation + 1);
    assert_eq!(pending.generation, ticket.generation());
    assert!(pending.mutation_pending);
    assert!(!pending.policy.enabled);
    assert!(!pending.failure_latched);
    assert!(capture.ensure_current().is_err());
    assert!(control.capture().is_err());
    assert_eq!(disk(&dirs), bytes);
    assert_eq!(
        fs::read(dirs.config.join("secrets.json")).unwrap(),
        b"fake-key sentinel"
    );
    assert_eq!(
        fs::read(dirs.config.join("settings.json")).unwrap(),
        b"general settings sentinel"
    );
    drop(ticket);
    failed(&control);
}

#[test]
fn owned_mutation_policy_ticket_moves_to_worker_and_keeps_budget() {
    let (_root, dirs, control) = fixture();
    let ticket = control.begin_enabled(false).unwrap();
    let generation = ticket.generation();
    std::thread::spawn(move || ticket.run())
        .join()
        .unwrap()
        .unwrap();
    let saved = DesktopControl::load(&dirs).snapshot();
    assert_eq!(
        saved.policy,
        DesktopPolicy {
            enabled: false,
            monthly_budget_usd: 0.04
        }
    );
    assert_eq!(control.snapshot().generation, generation);
    assert!(!control.snapshot().mutation_pending);
    assert!(!control.snapshot().failure_latched);
}

#[test]
fn owned_mutation_dropped_policy_and_key_tickets_fail_closed() {
    for key in [false, true] {
        let (_root, dirs, control) = fixture();
        let before = disk(&dirs);
        if key {
            drop(control.begin_key().unwrap());
        } else {
            drop(control.begin_enabled(false).unwrap());
        }
        failed(&control);
        assert_eq!(
            control.snapshot().error,
            Some(if key {
                DesktopError::KeyWrite
            } else {
                DesktopError::Write
            })
        );
        assert_eq!(disk(&dirs), before);
        assert_eq!(
            fs::read(dirs.config.join("secrets.json")).unwrap(),
            b"fake-key sentinel"
        );
        control.begin_enabled(true).unwrap().run().unwrap();
        assert!(control.snapshot().policy.enabled);
        assert!(!control.snapshot().failure_latched);
    }
}

#[test]
fn owned_mutation_failed_spawn_drops_captured_ticket() {
    let (_root, dirs, control) = fixture();
    let before = disk(&dirs);
    let ticket = control.begin_key().unwrap();
    let rejected_worker = move || ticket.run(|| Ok(()));
    // Simulate an executor rejecting a closure without ever invoking it.
    drop(rejected_worker);
    failed(&control);
    assert_eq!(disk(&dirs), before);
    control.begin_enabled(true).unwrap().run().unwrap();
    assert!(control.snapshot().policy.enabled);
}

#[test]
fn owned_mutation_concurrent_begin_is_busy_not_failure() {
    let (_root, _dirs, control) = fixture();
    let ticket = control.begin_key().unwrap();
    let pending = control.snapshot();
    let contender = Arc::clone(&control);
    let result = std::thread::spawn(move || contender.begin_budget(0.0).err())
        .join()
        .unwrap();
    assert_eq!(result, Some(DesktopError::Busy));
    assert_eq!(control.begin_enabled(false).err(), Some(DesktopError::Busy));
    assert_eq!(control.begin_key().err(), Some(DesktopError::Busy));
    assert_eq!(control.snapshot(), pending);
    assert!(!DesktopError::Busy.to_string().contains("failed"));
    ticket.run(|| Ok(())).unwrap();
    assert!(control.snapshot().policy.enabled);
}

#[test]
fn owned_mutation_blocking_helper_waits_for_owned_completion() {
    let (_root, _dirs, control) = fixture();
    let ticket = control.begin_enabled(false).unwrap();
    let generation = ticket.generation();
    let other = Arc::clone(&control);
    let (started_tx, started_rx) = mpsc::channel();
    let (done_tx, done_rx) = mpsc::channel();
    let worker = std::thread::spawn(move || {
        started_tx.send(()).unwrap();
        let result = other.save_policy(DesktopPolicy {
            enabled: true,
            monthly_budget_usd: 0.2,
        });
        done_tx.send(result).unwrap();
    });
    wait(&started_rx);
    assert!(matches!(
        done_rx.recv_timeout(Duration::from_millis(100)),
        Err(mpsc::RecvTimeoutError::Timeout)
    ));
    assert_eq!(control.snapshot().generation, generation);
    ticket.run().unwrap();
    done_rx
        .recv_timeout(Duration::from_secs(5))
        .unwrap()
        .unwrap();
    worker.join().unwrap();
    assert_eq!(control.snapshot().generation, generation + 1);
    assert_eq!(
        control.snapshot().policy,
        DesktopPolicy {
            enabled: true,
            monthly_budget_usd: 0.2
        }
    );
}

#[test]
fn owned_mutation_drop_notifies_old_blocking_helper() {
    let (_root, _dirs, control) = fixture();
    let ticket = control.begin_key().unwrap();
    let other = Arc::clone(&control);
    let (done_tx, done_rx) = mpsc::channel();
    let worker = std::thread::spawn(move || {
        done_tx.send(other.mutate_key(|| Ok(()))).unwrap();
    });
    drop(ticket);
    done_rx
        .recv_timeout(Duration::from_secs(5))
        .unwrap()
        .unwrap();
    worker.join().unwrap();
    failed(&control);
}

#[test]
fn owned_mutation_begin_rejects_while_old_helper_is_active() {
    let (_root, _dirs, control) = fixture();
    let other = Arc::clone(&control);
    let (entered_tx, entered_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let worker = std::thread::spawn(move || {
        other.mutate_key(|| {
            entered_tx.send(()).unwrap();
            release_rx.recv_timeout(Duration::from_secs(5)).unwrap();
            Ok(())
        })
    });
    wait(&entered_rx);
    let before = control.snapshot();
    let key = control.begin_key().err();
    let policy = control.begin_enabled(false).err();
    let after = control.snapshot();
    release_tx.send(()).unwrap();
    worker.join().unwrap().unwrap();
    assert_eq!(key, Some(DesktopError::Busy));
    assert_eq!(policy, Some(DesktopError::Busy));
    assert_eq!(before, after);
}

#[test]
fn owned_mutation_key_panic_clears_pending_and_allows_recovery() {
    let (_root, dirs, control) = fixture();
    let before = disk(&dirs);
    let ticket = control.begin_key().unwrap();
    let worker = std::thread::spawn(move || ticket.run(|| panic!("fake writer unwind")));
    assert!(worker.join().is_err());
    failed(&control);
    assert_eq!(control.snapshot().error, Some(DesktopError::KeyWrite));
    assert_eq!(disk(&dirs), before);
    control.begin_enabled(true).unwrap().run().unwrap();
    assert!(control.snapshot().policy.enabled);
}

#[test]
fn owned_mutation_stale_finish_and_drop_cannot_clear_new_operation() {
    let (_root, _dirs, control) = fixture();
    let old = control.begin_key().unwrap();
    let old_generation = old.generation();
    control
        .finish_operation(old_generation, Ok(()), None)
        .unwrap();
    let current = control.begin_key().unwrap();
    let before = control.snapshot();
    assert_eq!(
        control.finish_operation(old_generation, Err(DesktopError::Write), None),
        Err(DesktopError::Busy)
    );
    assert_eq!(control.snapshot(), before);
    drop(old);
    assert_eq!(control.snapshot(), before);
    current.run(|| Ok(())).unwrap();
    assert!(!control.snapshot().mutation_pending);
    assert!(!control.snapshot().failure_latched);
}

#[test]
fn owned_mutation_snapshot_and_busy_are_responsive_during_worker_io() {
    let (_root, _dirs, control) = fixture();
    let ticket = control.begin_key().unwrap();
    let (entered_tx, entered_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let worker = std::thread::spawn(move || {
        ticket.run(|| {
            entered_tx.send(()).unwrap();
            release_rx.recv_timeout(Duration::from_secs(5)).unwrap();
            Ok(())
        })
    });
    wait(&entered_rx);
    let reader = Arc::clone(&control);
    let (read_tx, read_rx) = mpsc::channel();
    let read_worker = std::thread::spawn(move || {
        read_tx
            .send((reader.snapshot(), reader.begin_enabled(false).err()))
            .unwrap();
    });
    let result = read_rx.recv_timeout(Duration::from_secs(2));
    release_tx.send(()).unwrap();
    let (snapshot, error) = result.expect("state reads and try-begin must not wait for IO");
    worker.join().unwrap().unwrap();
    read_worker.join().unwrap();
    assert!(snapshot.mutation_pending);
    assert_eq!(error, Some(DesktopError::Busy));
}

#[test]
fn owned_mutation_invalid_budget_changes_nothing() {
    let (_root, dirs, control) = fixture();
    let before = control.snapshot();
    let bytes = disk(&dirs);
    for budget in [-1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(
            control.begin_budget(budget).err(),
            Some(DesktopError::InvalidBudget)
        );
        assert_eq!(control.snapshot(), before);
        assert_eq!(disk(&dirs), bytes);
    }
}

#[test]
fn owned_mutation_budget_preserves_enabled_and_owns_control_after_caller_closes() {
    let (_root, dirs, control) = fixture();
    let ticket = control.begin_budget(0.2).unwrap();
    drop(control);
    std::thread::spawn(move || ticket.run())
        .join()
        .unwrap()
        .unwrap();
    assert_eq!(
        DesktopControl::load(&dirs).snapshot().policy,
        DesktopPolicy {
            enabled: true,
            monthly_budget_usd: 0.2
        }
    );
}

#[test]
fn owned_mutation_budget_after_failure_saves_effective_off() {
    let (_root, dirs, control) = fixture();
    assert!(control.mutate_key(|| Err(DesktopError::KeyWrite)).is_err());
    assert!(
        DesktopControl::load(&dirs).snapshot().policy.enabled,
        "retained disk policy is still enabled"
    );
    control.begin_budget(0.0).unwrap().run().unwrap();
    assert_eq!(
        control.snapshot().policy,
        DesktopPolicy {
            enabled: false,
            monthly_budget_usd: 0.0
        }
    );
    assert!(
        !control.snapshot().failure_latched,
        "successful explicit policy save clears latch but does not enable"
    );
    assert_eq!(
        DesktopControl::load(&dirs).snapshot().policy,
        control.snapshot().policy
    );
}

#[test]
fn owned_mutation_key_write_only_runs_on_worker_and_preserves_latch() {
    let (_root, dirs, control) = fixture();
    assert!(control.mutate_key(|| Err(DesktopError::KeyWrite)).is_err());
    let before = disk(&dirs);
    let ticket = control.begin_key().unwrap();
    assert_eq!(disk(&dirs), before);
    assert_eq!(
        fs::read(dirs.config.join("secrets.json")).unwrap(),
        b"fake-key sentinel"
    );
    let secret_path = dirs.config.join("secrets.json");
    let worker = std::thread::spawn(move || {
        ticket
            .run(|| fs::write(secret_path, b"fake replacement").map_err(|_| DesktopError::KeyWrite))
    });
    worker.join().unwrap().unwrap();
    failed(&control);
    assert_eq!(disk(&dirs), before);
    assert_eq!(
        fs::read(dirs.config.join("secrets.json")).unwrap(),
        b"fake replacement"
    );
    assert_eq!(
        fs::read(dirs.config.join("settings.json")).unwrap(),
        b"general settings sentinel"
    );
}
