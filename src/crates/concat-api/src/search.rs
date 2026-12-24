// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! `catalogue.list` with a `query`: the substring search, with Jev's picks
//! first where Jev is in use (`concat_host::jev::search`).
//!
//! Asking Jev takes up to a few seconds, and the Api answers one request
//! at a time, so a search that has to ask answers from a thread of its
//! own: [`Api::search_later`] takes the reply with it, and the requests
//! behind it go on. The same search waited on in place is what
//! [`Api::dispatch`] does, for the callers that have only that.

use std::sync::{Arc, Mutex, PoisonError, mpsc};

use concat_effects::Catalogue;
use concat_host::jev::desktop::{DesktopCapture, DesktopControl, SearchConsumer};
use concat_host::jev::search::{self, Candidate, Ranking, SearchCache, SearchKey};
use concat_host::jev::{EndpointRefused, JevClient, Unavailable};

use crate::message::{Search, Searched};
use crate::{Api, ApiError, ErrorCode, PackageInfo, Reply, Request, Response};

/// Where a request's response goes: the caller waiting on it.
pub type Respond = Box<dyn FnOnce(Response) + Send>;

/// Someone waiting on Jev's answer to one search, who makes their reply
/// from it.
type Waiter = Box<dyn FnOnce(&Result<Ranking, Unavailable>) + Send>;

/// How a search thread asks Jev: `search::ask`, and another in a test.
type Ask = fn(&JevClient, &SearchKey, &[Candidate]) -> Result<Ranking, Unavailable>;

/// The Api's searches: what Jev answered, shared with the threads that
/// ask it, and the client they ask with.
pub(crate) struct Searches {
    cache: Arc<Mutex<SearchCache<Waiter>>>,
    client: Option<Arc<JevClient>>,
    endpoint: Option<String>,
    /// The searches asking Jev now, at most `search::MOST_ASKING`.
    asking: search::Asking,
    ask: Ask,
    desktop: Option<DesktopSearches>,
    #[cfg(test)]
    before_desktop_ask: Option<Arc<dyn Fn() + Send + Sync>>,
}

/// A cache and client belong to one captured policy, not just a query.
/// Old workers retain their own cache Arc and cannot touch a newer epoch.
struct DesktopSearches {
    control: Arc<DesktopControl>,
    capture: DesktopCapture,
    cache: Arc<Mutex<SearchCache<Waiter>>>,
    client: Option<Arc<JevClient>>,
}

impl Default for Searches {
    fn default() -> Searches {
        Searches {
            cache: Arc::default(),
            client: None,
            endpoint: None,
            asking: search::Asking::default(),
            ask: search::ask,
            desktop: None,
            #[cfg(test)]
            before_desktop_ask: None,
        }
    }
}

impl Api {
    /// Answers `request` with `respond` from a thread of its own when it is
    /// a search that has to ask Jev, and hands both back otherwise, for
    /// the caller to [`dispatch`](Api::dispatch). What the hub calls first,
    /// so that a search waiting on Jev holds up no other request.
    pub fn search_later(
        &mut self,
        request: Request,
        respond: Respond,
    ) -> Option<(Request, Respond)> {
        match request {
            Request::CatalogueList {
                kind,
                query: Some(query),
            } => {
                self.search(
                    kind.as_deref(),
                    &query,
                    Box::new(move |result| respond(result.into())),
                );
                None
            }
            request => Some((request, respond)),
        }
    }

    /// Asks a stand-in for TypeSafe at `url` from now on, for a test: only
    /// on this machine's loopback, as `JevClient::with_endpoint` allows.
    pub fn ask_jev_at(&mut self, url: &str) -> Result<(), EndpointRefused> {
        JevClient::new(None, search::config(), &self.dirs).with_endpoint(url)?;
        self.searches.endpoint = Some(url.to_owned());
        self.searches.client = None;
        self.searches.desktop = None;
        Ok(())
    }

    /// [`Request::CatalogueList`] with a `query`, waited on here.
    pub(crate) fn search_now(
        &mut self,
        kind: Option<&str>,
        query: &str,
    ) -> Result<Reply, ApiError> {
        let (sent, answer) = mpsc::channel();
        self.search(
            kind,
            query,
            Box::new(move |result| {
                let _ = sent.send(result);
            }),
        );
        answer.recv().unwrap_or_else(|_| {
            Err(ApiError::new(
                ErrorCode::Failed,
                "the search ended without an answer",
            ))
        })
    }

    /// Searches, and hands the result to `done`: at once when Jev is not
    /// asked or has answered this search before, and from the thread that
    /// asks it otherwise.
    fn search(
        &mut self,
        kind: Option<&str>,
        query: &str,
        done: Box<dyn FnOnce(Result<Reply, ApiError>) + Send>,
    ) {
        let packages = match crate::catalogue(kind) {
            Ok(packages) => packages,
            Err(error) => return done(Err(error)),
        };
        let key = SearchKey::new(kind.and_then(search::kind_named), query);
        let candidates = search::candidates(Catalogue::builtin(), key.kind);
        if let Some(control) = self.jev_desktop.clone() {
            return self.search_desktop(control, key, candidates, packages, done);
        }
        let matches = packages.iter().filter(|p| holds(&key, p)).count();
        let skip = if candidates.is_empty() {
            Some("no_candidates")
        } else if !search::wants_jev(&key.query, matches) {
            Some("enough_matches")
        } else {
            None
        };
        if let Some(reason) = skip {
            return done(Ok(reply(&key, &candidates, packages, Err(reason))));
        }
        let cache = Arc::clone(&self.searches.cache);
        let mut held = cache.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(ranking) = held.ranking(&key) {
            let found = reply(&key, &candidates, packages, Ok(ranking));
            drop(held);
            return done(Ok(found));
        }
        let client = match self.jev_client() {
            Ok(client) => client,
            Err(reason) => {
                drop(held);
                return done(Ok(reply(&key, &candidates, packages, Err(reason))));
            }
        };
        let waiter: Waiter = {
            let (key, candidates) = (key.clone(), candidates.clone());
            Box::new(move |answer| {
                let answer = answer.as_ref().map_err(Unavailable::reason);
                done(Ok(reply(&key, &candidates, packages, answer)));
            })
        };
        if !held.wait(key.clone(), waiter) {
            return;
        }
        drop(held);
        // Every place taken: this search falls back now rather than add a
        // thread and a call to those already waiting on Jev.
        let Some(place) = self.searches.asking.take() else {
            return answered(&cache, &key, Err(Unavailable::Busy));
        };
        let asking = Arc::clone(&cache);
        let ask_key = key.clone();
        let ask = self.searches.ask;
        let spawned = std::thread::Builder::new()
            .name("concat search".to_owned())
            .spawn(move || {
                let answer = search::caught(|| ask(&client, &ask_key, &candidates));
                // Given back before anyone hears, so a search they make
                // next finds it free.
                drop(place);
                answered(&asking, &ask_key, answer);
            });
        if spawned.is_err() {
            answered(&cache, &key, Err(Unavailable::Busy));
        }
    }

