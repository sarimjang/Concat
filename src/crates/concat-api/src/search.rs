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
}

impl Default for Searches {
    fn default() -> Searches {
        Searches {
            cache: Arc::default(),
            client: None,
            endpoint: None,
            asking: search::Asking::default(),
            ask: search::ask,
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
                            "exists": {"type": "noul", "noul": 0.5}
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

    #[test]
    fn without_a_key_a_search_is_the_substring_search() {
        if std::env::var_os("CONCAT_JEV_API_KEY").is_some() {
            return;
        }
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
}
