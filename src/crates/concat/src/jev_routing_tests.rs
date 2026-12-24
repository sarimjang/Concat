// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Concat contributors

//! Process-isolated tests of the callback bindings in start(), not replacement
//! handlers. No native event loop is entered and no provider endpoint is used.
use super::*;
use slint::platform::{
    Platform, WindowAdapter,
    software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
};
use slint::{ComponentHandle, Model};
use std::{
    cell::Cell,
    io::{Read, Write},
    net::TcpListener,
    sync::{Arc, Mutex, mpsc},
    time::{Duration, Instant},
};

thread_local! {
    static ACTIVE: Cell<bool> = const { Cell::new(false) };
    static CLOCK: Cell<u64> = const { Cell::new(0) };
    static CHECK_ENDPOINT: Cell<Option<std::net::SocketAddr>> = const { Cell::new(None) };
    static CHECK_STARTS: Cell<usize> = const { Cell::new(0) };
    static EVENTS: RefCell<Option<mpsc::Receiver<Box<dyn FnOnce() + Send>>>> = const { RefCell::new(None) };
}
pub(super) fn active() -> bool {
    ACTIVE.with(Cell::get)
}
pub(crate) fn check_endpoint() -> Option<String> {
    CHECK_ENDPOINT
        .with(|endpoint| endpoint.get())
        .map(|address| {
            assert!(address.ip().is_loopback());
            CHECK_STARTS.with(|count| count.set(count.get() + 1));
            format!("http://{address}")
        })
}

struct TestPlatform {
    sender: mpsc::Sender<Box<dyn FnOnce() + Send>>,
}
struct Proxy(mpsc::Sender<Box<dyn FnOnce() + Send>>);
impl slint::platform::EventLoopProxy for Proxy {
    fn quit_event_loop(&self) -> Result<(), slint::EventLoopError> {
        Ok(())
    }
    fn invoke_from_event_loop(
        &self,
        event: Box<dyn FnOnce() + Send>,
    ) -> Result<(), slint::EventLoopError> {
        self.0
            .send(event)
            .map_err(|_| slint::EventLoopError::EventLoopTerminated)
    }
}
impl Platform for TestPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(MinimalSoftwareWindow::new(RepaintBufferType::ReusedBuffer))
    }
    fn duration_since_start(&self) -> Duration {
        Duration::from_millis(CLOCK.with(Cell::get))
    }
    fn new_event_loop_proxy(&self) -> Option<Box<dyn slint::platform::EventLoopProxy>> {
        Some(Box::new(Proxy(self.sender.clone())))
    }
}
fn pump(ms: u64) {
    CLOCK.with(|clock| clock.set(clock.get() + ms));
    slint::platform::update_timers_and_animations();
    // Release the receiver borrow before executing callbacks: publication can
    // itself post more work to the same UI broker.
    for _ in 0..1000 {
        let event = EVENTS.with(|events| events.borrow().as_ref().unwrap().try_recv().ok());
        match event {
            Some(event) => event(),
            None => return,
        }
    }
    panic!("UI queue failed to quiesce");
}

