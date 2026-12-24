// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

use super::*;
use concat_host::secrets::{Secret, save_jev_key};
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    thread,
    time::Duration,
};

/// Bounded socket reads; cleanup connections unblock accept even on a worker
/// failure. Only fake credentials and an OS-assigned loopback port are used.
fn server(count: usize) -> (String, thread::JoinHandle<Vec<String>>) {
    let (url, worker, _) = scripted_server(count, false);
    (url, worker)
}

fn scripted_server(
    count: usize,
    retry: bool,
) -> (
    String,
    thread::JoinHandle<Vec<String>>,
    Arc<std::sync::atomic::AtomicUsize>,
) {
    let requests = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let observed = Arc::clone(&requests);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    listener.set_nonblocking(true).unwrap();
    let worker = thread::spawn(move || {
        let mut received = Vec::new();
        for _ in 0..count {
            let deadline = std::time::Instant::now() + Duration::from_secs(10);
            let mut socket = loop {
                match listener.accept() {
                    Ok((socket, _)) => break socket,
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        if std::time::Instant::now() >= deadline {
                            return received;
                        }
                        thread::sleep(Duration::from_millis(5));
                    }
                    Err(_) => return received,
                }
            };
            // macOS accept() inherits the listener's nonblocking flag; a
            // read timeout alone does not make fragmented request reads wait.
            socket.set_nonblocking(false).unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            socket
                .set_write_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut bytes = Vec::new();
            let mut chunk = [0u8; 4096];
            loop {
                let n = match socket.read(&mut chunk) {
                    Ok(n) => n,
                    Err(error) => panic!("loopback request read failed: {:?}", error.kind()),
                };
                if n == 0 {
                    break;
                }
                bytes.extend_from_slice(&chunk[..n]);
                if let Some(end) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
                    let headers = String::from_utf8_lossy(&bytes[..end]);
                    let size: usize = headers
                        .lines()
                        .find_map(|line| {
                            let (name, value) = line.split_once(':')?;
                            name.eq_ignore_ascii_case("content-length")
                                .then(|| value.trim().parse().ok())
                                .flatten()
                        })
                        .unwrap_or(0);
                    if bytes.len() >= end + 4 + size {
                        break;
                    }
                }
            }
            if bytes.is_empty() {
                continue;
            }
            let body_start = bytes.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
            let asked: serde_json::Value = serde_json::from_slice(&bytes[body_start..]).unwrap();
            let options = asked["questions"]["best"]["criteria"].as_object().unwrap();
            assert!(options.contains_key("pixelate"));
            let probabilities: serde_json::Map<String, serde_json::Value> = options
                .keys()
                .map(|id| {
                    let value = if id == "pixelate" {
                        0.99
                    } else if id == "no_match" {
                        0.01
                    } else {
                        0.0
                    };
                    (id.clone(), serde_json::json!(value))
                })
                .collect();
            received.push(String::from_utf8(bytes).unwrap());
            observed.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            if retry && received.len() % 2 == 1 {
                respond(&mut socket, b"HTTP/1.1 429 Too Many Requests\r\nRetry-After: 0\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                continue;
            }
            let body = serde_json::json!({
                "model":"jev-1.14.0",
                "answers":{"best":{"type":"choice","choice":"pixelate","confidence":0.99,
                    "probabilities":probabilities}, "exists":{"type":"noul","noul":0.97}},
                "usage":{"input_tokens":10,"output_tokens":0}
            })
            .to_string();
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            respond(&mut socket, response.as_bytes());
        }
        received
    });
    (url, worker, requests)
}

// A bounded blocking socket must finish writing the fixture response.
fn respond(socket: &mut TcpStream, response: &[u8]) {
    socket
        .write_all(response)
        .expect("write loopback fixture response");
}

// Diagnostics are deliberately limited to stable reason codes. Never format
// Unavailable (Rejected can contain a response body), replies, or requests.
fn api_reason(response: concat_api::Response) -> String {
    match response {
        concat_api::Response::Result(concat_api::Reply::Search(search)) => match search.jev {
            concat_api::Searched::Ranked { .. } => "ranked".into(),
            concat_api::Searched::Fallback { reason } => reason,
        },
        _ => "unexpected_response_variant".into(),
    }
}

fn unblock(url: &str, count: usize) {
    let address = url.strip_prefix("http://").unwrap().parse().unwrap();
    for _ in 0..count {
        let _ = TcpStream::connect_timeout(&address, Duration::from_secs(5));
    }
}

const QUERY: &str = "馬賽克";
const KEY_A: &str = "ts_fake_gui_worker_A";
const KEY_B: &str = "ts_fake_gui_worker_B";

struct Consumers {
    root: std::path::PathBuf,
    dirs: AppDirs,
    control: Arc<DesktopControl>,
    gui: State,
    api: concat_api::Api,
    url: String,
    server: Option<thread::JoinHandle<Vec<String>>>,
    count: Arc<std::sync::atomic::AtomicUsize>,
}

