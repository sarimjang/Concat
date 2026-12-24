// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The Jev key stays in `secrets.json`, and neither the key nor what is
//! asked reaches a log or any other file.
//!
//! A test binary of its own, because it installs the process's one logger,
//! at trace level, and reads every line ureq and the client write while a
//! call is rate limited once and then answered.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::thread::ThreadId;
use std::time::Duration;

use concat_host::dirs::AppDirs;
use concat_host::jev::{JevClient, JevConfig, JevRequest, Question};
use concat_host::secrets::{self, Secret};

/// The key the tests save and call with.
const KEY: &str = "ts_leak_check_5f1d0c";

/// Text in the state that only the request's body may hold.
const MARKER: &str = "STATE-7f2c-模糊轉場";

/// Jev's answer to [`request`].
const ANSWER: &str = r#"{"model":"jev-1.14.0","answers":{"exists":{"type":"noul","noul":0.9}},"usage":{"input_tokens":120,"output_tokens":0}}"#;

/// Every line logged, at every level, with the thread that logged it: the
/// tests run side by side, and each reads only its own.
static LINES: Mutex<Vec<(ThreadId, String)>> = Mutex::new(Vec::new());

struct Capture;

static CAPTURE: Capture = Capture;

impl log::Log for Capture {
    fn enabled(&self, _: &log::Metadata<'_>) -> bool {
        true
    }

    fn log(&self, record: &log::Record<'_>) {
        let line = format!("{} {} {}", record.level(), record.target(), record.args());
        LINES
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((std::thread::current().id(), line));
    }

    fn flush(&self) {}
}

/// Sends every log line, trace included, to [`LINES`].
fn capture() {
    static INSTALLED: std::sync::Once = std::sync::Once::new();
    INSTALLED.call_once(|| {
        log::set_logger(&CAPTURE).expect("the only logger");
        log::set_max_level(log::LevelFilter::Trace);
    });
}

/// The lines this thread has logged.
fn logged() -> Vec<String> {
    let me = std::thread::current().id();
    LINES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .filter(|(thread, _)| *thread == me)
        .map(|(_, line)| line.clone())
        .collect()
}

/// A question about a search, with [`MARKER`] in its state.
fn request() -> JevRequest {
    JevRequest {
        state: vec![("search".to_owned(), serde_json::json!(MARKER))],
        questions: vec![(
            "exists".to_owned(),
            Question::Noul {
                instructions: "Is what the search names in the catalogue?".to_owned(),
                criteria: None,
            },
        )],
    }
}

/// A client with `key` in a scratch folder, calling a stand-in that is
/// rate limited once and then answers with `answers`.
fn client(dirs: &AppDirs, key: Secret, answers: &[&str]) -> JevClient {
    let answers = answers.iter().map(|answer| (*answer).to_owned()).collect();
    JevClient::new(Some(key), JevConfig::default(), dirs)
        .with_endpoint(&rate_limited_then_answering(answers))
        .expect("a loopback endpoint")
}

/// A stand-in for TypeSafe on a loopback port: a 429 that asks for no
/// wait, then `answers` in turn, and the last of them once they run out.
/// Its URL.
fn rate_limited_then_answering(answers: Vec<String>) -> String {
    assert!(!answers.is_empty(), "a stand-in needs something to say");
    let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback port");
    let url = format!("http://{}", listener.local_addr().expect("its address"));
    std::thread::spawn(move || {
        for (turn, stream) in listener.incoming().enumerate() {
            let Ok(mut stream) = stream else { continue };
            if read_request(&mut stream).is_none() {
                continue;
            }
            let reply = match turn {
                0 => http(429, "Retry-After: 0\r\n", "{}"),
                _ => http(200, "", &answers[(turn - 1).min(answers.len() - 1)]),
            };
            let _ = stream.write_all(reply.as_bytes());
        }
    });
    url
}

/// A response with `status`, the header lines `headers` and `body`, on a
/// connection that closes after it. It repeats [`KEY`] in a cookie and a
/// header, as a careless server might, so that every test also shows that
/// no header reaches a log.
fn http(status: u16, headers: &str, body: &str) -> String {
    format!(
        "HTTP/1.1 {status} Reply\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\
         Connection: close\r\nSet-Cookie: echo={KEY}\r\nX-Echo: {KEY}\r\n{headers}\r\n{body}",
        body.len()
    )
}