fn isolated(case: &str, name: &str) {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "concat-routing-{}-{nonce}-{case}",
        std::process::id()
    ));
    std::fs::create_dir_all(root.join("tmp")).unwrap();
    let mut child = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", name, "--nocapture", "--test-threads=1"])
        .env_clear()
        .env("CONCAT_JEV_ROUTING_CHILD", case)
        .env("HOME", &root)
        .env("USERPROFILE", &root)
        .env("TMPDIR", root.join("tmp"))
        .env("APPDATA", root.join("config"))
        .env("LOCALAPPDATA", root.join("data"))
        .env("XDG_CONFIG_HOME", root.join("config"))
        .env("XDG_DATA_HOME", root.join("data"))
        .env("XDG_CACHE_HOME", root.join("cache"))
        .env("HF_HOME", root.join("hf"))
        .env("HF_HUB_CACHE", root.join("hf/hub"))
        .env_remove("TYPESAFE_API_KEY")
        .env_remove("JEV_API_KEY")
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(45);
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            let _ = std::fs::remove_dir_all(&root);
            panic!("routing child timed out");
        }
        std::thread::park_timeout(Duration::from_millis(10));
    };
    let completed = root.join("routing-completed").is_file();
    std::fs::remove_dir_all(&root).unwrap();
    assert!(status.success(), "isolated routing child failed");
    assert!(
        completed,
        "child did not execute the requested routing test"
    );
}
fn run(case: &str, name: &str) {
    if std::env::var("CONCAT_JEV_ROUTING_CHILD").as_deref() != Ok(case) {
        isolated(case, name);
        return;
    }
    let root = std::path::PathBuf::from(std::env::var_os("HOME").unwrap());
    assert!(
        root.file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with("concat-routing-")),
        "routing child requires its dedicated temporary HOME"
    );
    // Reject portable-mode redirection before start() can write anything.
    let dirs = concat_host::AppDirs::locate().unwrap();
    assert!(dirs.config.starts_with(&root) && dirs.data.starts_with(&root));
    if case == "existing" {
        let key = concat_host::secrets::Secret::new("ts_fake_routing_key").unwrap();
        concat_host::secrets::save_jev_key(&dirs, &key).unwrap();
    }
    let (sender, receiver) = mpsc::channel();
    EVENTS.with(|slot| *slot.borrow_mut() = Some(receiver));
    slint::platform::set_platform(Box::new(TestPlatform { sender })).unwrap();
    ACTIVE.with(|flag| flag.set(true));
    // smoke bypasses the crash marker; our hook returns before smoke's exit.
    start(None, true).unwrap();
    std::fs::write(root.join("routing-completed"), b"complete").unwrap();
}
#[test]
// spectra-scenario: asset-search / Existing non-ASCII query waits for fresh intent
// spectra-scenario: jev-settings / Upgrade with a saved key
// Upgrade also uses desktop_default_off_upgrade_keeps_saved_key_and_settings
// for preserved budget/preferences and desktop API default-off assertions.
fn existing_non_ascii_query_waits_for_fresh_intent() {
    run(
        "existing",
        "jev_routing_tests::existing_non_ascii_query_waits_for_fresh_intent",
    );
}
#[test]
// spectra-scenario: jev-settings / No automatic transmission
// Real App callbacks and both Jev transports; composed with
// real_widget_secret_lifecycle for the compiled input/draft lifecycle.
fn no_automatic_transmission_from_mutations_or_publish() {
    run(
        "automatic",
        "jev_routing_tests::no_automatic_transmission_from_mutations_or_publish",
    );
}

