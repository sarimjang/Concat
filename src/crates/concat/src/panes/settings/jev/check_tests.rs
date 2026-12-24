// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;
use concat_host::jev::{
    Unavailable,
    desktop::{DesktopControl, DesktopPolicy},
};
use std::{
    fs,
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

struct Fixture {
    dirs: AppDirs,
    control: Arc<DesktopControl>,
}
impl Fixture {
    fn new(key: bool) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "concat-check-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        let dirs = AppDirs {
            config: root.clone(),
            data: root,
        };
        if key {
            fs::write(
                dirs.config.join("secrets.json"),
                br#"{"jevApiKey":"fake-check-only"}"#,
            )
            .unwrap();
        }
        let control = Arc::new(DesktopControl::load(&dirs));
        control
            .save_policy(DesktopPolicy {
                enabled: false,
                monthly_budget_usd: 0.0,
            })
            .unwrap();
        Self { dirs, control }
    }
    fn run(&self, endpoint: &str) -> CheckOutcome {
        let capture = self.control.capture().unwrap();
        let work = capture.reserve_check().unwrap();
        run(&self.dirs, capture, &work, Some(endpoint))
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dirs.config);
    }
}

#[test]
// spectra-scenario: jev-mcp-tools / Explicit check does not enable desktop use
fn explicit_check_while_disabled_get_models_has_no_body_or_ledger() {
    let f = Fixture::new(true);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = std::thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let mut request = Vec::new();
        let mut byte = [0];
        while !request.ends_with(b"\r\n\r\n") {
            match socket.read(&mut byte) {
                Ok(1) => request.push(byte[0]),
                _ => return request,
            }
        }
        let body = r#"{"models":[{"name":"server-private-model"}]}"#;
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        socket.write_all(response.as_bytes()).unwrap();
        request
    });
    let before = f.control.snapshot();
    let files = || {
        let mut entries: Vec<_> = fs::read_dir(&f.dirs.data)
            .unwrap()
            .map(|e| {
                let entry = e.unwrap();
                (entry.file_name(), fs::read(entry.path()).unwrap())
            })
            .collect();
        entries.sort_by(|a, b| a.0.cmp(&b.0));
        entries
    };
    let files_before = files();
    let mut state = super::super::jev::State::new(before);
    state.open(before);
    let (stamp, capture, work) = state.begin_check(&f.control).unwrap();
    assert_eq!(state.view().check_pending, Some(stamp));
    assert!(!state.view().enabled);
    let dirs = f.dirs.clone();
    let caller = std::thread::current().id();
    let (published, receive) = std::sync::mpsc::channel();
    dispatch(
        work,
        move |work| {
            assert_ne!(
                std::thread::current().id(),
                caller,
                "HTTP belongs off the event-loop caller"
            );
            run(&dirs, capture, work, Some(&format!("http://{address}")))
        },
        move |outcome, work| {
            published.send((outcome, work)).unwrap();
        },
        |job| {
            std::thread::Builder::new()
                .spawn(job)
                .map(|_| ())
                .map_err(|_| ())
        },
    )
    .unwrap();
    let (result, work) = receive.recv_timeout(Duration::from_secs(5)).unwrap();
    state.event(
        super::super::jev::Event::CheckFinished(stamp, result),
        f.control.snapshot(),
    );
    assert_eq!(state.view().check_outcome, Some(CheckOutcome::Success));
    assert!(state.view().check_pending.is_none());
    assert!(!state.view().enabled);
    assert!(
        f.control.capture().unwrap().reserve_check().is_err(),
        "publication retains work"
    );
    drop(work);
    assert!(f.control.capture().unwrap().reserve_check().is_ok());
    // Wake accept on a stub/no-connect failure so the RED test leaves no thread behind.
    let _ = TcpStream::connect(address);
    let request = String::from_utf8(server.join().unwrap()).unwrap();
    assert_eq!(result, CheckOutcome::Success);
    assert!(
        request.starts_with("GET /v1/models HTTP/1.1\r\n"),
        "{request}"
    );
    assert!(!request.to_ascii_lowercase().contains("transfer-encoding:"));
    for line in request
        .lines()
        .filter(|line| line.to_ascii_lowercase().starts_with("content-length:"))
    {
        assert_eq!(line.split_once(':').unwrap().1.trim(), "0");
    }
    assert_eq!(
        files(),
        files_before,
        "check must not create or change usage/config files"
    );
    assert_eq!(f.control.snapshot(), before);
    let mut api = concat_api::Api::with_dirs(f.dirs.clone(), Arc::new(|_| {}));
    api.use_jev_desktop(Arc::clone(&f.control));
    let status = match api.dispatch(concat_api::Request::JevStatus) {
        concat_api::Response::Result(reply @ concat_api::Reply::JevStatus(_)) => {
            serde_json::to_value(reply).unwrap()
        }
        _ => panic!("expected desktop status after check"),
    };
    assert_eq!(status["state"], "disabled");
    assert_eq!(status["reason"], "user_disabled");
    assert_eq!(status["keySource"], "saved");
    assert!(!status.to_string().contains("fake-check-only"));
    assert_eq!(
        files(),
        files_before,
        "status after check is also read-only"
    );
    assert!(!format!("{result:?}").contains("server-private-model"));
}