/// Reads one request on `stream`: up to its blank line, then as much body
/// as it says it has.
fn read_request(stream: &mut TcpStream) -> Option<()> {
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .ok()?;
    let mut bytes = Vec::new();
    let mut chunk = [0; 4096];
    let head = loop {
        if let Some(end) = bytes.windows(4).position(|window| window == b"\r\n\r\n") {
            break end + 4;
        }
        let read = stream.read(&mut chunk).ok()?;
        if read == 0 {
            return None;
        }
        bytes.extend_from_slice(&chunk[..read]);
    };
    let length = String::from_utf8_lossy(&bytes[..head])
        .lines()
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.trim().eq_ignore_ascii_case("content-length"))
        .and_then(|(_, value)| value.trim().parse::<usize>().ok())
        .unwrap_or(0);
    while bytes.len() - head < length {
        let read = stream.read(&mut chunk).ok()?;
        if read == 0 {
            break;
        }
        bytes.extend_from_slice(&chunk[..read]);
    }
    Some(())
}

/// Every file under `folder`, at any depth.
fn files(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder).expect("a readable folder") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            found.extend(files(&path));
        } else {
            found.push(path);
        }
    }
    found
}

/// Whether the file at `path` holds `text` anywhere.
fn holds(path: &Path, text: &str) -> bool {
    let bytes = std::fs::read(path).expect("a readable file");
    bytes
        .windows(text.len())
        .any(|window| window == text.as_bytes())
}

#[test]
fn a_call_retried_and_answered_logs_neither_the_key_nor_the_state() {
    capture();
    let folder = tempfile::tempdir().expect("a scratch folder");
    let dirs = AppDirs::under(folder.path());
    let reply = client(&dirs, Secret::new(KEY).expect("a key"), &[ANSWER])
        .ask(&request())
        .expect("answered on the second try");
    assert_eq!(reply.input_tokens, 120);
    assert!(!format!("{reply:?}").contains(KEY));
    let lines = logged();
    // The capture saw the whole call, so what it lacks is not missing for
    // want of looking: both tries, what was billed, and ureq writing the
    // request's header with the key hidden.
    for seen in [
        "try 1: 429",
        "try 2: 200",
        "120 input tokens",
        "Authorization: ***",
    ] {
        assert!(
            lines.iter().any(|line| line.contains(seen)),
            "no line says {seen:?}: {lines:#?}"
        );
    }
    for line in &lines {
        assert!(!line.contains(KEY), "the key was logged: {line}");
        assert!(!line.contains(MARKER), "the state was logged: {line}");
    }
}