struct Server {
    address: std::net::SocketAddr,
    count: Arc<std::sync::atomic::AtomicUsize>,
    stop: Arc<std::sync::atomic::AtomicBool>,
    worker: Option<std::thread::JoinHandle<()>>,
    failure: Arc<Mutex<Option<String>>>,
}
impl Server {
    fn new() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        listener.set_nonblocking(true).unwrap();
        let count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let failure = Arc::new(Mutex::new(None));
        let (observed, stopping, failed) = (count.clone(), stop.clone(), failure.clone());
        let worker = std::thread::spawn(move || {
            let result = (|| -> std::io::Result<()> {
                while !stopping.load(std::sync::atomic::Ordering::SeqCst) {
                    let mut socket = match listener.accept() {
                        Ok((socket, _)) => socket,
                        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                            std::thread::park_timeout(Duration::from_millis(2));
                            continue;
                        }
                        Err(error) => return Err(error),
                    };
                    observed.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    socket.set_nonblocking(false)?;
                    socket.set_read_timeout(Some(Duration::from_secs(3)))?;
                    socket.set_write_timeout(Some(Duration::from_secs(3)))?;
                    let mut bytes = Vec::new();
                    let mut chunk = [0; 4096];
                    loop {
                        let n = socket.read(&mut chunk)?;
                        if n == 0 {
                            return Err(std::io::ErrorKind::UnexpectedEof.into());
                        }
                        bytes.extend_from_slice(&chunk[..n]);
                        if bytes.len() > 1_048_576 {
                            return Err(std::io::ErrorKind::InvalidData.into());
                        }
                        if let Some(end) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
                            let size: usize = String::from_utf8_lossy(&bytes[..end])
                                .lines()
                                .find_map(|line| {
                                    let (name, value) = line.split_once(':')?;
                                    name.eq_ignore_ascii_case("content-length")
                                        .then(|| value.trim().parse().ok())
                                        .flatten()
                                })
                                .unwrap_or(0);
                            if bytes.len() < end + 4 + size {
                                continue;
                            }
                            if bytes.starts_with(b"GET /v1/models HTTP/1.1\r\n") {
                                assert_eq!(size, 0, "models check must have no body");
                                let body = r#"{"models":[{"name":"jev-1.14.0"}]}"#;
                                write!(
                                    socket,
                                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                                    body.len(),
                                    body
                                )?;
                                break;
                            }
                            let asked: serde_json::Value =
                                serde_json::from_slice(&bytes[end + 4..end + 4 + size])?;
                            let options = asked["questions"]["best"]["criteria"]
                                .as_object()
                                .expect("choice candidates");
                            let probabilities: serde_json::Map<String, serde_json::Value> = options
                                .keys()
                                .map(|id| {
                                    (
                                        id.clone(),
                                        serde_json::json!(if id == "pixelate" {
                                            0.99
                                        } else if id == "no_match" {
                                            0.01
                                        } else {
                                            0.0
                                        }),
                                    )
                                })
                                .collect();
                            let body = serde_json::json!({"model":"jev-1.14.0", "answers":{
                                "best":{"type":"choice","choice":"pixelate","confidence":0.99,"probabilities":probabilities},
                                "exists":{"type":"noul","noul":0.97}},"usage":{"input_tokens":10,"output_tokens":0}}).to_string();
                            write!(
                                socket,
                                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                                body.len(),
                                body
                            )?;
                            break;
                        }
                    }
                }
                Ok(())
            })();
            if let Err(error) = result {
                *failed.lock().unwrap() = Some(format!("{:?}", error.kind()));
            }
        });
        Self {
            address,
            count,
            stop,
            worker: Some(worker),
            failure,
        }
    }
    fn finish(mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::SeqCst);
        self.worker
            .take()
            .unwrap()
            .join()
            .expect("loopback fixture panicked");
        assert!(
            self.failure.lock().unwrap().is_none(),
            "loopback fixture failed"
        );
    }
    fn count(&self) -> usize {
        self.count.load(std::sync::atomic::Ordering::SeqCst)
    }
    fn quiet(&self) {
        // Progress logical timers while giving any wrongly admitted worker a
        // bounded opportunity to arrive at the socket.
        pump(1000);
        let end = Instant::now() + Duration::from_millis(100);
        while Instant::now() < end {
            pump(0);
            std::thread::park_timeout(Duration::from_millis(2));
        }
        assert_eq!(self.count(), 0, "unexpected HTTP before fresh intent");
        assert!(self.failure.lock().unwrap().is_none());
    }
}
impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::SeqCst);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn settle_settings(shell: &Shell, ready: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        pump(0);
        let idle = shell
            .studio
            .borrow()
            .settings
            .jev
            .as_ref()
            .is_some_and(|adapter| adapter.state.view().pending.is_none());
        if idle && ready() {
            assert!(
                shell
                    .studio
                    .borrow()
                    .settings
                    .jev
                    .as_ref()
                    .unwrap()
                    .state
                    .view()
                    .problem
                    .is_none()
            );
            return;
        }
        assert!(
            Instant::now() < deadline,
            "Settings completion did not reach the real UI bridge"
        );
        std::thread::park_timeout(Duration::from_millis(2));
    }
}