    /// Desktop-only orchestration. Capture before reading credentials, keep
    /// workers in their original cache, and recheck each publication.
    fn search_desktop(
        &mut self,
        control: Arc<DesktopControl>,
        key: SearchKey,
        candidates: Vec<Candidate>,
        packages: Vec<PackageInfo>,
        done: Box<dyn FnOnce(Result<Reply, ApiError>) + Send>,
    ) {
        let capture = match control.capture() {
            Ok(capture) => capture,
            Err(error) => return done(Ok(reply(&key, &candidates, packages, Err(error.reason())))),
        };
        if let Some(error) = desktop_refusal(&control, &capture) {
            return done(Ok(reply(&key, &candidates, packages, Err(error.reason()))));
        }
        let same_epoch = self.searches.desktop.as_ref().is_some_and(|epoch| {
            Arc::ptr_eq(&epoch.control, &control)
                && epoch.capture.generation() == capture.generation()
        });
        if !same_epoch {
            self.searches.desktop = Some(DesktopSearches {
                control: Arc::clone(&control),
                capture: capture.clone(),
                cache: Arc::default(),
                client: None,
            });
        }
        // Policy wins over both shortcut reasons, but kind validation has
        // already happened in search(). Even shortcut publication is gated.
        let matches = packages.iter().filter(|p| holds(&key, p)).count();
        let skip = if candidates.is_empty() {
            Some("no_candidates")
        } else if !search::wants_jev(&key.query, matches) {
            Some("enough_matches")
        } else {
            None
        };
        if let Some(reason) = skip {
            let error = desktop_refusal(&control, &capture);
            return done(Ok(reply(
                &key,
                &candidates,
                packages,
                Err(error.as_ref().map_or(reason, Unavailable::reason)),
            )));
        }
        let epoch = self.searches.desktop.as_mut().expect("desktop epoch");
        let cache = Arc::clone(&epoch.cache);
        let ranking = cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .ranking(&key)
            .cloned();
        if let Some(ranking) = ranking {
            let error = desktop_refusal(&control, &capture);
            let answer = error
                .as_ref()
                .map_or(Ok(&ranking), |error| Err(error.reason()));
            return done(Ok(reply(&key, &candidates, packages, answer)));
        }
        let client = match &epoch.client {
            Some(client) => Ok(Arc::clone(client)),
            None => {
                // Only Saved is legal here; legacy source selection is for
                // unbound APIs. Never attach a new capture to an old key.
                let loaded = concat_host::jev::KeySource::Saved.key(&self.dirs);
                match loaded {
                    Ok(Some(key)) => {
                        let client = JevClient::new(Some(key), search::config(), &self.dirs)
                            .with_desktop(capture.clone());
                        let endpoint = self.searches.endpoint.as_deref();
                        let configured = match endpoint {
                            Some(url) => client.with_endpoint(url).map_err(|_| "offline"),
                            None => Ok(client),
                        };
                        configured.map(|client| {
                            let client = Arc::new(client);
                            epoch.client = Some(Arc::clone(&client));
                            client
                        })
                    }
                    Ok(None) => Err("no_key"),
                    Err(_) => Err("key_unreadable"),
                }
            }
        };
        if let Some(error) = desktop_refusal(&control, &capture) {
            return done(Ok(reply(&key, &candidates, packages, Err(error.reason()))));
        }
        let client = match client {
            Ok(client) => client,
            Err(reason) => return done(Ok(reply(&key, &candidates, packages, Err(reason)))),
        };
        let waiter: Waiter = {
            let (key, candidates) = (key.clone(), candidates.clone());
            let control = Arc::clone(&control);
            let capture = capture.clone();
            Box::new(move |answer| {
                // A mutation can happen after the worker's check, or while
                // another waiter is responding. Gate every individual reply.
                let error = desktop_refusal(&control, &capture);
                let answer = match &error {
                    Some(error) => Err(error.reason()),
                    None => answer.as_ref().map_err(Unavailable::reason),
                };
                done(Ok(reply(&key, &candidates, packages, answer)));
            })
        };
        let mut held = cache.lock().unwrap_or_else(PoisonError::into_inner);
        // A worker may have finished while this caller loaded its client.
        // Inspect and join atomically so a completed ranking is not replaced.
        if let Some(ranking) = held.ranking(&key).cloned() {
            drop(held);
            waiter(&Ok(ranking));
            return;
        }
        let first = held.wait(key.clone(), waiter);
        drop(held);
        if !first {
            return;
        }
        let work = match capture.reserve_search(SearchConsumer::Api) {
            Ok(work) => work,
            Err(error) => return answered(&cache, &key, Err(error)),
        };
        // Keep the API's existing limiter as well: neither policy changes nor
        // a different injected control reset its outstanding worker count.
        let Some(place) = self.searches.asking.take() else {
            return answered(&cache, &key, Err(Unavailable::Busy));
        };
        let asking = Arc::clone(&cache);
        let ask_key = key.clone();
        #[cfg(test)]
        let before_ask = self.searches.before_desktop_ask.clone();
        let spawned = std::thread::Builder::new()
            .name("concat desktop search".to_owned())
            .spawn(move || {
                #[cfg(test)]
                if let Some(before_ask) = before_ask {
                    before_ask();
                }
                let answer =
                    search::caught(|| search::ask_with_work(&client, &ask_key, &candidates, &work));
                let answer = match desktop_refusal(&control, &capture) {
                    Some(error) => Err(error),
                    None => answer,
                };
                answered(&asking, &ask_key, answer);
                // Reservations cover actual completion and all publication,
                // not merely completion of an obsolete waiter's callback.
                drop(work);
                drop(place);
            });
        if spawned.is_err() {
            answered(&cache, &key, Err(Unavailable::Busy));
        }
    }