#[test]
fn a_key_the_server_echoes_as_a_model_is_logged_hidden() {
    capture();
    let folder = tempfile::tempdir().expect("a scratch folder");
    let dirs = AppDirs::under(folder.path());
    let answered_by_the_key = ANSWER.replace("jev-1.14.0", KEY);
    let listing_the_key = format!(r#"{{"models":[{{"name":"{KEY}"}}]}}"#);
    let client = client(
        &dirs,
        Secret::new(KEY).expect("a key"),
        &[&answered_by_the_key, &listing_the_key],
    );
    let reply = client.ask(&request()).expect("answered on the second try");
    assert_eq!(reply.model, "***");
    assert_eq!(client.check(), Ok(vec!["***".to_owned()]));
    let lines = logged();
    // The capture saw the line that names the model, and the check, so
    // what it lacks is not missing for want of looking.
    for seen in ["120 input tokens, model ***", "GET /v1/models, try 1: 200"] {
        assert!(
            lines.iter().any(|line| line.contains(seen)),
            "no line says {seen:?}: {lines:#?}"
        );
    }
    for line in &lines {
        assert!(!line.contains(KEY), "the key was logged: {line}");
    }
}

#[test]
fn a_key_spelled_another_way_is_neither_logged_nor_written() {
    capture();
    let folder = tempfile::tempdir().expect("a scratch folder");
    let dirs = AppDirs::under(folder.path());
    let spelled = ANSWER.replace("jev-1.14.0", &KEY.replace('_', " "));
    client(&dirs, Secret::new(KEY).expect("a key"), &[&spelled])
        .ask(&request())
        .expect("answered on the second try");
    let lines = logged();
    assert!(
        lines.iter().any(|line| line.contains("120 input tokens")),
        "no line says what was billed: {lines:#?}"
    );
    for line in &lines {
        assert!(!line.contains(KEY), "the key was logged: {line}");
    }
    let written = files(folder.path());
    assert!(!written.is_empty(), "the call left no usage line");
    for path in &written {
        assert!(!holds(path, KEY), "{} holds the key", path.display());
    }
}

#[test]
fn a_key_with_backslashes_is_not_rebuilt_by_escaping() {
    capture();
    let folder = tempfile::tempdir().expect("a scratch folder");
    let dirs = AppDirs::under(folder.path());
    // The key is the model's name with its backslash doubled: a log that
    // escaped the name, as `{:?}` does, would write the key.
    let model = r"ts\leak";
    let key = r"ts\\leak";
    let answered = ANSWER.replace(
        "\"jev-1.14.0\"",
        &serde_json::to_string(model).expect("a JSON string"),
    );
    let reply = client(&dirs, Secret::new(key).expect("a key"), &[&answered])
        .ask(&request())
        .expect("answered on the second try");
    assert_eq!(reply.model, model);
    let lines = logged();
    assert!(
        lines.iter().any(|line| line.contains("120 input tokens")),
        "no line says what was billed: {lines:#?}"
    );
    for line in &lines {
        assert!(!line.contains(key), "the key was logged: {line}");
    }
}

/// A finite stand-in whose listener is also closed when an assertion unwinds.
struct RefusalServer {
    url: String,
    stop: std::sync::mpsc::Sender<()>,
    worker: Option<std::thread::JoinHandle<usize>>,
}

impl RefusalServer {
    fn read_bounded(stream: &mut TcpStream) -> Option<()> {
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        let mut bytes = Vec::new();
        let mut chunk = [0; 4096];
        loop {
            if let Some(end) = bytes.windows(4).position(|part| part == b"\r\n\r\n") {
                let head = end + 4;
                let length = String::from_utf8_lossy(&bytes[..head])
                    .lines()
                    .filter_map(|line| line.split_once(':'))
                    .find(|(name, _)| name.trim().eq_ignore_ascii_case("content-length"))
                    .and_then(|(_, value)| value.trim().parse::<usize>().ok())
                    .unwrap_or(0);
                if bytes.len() - head >= length {
                    return Some(());
                }
            }
            if bytes.len() >= 64 * 1024 {
                return None;
            }
            let left = deadline.checked_duration_since(std::time::Instant::now())?;
            if left.is_zero() {
                return None;
            }
            stream.set_read_timeout(Some(left)).ok()?;
            let count = stream.read(&mut chunk).ok()?;
            if count == 0 {
                return None;
            }
            bytes.extend_from_slice(&chunk[..count]);
        }
    }

    fn start(body: String) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback port");
        listener.set_nonblocking(true).expect("nonblocking accept");
        let url = format!("http://{}", listener.local_addr().expect("its address"));
        let (stop, stopped) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || {
            let deadline = std::time::Instant::now() + Duration::from_secs(5);
            let replies = [http(401, "", &body), http(200, "", ANSWER)];
            let mut served = 0;
            while served < replies.len() && std::time::Instant::now() < deadline {
                match stopped.recv_timeout(Duration::from_millis(5)) {
                    Ok(()) | Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                }
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        // macOS may inherit the listener's nonblocking flag.
                        stream
                            .set_nonblocking(false)
                            .expect("blocking accepted socket");
                        // Absolute read deadline and bounded writes also
                        // bound cleanup if the client stops midway.
                        stream
                            .set_write_timeout(Some(Duration::from_secs(2)))
                            .expect("bounded writes");
                        if Self::read_bounded(&mut stream).is_none() {
                            break;
                        }
                        if stream.write_all(replies[served].as_bytes()).is_err() {
                            break;
                        }
                        served += 1;
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {}
                    Err(_) => break,
                }
            }
            served
        });
        Self {
            url,
            stop,
            worker: Some(worker),
        }
    }

    fn finish(mut self) -> usize {
        self.worker
            .take()
            .expect("server worker")
            .join()
            .expect("server finished")
    }
}

