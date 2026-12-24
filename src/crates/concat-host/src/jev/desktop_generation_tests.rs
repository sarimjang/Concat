// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Task 1.3 production-API RED contracts; all credentials and endpoints are fake.
use super::desktop::{DesktopCapture, DesktopControl, DesktopPolicy, SearchConsumer};
use super::fake::{Fake, Reply, Untouched};
use super::wire::tests::search;
use super::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};

fn fixture(enabled: bool) -> (tempfile::TempDir, AppDirs, Arc<DesktopControl>) {
    let root = tempfile::tempdir().unwrap();
    let dirs = AppDirs::under(root.path());
    let control = Arc::new(DesktopControl::load(&dirs));
    set(&control, enabled);
    (root, dirs, control)
}

fn set(control: &DesktopControl, enabled: bool) {
    control
        .save_policy(DesktopPolicy {
            enabled,
            monthly_budget_usd: 0.04,
        })
        .unwrap();
}

fn client(dirs: &AppDirs, url: &str, capture: DesktopCapture) -> JevClient {
    // Capture is a caller argument: it necessarily precedes credential loading.
    JevClient::new(
        Some(Secret::new("ts_fake_generation_key").unwrap()),
        JevConfig {
            max_in_flight: 1,
            read_timeout: Duration::from_secs(3),
            queue_wait: Duration::from_secs(3),
            ..JevConfig::default()
        },
        dirs,
    )
    .with_endpoint(url)
    .unwrap()
    .with_desktop(capture)
}

fn answer() -> String {
    serde_json::json!({
        "model": "jev-1.14.0",
        "answers": {
            "best": {"type":"choice", "choice":"blur", "confidence":0.8,
                "probabilities":{"zoom":0.05,"blur":0.9,"fade":0.05}},
            "exists":{"type":"noul","noul":0.97}
        },
        "usage":{"input_tokens":2563,"output_tokens":0}
    })
    .to_string()
}