impl Consumers {
    fn new(retry: bool) -> Self {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("concat-consumers-{}-{nonce}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let dirs = AppDirs::under(&root);
        let control = Arc::new(DesktopControl::load(&dirs));
        control
            .save_policy(concat_host::jev::desktop::DesktopPolicy {
                enabled: true,
                monthly_budget_usd: 1.0,
            })
            .unwrap();
        save_jev_key(&dirs, &Secret::new(KEY_A).unwrap()).unwrap();
        let gui = State::new(Arc::clone(&control));
        let api = concat_api::Api::with_dirs(dirs.clone(), Arc::new(|_| {}));
        // Leave the legacy default environment source untouched: desktop
        // binding alone must select the saved credential.
        let (url, server, count) = scripted_server(32, retry);
        let mut fixture = Self {
            root,
            dirs,
            control,
            gui,
            api,
            url,
            server: Some(server),
            count,
        };
        fixture.api.ask_jev_at(&fixture.url).unwrap();
        fixture.api.use_jev_desktop(Arc::clone(&fixture.control));
        fixture
    }

    fn count(&self) -> usize {
        self.count.load(std::sync::atomic::Ordering::SeqCst)
    }

    fn api(&mut self) -> String {
        api_reason(self.api.dispatch(concat_api::Request::CatalogueList {
            kind: Some("effect".into()),
            query: Some(QUERY.into()),
        }))
    }

    fn worker(&mut self, request: Request) -> (Request, String) {
        let dirs = self.dirs.clone();
        let endpoint = self.url.clone();
        let caller = thread::current().id();
        let (request, answer) = thread::spawn(move || {
            assert_ne!(caller, thread::current().id());
            let answer = run_worker(&request, &dirs, Some(&endpoint));
            (request, answer)
        })
        .join()
        .unwrap();
        let reason = answer
            .as_ref()
            .err()
            .map_or("ranked", |error| error.reason())
            .to_owned();
        self.gui.complete(&request, answer);
        (request, reason)
    }

    fn gui(&mut self) -> (Request, String) {
        // Mutation never grants intent: every new-generation run requires a
        // fresh edit before invoking the real worker, not a publish/Enter.
        let pause = self.gui.edited(Kind::Effect, QUERY, false).unwrap();
        let mut requests = self.gui.ready(pause);
        assert_eq!(requests.len(), 1);
        self.worker(requests.pop().unwrap())
    }

    fn policy(&mut self, enabled: bool, budget: f64) {
        let before = self.gui.version();
        self.control
            .save_policy(concat_host::jev::desktop::DesktopPolicy {
                enabled,
                monthly_budget_usd: budget,
            })
            .unwrap();
        self.invalidated(before);
    }

    fn invalidated(&mut self, before: Version) {
        assert!(self.gui.ranking(Kind::Effect, QUERY).is_none());
        assert_ne!(before, self.gui.version());
        self.gui.view(Kind::Effect, QUERY, false);
        let pause = PauseId(self.gui.pause);
        assert!(
            self.gui.ready(pause).is_empty(),
            "mutation/view must not replay old intent"
        );
    }

    fn finish(&mut self, expected_keys: &[&str]) {
        unblock(&self.url, 32);
        let received = self.server.take().unwrap().join().unwrap();
        assert_eq!(
            received.len(),
            expected_keys.len(),
            "no duplicate or unexpected HTTP attempts"
        );
        for (request, key) in received.iter().zip(expected_keys) {
            let headers = request.split("\r\n\r\n").next().unwrap();
            let correct = headers.lines().any(|line| {
                line.split_once(':').is_some_and(|(name, value)| {
                    name.eq_ignore_ascii_case("authorization")
                        && value.trim() == format!("Bearer {key}")
                })
            });
            assert!(
                correct,
                "request must authenticate with its expected saved-key generation"
            );
        }
    }
}

impl Drop for Consumers {
    fn drop(&mut self) {
        if let Some(server) = self.server.take() {
            unblock(&self.url, 32);
            let _ = server.join();
        }
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

// Compare observable row data, not Slint Image handle identity (even
// Image::default() is not a value-equality oracle). Fixture art is empty.
#[derive(Clone, Debug, PartialEq)]
struct ShelfRow {
    id: slint::SharedString,
    name: slint::SharedString,
    description: slint::SharedString,
    category: slint::SharedString,
    group: i32,
    favourite: bool,
    art_size: (u32, u32),
}

// Exercise the real shelf builder without loading images or a Slint platform.
// Every builtin card is preseeded so package_art cannot take its I/O branch.
fn rebuilt_shelves(
    query: &str,
    ranking: Option<&Ranking>,
) -> (Vec<slint::SharedString>, Vec<ShelfRow>) {
    let art = std::cell::RefCell::new(
        Catalogue::builtin()
            .of_kind(Kind::Effect)
            .map(|package| (package.id().to_owned(), slint::Image::default()))
            .collect::<HashMap<_, _>>(),
    );
    let view = crate::studio::LibraryView {
        query: query.into(),
        ..Default::default()
    };
    let (groups, entries) = crate::studio::shelves(
        Kind::Effect,
        &view,
        &[],
        &art,
        &HashMap::new(),
        |_| true,
        ranking,
    );
    let rows = entries
        .into_iter()
        .map(|row| {
            let size = row.art.size();
            assert_eq!(
                (size.width, size.height),
                (0, 0),
                "fixture must use cached empty art"
            );
            ShelfRow {
                id: row.id,
                name: row.name,
                description: row.description,
                category: row.category,
                group: row.group,
                favourite: row.favourite,
                art_size: (size.width, size.height),
            }
        })
        .collect();
    (groups, rows)
}

fn rebuilt_stamp(query: &str, searches: Version) -> crate::studio::ShelfStamp {
    crate::studio::ShelfStamp {
        catalogue: 0,
        cards: 0,
        lang: "en".into(),
        views: vec![(query.into(), -1, false, String::new())],
        favourites: Vec::new(),
        searches,
    }
}

#[test]
// spectra-scenario: asset-search / Without a ranking
fn actual_unranked_shelves_equal_substring_rows_without_http() {
    let mut f = Consumers::new(false);
    let (groups, all) = rebuilt_shelves("", None);
    assert!(
        !all.is_empty(),
        "positive control: real catalogue rows are built"
    );
    for query in ["", "blur", QUERY] {
        assert!(f.gui.ranking(Kind::Effect, query).is_none());
        let actual = rebuilt_shelves(query, f.gui.ranking(Kind::Effect, query));
        let expected: Vec<_> = all
            .iter()
            .filter(|entry| {
                query.is_empty()
                    || search::substring(query, entry.name.as_str(), entry.description.as_str())
            })
            .cloned()
            .collect();
        if query == "blur" {
            assert!(!expected.is_empty(), "exercise nonempty substring output");
        }
        assert_eq!(actual.0, groups, "queries preserve all category labels");
        assert_eq!(
            actual.1, expected,
            "all row fields and ordering equal local substring filtering"
        );
    }
    assert_eq!(f.count(), 0, "shelf reads must not dispatch HTTP");
    f.finish(&[]);
}

#[test]
// spectra-scenario: asset-search / A ranking arrives
// spectra-scenario: asset-search / Disabling removes a held ranking
fn actual_ranked_shelf_rebuild_and_disable_use_real_worker_answer() {
    let mut f = Consumers::new(false);
    let baseline = rebuilt_shelves(QUERY, None);
    let before = rebuilt_stamp(QUERY, f.gui.version());
    let pause = f.gui.edited(Kind::Effect, QUERY, false).unwrap();
    let request = f.gui.ready(pause).pop().unwrap();
    let dirs = f.dirs.clone();
    let endpoint = f.url.clone();
    let (request, answer) = thread::spawn(move || {
        let answer = run_worker(&request, &dirs, Some(&endpoint));
        (request, answer)
    })
    .join()
    .unwrap();
    let ranking = answer.expect("real GUI worker must produce a ranking");
    assert!(f.gui.complete(&request, Ok(ranking.clone())));
    let ranked_stamp = rebuilt_stamp(QUERY, f.gui.version());
    assert!(
        ranked_stamp != before,
        "actual shelf stamp changes on publication"
    );
    let picks = ranking.picks();
    assert!(!picks.is_empty());
    let rebuilt = rebuilt_shelves(QUERY, f.gui.ranking(Kind::Effect, QUERY));
    assert_eq!(rebuilt.0, baseline.0);
    assert_eq!(rebuilt.1.first().unwrap().id.as_str(), "concat.pixelate");
    assert_eq!(
        rebuilt
            .1
            .iter()
            .take(picks.len())
            .map(|row| row.id.as_str())
            .collect::<Vec<_>>(),
        picks
    );
    assert_ne!(
        rebuilt.1, baseline.1,
        "ranking must actually change rebuilt rows"
    );
    assert_eq!(f.count(), 1);
    for _ in 0..3 {
        assert_eq!(
            rebuilt_shelves(QUERY, f.gui.ranking(Kind::Effect, QUERY)),
            rebuilt
        );
    }
    assert_eq!(f.count(), 1, "rebuilding shelves is read-only");

    // Also hold a distinct, actually completed worker before publication, so
    // late-result rejection is not tested only with a duplicate completion.
    let late_query = format!("{QUERY} late");
    let pause = f.gui.edited(Kind::Effect, &late_query, false).unwrap();
    let late = f.gui.ready(pause).pop().unwrap();
    let dirs = f.dirs.clone();
    let endpoint = f.url.clone();
    let (late, late_answer) = thread::spawn(move || {
        let answer = run_worker(&late, &dirs, Some(&endpoint));
        (late, answer)
    })
    .join()
    .unwrap();
    assert!(late_answer.is_ok());
    assert!(f.gui.ranking(Kind::Effect, QUERY).is_some());
    f.policy(false, 1.0);
    let disabled = rebuilt_stamp(QUERY, f.gui.version());
    assert!(disabled != ranked_stamp);
    assert_eq!(
        rebuilt_shelves(QUERY, f.gui.ranking(Kind::Effect, QUERY)),
        baseline
    );
    assert!(!f.gui.complete(&late, late_answer));
    assert!(!f.gui.complete(&request, Ok(ranking)));
    assert!(rebuilt_stamp(QUERY, f.gui.version()) == disabled);
    assert_eq!(
        rebuilt_shelves(QUERY, f.gui.ranking(Kind::Effect, QUERY)),
        baseline
    );
    assert_eq!(
        rebuilt_shelves(&late_query, f.gui.ranking(Kind::Effect, &late_query)),
        rebuilt_shelves(&late_query, None)
    );
    assert_eq!(
        f.count(),
        2,
        "disabling, publication and shelf reads cannot send"
    );
    f.finish(&[KEY_A, KEY_A]);
    // Real shelf rows and ShelfStamp are covered, not native event routing or
    // Studio::publish's widget-model assignment.
}

#[test]
// spectra-scenario: asset-search / Budget and clear invalidate both consumers
fn desktop_actual_consumers_policy_reenable_replace_budget_and_clear() {
    let mut f = Consumers::new(false);
    let (old, reason) = f.gui();
    assert_eq!(reason, "ranked", "GUI initial stable reason");
    assert_eq!(f.api(), "ranked", "API initial stable reason");
    assert!(f.gui.ranking(Kind::Effect, QUERY).is_some());
    assert_eq!(f.api(), "ranked");
    assert_eq!(f.count(), 2, "held API ranking must not duplicate HTTP");

    f.policy(false, 1.0);
    assert!(f.gui.edited(Kind::Effect, QUERY, false).is_none());
    let (_, reason) = f.worker(old);
    assert_eq!(reason, "user_disabled", "GUI gate precedes cached client");
    assert_eq!(f.api(), "user_disabled", "API gate precedes held ranking");
    assert_eq!(f.count(), 2, "disabled consumers send no HTTP");

    f.policy(true, 1.0);
    assert_eq!(f.gui().1, "ranked");
    assert_eq!(f.api(), "ranked");
    assert_eq!(f.count(), 4, "reenable must replace both cached rankings");

    let before = f.gui.version();
    f.control
        .mutate_key(|| {
            save_jev_key(&f.dirs, &Secret::new(KEY_B).unwrap())
                .map_err(|_| concat_host::jev::desktop::DesktopError::KeyWrite)
        })
        .unwrap();
    f.invalidated(before);
    assert_eq!(f.gui().1, "ranked");
    assert_eq!(f.api(), "ranked");
    assert_eq!(f.count(), 6, "same query must use replacement clients");

    let baseline = rebuilt_shelves(QUERY, None);
    assert_ne!(
        rebuilt_shelves(QUERY, f.gui.ranking(Kind::Effect, QUERY)).1,
        baseline.1
    );
    f.policy(true, 0.0);
    assert_eq!(
        rebuilt_shelves(QUERY, f.gui.ranking(Kind::Effect, QUERY)),
        baseline
    );
    assert_eq!(f.gui().1, "budget_exceeded");
    assert_eq!(f.api(), "budget_exceeded");
    assert_eq!(
        rebuilt_shelves(QUERY, f.gui.ranking(Kind::Effect, QUERY)),
        baseline
    );
    assert_eq!(
        f.count(),
        6,
        "budget-zero consumers and shelf rebuilds send no HTTP"
    );

    f.policy(true, 1.0);
    assert_eq!(f.gui().1, "ranked");
    assert_eq!(f.api(), "ranked");
    assert_eq!(f.count(), 8);
    assert_ne!(
        rebuilt_shelves(QUERY, f.gui.ranking(Kind::Effect, QUERY)).1,
        baseline.1
    );
    let before = f.gui.version();
    f.control
        .mutate_key(|| {
            concat_host::secrets::forget_jev_key(&f.dirs)
                .map_err(|_| concat_host::jev::desktop::DesktopError::KeyWrite)
        })
        .unwrap();
    f.invalidated(before);
    assert_eq!(
        rebuilt_shelves(QUERY, f.gui.ranking(Kind::Effect, QUERY)),
        baseline
    );
    assert_eq!(f.gui().1, "no_key");
    assert_eq!(f.api(), "no_key");
    assert_eq!(
        rebuilt_shelves(QUERY, f.gui.ranking(Kind::Effect, QUERY)),
        baseline
    );
    assert_eq!(
        f.count(),
        8,
        "cleared consumers and shelf rebuilds send no HTTP"
    );
    f.finish(&[KEY_A, KEY_A, KEY_A, KEY_A, KEY_B, KEY_B, KEY_B, KEY_B]);
}

#[test]
fn actual_shelves_put_real_picks_before_nonempty_substring_tail() {
    let mut f = Consumers::new(false);
    // Choose a catalogue name with a small, nonempty local result set which
    // excludes the server's Pixelate pick. Avoid hardcoding incidental names.
    let candidates = search::candidates(Catalogue::builtin(), Some(Kind::Effect));
    let query = candidates
        .iter()
        .map(|candidate| candidate.name.to_lowercase())
        .find(|query| {
            let (_, rows) = rebuilt_shelves(query, None);
            !rows.is_empty()
                && rows.iter().all(|row| row.id.as_str() != "concat.pixelate")
                && search::wants_jev(
                    query,
                    candidates
                        .iter()
                        .filter(|candidate| {
                            search::substring(query, &candidate.name, &candidate.description)
                        })
                        .count(),
                )
        })
        .expect("catalogue must contain an eligible non-Pixelate local match");
    let baseline = rebuilt_shelves(&query, None);
    let pause = f.gui.edited(Kind::Effect, &query, false).unwrap();
    let request = f.gui.ready(pause).pop().unwrap();
    assert_eq!(f.worker(request).1, "ranked");
    let ranking = f.gui.ranking(Kind::Effect, &query).unwrap();
    let picks = ranking.picks();
    let actual = rebuilt_shelves(&query, Some(ranking));
    let mut expected = picks
        .iter()
        .map(|pick| (*pick).to_owned())
        .collect::<Vec<_>>();
    expected.extend(
        baseline
            .1
            .iter()
            .filter(|row| !picks.contains(&row.id.as_str()))
            .map(|row| row.id.to_string()),
    );
    assert!(
        expected.len() > picks.len(),
        "nonempty unranked tail is essential"
    );
    assert_eq!(
        actual
            .1
            .iter()
            .map(|row| row.id.to_string())
            .collect::<Vec<_>>(),
        expected
    );
    assert_eq!(actual.0, baseline.0);
    assert_eq!(f.count(), 1, "actual shelf construction does not send HTTP");
    f.finish(&[KEY_A]);
}

#[test]
// spectra-scenario: jev-client / Mutation failure
fn failed_private_write_invalidates_both_actual_consumers_and_shelves() {
    let mut f = Consumers::new(false);
    let (old, reason) = f.gui();
    assert_eq!(reason, "ranked");
    assert_eq!(f.api(), "ranked");
    let baseline = rebuilt_shelves(QUERY, None);
    assert_ne!(
        rebuilt_shelves(QUERY, f.gui.ranking(Kind::Effect, QUERY)).1,
        baseline.1
    );
    let before = f.gui.version();
    let generation = f.control.snapshot().generation;
    let policy = std::fs::read(f.dirs.config.join("jev-policy.json")).unwrap();
    std::fs::write(f.dirs.config.join("secrets.json"), b"[]").unwrap();
    let raw_key = "ts_fake_failed_replacement_do_not_publish";
    let error = f
        .control
        .mutate_key(|| {
            save_jev_key(&f.dirs, &Secret::new(raw_key).unwrap())
                .map_err(|_| concat_host::jev::desktop::DesktopError::KeyWrite)
        })
        .unwrap_err();
    assert_eq!(error, concat_host::jev::desktop::DesktopError::KeyWrite);
    let snapshot = f.control.snapshot();
    assert!(snapshot.generation > generation);
    assert!(snapshot.failure_latched);
    assert!(!snapshot.policy.enabled);
    assert_ne!(f.gui.version(), before);
    assert!(f.gui.ranking(Kind::Effect, QUERY).is_none());
    assert_eq!(
        rebuilt_shelves(QUERY, f.gui.ranking(Kind::Effect, QUERY)),
        baseline
    );
    assert_eq!(
        f.worker(old).1,
        "user_disabled",
        "old GUI client cannot bypass failure latch"
    );
    assert!(f.gui.edited(Kind::Effect, QUERY, false).is_none());
    let reply = match f.api.dispatch(concat_api::Request::CatalogueList {
        kind: Some("effect".into()),
        query: Some(QUERY.into()),
    }) {
        concat_api::Response::Result(reply @ concat_api::Reply::Search(_)) => {
            serde_json::to_value(reply).unwrap()
        }
        _ => panic!("expected sanitized fallback reply"),
    };
    assert_eq!(reply["jev"]["state"], "fallback");
    assert_eq!(reply["jev"]["reason"], "user_disabled");
    assert_eq!(reply["packages"], serde_json::json!([]));
    for returned in [
        reply.to_string(),
        format!("{error:?}"),
        format!("{snapshot:?}"),
    ] {
        assert!(!returned.contains(raw_key));
        assert!(!returned.contains(KEY_A));
        assert!(!returned.contains("secrets.json"));
    }
    assert_eq!(
        std::fs::read(f.dirs.config.join("secrets.json")).unwrap(),
        b"[]"
    );
    assert_eq!(
        std::fs::read(f.dirs.config.join("jev-policy.json")).unwrap(),
        policy
    );
    assert_eq!(
        rebuilt_shelves(QUERY, f.gui.ranking(Kind::Effect, QUERY)),
        baseline
    );
    assert_eq!(
        f.count(),
        2,
        "failed mutation, fallback, and rebuild cannot send HTTP"
    );
    f.finish(&[KEY_A, KEY_A]);
}

#[test]
fn missing_policy_reload_keeps_key_and_defaults_both_actual_consumers_off() {
    let mut f = Consumers::new(false);
    let secrets = std::fs::read(f.dirs.config.join("secrets.json")).unwrap();
    std::fs::remove_file(f.dirs.config.join("jev-policy.json")).unwrap();
    f.control = Arc::new(DesktopControl::load(&f.dirs));
    f.gui = State::new(Arc::clone(&f.control));
    f.api.use_jev_desktop(Arc::clone(&f.control));
    let snapshot = f.control.snapshot();
    assert!(!snapshot.policy.enabled);
    assert_eq!(snapshot.policy.monthly_budget_usd, 1.0);
    assert!(f.gui.edited(Kind::Effect, QUERY, false).is_none());
    assert_eq!(
        rebuilt_shelves(QUERY, f.gui.ranking(Kind::Effect, QUERY)),
        rebuilt_shelves(QUERY, None)
    );
    assert_eq!(f.api(), "user_disabled");
    let status = match f.api.dispatch(concat_api::Request::JevStatus) {
        concat_api::Response::Result(reply @ concat_api::Reply::JevStatus(_)) => {
            serde_json::to_value(reply).unwrap()
        }
        _ => panic!("expected desktop status"),
    };
    assert_eq!(status["state"], "disabled");
    assert_eq!(status["reason"], "user_disabled");
    assert_eq!(status["keySource"], "saved");
    assert_eq!(status["usage"]["budgetUsd"], 1.0);
    assert!(!status.to_string().contains(KEY_A));
    assert_eq!(
        std::fs::read(f.dirs.config.join("secrets.json")).unwrap(),
        secrets
    );
    assert!(!f.dirs.config.join("jev-policy.json").exists());
    assert_eq!(f.count(), 0);
    f.finish(&[]);
    // Default-off consumer composition, not the full visible startup sheet.
}

#[test]
fn desktop_fast_loopback_responses_survive_repeated_generations() {
    let mut f = Consumers::new(false);
    for generation in 0..8 {
        f.policy(true, 1.0);
        assert_eq!(f.gui().1, "ranked", "GUI generation {generation}");
        assert_eq!(f.api(), "ranked", "API generation {generation}");
        assert_eq!(f.count(), (generation + 1) * 2);
    }
    f.finish(&[KEY_A; 16]);
}

#[test]
fn desktop_actual_consumers_retry_429_then_valid_reply() {
    let mut f = Consumers::new(true);
    assert_eq!(f.gui().1, "ranked", "GUI retry stable reason");
    assert!(f.gui.ranking(Kind::Effect, QUERY).is_some());
    assert_eq!(f.count(), 2, "GUI must retry once");
    assert_eq!(f.api(), "ranked", "API retry stable reason");
    assert_eq!(f.count(), 4, "API must retry once");
    assert_eq!(f.api(), "ranked");
    let pause = f.gui.edited(Kind::Effect, QUERY, false).unwrap();
    assert!(f.gui.ready(pause).is_empty());
    assert_eq!(f.count(), 4, "held rankings must not retry again");
    f.finish(&[KEY_A; 4]);
}

/// Each accepted request gets its own bounded, blocking socket worker. The
/// first eight responses wait for explicit release, not elapsed time. Drop
/// releases every waiter and wakes blocking accept even after an assertion.
struct HeldServer {
    url: String,
    arrived: std::sync::mpsc::Receiver<()>,
    releases: Arc<Mutex<Vec<std::sync::mpsc::Sender<()>>>>,
    stop: Arc<std::sync::atomic::AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}

impl HeldServer {
    fn new(count: Arc<std::sync::atomic::AtomicUsize>) -> Self {
        use std::sync::{atomic::Ordering, mpsc};
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let (sent, arrived) = mpsc::channel();
        let releases = Arc::new(Mutex::new(Vec::new()));
        let held = Arc::clone(&releases);
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let stopping = Arc::clone(&stop);
        let worker = thread::spawn(move || {
            let mut workers = Vec::new();
            while let Ok((mut socket, _)) = listener.accept() {
                if stopping.load(Ordering::SeqCst) {
                    break;
                }
                let sent = sent.clone();
                let count = Arc::clone(&count);
                let (release, released) = mpsc::channel();
                held.lock().unwrap().push(release);
                workers.push(thread::spawn(move || {
                    socket.set_nonblocking(false).unwrap();
                    socket.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
                    socket.set_write_timeout(Some(Duration::from_secs(5))).unwrap();
                    let mut bytes = Vec::new();
                    let mut chunk = [0; 4096];
                    let body_start = loop {
                        let n = match socket.read(&mut chunk) { Ok(0) | Err(_) => return, Ok(n) => n };
                        bytes.extend_from_slice(&chunk[..n]);
                        if let Some(end) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
                            let headers = String::from_utf8_lossy(&bytes[..end]);
                            let size = headers.lines().find_map(|line| {
                                let (name, value) = line.split_once(':')?;
                                name.eq_ignore_ascii_case("content-length").then(|| value.trim().parse::<usize>().ok()).flatten()
                            }).unwrap_or(0);
                            if bytes.len() >= end + 4 + size { break end + 4; }
                        }
                    };
                    let asked: serde_json::Value = serde_json::from_slice(&bytes[body_start..]).unwrap();
                    let options = asked["questions"]["best"]["criteria"].as_object().unwrap();
                    assert!(options.contains_key("pixelate"));
                    let probabilities: serde_json::Map<String, serde_json::Value> = options.keys().map(|id| {
                        (id.clone(), serde_json::json!(if id == "pixelate" { 0.99 } else if id == "no_match" { 0.01 } else { 0.0 }))
                    }).collect();
                    let number = count.fetch_add(1, Ordering::SeqCst);
                    if number < 8 {
                        let _ = sent.send(());
                        if released.recv_timeout(Duration::from_secs(5)).is_err() { return; }
                    }
                    let body = serde_json::json!({
                        "model":"jev-1.14.0",
                        "answers":{"best":{"type":"choice","choice":"pixelate","confidence":0.99,
                            "probabilities":probabilities}, "exists":{"type":"noul","noul":0.97}},
                        "usage":{"input_tokens":10,"output_tokens":0}
                    }).to_string();
                    let response = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body);
                    // A failed assertion may have let the real client time out.
                    let _ = socket.write_all(response.as_bytes());
                }));
            }
            for worker in workers {
                worker.join().unwrap();
            }
        });
        Self {
            url,
            arrived,
            releases,
            stop,
            worker: Some(worker),
        }
    }