impl Drop for RefusalServer {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

#[test]
// spectra-scenario: jev-mcp-tools / A refused key
fn a_refused_key_logs_one_sanitized_warning_across_status_replacement_and_recovery() {
    use concat_host::jev::Unavailable;
    use concat_host::jev::{Disabled, JevState, KeySource, status};

    const REFUSED: &str = "ts_fake_refusal_log_a_42";
    const REPLACEMENT: &str = "ts_fake_refusal_log_b_42";
    const ECHO: &str = "REFUSAL-RESPONSE-BODY-42";
    const WARNING: &str = "jev: TypeSafe refused the API key; jev_status reports key_rejected until a request with it works";

    capture();
    let before = logged().len();
    log::trace!("refusal-log-capture-positive-control");
    let folder = tempfile::tempdir().expect("a scratch folder");
    let dirs = AppDirs::under(folder.path());
    let body = serde_json::json!({"error": format!("{ECHO} {REFUSED} {MARKER}")}).to_string();
    let server = RefusalServer::start(body.clone());
    let config = JevConfig {
        deadline: Duration::from_secs(3),
        ..JevConfig::default()
    };
    let client = JevClient::new(
        Some(Secret::new(REFUSED).expect("fake key")),
        config.clone(),
        &dirs,
    )
    .with_endpoint(&server.url)
    .expect("a loopback endpoint");
    let status_with = |key: &str| {
        secrets::save_jev_key(&dirs, &Secret::new(key).expect("fake key"))
            .expect("saved in scratch");
        status(KeySource::Saved, &config, &dirs).state
    };
    assert_eq!(status_with(REFUSED), JevState::Enabled);
    // Keep calls on this test thread: logged() filters by ThreadId.
    assert_eq!(client.ask(&request()), Err(Unavailable::Unauthorized));
    for _ in 0..3 {
        assert_eq!(
            status_with(REFUSED),
            JevState::Disabled {
                reason: Disabled::KeyRejected
            }
        );
    }
    assert_eq!(status_with(REPLACEMENT), JevState::Enabled);
    assert_eq!(
        status_with(REFUSED),
        JevState::Disabled {
            reason: Disabled::KeyRejected
        }
    );
    assert!(client.ask(&request()).is_ok(), "the original key recovers");
    assert_eq!(status_with(REFUSED), JevState::Enabled);
    assert_eq!(server.finish(), 2, "status never sends a request");

    let lines = logged();
    let lines = &lines[before..];
    for seen in [
        "refusal-log-capture-positive-control",
        "try 1: 401",
        "try 1: 200",
        "Authorization: ***",
    ] {
        assert!(
            lines.iter().any(|line| line.contains(seen)),
            "missing capture control {seen:?}: {lines:#?}"
        );
    }
    let warnings: Vec<_> = lines
        .iter()
        .filter(|line| line.starts_with("WARN "))
        .collect();
    assert_eq!(
        warnings.len(),
        1,
        "status/replacement/recovery must not repeat the warning: {warnings:#?}"
    );
    assert!(
        warnings[0].ends_with(WARNING),
        "unexpected warning: {warnings:?}"
    );
    for line in lines {
        for secret in [REFUSED, REPLACEMENT, KEY, MARKER, ECHO, body.as_str()] {
            assert!(
                !line.contains(secret),
                "private request/response content reached the log: {line}"
            );
        }
    }
}

#[test]
fn the_key_is_in_no_file_but_secrets_json() {
    let folder = tempfile::tempdir().expect("a scratch folder");
    let dirs = AppDirs::under(folder.path());
    secrets::save_jev_key(&dirs, &Secret::new(KEY).expect("a key")).expect("saved");
    let key = secrets::load_jev_key(&dirs)
        .expect("read")
        .expect("the saved key");
    client(&dirs, key, &[ANSWER])
        .ask(&request())
        .expect("answered");
    let written = files(folder.path());
    // The call left its usage line, so there was more than the key to scan.
    assert!(
        written
            .iter()
            .any(|path| path.extension().is_some_and(|extension| extension == "tsv")),
        "{written:?}"
    );
    let holding: Vec<&PathBuf> = written.iter().filter(|path| holds(path, KEY)).collect();
    assert_eq!(holding, [&folder.path().join("secrets.json")]);
    for path in &written {
        assert!(!holds(path, MARKER), "{} holds the state", path.display());
    }
}