    /// The client searches ask Jev with, made the first time a key is
    /// there; the reason Jev cannot be asked otherwise.
    fn jev_client(&mut self) -> Result<Arc<JevClient>, &'static str> {
        let key = match self.jev_keys.key(&self.dirs) {
            Ok(Some(key)) => key,
            Ok(None) => {
                self.searches.client = None;
                return Err("no_key");
            }
            Err(_) => {
                self.searches.client = None;
                return Err("key_unreadable");
            }
        };
        if let Some(client) = &self.searches.client {
            return Ok(Arc::clone(client));
        }
        let mut client = JevClient::new(Some(key), search::config(), &self.dirs);
        if let Some(url) = &self.searches.endpoint {
            client = client.with_endpoint(url).map_err(|_| "offline")?;
        }
        let client = Arc::new(client);
        self.searches.client = Some(Arc::clone(&client));
        Ok(client)
    }
}

/// One effective snapshot gates publication without holding a lock across a
/// callback. This snapshot is the publication decision point; callbacks can
/// run after a concurrent mutation. A stale enabled generation falls back as busy.
fn desktop_refusal(control: &DesktopControl, capture: &DesktopCapture) -> Option<Unavailable> {
    let now = control.snapshot();
    if !now.policy.enabled {
        Some(Unavailable::UserDisabled)
    } else if now.generation != capture.generation() {
        Some(Unavailable::Busy)
    } else {
        None
    }
}

/// Keeps Jev's `answer` for `key` and answers everyone waiting on it.
fn answered(
    cache: &Mutex<SearchCache<Waiter>>,
    key: &SearchKey,
    answer: Result<Ranking, Unavailable>,
) {
    let waiting = cache
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .arrived(key, &answer);
    for waiter in waiting {
        waiter(&answer);
    }
}

/// Whether the substring search finds `package` for `key`.
fn holds(key: &SearchKey, package: &PackageInfo) -> bool {
    search::substring(&key.query, &package.name, &package.description)
}

/// The substring matches among `packages`, name matches first, each run
/// in catalogue order (`search::substring_rank`).
fn matching(key: &SearchKey, packages: Vec<PackageInfo>) -> Vec<PackageInfo> {
    let mut found: Vec<PackageInfo> = packages.into_iter().filter(|p| holds(key, p)).collect();
    found.sort_by_key(|p| search::substring_rank(&key.query, &p.name));
    found
}