pub(super) fn after_binding(app: &App, shell: &Shell) {
    let server = Server::new();
    CHECK_ENDPOINT.with(|endpoint| endpoint.set(Some(server.address)));
    shell
        .studio
        .borrow_mut()
        .search_test_endpoint(server.address);
    let (control, dirs) = {
        let studio = shell.studio.borrow();
        (studio.host.jev_desktop.clone(), studio.host.dirs.clone())
    };
    let library = app.global::<Library>();
    library.invoke_query_changed(1, "馬賽克".into());
    pump(400);
    server.quiet();
    let shelf_ids = || {
        (0..shell.models.catalogue_effects.row_count())
            .map(|row| {
                shell
                    .models
                    .catalogue_effects
                    .row_data(row)
                    .unwrap()
                    .id
                    .to_string()
            })
            .collect::<Vec<_>>()
    };
    let substring_ids = shelf_ids();
    let unchanged = || {
        shell.studio.borrow().publish(app, &shell.models);
        server.quiet();
        assert_eq!(shell.studio.borrow().search_test_admissions(), 0);
        assert_eq!(
            CHECK_STARTS.with(Cell::get),
            0,
            "Settings action must not start a models check"
        );
        assert_eq!(
            shelf_ids(),
            substring_ids,
            "existing query must retain its substring rows"
        );
    };
    // Use registered Settings callbacks and their actual background completion
    // bridge, not direct mutations standing in for Settings user actions.
    app.invoke_app_menu_selected("settings".into());
    app.invoke_settings_page_changed(8);
    let existing = std::env::var("CONCAT_JEV_ROUTING_CHILD").as_deref() == Ok("existing");
    settle_settings(shell, || {
        use crate::panes::settings::jev::Presence;
        shell
            .studio
            .borrow()
            .settings
            .jev
            .as_ref()
            .is_some_and(|adapter| {
                adapter.state.view().presence
                    == if existing {
                        Presence::Present
                    } else {
                        Presence::Absent
                    }
            })
    });
    assert!(
        !app.get_settings().jev_enabled,
        "saved key must not opt an upgraded window in"
    );
    assert!(!format!("{:?}", app.get_settings()).contains("ts_fake_routing_key"));
    unchanged();
    app.invoke_settings_jev_save_key("ts_fake_routing_key".into());
    settle_settings(shell, || {
        concat_host::secrets::load_jev_key(&dirs).unwrap().is_some()
    });
    unchanged();
    app.invoke_settings_jev_enabled(true);
    settle_settings(shell, || control.snapshot().policy.enabled);
    unchanged();
    if !existing {
        app.invoke_settings_jev_budget("7".into());
        settle_settings(shell, || {
            control.snapshot().policy.monthly_budget_usd == 7.0
        });
        unchanged();
        app.invoke_settings_jev_save_key("ts_fake_rotated_routing_key".into());
        settle_settings(shell, || {
            concat_host::secrets::load_jev_key(&dirs).unwrap().is_some()
        });
        unchanged();
        app.invoke_settings_jev_clear();
        settle_settings(shell, || {
            concat_host::secrets::load_jev_key(&dirs).unwrap().is_none()
        });
        unchanged();
        app.invoke_settings_jev_save_key("ts_fake_routing_key".into());
        settle_settings(shell, || {
            concat_host::secrets::load_jev_key(&dirs).unwrap().is_some()
        });
        unchanged();
        app.invoke_settings_jev_enabled(false);
        settle_settings(shell, || !control.snapshot().policy.enabled);
        unchanged();
        app.invoke_settings_jev_enabled(true);
        settle_settings(shell, || control.snapshot().policy.enabled);
        unchanged();
    }
    shell.studio.borrow().publish(app, &shell.models);
    // Bound application-level navigation and Enter callbacks, not a new edit.
    app.global::<Editor>().invoke_tab_selected(0);
    app.global::<Editor>()
        .invoke_key_chord("\n".into(), false, false, false, false, true);
    library.invoke_query_changed(1, "馬賽克".into()); // unchanged text is not intent
    server.quiet();
    library.invoke_query_changed(1, "馬賽克效果".into());
    pump(399);
    assert_eq!(shell.studio.borrow().search_test_admissions(), 0);
    assert_eq!(server.count(), 0);
    pump(1);
    assert_eq!(shell.studio.borrow().search_test_admissions(), 1);
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        pump(0);
        if shell.studio.borrow().search_test_ranked(1, "馬賽克效果") {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "worker result never reached Studio through UI broker"
        );
        assert!(
            server.failure.lock().unwrap().is_none(),
            "loopback fixture failed"
        );
        std::thread::park_timeout(Duration::from_millis(2));
    }
    assert_eq!(server.count(), 1);
    // on_ui_retained completed and published before returning from pump().
    assert_eq!(
        library.get_views().row_data(1).unwrap().query.as_str(),
        "馬賽克效果"
    );
    assert_eq!(
        shell
            .models
            .catalogue_effects
            .row_data(0)
            .expect("ranked shelf was published")
            .id
            .as_str(),
        "concat.pixelate"
    );
    // Positive control for the real Settings check transport and completion
    // bridge: explicit check succeeds while permission remains off.
    assert_eq!(CHECK_STARTS.with(Cell::get), 0);
    app.invoke_settings_jev_enabled(false);
    settle_settings(shell, || !control.snapshot().policy.enabled);
    app.invoke_settings_jev_check();
    settle_settings(shell, || {
        shell
            .studio
            .borrow()
            .settings
            .jev
            .as_ref()
            .unwrap()
            .state
            .view()
            .check_outcome
            == Some(crate::panes::settings::jev::CheckOutcome::Success)
    });
    assert_eq!(CHECK_STARTS.with(Cell::get), 1);
    assert_eq!(server.count(), 2);
    assert!(!app.get_settings().jev_enabled);
    assert_eq!(
        app.get_settings().jev_check_status.as_str(),
        crate::i18n::t("settings.jevCheckSuccess")
    );
    server.finish();
}