    fn release(&self) {
        for release in self.releases.lock().unwrap().drain(..) {
            let _ = release.send(());
        }
    }
}

impl Drop for HeldServer {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::SeqCst);
        self.release();
        unblock(&self.url, 1);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

struct HeldGuiWorkers {
    workers: Vec<thread::JoinHandle<(Request, Result<Ranking, Unavailable>)>>,
    releases: Arc<Mutex<Vec<std::sync::mpsc::Sender<()>>>>,
}

impl Drop for HeldGuiWorkers {
    fn drop(&mut self) {
        for release in self.releases.lock().unwrap().drain(..) {
            let _ = release.send(());
        }
        for worker in self.workers.drain(..) {
            let _ = worker.join();
        }
    }
}

#[test]
// spectra-scenario: jev-client / Rotation cannot multiply work slots
// Compose with completed_real_worker_cannot_publish_after_rotation_or_release_its_slot_early
// and check_pending_survives_close_reopen_and_ends_only_on_matching_completion.
fn desktop_actual_eight_held_workers_keep_per_consumer_slots_across_generations() {
    use std::sync::mpsc;
    let mut f = Consumers::new(false);
    // Retire the sequential fixture before any request; this test needs eight
    // simultaneously accepted HTTP requests, not eight queued connections.
    unblock(&f.url, 32);
    assert!(f.server.take().unwrap().join().unwrap().is_empty());
    let held = HeldServer::new(Arc::clone(&f.count));
    f.url = held.url.clone();
    f.api.ask_jev_at(&f.url).unwrap();
    let mut gui_workers = HeldGuiWorkers {
        workers: Vec::new(),
        releases: Arc::clone(&held.releases),
    };
    let mut api_answers = Vec::new();
    for index in 0..4 {
        let query = if index == 0 {
            QUERY.to_owned()
        } else {
            format!("{QUERY}{index}")
        };
        let pause = f.gui.edited(Kind::Effect, &query, false).unwrap();
        let request = f.gui.ready(pause).pop().unwrap();
        let dirs = f.dirs.clone();
        let endpoint = f.url.clone();
        gui_workers.workers.push(thread::spawn(move || {
            let answer = run_worker(&request, &dirs, Some(&endpoint));
            (request, answer)
        }));
        let (sent, received) = mpsc::channel();
        assert!(
            f.api
                .search_later(
                    concat_api::Request::CatalogueList {
                        kind: Some("effect".into()),
                        query: Some(query),
                    },
                    Box::new(move |response| {
                        let _ = sent.send(api_reason(response));
                    })
                )
                .is_none()
        );
        api_answers.push(received);
    }
    for _ in 0..8 {
        held.arrived
            .recv_timeout(Duration::from_secs(5))
            .expect("eight actual HTTP requests must arrive");
    }
    assert_eq!(f.count(), 8);
    for generation in 0..3 {
        f.policy(true, 1.0);
        let key = if generation % 2 == 0 { KEY_B } else { KEY_A };
        f.control
            .mutate_key(|| {
                save_jev_key(&f.dirs, &Secret::new(key).unwrap())
                    .map_err(|_| concat_host::jev::desktop::DesktopError::KeyWrite)
            })
            .unwrap();
        let pause = f.gui.edited(Kind::Effect, QUERY, false).unwrap();
        assert!(
            f.gui.ready(pause).is_empty(),
            "GUI's four old reservations survive rotation"
        );
        assert_eq!(
            f.api(),
            "busy",
            "API's four old reservations survive rotation"
        );
        assert_eq!(f.count(), 8, "fresh generations must not reach the wire");
        assert!(
            gui_workers
                .workers
                .iter()
                .all(|worker| !worker.is_finished()),
            "HTTP workers must still be held, not timed out"
        );
        for answer in &api_answers {
            assert!(
                matches!(answer.try_recv(), Err(mpsc::TryRecvError::Empty)),
                "old API work remains held"
            );
        }
    }
    held.release();
    for worker in gui_workers.workers.drain(..) {
        let (request, answer) = worker.join().unwrap();
        assert!(
            !f.gui.complete(&request, answer),
            "obsolete GUI completion cannot publish"
        );
        assert!(f.gui.ranking(Kind::Effect, &request.key.query).is_none());
    }
    for answer in api_answers {
        assert_eq!(answer.recv_timeout(Duration::from_secs(5)).unwrap(), "busy");
        assert!(
            matches!(
                answer.recv_timeout(Duration::from_secs(5)),
                Err(mpsc::RecvTimeoutError::Disconnected)
            ),
            "exactly one API completion"
        );
    }
    assert_eq!(f.gui().1, "ranked");
    // API callbacks precede the final reservation drop by a few instructions.
    // Retry only busy until that actual drop; no sleep is an ordering oracle.
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    loop {
        let reason = f.api();
        if reason == "ranked" {
            break;
        }
        assert_eq!(reason, "busy");
        assert!(
            std::time::Instant::now() < deadline,
            "API reservations must eventually release"
        );
        thread::yield_now();
    }
    assert_eq!(
        f.count(),
        10,
        "one new-generation wire request per consumer"
    );
    assert_eq!(f.api(), "ranked");
    assert_eq!(f.count(), 10, "new API ranking is cached");
}

#[test]
// spectra-scenario: jev-client / Admission wins the update race
// Host admission-winner test proves billing; API old/new waiter test proves cache exclusion.
fn completed_real_worker_cannot_publish_after_rotation_or_release_its_slot_early() {
    let mut f = Consumers::new(false);
    let pause = f.gui.edited(Kind::Effect, QUERY, false).unwrap();
    let old = f.gui.ready(pause).pop().unwrap();
    let dirs = f.dirs.clone();
    let endpoint = f.url.clone();
    let (old, answer) = thread::spawn(move || {
        let answer = run_worker(&old, &dirs, Some(&endpoint));
        (old, answer)
    })
    .join()
    .unwrap();
    assert!(
        answer.is_ok(),
        "real old-generation response must finish before rotation"
    );
    assert_eq!(f.count(), 1);
    assert!(
        f.gui.ranking(Kind::Effect, QUERY).is_none(),
        "not published yet"
    );
    f.control
        .mutate_key(|| {
            save_jev_key(&f.dirs, &Secret::new(KEY_B).unwrap())
                .map_err(|_| concat_host::jev::desktop::DesktopError::KeyWrite)
        })
        .unwrap();
    let pause = f.gui.edited(Kind::Effect, QUERY, false).unwrap();
    let fresh = f.gui.ready(pause).pop().unwrap();
    assert_ne!(fresh.identity, old.identity);
    let capture = f.control.capture().unwrap();
    let held_a = capture.reserve_search(SearchConsumer::Gui).unwrap();
    let held_b = capture.reserve_search(SearchConsumer::Gui).unwrap();
    assert!(
        matches!(
            capture.reserve_search(SearchConsumer::Gui),
            Err(Unavailable::Busy)
        ),
        "completed worker retains fourth slot until publication ownership drops"
    );
    let version = f.gui.version();
    assert!(!f.gui.complete(&old, answer));
    assert_eq!(f.gui.version(), version);
    assert_eq!(
        f.gui.pending.get(&fresh.key),
        Some(&fresh.identity),
        "old publication must not remove current same-query waiter"
    );
    assert!(f.gui.ranking(Kind::Effect, QUERY).is_none());
    assert!(
        matches!(
            capture.reserve_search(SearchConsumer::Gui),
            Err(Unavailable::Busy)
        ),
        "complete borrows ownership; it cannot free the retained request"
    );
    drop(old);
    let released = capture
        .reserve_search(SearchConsumer::Gui)
        .expect("dropping old request releases exactly its slot");
    assert!(matches!(
        capture.reserve_search(SearchConsumer::Gui),
        Err(Unavailable::Busy)
    ));
    drop((released, held_a, held_b));
    let (fresh, reason) = f.worker(fresh);
    assert_eq!(reason, "ranked");
    assert!(f.gui.ranking(Kind::Effect, QUERY).is_some());
    assert!(!f.gui.pending.contains_key(&fresh.key));
    assert_ne!(f.gui.version(), version);
    assert_eq!(f.count(), 2);
    f.finish(&[KEY_A, KEY_B]);
    // State publication is observed; rebuilding Studio shelves is not.
}

#[test]
// spectra-scenario: jev-client / One policy for both consumers
fn desktop_actual_consumers_nonzero_budget_denies_recorded_million_tokens() {
    let mut f = Consumers::new(false);
    let client = JevClient::new(None, search::config(), &f.dirs);
    let month = client.spend().unwrap().month;
    let folder = f.dirs.data.join("jev-usage");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        folder.join(format!("{month}.tsv")),
        "0\tjev-1.14.0\t1000000\n",
    )
    .unwrap();
    f.policy(true, 0.04);
    assert_eq!(f.gui().1, "budget_exceeded");
    assert_eq!(f.api(), "budget_exceeded");
    assert_eq!(f.count(), 0, "both consumers honor USD 0.04 before HTTP");
    f.finish(&[]);
}