/// The reply to a search of `packages`: Jev's picks first and then the
/// substring matches when it answered, the matches alone with the reason
/// when it did not.
fn reply(
    key: &SearchKey,
    candidates: &[Candidate],
    packages: Vec<PackageInfo>,
    answer: Result<&Ranking, &str>,
) -> Reply {
    let search = match answer {
        Err(reason) => Search {
            packages: matching(key, packages),
            jev: Searched::Fallback {
                reason: reason.to_owned(),
            },
        },
        Ok(ranking) => {
            let picks = ranking.picks();
            let mut found: Vec<PackageInfo> = picks
                .iter()
                .filter_map(|id| packages.iter().find(|p| p.id == *id).cloned())
                .collect();
            found.extend(
                matching(key, packages)
                    .into_iter()
                    .filter(|p| !picks.contains(&p.id.as_str())),
            );
            Search {
                packages: found,
                jev: Searched::Ranked {
                    model: ranking.model.clone(),
                    judgement: ranking.judgement(key, candidates),
                },
            }
        }
    };
    Reply::Search(search)
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::time::{Duration, Instant};

    use concat_host::AppDirs;
    use concat_host::jev::KeySource;
    use concat_host::secrets::{Secret, save_jev_key};
    use serde_json::{Value, json};

    use super::*;

    /// A stand-in for TypeSafe on a loopback port. With `answer`, it gives
    /// each option of the `best` Choice the probability listed for it and
    /// every other option none; without, it reads the request and never
    /// answers.
    fn stand_in(answer: Option<&'static [(&'static str, f64)]>) -> String {
        stand_in_spending(answer, 2563).0
    }

    /// [`stand_in`], whose answers each cost `tokens` input tokens, and
    /// the count of connections made to it.
    fn stand_in_spending(
        answer: Option<&'static [(&'static str, f64)]>,
        tokens: u64,
    ) -> (String, Arc<std::sync::atomic::AtomicUsize>) {
        stand_in_with(answer, tokens, 0.5)
    }

    /// [`stand_in`], whose answers carry configurable `tokens` and Noul
    /// `exists` score.
    fn stand_in_with(
        answer: Option<&'static [(&'static str, f64)]>,
        tokens: u64,
        exists: f64,
    ) -> (String, Arc<std::sync::atomic::AtomicUsize>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback port");
        let url = format!("http://{}", listener.local_addr().expect("an address"));
        let connections = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counted = Arc::clone(&connections);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                std::thread::spawn(move || {
                    let mut reader = BufReader::new(&stream);
                    let mut length = 0;
                    loop {
                        let mut line = String::new();
                        if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                            break;
                        }
                        if let Some(value) =
                            line.to_ascii_lowercase().strip_prefix("content-length:")
                        {
                            length = value.trim().parse().unwrap_or(0);
                        }
                    }
                    let mut body = vec![0; length];
                    let _ = reader.read_exact(&mut body);
                    let Some(answer) = answer else {
                        std::thread::sleep(Duration::from_secs(30));
                        return;
                    };
                    let asked: Value = serde_json::from_slice(&body).unwrap_or_default();
                    let options = asked["questions"]["best"]["criteria"]
                        .as_object()
                        .cloned()
                        .unwrap_or_default();
                    let probabilities: serde_json::Map<String, Value> = options
                        .keys()
                        .map(|option| {
                            let p = answer
                                .iter()
                                .find(|(id, _)| id == option)
                                .map_or(0.0, |a| a.1);
                            (option.clone(), json!(p))
                        })
                        .collect();
                    let text = json!({
                        "model": "jev-1.14.0",
                        "answers": {
                            "best": {"type": "choice", "choice": answer[0].0, "confidence": 0.9,
                                     "probabilities": probabilities},
                            "exists": {"type": "noul", "noul": exists}
                        },
                        "usage": {"input_tokens": tokens}
                    })
                    .to_string();
                    let _ = write!(
                        &stream,
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
                        text.len()
                    );
                });
            }
        });
        (url, connections)
    }

    /// An Api with a saved key it reads, asking the stand-in at `url`.
    fn api_asking(url: Option<&str>) -> (Api, tempfile::TempDir) {
        let scratch = tempfile::tempdir().expect("scratch");
        let dirs = AppDirs::under(scratch.path());
        let mut api = Api::with_dirs(dirs.clone(), Arc::new(|_| {}));
        if let Some(url) = url {
            save_jev_key(&dirs, &Secret::new("ts_search_secret").expect("a key")).expect("saved");
            api.read_jev_key_from(KeySource::Saved);
            api.ask_jev_at(url).expect("loopback");
        }
        (api, scratch)
    }

    fn searched(api: &mut Api, kind: Option<&str>, query: &str) -> Value {
        let request = Request::CatalogueList {
            kind: kind.map(str::to_owned),
            query: Some(query.to_owned()),
        };
        match api.dispatch(request) {
            Response::Result(reply @ Reply::Search(_)) => {
                serde_json::to_value(reply).expect("JSON")
            }
            Response::Result(_) => panic!("not a search"),
            Response::Error(error) => panic!("refused: {error}"),
        }
    }

    fn ids(found: &Value) -> Vec<&str> {
        found["packages"]
            .as_array()
            .expect("packages")
            .iter()
            .map(|p| p["id"].as_str().expect("an id"))
            .collect()
    }

    // Desktop generation regressions use real loopback HTTP with responses
    // released by the test, never sleeps or process-global credential changes.
    struct DesktopFake {
        url: String,
        requests: mpsc::Receiver<DesktopRequest>,
        stopping: Arc<std::sync::atomic::AtomicBool>,
        listener: Option<std::thread::JoinHandle<()>>,
    }

    impl Drop for DesktopFake {
        fn drop(&mut self) {
            self.stopping
                .store(true, std::sync::atomic::Ordering::Release);
            // Wake blocking accept so the listener and its readers can exit.
            let _ = std::net::TcpStream::connect(self.url.trim_start_matches("http://"));
            if let Some(listener) = self.listener.take() {
                let _ = listener.join();
            }
        }
    }

    struct DesktopRequest {
        stream: std::net::TcpStream,
        authorization: String,
        body: Value,
    }

    impl DesktopFake {
        fn new() -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let url = format!("http://{}", listener.local_addr().unwrap());
            let (sent, requests) = mpsc::channel();
            let stopping = Arc::new(std::sync::atomic::AtomicBool::new(false));
            let stop = Arc::clone(&stopping);
            let listener = std::thread::spawn(move || {
                let mut readers = Vec::new();
                for stream in listener.incoming().flatten() {
                    if stop.load(std::sync::atomic::Ordering::Acquire) {
                        break;
                    }
                    let sent = sent.clone();
                    readers.push(std::thread::spawn(move || {
                        stream
                            .set_read_timeout(Some(Duration::from_secs(5)))
                            .unwrap();
                        let mut reader = BufReader::new(&stream);
                        let mut length = 0;
                        let mut authorization = String::new();
                        loop {
                            let mut line = String::new();
                            if reader.read_line(&mut line).unwrap_or(0) == 0 {
                                return;
                            }
                            if line == "\r\n" {
                                break;
                            }
                            if let Some((name, value)) = line.split_once(':') {
                                if name.eq_ignore_ascii_case("content-length") {
                                    length = value.trim().parse().unwrap();
                                }
                                if name.eq_ignore_ascii_case("authorization") {
                                    authorization = value.trim().to_owned();
                                }
                            }
                        }
                        let mut bytes = vec![0; length];
                        reader.read_exact(&mut bytes).unwrap();
                        let body = serde_json::from_slice(&bytes).unwrap();
                        drop(reader);
                        let _ = sent.send(DesktopRequest {
                            stream,
                            authorization,
                            body,
                        });
                    }));
                }
                for reader in readers {
                    let _ = reader.join();
                }
            });
            Self {
                url,
                requests,
                stopping,
                listener: Some(listener),
            }
        }

        fn next(&self) -> DesktopRequest {
            self.requests
                .recv_timeout(Duration::from_secs(5))
                .expect("an admitted fake HTTP request")
        }
    }

    impl DesktopRequest {
        fn answer(mut self, winner: &str) {
            let options = self.body["questions"]["best"]["criteria"]
                .as_object()
                .expect("Choice criteria");
            assert!(
                options.contains_key(winner),
                "winner must be an actual option"
            );
            let probabilities: serde_json::Map<String, Value> = options
                .keys()
                .map(|option| {
                    (
                        option.clone(),
                        json!(if option == winner { 0.99 } else { 0.0 }),
                    )
                })
                .collect();
            let body = json!({
                "model": "jev-1.14.0",
                "answers": {
                    "best": {"type": "choice", "choice": winner, "confidence": 0.99, "probabilities": probabilities},
                    "exists": {"type": "noul", "noul": 0.5}
                },
                "usage": {"input_tokens": 2563}
            }).to_string();
            // Obsolete work may have already closed its socket; publication is
            // checked at the API callback, not by assuming a write succeeds.
            let _ = write!(
                self.stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    }

    fn desktop_fixture(
        fake: &DesktopFake,
    ) -> (
        Api,
        tempfile::TempDir,
        Arc<concat_host::jev::DesktopControl>,
    ) {
        let (mut api, root) = api_asking(Some(&fake.url));
        let control = Arc::new(concat_host::jev::DesktopControl::load(api.dirs()));
        control
            .save_policy(concat_host::jev::DesktopPolicy {
                enabled: true,
                monthly_budget_usd: 1.0,
            })
            .unwrap();
        api.use_jev_desktop(Arc::clone(&control));
        (api, root, control)
    }

    fn desktop_query(api: &mut Api, query: &str) -> mpsc::Receiver<Response> {
        let (sent, received) = mpsc::channel();
        assert!(
            api.search_later(
                Request::CatalogueList {
                    kind: Some("effect".into()),
                    query: Some(query.into()),
                },
                Box::new(move |response| {
                    let _ = sent.send(response);
                })
            )
            .is_none()
        );
        received
    }

    fn desktop_result(received: &mpsc::Receiver<Response>) -> Value {
        let response = received
            .recv_timeout(Duration::from_secs(5))
            .expect("one completion");
        let Response::Result(reply) = response else {
            panic!("search must fall back, not fail");
        };
        let value = serde_json::to_value(reply).unwrap();
        assert!(!value.to_string().contains("ts_search_secret"));
        assert!(!value.to_string().contains("ts_desktop_replacement"));
        value
    }

    fn desktop_ranked(value: &Value, winner: &str) {
        assert_eq!(
            value["jev"]["state"], "ranked",
            "priming must succeed: {value}"
        );
        assert_eq!(value["jev"]["model"], "jev-1.14.0");
        assert_eq!(
            value["jev"]["judgement"],
            json!({"decision": format!("concat.{winner}"), "jevConfidence": 0.99, "jevBand": "review"})
        );
        assert_eq!(ids(value), [format!("concat.{winner}")]);
    }

    fn desktop_prime(api: &mut Api, fake: &DesktopFake) {
        let received = desktop_query(api, "馬賽克");
        let request = fake.next();
        assert_eq!(request.authorization, "Bearer ts_search_secret");
        request.answer("pixelate");
        desktop_ranked(&desktop_result(&received), "pixelate");
    }

    fn desktop_fallback(value: &Value, reason: &str) {
        assert_eq!(value["jev"], json!({"state": "fallback", "reason": reason}));
    }

    #[test]
    // spectra-scenario: jev-client / Update wins the admission race
    // Host desktop_generation_admission_update_before_send_is_zero_http proves
    // zero socket accepts; this real consumer proves substring/once-only replies.
    fn desktop_update_before_admission_delivers_one_substring_fallback_per_waiter() {
        let fake = DesktopFake::new();
        let (mut api, _root, control) = desktop_fixture(&fake);
        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let release_rx = Mutex::new(release_rx);
        api.searches.before_desktop_ask = Some(Arc::new(move || {
            entered_tx.send(()).unwrap();
            release_rx
                .lock()
                .unwrap()
                .recv_timeout(Duration::from_secs(5))
                .unwrap();
        }));
        let first = desktop_query(&mut api, "馬賽克");
        entered_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        let joined = desktop_query(&mut api, "馬賽克");
        control
            .save_policy(concat_host::jev::DesktopPolicy {
                enabled: false,
                monthly_budget_usd: 1.0,
            })
            .unwrap();
        release_tx.send(()).unwrap();
        for waiter in [&first, &joined] {
            let value = desktop_result(waiter);
            desktop_fallback(&value, "user_disabled");
            assert!(
                ids(&value).is_empty(),
                "Chinese query has no substring matches in this fixture"
            );
            assert!(matches!(
                waiter.recv_timeout(Duration::from_secs(1)),
                Err(mpsc::RecvTimeoutError::Disconnected)
            ));
        }
        assert!(matches!(
            fake.requests.try_recv(),
            Err(mpsc::TryRecvError::Empty)
        ));
        // The host admission-race test separately observes zero socket accepts.
        // Here, positive control proves the same API/fixture can actually send.
        api.searches.before_desktop_ask = None;
        control
            .save_policy(concat_host::jev::DesktopPolicy {
                enabled: true,
                monthly_budget_usd: 1.0,
            })
            .unwrap();
        desktop_prime(&mut api, &fake);
    }

    #[test]
    // spectra-scenario: asset-search / Window API cannot bypass desktop opt-in
    fn desktop_cache_invalidation_policy_precedes_cache_and_shortcuts() {
        let fake = DesktopFake::new();
        let (mut api, _root, control) = desktop_fixture(&fake);
        desktop_prime(&mut api, &fake);
        control
            .save_policy(concat_host::jev::DesktopPolicy {
                enabled: false,
                monthly_budget_usd: 1.0,
            })
            .unwrap();
        for (kind, query) in [
            (Some("effect"), "馬賽克"),
            (None, "blur"),
            (Some("generator"), "馬賽克"),
        ] {
            let result = searched(&mut api, kind, query);
            desktop_fallback(&result, "user_disabled");
            if query == "馬賽克" {
                assert!(ids(&result).is_empty());
            }
        }
        assert!(matches!(
            api.dispatch(Request::CatalogueList {
                kind: Some("sticker".into()),
                query: Some("x".into())
            }),
            Response::Error(_)
        ));
        assert!(matches!(
            api.dispatch(Request::CatalogueList {
                kind: None,
                query: None
            }),
            Response::Result(Reply::Packages(_))
        ));
        assert!(fake.requests.try_recv().is_err(), "off must not send HTTP");
    }

    #[test]
    fn desktop_cache_invalidation_pending_and_failure_latch_precede_held_rankings() {
        let fake = DesktopFake::new();
        let (mut api, _root, control) = desktop_fixture(&fake);
        desktop_prime(&mut api, &fake);
        let result = control.mutate_key(|| {
            desktop_fallback(
                &searched(&mut api, Some("effect"), "馬賽克"),
                "user_disabled",
            );
            Err(concat_host::jev::DesktopError::KeyWrite)
        });
        assert!(result.is_err());
        desktop_fallback(
            &searched(&mut api, Some("effect"), "馬賽克"),
            "user_disabled",
        );
        assert!(fake.requests.try_recv().is_err());
    }

    #[test]
    fn desktop_cache_invalidation_budget_and_clear_drop_held_rankings() {
        for clear in [false, true] {
            let fake = DesktopFake::new();
            let (mut api, _root, control) = desktop_fixture(&fake);
            desktop_prime(&mut api, &fake);
            if clear {
                control
                    .mutate_key(|| {
                        concat_host::secrets::forget_jev_key(api.dirs())
                            .map_err(|_| concat_host::jev::DesktopError::KeyWrite)
                    })
                    .unwrap();
            } else {
                control
                    .save_policy(concat_host::jev::DesktopPolicy {
                        enabled: true,
                        monthly_budget_usd: 0.0,
                    })
                    .unwrap();
            }
            let result = searched(&mut api, Some("effect"), "馬賽克");
            desktop_fallback(&result, if clear { "no_key" } else { "budget_exceeded" });
            assert!(ids(&result).is_empty());
            assert!(fake.requests.try_recv().is_err());
        }
    }

    #[test]
    fn desktop_cache_invalidation_replacement_rebuilds_client_for_same_query() {
        let fake = DesktopFake::new();
        let (mut api, _root, control) = desktop_fixture(&fake);
        desktop_prime(&mut api, &fake);
        control
            .mutate_key(|| {
                save_jev_key(api.dirs(), &Secret::new("ts_desktop_replacement").unwrap())
                    .map_err(|_| concat_host::jev::DesktopError::KeyWrite)
            })
            .unwrap();
        let received = desktop_query(&mut api, "馬賽克");
        let request = fake.next();
        assert_eq!(request.authorization, "Bearer ts_desktop_replacement");
        request.answer("zoom-blur");
        desktop_ranked(&desktop_result(&received), "zoom-blur");
    }

    #[test]
    fn desktop_cache_invalidation_obsolete_completion_without_another_query() {
        for enabled in [false, true] {
            let fake = DesktopFake::new();
            let (mut api, _root, control) = desktop_fixture(&fake);
            desktop_prime(&mut api, &fake);
            let received = desktop_query(&mut api, "舊世代");
            let pending = fake.next();
            let generation = control.snapshot().generation;
            control
                .save_policy(concat_host::jev::DesktopPolicy {
                    enabled,
                    monthly_budget_usd: 0.5,
                })
                .unwrap();
            assert!(control.snapshot().generation > generation);
            // No later API query performs invalidation on this path.
            pending.answer("pixelate");
            let result = desktop_result(&received);
            desktop_fallback(&result, if enabled { "busy" } else { "user_disabled" });
            assert!(ids(&result).is_empty());
            assert!(matches!(
                received.recv_timeout(Duration::from_secs(1)),
                Err(mpsc::RecvTimeoutError::Disconnected)
            ));
        }
    }

    #[test]
    // spectra-scenario: asset-search / Replacement with the same query in flight
    // spectra-scenario: jev-client / Admission wins the update race
    // Compose with host admission-winner billing and GUI stale-worker rejection.
    fn desktop_cache_invalidation_old_completion_cannot_remove_new_same_query_waiters() {
        let fake = DesktopFake::new();
        let (mut api, _root, control) = desktop_fixture(&fake);
        desktop_prime(&mut api, &fake);
        let old = desktop_query(&mut api, "同一查詢");
        let old_request = fake.next();
        control
            .mutate_key(|| {
                save_jev_key(api.dirs(), &Secret::new("ts_desktop_replacement").unwrap())
                    .map_err(|_| concat_host::jev::DesktopError::KeyWrite)
            })
            .unwrap();
        let new = desktop_query(&mut api, "同一查詢");
        let new_request = fake.next();
        assert_eq!(new_request.authorization, "Bearer ts_desktop_replacement");
        old_request.answer("pixelate");
        desktop_fallback(&desktop_result(&old), "busy");
        // A third waiter must join B, not consume A's obsolete cached answer.
        let joined = desktop_query(&mut api, "同一查詢");
        new_request.answer("zoom-blur");
        desktop_ranked(&desktop_result(&new), "zoom-blur");
        desktop_ranked(&desktop_result(&joined), "zoom-blur");
        for waiter in [&old, &new, &joined] {
            assert!(
                matches!(
                    waiter.recv_timeout(Duration::from_secs(1)),
                    Err(mpsc::RecvTimeoutError::Disconnected)
                ),
                "each old and new generation waiter must complete exactly once"
            );
        }
        desktop_ranked(&searched(&mut api, Some("effect"), "同一查詢"), "zoom-blur");
        assert!(fake.requests.try_recv().is_err());
    }

    #[test]
    fn desktop_cache_invalidation_binding_overrides_legacy_environment_source() {
        const CHILD: &str = "CONCAT_DESKTOP_SEARCH_BINDING_CHILD";
        if std::env::var_os(CHILD).is_none() {
            let home = tempfile::tempdir().unwrap();
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .env_clear().env("HOME", home.path()).env(CHILD, "1")
                .arg("--exact").arg("search::tests::desktop_cache_invalidation_binding_overrides_legacy_environment_source")
                .output().unwrap();
            assert!(
                output.status.success(),
                "{}\n{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed"));
            return;
        }
        let fake = DesktopFake::new();
        let (mut api, _root, _control) = desktop_fixture(&fake);
        // No environment lookup is needed or allowed for a bound desktop API.
        api.read_jev_key_from(KeySource::Environment);
        let received = desktop_query(&mut api, "馬賽克");
        let request = fake.next();
        assert_eq!(request.authorization, "Bearer ts_search_secret");
        request.answer("pixelate");
        desktop_ranked(&desktop_result(&received), "pixelate");
    }

    #[test]
    fn desktop_cache_invalidation_no_query_and_invalid_kind_keep_original_shape() {
        let fake = DesktopFake::new();
        let (mut api, _root, control) = desktop_fixture(&fake);
        control
            .save_policy(concat_host::jev::DesktopPolicy::default())
            .unwrap();
        let expected = serde_json::to_value(crate::catalogue(None).unwrap()).unwrap();
        match api.dispatch(Request::CatalogueList {
            kind: None,
            query: None,
        }) {
            Response::Result(Reply::Packages(list)) => {
                assert_eq!(serde_json::to_value(list).unwrap(), expected)
            }
            _ => panic!("no-query must retain the plain list"),
        }
        assert!(matches!(
            api.dispatch(Request::CatalogueList {
                kind: Some("sticker".into()),
                query: Some("x".into())
            }),
            Response::Error(_)
        ));
        assert!(fake.requests.try_recv().is_err());
    }

    #[test]
    fn desktop_cache_invalidation_old_workers_keep_all_four_places_across_mutations() {
        let fake = DesktopFake::new();
        let (mut api, _root, control) = desktop_fixture(&fake);
        desktop_prime(&mut api, &fake);
        let mut held = Vec::new();
        for n in 0..search::MOST_ASKING {
            let received = desktop_query(&mut api, &format!("舊工作 {n}"));
            held.push((received, fake.next()));
        }
        for n in 0..3 {
            let generation = control.snapshot().generation;
            control
                .save_policy(concat_host::jev::DesktopPolicy {
                    enabled: true,
                    monthly_budget_usd: 0.5 + n as f64 * 0.1,
                })
                .unwrap();
            assert!(control.snapshot().generation > generation);
            let received = desktop_query(&mut api, &format!("新工作 {n}"));
            desktop_fallback(&desktop_result(&received), "busy");
        }
        assert!(
            fake.requests.try_recv().is_err(),
            "generation changes must not reset capacity"
        );
        for (received, request) in held {
            request.answer("pixelate");
            desktop_fallback(&desktop_result(&received), "busy");
        }
        // Draining an obsolete waiter need not mean its HTTP worker has
        // released its place yet; do not assert immediate slot reuse here.
    }

    #[test]
    fn desktop_cache_invalidation_hot_binding_compares_control_identity() {
        let fake = DesktopFake::new();
        let (mut api, _root, first) = desktop_fixture(&fake);
        desktop_prime(&mut api, &fake);
        let other_root = tempfile::tempdir().unwrap();
        let other = Arc::new(concat_host::jev::DesktopControl::load(&AppDirs::under(
            other_root.path(),
        )));
        other
            .save_policy(concat_host::jev::DesktopPolicy {
                enabled: true,
                monthly_budget_usd: 0.0,
            })
            .unwrap();
        assert_eq!(first.snapshot().generation, other.snapshot().generation);
        api.use_jev_desktop(other);
        desktop_fallback(
            &searched(&mut api, Some("effect"), "馬賽克"),
            "budget_exceeded",
        );
    }

    #[test]
    fn without_a_key_a_search_is_the_substring_search() {
        const CHILD: &str = "CONCAT_NO_KEY_SEARCH_TEST_CHILD";
        if std::env::var_os(CHILD).is_none() {
            let home = tempfile::tempdir().unwrap();
            let mut child = std::process::Command::new(std::env::current_exe().unwrap())
                .env_clear()
                .env("HOME", home.path())
                .env(CHILD, "1")
                .arg("--exact")
                .arg("search::tests::without_a_key_a_search_is_the_substring_search")
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn()
                .unwrap();
            let deadline = std::time::Instant::now() + Duration::from_secs(30);
            while child.try_wait().unwrap().is_none() {
                if std::time::Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    panic!("hermetic no-key search child timed out");
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            let output = child.wait_with_output().unwrap();
            assert!(
                output.status.success(),
                "{}\n{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed"));
            return;
        }
        assert!(std::env::var_os("CONCAT_JEV_API_KEY").is_none());
        let (mut api, _scratch) = api_asking(None);
        let chinese = searched(&mut api, Some("effect"), "馬賽克");
        assert_eq!(
            chinese,
            json!({"packages": [], "jev": {"state": "fallback", "reason": "no_key"}})
        );
        let blur = searched(&mut api, None, "blur");
        assert_eq!(
            blur["jev"],
            json!({"state": "fallback", "reason": "enough_matches"})
        );
        assert_eq!(ids(&blur).len(), 7);
        assert!(ids(&blur).contains(&"concat.gaussian-blur"));
        assert!(matches!(
            api.dispatch(Request::CatalogueList {
                kind: Some("sticker".into()),
                query: Some("x".into())
            }),
            Response::Error(_)
        ));
        match api.dispatch(Request::CatalogueList {
            kind: None,
            query: None,
        }) {
            Response::Result(Reply::Packages(list)) => assert!(list.len() >= 127),
            _ => panic!("the plain list"),
        }
    }

    /// A package named for the query comes before one that only mentions
    /// it (asset-search, "Name matches come first"): Corona says "blur" in
    /// its description and was listed before Gaussian Blur.
    #[test]
    fn name_matches_come_before_description_matches() {
        let (mut api, _scratch) = api_asking(None);
        let blur = searched(&mut api, None, "blur");
        let named: Vec<bool> = blur["packages"]
            .as_array()
            .expect("packages")
            .iter()
            .map(|p| {
                p["name"]
                    .as_str()
                    .expect("a name")
                    .to_lowercase()
                    .contains("blur")
            })
            .collect();
        assert!(named.contains(&false), "{blur}");
        assert!(named.windows(2).all(|pair| pair[0] || !pair[1]), "{blur}");
        let list = ids(&blur);
        let at = |id: &str| list.iter().position(|found| *found == id);
        assert!(at("concat.gaussian-blur") < at("concat.corona"), "{list:?}");
    }

    #[test]
    // spectra-scenario: asset-search / A Chinese query with Jev
    fn a_chinese_search_finds_pixelate_through_jev() {
        let url = stand_in(Some(&[
            ("pixelate", 0.99),
            ("zoom-blur", 0.004),
            ("no_match", 0.006),
        ]));
        let (mut api, _scratch) = api_asking(Some(&url));
        let found = searched(&mut api, Some("effect"), "馬賽克");
        assert_eq!(ids(&found), ["concat.pixelate"]);
        assert_eq!(
            found["jev"],
            json!({"state": "ranked", "model": "jev-1.14.0",
                   "judgement": {"decision": "concat.pixelate", "jevConfidence": 0.99, "jevBand": "review"}})
        );
        assert!(!found.to_string().contains("ts_search_secret"));
    }

    #[test]
    fn no_match_adds_nothing() {
        let url = stand_in(Some(&[("no_match", 0.54), ("motion-blur", 0.42)]));
        let (mut api, _scratch) = api_asking(Some(&url));
        let found = searched(&mut api, Some("effect"), "畫面晃動");
        assert_eq!(ids(&found), Vec::<&str>::new());
        assert_eq!(found["jev"]["judgement"]["decision"], "no_match");
    }

    #[test]
    fn past_four_searches_asking_at_once_the_rest_fall_back_as_busy() {
        let url = stand_in(None);
        let (api, _scratch) = api_asking(Some(&url));
        let api = Arc::new(Mutex::new(api));
        let (sent, answers) = mpsc::channel();
        for n in 0..search::MOST_ASKING + 2 {
            let sent = sent.clone();
            // Timed from its own request: the first loads the catalogue.
            let began = Instant::now();
            api.lock().expect("the api").search_later(
                Request::CatalogueList {
                    kind: Some("effect".to_owned()),
                    query: Some(format!("馬賽克 {n}")),
                },
                Box::new(move |response| {
                    let _ = sent.send((response, began.elapsed()));
                }),
            );
        }
        let reason = |response: Response| match response {
            Response::Result(reply) => serde_json::to_value(reply).expect("JSON")["jev"]["reason"]
                .as_str()
                .expect("a fallback")
                .to_owned(),
            Response::Error(error) => panic!("refused: {error}"),
        };
        let mut busy = 0;
        let mut timeout = 0;
        for _ in 0..search::MOST_ASKING + 2 {
            let (response, took) = answers
                .recv_timeout(Duration::from_secs(5))
                .expect("an answer");
            match reason(response).as_str() {
                "busy" => {
                    busy += 1;
                    assert!(took < Duration::from_millis(200), "busy took {took:?}");
                }
                "timeout" => timeout += 1,
                other => panic!("{other}"),
            }
        }
        assert_eq!((busy, timeout), (2, search::MOST_ASKING));

        // Their threads have ended: a new search asks Jev again.
        let again = searched(
            &mut api.lock().expect("the api"),
            Some("effect"),
            "馬賽克 again",
        );
        assert_eq!(again["jev"]["reason"], "timeout");
    }

    #[test]
    fn a_search_whose_ask_panics_falls_back_and_is_asked_again() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static ASKED: AtomicUsize = AtomicUsize::new(0);
        let url = stand_in(None);
        let (mut api, _scratch) = api_asking(Some(&url));
        api.searches.ask = |_, _, _| {
            ASKED.fetch_add(1, Ordering::SeqCst);
            panic!("a search's ask that panics");
        };
        let (sent, answers) = mpsc::channel();
        for _ in 0..2 {
            let sent = sent.clone();
            api.search_later(
                Request::CatalogueList {
                    kind: Some("effect".to_owned()),
                    query: Some("馬賽克".to_owned()),
                },
                Box::new(move |response| {
                    let _ = sent.send(response);
                }),
            );
            let response = answers
                .recv_timeout(Duration::from_secs(5))
                .expect("an answer, not a hang");
            let Response::Result(reply) = response else {
                panic!("refused")
            };
            assert_eq!(
                serde_json::to_value(reply).expect("JSON"),
                json!({"packages": [], "jev": {"state": "fallback", "reason": "busy"}})
            );
        }
        assert_eq!(
            ASKED.load(Ordering::SeqCst),
            2,
            "asked again after the panic"
        );
    }

    #[test]
    fn past_the_budget_a_chinese_search_falls_back_and_sends_nothing() {
        // Thirty million tokens, US$1.26: past the search's dollar a month.
        let (url, connections) =
            stand_in_spending(Some(&[("pixelate", 0.99), ("no_match", 0.01)]), 30_000_000);
        let (mut api, _scratch) = api_asking(Some(&url));
        assert_eq!(
            searched(&mut api, Some("effect"), "馬賽克")["jev"]["state"],
            "ranked"
        );
        let found = searched(&mut api, Some("effect"), "畫面晃動");
        assert_eq!(
            found,
            json!({"packages": [], "jev": {"state": "fallback", "reason": "budget_exceeded"}})
        );
        assert_eq!(
            connections.load(std::sync::atomic::Ordering::SeqCst),
            1,
            "nothing sent past the budget"
        );
    }

    #[test]
    fn jev_that_never_answers_falls_back_in_seconds() {
        let url = stand_in(None);
        let (mut api, _scratch) = api_asking(Some(&url));
        let began = Instant::now();
        let found = searched(&mut api, Some("effect"), "馬賽克");
        assert_eq!(
            found["jev"],
            json!({"state": "fallback", "reason": "timeout"})
        );
        assert!(
            began.elapsed() < Duration::from_secs(4),
            "{:?}",
            began.elapsed()
        );
    }

    #[test]
    // spectra-scenario: asset-search / Zero substring hits yield unsure rather than rejecting low-confidence candidates
    // spectra-scenario: asset-search / Another candidate matching substring counter-evidences a different winner
    // spectra-scenario: asset-search / Separated candidate and no_match rules match the decision matrix
    // spectra-scenario: asset-search / Noul exists does not alter candidate or no_match bands
    fn catalogue_list_applies_separated_band_rules_without_using_exists() {
        // ASCII 0-hit low-confidence typo stays review rather than reject.
        let url = stand_in(Some(&[("dissolve", 0.15), ("no_match", 0.05)]));
        let (mut api, _scratch) = api_asking(Some(&url));
        let found = searched(&mut api, Some("transition"), "crossfaid");
        assert_eq!(ids(&found), ["concat.dissolve"]);
        assert_eq!(
            found["jev"],
            json!({
                "state": "ranked",
                "model": "jev-1.14.0",
                "judgement": {"decision": "concat.dissolve", "jevConfidence": 0.15, "jevBand": "review"}
            })
        );

        // ASCII other-candidate match (reverb -> concat.stadium) rejects low-confidence hall and reviews above 0.2.
        for (p, expected_band) in [(0.15, "reject"), (0.52, "review")] {
            let answer: &'static [(&'static str, f64)] = if p < 0.2 {
                &[("hall", 0.15), ("no_match", 0.05)]
            } else {
                &[("hall", 0.52), ("no_match", 0.05)]
            };
            let url = stand_in(Some(answer));
            let (mut api, _scratch) = api_asking(Some(&url));
            let found = searched(&mut api, Some("audio"), "reverb");
            assert_eq!(
                found["jev"]["judgement"],
                json!({"decision": "concat.hall", "jevConfidence": p, "jevBand": expected_band})
            );
        }

        // Non-ASCII candidate and no_match keep jevBand == "review" regardless of Noul exists.
        for exists in [0.99, 0.01] {
            let (url, _) = stand_in_with(
                Some(&[("pixelate", 0.99), ("no_match", 0.01)]),
                2563,
                exists,
            );
            let (mut api, _scratch) = api_asking(Some(&url));
            let cand = searched(&mut api, Some("effect"), "馬賽克");
            assert_eq!(cand["jev"]["judgement"]["decision"], "concat.pixelate");
            assert_eq!(cand["jev"]["judgement"]["jevBand"], "review");

            let (url, _) = stand_in_with(
                Some(&[("no_match", 0.90), ("motion-blur", 0.05)]),
                2563,
                exists,
            );
            let (mut api, _scratch) = api_asking(Some(&url));
            let none = searched(&mut api, Some("effect"), "畫面晃動");
            assert_eq!(none["jev"]["judgement"]["decision"], "no_match");
            assert_eq!(none["jev"]["judgement"]["jevBand"], "review");
        }
    }
}