#[test]
fn no_key_and_readonly_credential_error_make_zero_connections_and_no_policy_change() {
    let f = Fixture::new(false);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let endpoint = format!("http://{}", listener.local_addr().unwrap());
    let before = f.control.snapshot();
    assert_eq!(f.run(&endpoint), CheckOutcome::NoKey);
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    fs::write(
        f.dirs.config.join("secrets.json"),
        b"private-corrupt-payload",
    )
    .unwrap();
    let result = f.run(&endpoint);
    assert_eq!(result, CheckOutcome::KeyUnreadable);
    assert!(!format!("{result:?}").contains("private-corrupt-payload"));
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    assert_eq!(f.control.snapshot(), before);
}

#[test]
fn spawn_failure_and_panic_release_check_without_policy_latch() {
    let f = Fixture::new(false);
    let before = f.control.snapshot();
    let work = f.control.capture().unwrap().reserve_check().unwrap();
    assert!(
        dispatch(
            work,
            |_| CheckOutcome::Success,
            |_, _| panic!("spawn failed"),
            |job| {
                drop(job);
                Err(())
            }
        )
        .is_err()
    );
    let work = f.control.capture().unwrap().reserve_check().unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    dispatch(
        work,
        |_| panic!("private-worker-panic"),
        move |outcome, work| {
            drop(work);
            tx.send(outcome).unwrap();
        },
        |job| {
            job();
            Ok(())
        },
    )
    .unwrap();
    assert_eq!(
        rx.recv_timeout(Duration::from_secs(3)).unwrap(),
        CheckOutcome::WorkerFailed
    );
    assert!(f.control.capture().unwrap().reserve_check().is_ok());
    assert_eq!(f.control.snapshot(), before);
}

#[test]
fn dispatch_nonblocking_and_check_slot_retained_through_publication() {
    let f = Fixture::new(false);
    let before = f.control.snapshot();
    let work = f.control.capture().unwrap().reserve_check().unwrap();
    let (entered_tx, entered_rx) = std::sync::mpsc::channel();
    let (release_tx, release_rx) = std::sync::mpsc::channel();
    let (published_tx, published_rx) = std::sync::mpsc::channel();
    let (finish_tx, finish_rx) = std::sync::mpsc::channel();
    let (done_tx, done_rx) = std::sync::mpsc::channel();
    dispatch(
        work,
        move |_| {
            entered_tx.send(()).unwrap();
            release_rx.recv_timeout(Duration::from_secs(3)).unwrap();
            CheckOutcome::Success
        },
        move |outcome, work| {
            published_tx.send(outcome).unwrap();
            finish_rx.recv_timeout(Duration::from_secs(3)).unwrap();
            drop(work);
            done_tx.send(()).unwrap();
        },
        |job| {
            std::thread::Builder::new()
                .spawn(job)
                .map(|_| ())
                .map_err(|_| ())
        },
    )
    .unwrap();
    // Reaching this barrier proves dispatch returned while execution is blocked.
    entered_rx.recv_timeout(Duration::from_secs(3)).unwrap();
    assert!(f.control.capture().unwrap().reserve_check().is_err());
    release_tx.send(()).unwrap();
    assert_eq!(
        published_rx.recv_timeout(Duration::from_secs(3)).unwrap(),
        CheckOutcome::Success
    );
    assert!(
        f.control.capture().unwrap().reserve_check().is_err(),
        "slot must cover UI publication"
    );
    finish_tx.send(()).unwrap();
    done_rx.recv_timeout(Duration::from_secs(3)).unwrap();
    assert!(f.control.capture().unwrap().reserve_check().is_ok());
    assert_eq!(f.control.snapshot(), before);
}