struct OriginalCleanup {
    root: std::path::PathBuf,
    url: String,
    server: Option<thread::JoinHandle<Vec<String>>>,
}
impl Drop for OriginalCleanup {
    fn drop(&mut self) {
        if let Some(server) = self.server.take() {
            unblock(&self.url, 4);
            let _ = server.join();
        }
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[test]
fn desktop_actual_worker_and_window_api_share_policy_and_saved_key_generation() {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "concat-shelf-worker-{}-{nonce}",
        std::process::id()
    ));
    std::fs::create_dir(&root).unwrap();
    let dirs = AppDirs::under(&root);
    let control = Arc::new(DesktopControl::load(&dirs));
    control
        .save_policy(concat_host::jev::desktop::DesktopPolicy {
            enabled: true,
            monthly_budget_usd: 1.0,
        })
        .unwrap();
    save_jev_key(&dirs, &Secret::new("ts_fake_gui_worker_A").unwrap()).unwrap();
    let mut gui = State::new(Arc::clone(&control));
    let mut api = concat_api::Api::with_dirs(dirs.clone(), Arc::new(|_| {}));
    let (url, server) = server(4);
    let mut cleanup = OriginalCleanup {
        root: root.clone(),
        url: url.clone(),
        server: Some(server),
    };
    api.ask_jev_at(&url).unwrap();
    api.use_jev_desktop(Arc::clone(&control));