/// A one-shot boundary latch, not a sleep-based ordering assertion.
fn gate(client: &mut JevClient, point: DesktopHookPoint) -> (mpsc::Receiver<()>, mpsc::Sender<()>) {
    let (entered_tx, entered_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let release_rx = Mutex::new(release_rx);
    let first = AtomicBool::new(true);
    client.desktop_hook = Some(Arc::new(move |at| {
        if at == point && first.swap(false, Ordering::SeqCst) {
            entered_tx.send(()).unwrap();
            release_rx
                .lock()
                .unwrap()
                .recv_timeout(Duration::from_secs(10))
                .unwrap();
        }
    }));
    (entered_rx, release_tx)
}

fn entered(rx: &mpsc::Receiver<()>) {
    rx.recv_timeout(Duration::from_secs(5))
        .expect("worker reached controlled boundary");
}

#[test]
fn desktop_generation_admission_update_before_send_is_zero_http() {
    let (_root, dirs, control) = fixture(true);
    let port = Untouched::new();
    let ticket = control.capture().unwrap();
    let work = ticket.reserve_search(SearchConsumer::Gui).unwrap();
    let mut client = client(&dirs, &port.url, ticket);
    let (at, release) = gate(&mut client, DesktopHookPoint::BeforeAttempt);
    let worker = std::thread::spawn(move || {
        let result = client.ask_with_work(&search(), &work);
        (result, client.spend().unwrap())
    });
    entered(&at);
    set(&control, false);
    release.send(()).unwrap();
    let (result, spend) = worker.join().unwrap();
    assert_eq!(spend.input_tokens, 0);
    assert_eq!(spend.usd, 0.0);
    // Budget preflight deliberately opens an appendable ledger before HTTP.
    // An empty file is not a billed record; check bytes, not file existence.
    let entries: Vec<_> = std::fs::read_dir(dirs.data.join("jev-usage"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert!(
        !entries.is_empty(),
        "budget preflight exercised ledger preparation"
    );
    for path in entries {
        assert!(
            std::fs::read(path).unwrap().is_empty(),
            "unadmitted work must append no usage record"
        );
    }
    assert!(
        !port.connected(),
        "invalidated attempt must never open a socket"
    );
    assert_eq!(result.unwrap_err().reason(), "user_disabled");
}

#[test]
// spectra-scenario: jev-client / Admission wins the update race
// Companion API old/new waiter and GUI stale-worker tests prove cache/publication exclusion.
fn desktop_generation_admission_winner_bills_but_discards_old_reply() {
    let (_root, dirs, control) = fixture(true);
    let fake = Fake::answering(vec![Reply::ok(answer())]);
    let ticket = control.capture().unwrap();
    let work = ticket.reserve_search(SearchConsumer::Api).unwrap();
    let mut client = client(&dirs, &fake.url, ticket.clone());
    let (at, release) = gate(&mut client, DesktopHookPoint::AfterAdmission);
    let worker = std::thread::spawn(move || {
        let result = client.ask_with_work(&search(), &work);
        (result, client.spend().unwrap())
    });
    entered(&at);
    set(&control, false);
    release.send(()).unwrap();
    let (result, spend) = worker.join().unwrap();
    assert_eq!(
        fake.received().len(),
        1,
        "already admitted attempt may finish"
    );
    assert_eq!(spend.input_tokens, 2563, "obsolete success still bills");
    assert!((spend.usd - 2563.0 * 0.000000042).abs() < 1e-12);
    let persisted = super::usage::read_usage(&dirs, 0.04).spend.unwrap();
    assert_eq!(
        persisted.input_tokens, 2563,
        "a fresh local reader sees obsolete billing"
    );
    assert_eq!(persisted.usd, spend.usd);
    assert_eq!(result.unwrap_err().reason(), "user_disabled");
    // Err prevents a reply escaping this client; actual cache/publication is consumer-owned.
    assert!(ticket.ensure_current().is_err());
}

#[test]
fn desktop_generation_admission_held_response_rotation_is_busy() {
    let (_root, dirs, control) = fixture(true);
    let fake = Fake::answering(vec![Reply::ok(answer())]);
    let ticket = control.capture().unwrap();
    let work = ticket.reserve_search(SearchConsumer::Api).unwrap();
    let mut client = client(&dirs, &fake.url, ticket);
    let (at, release) = gate(&mut client, DesktopHookPoint::AfterResponse);
    let worker = std::thread::spawn(move || {
        let result = client.ask_with_work(&search(), &work);
        (result, client.spend().unwrap())
    });
    entered(&at);
    control.mutate_key(|| Ok(())).unwrap();
    release.send(()).unwrap();
    let (result, spend) = worker.join().unwrap();
    assert_eq!(spend.input_tokens, 2563);
    assert_eq!(result.unwrap_err().reason(), "busy");
}

#[test]
// spectra-scenario: jev-client / Retry loses admission
// Nonzero selected-backoff boundary, not observation inside OS sleep. The API
// desktop_update_before_admission_delivers_one_substring_fallback_per_waiter
// supplies real fallback publication for the same stale-admission refusal.
fn desktop_generation_admission_retry_rechecks_after_controlled_backoff() {
    let (_root, dirs, control) = fixture(true);
    let fake = Fake::answering(vec![
        Reply::status(429, "{}").header("Retry-After", "1"),
        Reply::ok(answer()),
    ]);
    let ticket = control.capture().unwrap();
    let work = ticket.reserve_search(SearchConsumer::Gui).unwrap();
    let mut client = client(&dirs, &fake.url, ticket);
    let (at, release) = gate(&mut client, DesktopHookPoint::BeforeRetry);
    let worker = std::thread::spawn(move || client.ask_with_work(&search(), &work));
    entered(&at);
    assert_eq!(fake.received().len(), 1);
    control.mutate_key(|| Ok(())).unwrap();
    let released = Instant::now();
    release.send(()).unwrap();
    let result = worker.join().unwrap();
    assert!(
        released.elapsed() >= Duration::from_secs(1),
        "the selected nonzero backoff must run"
    );
    assert_eq!(
        fake.received().len(),
        1,
        "no second HTTP attempt after rotation"
    );
    assert_eq!(result.unwrap_err().reason(), "busy");
}

// spectra-scenario: jev-client / Queue and explicit check
#[test]
fn desktop_generation_admission_queued_check_invalidated_while_off() {
    let (_root, dirs, control) = fixture(false);
    let port = Untouched::new();
    let ticket = control.capture().unwrap();
    let work = ticket.reserve_check().unwrap();
    let mut made = client(&dirs, &port.url, ticket);
    let (at_tx, at) = mpsc::channel();
    made.slots.wait_observed = Some(at_tx);
    let made = Arc::new(made);
    // Occupy the actual transport slot, not a copied counter.
    let occupied = made.slots.take(Duration::ZERO).unwrap();
    let worker_client = Arc::clone(&made);
    let worker = std::thread::spawn(move || worker_client.check_with_work(&work));
    entered(&at);
    // Notification occurs with the slot mutex held. Acquiring that same
    // mutex proves the worker released it into the real Condvar wait.
    let waiting = made.slots.taken.lock().unwrap();
    assert_eq!(*waiting, 1);
    assert!(
        !worker.is_finished(),
        "check remains queued behind the held slot"
    );
    control.mutate_key(|| Ok(())).unwrap();
    drop(waiting);
    drop(occupied);
    let result = worker.join().unwrap();
    assert!(!port.connected());
    assert_eq!(result.unwrap_err().reason(), "user_disabled");
}

#[test]
// spectra-scenario: jev-mcp-tools / Desktop disabled reason precedes key reasons
// Compose with desktop_status_policy_off_pending_and_failure_precede_key_errors
// for the full reason matrix; this test observes readonly transport absence.
fn readonly_status_and_unknown_usage_emit_no_http_with_positive_observer_control() {
    let (_root, dirs, control) = fixture(false);
    let observed = super::observe_http(&dirs);
    let fake = Fake::answering(vec![Reply::ok(r#"{"models":[{"name":"jev-1.14.0"}]}"#)]);
    let probe = JevClient::new(
        Some(Secret::new("fake-observer-control").unwrap()),
        JevConfig::default(),
        &dirs,
    )
    .with_endpoint(&fake.url)
    .unwrap();
    assert!(probe.check().is_ok());
    assert_eq!(
        observed.swap(0, Ordering::SeqCst),
        1,
        "observer must see real HTTP"
    );
    assert_eq!(fake.received().len(), 1);

    // Missing saved key, off and pending status: all use the real status reader.
    let off = super::status::desktop_status(&control, &dirs);
    assert_eq!(
        off.state,
        JevState::Disabled {
            reason: Disabled::UserDisabled
        }
    );
    assert_eq!(off.usage.unwrap().input_tokens, 0);
    let pending = control.begin_enabled(true).unwrap();
    let status = super::status::desktop_status(&control, &dirs);
    assert_eq!(
        status.state,
        JevState::Disabled {
            reason: Disabled::UserDisabled
        }
    );
    assert_eq!(status.key_source, KeySource::Saved);
    assert_eq!(status.usage.unwrap().input_tokens, 0);
    drop(pending);

    // A non-directory ledger root is unreadable in every UTC month.
    std::fs::write(dirs.data.join("jev-usage"), b"not a directory").unwrap();
    let before = control.snapshot();
    let usage = super::usage::read_usage(&dirs, before.policy.monthly_budget_usd);
    assert!(usage.spend.is_none());
    assert_eq!(control.snapshot(), before);
    assert_eq!(
        observed.load(Ordering::SeqCst),
        0,
        "readonly projections must never attempt HTTP"
    );
}

#[test]
fn desktop_generation_admission_work_caps_survive_rotation_and_release_only_owned_place() {
    let (_root, _dirs, control) = fixture(true);
    let capture = control.capture().unwrap();
    let mut gui: Vec<_> = (0..4)
        .map(|_| capture.reserve_search(SearchConsumer::Gui).unwrap())
        .collect();
    let api: Vec<_> = (0..4)
        .map(|_| capture.reserve_search(SearchConsumer::Api).unwrap())
        .collect();
    let check = capture.reserve_check().unwrap();
    for _ in 0..6 {
        control.mutate_key(|| Ok(())).unwrap();
        let fresh = control.capture().unwrap();
        assert!(fresh.reserve_search(SearchConsumer::Gui).is_err());
        assert!(fresh.reserve_search(SearchConsumer::Api).is_err());
        assert!(
            fresh.reserve_check().is_err(),
            "reopened sheet cannot start a second check"
        );
    }
    let fresh = control.capture().unwrap();
    drop(gui.pop());
    let replacement = fresh.reserve_search(SearchConsumer::Gui).unwrap();
    assert!(fresh.reserve_search(SearchConsumer::Gui).is_err());
    drop(gui.pop());
    let replacement_two = fresh.reserve_search(SearchConsumer::Gui).unwrap();
    assert!(
        fresh.reserve_search(SearchConsumer::Gui).is_err(),
        "old completion frees only one old place"
    );
    assert!(fresh.reserve_search(SearchConsumer::Api).is_err());
    drop((gui, api, replacement, replacement_two, check));
    assert!(fresh.reserve_check().is_ok());
    assert!(fresh.reserve_search(SearchConsumer::Gui).is_ok());
    assert!(fresh.reserve_search(SearchConsumer::Api).is_ok());
}

#[test]
fn desktop_generation_admission_old_capture_never_rebinds_old_key_to_new_generation() {
    let (_root, dirs, control) = fixture(true);
    let old = control.capture().unwrap();
    let generation = old.generation();
    let work = old.reserve_search(SearchConsumer::Gui).unwrap();
    control.mutate_key(|| Ok(())).unwrap();
    let port = Untouched::new();
    let made = client(&dirs, &port.url, old.clone());
    assert_eq!(old.generation(), generation);
    let result = made.ask_with_work(&search(), &work);
    assert!(!port.connected());
    assert_eq!(result.unwrap_err().reason(), "busy");
    assert!(old.ensure_current().is_err());
}

#[test]
fn desktop_generation_admission_capture_unavailable_during_key_io() {
    let (_root, _dirs, control) = fixture(true);
    let cloned = Arc::clone(&control);
    let (at_tx, at_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let worker = std::thread::spawn(move || {
        cloned.mutate_key(|| {
            at_tx.send(()).unwrap();
            release_rx.recv_timeout(Duration::from_secs(5)).unwrap();
            Ok(())
        })
    });
    entered(&at_rx);
    let captured = control.capture();
    release_tx.send(()).unwrap();
    worker.join().unwrap().unwrap();
    assert!(
        captured.is_err(),
        "never pair a partially replaced key with a fresh ticket"
    );
}

#[test]
fn desktop_generation_admission_explicit_check_only_and_headless_unchanged() {
    let (_root, dirs, control) = fixture(false);
    let fake = Fake::answering(vec![
        Reply::ok(r#"{"models":[{"name":"jev-1.14.0"}]}"#),
        Reply::ok(r#"{"models":[{"name":"jev-1.14.0"}]}"#),
    ]);
    let ticket = control.capture().unwrap();
    let made = client(&dirs, &fake.url, ticket.clone());
    assert!(
        made.check_with_work(&ticket.reserve_check().unwrap())
            .is_ok()
    );
    assert_eq!(fake.received().len(), 1);
    assert!(
        made.check().is_err(),
        "bound check needs an explicit owned authority"
    );
    assert_eq!(fake.received().len(), 1);
}

#[test]
fn desktop_generation_admission_headless_unbound_ignores_policy() {
    let (_root, dirs, _control) = fixture(false);
    let fake = Fake::answering(vec![Reply::ok(r#"{"models":[{"name":"jev-1.14.0"}]}"#)]);
    let headless = JevClient::new(
        Some(Secret::new("ts_fake_headless").unwrap()),
        JevConfig::default(),
        &dirs,
    )
    .with_endpoint(&fake.url)
    .unwrap();
    assert!(headless.check().is_ok());
    assert_eq!(headless.config.monthly_budget_usd, 1.0);
}

#[test]
fn desktop_generation_admission_search_permit_is_not_check_authority() {
    let (_root, dirs, control) = fixture(true);
    let fake = Fake::answering(vec![Reply::ok(r#"{"models":[]}"#)]);
    let ticket = control.capture().unwrap();
    let work = ticket.reserve_search(SearchConsumer::Gui).unwrap();
    let made = client(&dirs, &fake.url, ticket);
    assert!(made.check_with_work(&work).is_err());
    assert_eq!(fake.connections(), 0);
}

#[test]
fn desktop_generation_admission_other_control_permit_is_refused() {
    let (_root, dirs, control) = fixture(true);
    let (_other_root, _other_dirs, other) = fixture(true);
    let fake = Fake::answering(vec![Reply::ok(r#"{"models":[]}"#)]);
    let work = other.capture().unwrap().reserve_check().unwrap();
    let made = client(&dirs, &fake.url, control.capture().unwrap());
    assert!(made.check_with_work(&work).is_err());
    assert_eq!(fake.connections(), 0);
}

#[test]
fn desktop_generation_admission_api_pool_is_four() {
    let (_root, _dirs, control) = fixture(true);
    let ticket = control.capture().unwrap();
    let _held: Vec<_> = (0..4)
        .map(|_| ticket.reserve_search(SearchConsumer::Api).unwrap())
        .collect();
    control.mutate_key(|| Ok(())).unwrap();
    assert!(
        control
            .capture()
            .unwrap()
            .reserve_search(SearchConsumer::Api)
            .is_err()
    );
}

#[test]
fn desktop_generation_admission_check_pool_is_one() {
    let (_root, _dirs, control) = fixture(false);
    let _held = control.capture().unwrap().reserve_check().unwrap();
    control.mutate_key(|| Ok(())).unwrap();
    assert!(control.capture().unwrap().reserve_check().is_err());
}

#[test]
fn desktop_generation_admission_work_authority_is_single_use() {
    let (_root, dirs, control) = fixture(false);
    let fake = Fake::answering(vec![
        Reply::ok(r#"{"models":[]}"#),
        Reply::ok(r#"{"models":[]}"#),
    ]);
    let ticket = control.capture().unwrap();
    let work = ticket.reserve_check().unwrap();
    let made = client(&dirs, &fake.url, ticket);
    assert!(made.check_with_work(&work).is_ok());
    assert!(
        made.check_with_work(&work).is_err(),
        "one user action cannot authorize another check"
    );
    assert_eq!(fake.received().len(), 1);
}

#[test]
fn desktop_generation_admission_work_and_client_generations_must_match() {
    for old_work in [false, true] {
        let (_root, dirs, control) = fixture(true);
        let fake = Fake::answering(vec![Reply::ok(r#"{"models":[]}"#)]);
        let old = control.capture().unwrap();
        let held = old_work.then(|| old.reserve_check().unwrap());
        control.mutate_key(|| Ok(())).unwrap();
        let fresh = control.capture().unwrap();
        let (binding, work) = if let Some(work) = held {
            (fresh, work)
        } else {
            (old, fresh.reserve_check().unwrap())
        };
        let made = client(&dirs, &fake.url, binding);
        assert!(made.check_with_work(&work).is_err());
        assert_eq!(fake.connections(), 0);
    }
}

#[test]
fn desktop_generation_admission_unbound_client_rejects_work() {
    let (_root, dirs, control) = fixture(true);
    let fake = Fake::answering(vec![Reply::ok(r#"{"models":[]}"#)]);
    let capture = control.capture().unwrap();
    let check = capture.reserve_check().unwrap();
    let search_work = capture.reserve_search(SearchConsumer::Gui).unwrap();
    let made = JevClient::new(
        Some(Secret::new("ts_fake_headless").unwrap()),
        JevConfig::default(),
        &dirs,
    )
    .with_endpoint(&fake.url)
    .unwrap();
    assert!(made.check_with_work(&check).is_err());
    assert!(made.ask_with_work(&search(), &search_work).is_err());
    assert_eq!(fake.connections(), 0);
    assert!(made.check().is_ok(), "legacy headless check remains usable");
}

#[test]
fn desktop_generation_admission_borrowed_authority_is_atomic() {
    let (_root, dirs, control) = fixture(false);
    let fake = Fake::answering(vec![Reply::ok(r#"{"models":[]}"#)]);
    let capture = control.capture().unwrap();
    let work = Arc::new(capture.reserve_check().unwrap());
    let made = Arc::new(client(&dirs, &fake.url, capture));
    let start = Arc::new(std::sync::Barrier::new(3));
    let workers: Vec<_> = (0..2)
        .map(|_| {
            let made = Arc::clone(&made);
            let work = Arc::clone(&work);
            let start = Arc::clone(&start);
            std::thread::spawn(move || {
                start.wait();
                made.check_with_work(&work)
            })
        })
        .collect();
    start.wait();
    let successes = workers
        .into_iter()
        .map(|worker| usize::from(worker.join().unwrap().is_ok()))
        .sum::<usize>();
    assert_eq!(successes, 1);
    assert_eq!(fake.received().len(), 1);
}

#[test]
fn desktop_generation_admission_worker_retains_check_until_publication_finishes() {
    let (_root, dirs, control) = fixture(false);
    let fake = Fake::answering(vec![Reply::ok(r#"{"models":[]}"#)]);
    let capture = control.capture().unwrap();
    let work = capture.reserve_check().unwrap();
    let made = client(&dirs, &fake.url, capture);
    let (finished_tx, finished_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let worker = std::thread::spawn(move || {
        made.check_with_work(&work).unwrap();
        finished_tx.send(()).unwrap();
        release_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        drop(work);
    });
    entered(&finished_rx);
    control.mutate_key(|| Ok(())).unwrap();
    let blocked = control.capture().unwrap().reserve_check().is_err();
    release_tx.send(()).unwrap();
    worker.join().unwrap();
    assert!(
        blocked,
        "HTTP completion does not release the enclosing worker's place"
    );
    assert!(control.capture().unwrap().reserve_check().is_ok());
}

#[test]
fn desktop_generation_admission_rebinding_cannot_refresh_old_client() {
    let (_root, dirs, control) = fixture(true);
    let fake = Fake::answering(vec![Reply::ok(r#"{"models":[]}"#)]);
    let old = control.capture().unwrap();
    let made = client(&dirs, &fake.url, old);
    control.mutate_key(|| Ok(())).unwrap();
    let fresh = control.capture().unwrap();
    let work = fresh.reserve_check().unwrap();
    let made = made.with_desktop(fresh);
    assert!(made.check_with_work(&work).is_err());
    assert_eq!(fake.connections(), 0);
}

#[test]
fn desktop_generation_admission_capture_exposes_effective_failure_disable() {
    let (_root, dirs, control) = fixture(true);
    assert!(
        control
            .mutate_key(|| Err(super::desktop::DesktopError::KeyWrite))
            .is_err()
    );
    let ticket = control.capture().unwrap();
    assert!(
        !ticket.policy().enabled,
        "capture must expose effective consent, not retained saved true"
    );
    assert!(ticket.reserve_search(SearchConsumer::Gui).is_err());
    let work = ticket.reserve_check().unwrap();
    let fake = Fake::answering(vec![Reply::ok(r#"{"models":[]}"#)]);
    let made = client(&dirs, &fake.url, ticket);
    assert!(
        made.check_with_work(&work).is_ok(),
        "explicit check remains allowed"
    );
    assert!(
        control.snapshot().failure_latched,
        "check cannot restore consent"
    );
}

#[test]
fn desktop_generation_admission_binding_uses_captured_budget_not_later_policy() {
    let (_root, dirs, control) = fixture(true);
    let ticket = control.capture().unwrap();
    control
        .save_policy(DesktopPolicy {
            enabled: true,
            monthly_budget_usd: 9.0,
        })
        .unwrap();
    let port = Untouched::new();
    let made = client(&dirs, &port.url, ticket.clone());
    assert_eq!(ticket.policy().monthly_budget_usd, 0.04);
    assert_eq!(made.config.monthly_budget_usd, 0.04);
    assert!(ticket.ensure_current().is_err());
}