#[test]
fn captured_generation_changed_before_saved_key_load_never_connects() {
    let f = Fixture::new(true);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let endpoint = format!("http://{}", listener.local_addr().unwrap());
    let capture = f.control.capture().unwrap();
    let work = capture.reserve_check().unwrap();
    let dirs = f.dirs.clone();
    let (entered_tx, entered_rx) = std::sync::mpsc::channel();
    let (release_tx, release_rx) = std::sync::mpsc::channel();
    let worker = std::thread::spawn(move || {
        entered_tx.send(()).unwrap();
        release_rx.recv_timeout(Duration::from_secs(3)).unwrap();
        run(&dirs, capture, &work, Some(&endpoint))
    });
    entered_rx.recv_timeout(Duration::from_secs(3)).unwrap();
    f.control
        .mutate_key(|| {
            fs::write(
                f.dirs.config.join("secrets.json"),
                br#"{"jevApiKey":"fake-rotated"}"#,
            )
            .map_err(|_| concat_host::jev::desktop::DesktopError::KeyWrite)
        })
        .unwrap();
    release_tx.send(()).unwrap();
    assert_ne!(worker.join().unwrap(), CheckOutcome::Success);
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    assert!(!f.control.snapshot().failure_latched);
}

#[test]
fn rotation_during_saved_key_load_cannot_rebind_old_capture_or_connect() {
    let f = Fixture::new(true);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let endpoint = format!("http://{}", listener.local_addr().unwrap());
    let capture = f.control.capture().unwrap();
    let work = capture.reserve_check().unwrap();
    let dirs = f.dirs.clone();
    let (loaded_tx, loaded_rx) = std::sync::mpsc::channel();
    let (release_tx, release_rx) = std::sync::mpsc::channel();
    let worker = std::thread::spawn(move || {
        run_with_loader(&dirs, capture, &work, Some(&endpoint), || {
            let old_key = KeySource::Saved.key(&dirs).map_err(|_| ());
            loaded_tx.send(()).unwrap();
            release_rx.recv_timeout(Duration::from_secs(3)).unwrap();
            old_key
        })
    });
    loaded_rx.recv_timeout(Duration::from_secs(3)).unwrap();
    f.control
        .mutate_key(|| {
            fs::write(
                f.dirs.config.join("secrets.json"),
                br#"{"jevApiKey":"fake-rotated-during-load"}"#,
            )
            .map_err(|_| concat_host::jev::desktop::DesktopError::KeyWrite)
        })
        .unwrap();
    release_tx.send(()).unwrap();
    assert_ne!(worker.join().unwrap(), CheckOutcome::Success);
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    assert!(!f.control.snapshot().failure_latched);
}

#[test]
// spectra-scenario: jev-settings / Late check result
fn admitted_check_close_discards_actual_late_response_without_rotation() {
    admitted_late_response(false);
}

#[test]
// spectra-scenario: jev-settings / Late check result
fn admitted_check_rotation_discards_actual_late_response_without_close() {
    admitted_late_response(true);
}