    let mut answers = Vec::new();
    let mut reasons = Vec::new();
    for key in ["ts_fake_gui_worker_A", "ts_fake_gui_worker_B"] {
        if key.ends_with('B') {
            control
                .mutate_key(|| {
                    save_jev_key(&dirs, &Secret::new(key).unwrap())
                        .map_err(|_| concat_host::jev::desktop::DesktopError::KeyWrite)
                })
                .unwrap();
            assert!(gui.ranking(Kind::Effect, "馬賽克").is_none());
        }
        let pause = gui.edited(Kind::Effect, "馬賽克", false).unwrap();
        let request = gui.ready(pause).pop().unwrap();
        let worker_dirs = dirs.clone();
        let endpoint = url.clone();
        let caller_thread = thread::current().id();
        let (request, answer) = thread::spawn(move || {
            assert_ne!(thread::current().id(), caller_thread);
            let answer = run_worker(&request, &worker_dirs, Some(&endpoint));
            (request, answer)
        })
        .join()
        .unwrap();
        let success = answer.is_ok();
        reasons.push(
            answer
                .as_ref()
                .err()
                .map_or("ranked", |error| error.reason())
                .to_owned(),
        );
        gui.complete(&request, answer);
        answers.push(success);
        let response = api.dispatch(concat_api::Request::CatalogueList {
            kind: Some("effect".into()),
            query: Some("馬賽克".into()),
        });
        let reason = api_reason(response);
        answers.push(reason == "ranked");
        reasons.push(reason);
    }
    // Clean up server before assertions so a regression cannot leak a blocked
    // accept thread. The extra sockets never contain credentials or payloads.
    unblock(&url, 4);
    let received = cleanup.server.take().unwrap().join().unwrap();
    control
        .save_policy(concat_host::jev::desktop::DesktopPolicy {
            enabled: false,
            monthly_budget_usd: 1.0,
        })
        .unwrap();
    assert!(gui.ranking(Kind::Effect, "馬賽克").is_none());
    let response = api.dispatch(concat_api::Request::CatalogueList {
        kind: Some("effect".into()),
        query: Some("馬賽克".into()),
    });
    let disabled = match response {
        concat_api::Response::Result(reply @ concat_api::Reply::Search(_)) => {
            serde_json::to_value(reply).unwrap()["jev"]["reason"] == "user_disabled"
        }
        _ => false,
    };
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(
        answers,
        vec![true; 4],
        "both real consumers must rank in both generations; stable reasons: {reasons:?}"
    );
    assert_eq!(received.len(), 4, "one request per consumer per generation");
    assert!(
        received[..2]
            .iter()
            .all(|r| r.contains("ts_fake_gui_worker_A"))
    );
    assert!(
        received[2..]
            .iter()
            .all(|r| r.contains("ts_fake_gui_worker_B"))
    );
    assert!(disabled, "API policy gate must precede its held ranking");
}