// Isolate the two invalidators: neither may pass only because the other ran.
fn admitted_late_response(rotate: bool) {
    use super::super::jev::{Event, State};
    let f = Fixture::new(true);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let (admitted_tx, admitted_rx) = std::sync::mpsc::channel();
    let (respond_tx, respond_rx) = std::sync::mpsc::channel();
    let server = std::thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let mut bytes = Vec::new();
        let mut byte = [0];
        while !bytes.ends_with(b"\r\n\r\n") {
            if socket.read(&mut byte).unwrap_or(0) != 1 {
                return;
            }
            bytes.push(byte[0]);
        }
        admitted_tx.send(()).unwrap();
        respond_rx.recv_timeout(Duration::from_secs(3)).unwrap();
        let body = r#"{"models":[]}"#;
        write!(
            socket,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        )
        .unwrap();
    });
    let mut state = State::new(f.control.snapshot());
    state.open(f.control.snapshot());
    let (stamp, capture, work) = state.begin_check(&f.control).unwrap();
    let dirs = f.dirs.clone();
    let worker = std::thread::spawn(move || {
        let result = run(&dirs, capture, &work, Some(&format!("http://{address}")));
        (result, work)
    });
    let admitted = admitted_rx.recv_timeout(Duration::from_secs(3));
    if admitted.is_err() {
        let _ = TcpStream::connect(address);
        let _ = worker.join();
        let _ = server.join();
        panic!("check did not reach loopback server");
    }
    let before = f.control.snapshot();
    let epoch = state.view().epoch;
    if rotate {
        let (op, mutation) = state.begin_clear(&f.control).unwrap();
        run_key_rotation(&f, mutation);
        state.event(Event::Finished(op, Ok(())), f.control.snapshot());
        assert_eq!(state.view().epoch, epoch);
        assert!(state.view().open);
        assert!(f.control.snapshot().generation > before.generation);
    } else {
        state.close();
        assert_eq!(f.control.snapshot(), before, "close alone must not rotate");
    }
    assert!(!state.check_enabled(&f.control));
    respond_tx.send(()).unwrap();
    let (outcome, work) = worker.join().unwrap();
    server.join().unwrap();
    if rotate {
        assert_ne!(outcome, CheckOutcome::Success);
    } else {
        assert_eq!(
            outcome,
            CheckOutcome::Success,
            "close does not cancel transport"
        );
    }
    let visible = state.view();
    state.event(Event::CheckFinished(stamp, outcome), f.control.snapshot());
    let mut expected = visible;
    expected.check_pending = None;
    assert_eq!(
        state.view(),
        expected,
        "late completion only releases its pending stamp"
    );
    assert!(f.control.capture().unwrap().reserve_check().is_err());
    drop(work);
    if !rotate {
        assert!(!state.view().open, "completion must not reopen the sheet");
        state.open(f.control.snapshot());
        state.event(Event::CheckFinished(stamp, outcome), f.control.snapshot());
        assert!(state.view().check_outcome.is_none());
    }
    assert!(state.check_enabled(&f.control));
    assert!(!f.control.snapshot().failure_latched);
}

fn run_key_rotation(f: &Fixture, mutation: concat_host::jev::desktop::KeyMutation) {
    mutation
        .run(|| {
            fs::write(
                f.dirs.config.join("secrets.json"),
                br#"{"jevApiKey":"fake-independent-rotation"}"#,
            )
            .map_err(|_| concat_host::jev::desktop::DesktopError::KeyWrite)
        })
        .unwrap();
}

#[test]
fn every_stable_failure_has_a_payload_free_localized_category() {
    for (error, expected, suffix) in [
        (
            Unavailable::UserDisabled,
            CheckOutcome::UserDisabled,
            "UserDisabled",
        ),
        (Unavailable::NoKey, CheckOutcome::NoKey, "NoKey"),
        (
            Unavailable::BudgetExceeded {
                spent_usd: 2.0,
                budget_usd: 1.0,
            },
            CheckOutcome::BudgetExceeded,
            "BudgetExceeded",
        ),
        (
            Unavailable::BudgetUnknown,
            CheckOutcome::BudgetUnknown,
            "BudgetUnknown",
        ),
        (Unavailable::Busy, CheckOutcome::Busy, "Busy"),
        (Unavailable::Offline, CheckOutcome::Offline, "Offline"),
        (
            Unavailable::UntrustedCertificate,
            CheckOutcome::UntrustedCertificate,
            "UntrustedCertificate",
        ),
        (Unavailable::Timeout, CheckOutcome::Timeout, "Timeout"),
        (
            Unavailable::Unauthorized,
            CheckOutcome::Unauthorized,
            "Unauthorized",
        ),
        (
            Unavailable::RateLimited,
            CheckOutcome::RateLimited,
            "RateLimited",
        ),
        (
            Unavailable::Overloaded,
            CheckOutcome::Overloaded,
            "Overloaded",
        ),
        (
            Unavailable::Rejected {
                status: 400,
                detail: "private-server-body".into(),
            },
            CheckOutcome::Rejected,
            "Rejected",
        ),
        (
            Unavailable::ServerError { status: 503 },
            CheckOutcome::ServerError,
            "ServerError",
        ),
        (Unavailable::Malformed, CheckOutcome::Malformed, "Malformed"),
    ] {
        let outcome = CheckOutcome::from_unavailable(error);
        assert_eq!(outcome, expected);
        assert_eq!(
            outcome.translation_key(),
            format!("settings.jevCheck{suffix}")
        );
        assert!(!format!("{outcome:?}").contains("private-server-body"));
    }
    for (outcome, suffix) in [
        (CheckOutcome::Success, "Success"),
        (CheckOutcome::KeyUnreadable, "KeyUnreadable"),
        (CheckOutcome::WorkerFailed, "WorkerFailed"),
    ] {
        assert_eq!(
            outcome.translation_key(),
            format!("settings.jevCheck{suffix}")
        );
    }
}
