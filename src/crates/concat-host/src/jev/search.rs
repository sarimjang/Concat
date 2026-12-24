// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The effects library's search with Jev on top of it, shared by the
//! library tabs and `catalogue.list`.
//!
//! The library is written in English and searched by substring, so a
//! search in another language finds nothing. Where that search cannot
//! answer, Jev is asked one Choice over the tab's packages, in the shape
//! the 9.5.1 spike measured (`docs/research/2026-10-24-ai-ops/spike-9.5`),
//! and its picks go first. Asking blocks, so the callers ask on a thread
//! of their own and keep the answers in a [`SearchCache`] they read from
//! wherever they must not wait.

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use concat_effects::Catalogue;
use concat_effects::catalogue::Package;
use concat_effects::manifest::Kind;
use serde_json::Value;

use super::{
    Answer, BandThresholds, JevClient, JevConfig, JevJudgement, JevReply, JevRequest, NoulCriteria,
    Question, RuleVerdict, Unavailable,
};

/// The Choice's option for "none of these".
pub const NO_MATCH: &str = "no_match";

/// Fewer substring matches than this and Jev is asked, whatever the query.
const FEW_MATCHES: usize = 3;

/// The most of Jev's picks shown: the spike measured the top five.
const MOST_PICKS: usize = 5;

/// How many rankings a cache keeps before it drops the oldest.
const KEPT: usize = 64;

/// The most searches that may be asking Jev at once, each on its own
/// thread: as many calls as the client lets be in flight
/// (`JevConfig::max_in_flight`), so a burst of different queries neither
/// piles up threads nor spends past what could be sent anyway.
pub const MOST_ASKING: usize = 4;

/// How many searches are asking Jev, shared by whoever starts them.
#[derive(Clone, Default)]
pub struct Asking(Arc<AtomicUsize>);

impl Asking {
    /// A place for one more search to ask, while fewer than
    /// [`MOST_ASKING`] are; `None` when they all are taken, and the search
    /// falls back as `busy`. The place is given back when it is dropped,
    /// on a panic too.
    pub fn take(&self) -> Option<Place> {
        let mut taken = self.0.load(Ordering::Acquire);
        while taken < MOST_ASKING {
            match self.0.compare_exchange_weak(
                taken,
                taken + 1,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => return Some(Place(Arc::clone(&self.0))),
                Err(now) => taken = now,
            }
        }
        None
    }
}

/// One search's place among those asking Jev; see [`Asking::take`].
pub struct Place(Arc<AtomicUsize>);

impl Drop for Place {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

/// The kinds the library has a tab for, in the order the tabs sit.
const TAB_KINDS: [Kind; 4] = [Kind::Filter, Kind::Effect, Kind::Audio, Kind::Transition];

/// The colour panel's own package, which has a tab and no shelf.
const ADJUST_ID: &str = "concat.adjust";

const CONTEXT: &str = "Concat is a video editor. Its effects library is written in English. \
    People search it in their own words, here Traditional Chinese as written in Taiwan. A \
    search describes the result the person wants, which is often not the effect's name.";

/// One search: the tab it is typed in, or none for every tab, and the
/// query as typed, trimmed.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SearchKey {
    /// The tab's kind; `None` searches every tab.
    pub kind: Option<Kind>,
    /// The query, trimmed and otherwise as typed.
    pub query: String,
}

impl SearchKey {
    /// The search for `query` in `kind`'s tab.
    pub fn new(kind: Option<Kind>, query: &str) -> SearchKey {
        SearchKey {
            kind,
            query: query.trim().to_owned(),
        }
    }
}

/// A package as Jev reads it: one option of the Choice.
#[derive(Clone, Debug, PartialEq)]
pub struct Candidate {
    /// The package id, `author.name`.
    pub id: String,
    /// What the card says.
    pub name: String,
    /// Its tab.
    pub kind: Kind,
    /// Its shelf.
    pub category: String,
    /// A sentence about it.
    pub description: String,
}

impl Candidate {
    fn of(package: &Package) -> Candidate {
        let meta = &package.manifest.effect;
        Candidate {
            id: meta.id.clone(),
            name: meta.name.clone(),
            kind: package.kind(),
            category: meta.category.clone(),
            description: meta.description.clone(),
        }
    }

    /// The option's id: the package id without `concat.`, as the spike
    /// asked.
    fn option(&self) -> &str {
        self.id.strip_prefix("concat.").unwrap_or(&self.id)
    }

    fn described(&self, every_tab: bool) -> String {
        if every_tab {
            format!(
                "{} ({}, {}): {}",
                self.name,
                kind_name(self.kind),
                self.category,
                self.description
            )
        } else {
            format!("{} ({}): {}", self.name, self.category, self.description)
        }
    }
}

/// A kind as the API spells it: `filter`, `effect`, ...
pub fn kind_name(kind: Kind) -> String {
    format!("{kind:?}").to_ascii_lowercase()
}

/// The kind the API spells `name`, if any.
pub fn kind_named(name: &str) -> Option<Kind> {
    [
        Kind::Effect,
        Kind::Filter,
        Kind::Audio,
        Kind::Transition,
        Kind::Generator,
    ]
    .into_iter()
    .find(|kind| kind_name(*kind) == name)
}

/// Whether the library tab of the package's kind shows it: not the colour
/// panel's package, nor a look made from a table, which the Adjustments
/// page lists instead.
pub fn on_tab(package: &Package) -> bool {
    TAB_KINDS.contains(&package.kind())
        && package.id() != ADJUST_ID
        && !(package.kind() == Kind::Filter && package.lut().is_some())
}

/// What Jev chooses among for a search in `kind`'s tab, or in every tab:
/// the packages those tabs show, in catalogue order.
pub fn candidates(catalogue: &Catalogue, kind: Option<Kind>) -> Vec<Candidate> {
    catalogue
        .packages()
        .filter(|package| on_tab(package) && kind.is_none_or(|kind| package.kind() == kind))
        .map(Candidate::of)
        .collect()
}

/// The search as it was before Jev: `query`, trimmed, lower-cased, in the
/// name or the description, lower-cased.
pub fn substring(query: &str, name: &str, description: &str) -> bool {
    let query = query.trim().to_lowercase();
    name.to_lowercase().contains(&query) || description.to_lowercase().contains(&query)
}

/// Where the substring search found `query` in a package it matched:
/// `0` in the name, `1` in the description alone. The substring search
/// lists the name matches first, each run in catalogue order, so a search
/// for "blur" gives Gaussian Blur before Corona, which only mentions blur.
pub fn substring_rank(query: &str, name: &str) -> u8 {
    u8::from(!name.to_lowercase().contains(&query.trim().to_lowercase()))
}

/// Whether Jev is asked about `query` when the substring search found
/// `matches`: when the query is not all ASCII, which the substring search
/// cannot read, or when it found too little.
pub fn wants_jev(query: &str, matches: usize) -> bool {
    !query.trim().is_ascii() || matches < FEW_MATCHES
}

/// The question for `key` over `candidates`, as the spike asked it: the
/// state's fields in its order, one Choice over the candidates in theirs
/// with `no_match` last, and the Noul it asked beside, which decides
/// nothing here but keeps the request the shape that was measured.
pub fn request(key: &SearchKey, candidates: &[Candidate]) -> JevRequest {
    let every_tab = key.kind.is_none();
    let tab = match key.kind {
        None => "Every tab: filters, effects, audio and transitions",
        Some(Kind::Filter) => "Filters: colour looks for a whole clip",
        Some(Kind::Effect) => "Effects: picture effects such as blur, keying and distortion",
        Some(Kind::Audio) => "Audio: effects for a clip's sound",
        Some(Kind::Transition) => "Transitions: how one shot changes into the next",
        Some(Kind::Generator) => "Generators: pictures made from nothing",
    };
    let catalogue: Vec<Value> = candidates
        .iter()
        .map(|candidate| Value::String(candidate.described(every_tab)))
        .collect();
    let mut options: Vec<(String, Option<String>)> = candidates
        .iter()
        .map(|candidate| {
            (
                candidate.option().to_owned(),
                Some(candidate.described(every_tab)),
            )
        })
        .collect();
    options.push((
        NO_MATCH.to_owned(),
        Some("None of these effects gives the result the search asks for.".to_owned()),
    ));
    JevRequest {
        state: vec![
            ("context".to_owned(), Value::from(CONTEXT)),
            ("library_tab".to_owned(), Value::from(tab)),
            ("search".to_owned(), Value::from(key.query.as_str())),
            ("catalogue".to_owned(), Value::Array(catalogue)),
        ],
        questions: vec![
            (
                "best".to_owned(),
                Question::Choice {
                    instructions: "Which effect gives the result that `search` asks for?"
                        .to_owned(),
                    options,
                },
            ),
            (
                "exists".to_owned(),
                Question::Noul {
                    instructions:
                        "Does any effect in `catalogue` give the result that `search` asks for?"
                            .to_owned(),
                    criteria: Some(NoulCriteria {
                        yes:
                            "At least one effect in `catalogue` gives the result `search` asks for."
                                .to_owned(),
                        no: "No effect in `catalogue` gives the result `search` asks for."
                            .to_owned(),
                    }),
                },
            ),
        ],
    }
}

/// How a search calls Jev: as the client's defaults, but giving up within
/// about three seconds (the deadline plus one read), where the spike's
/// slowest answer took 0.35. A search is typed and waited on; past that,
/// the substring results are the better answer.
pub fn config() -> JevConfig {
    JevConfig {
        connect_timeout: Duration::from_secs(1),
        read_timeout: Duration::from_secs(2),
        deadline: Duration::from_secs(1),
        queue_wait: Duration::from_millis(500),
        ..JevConfig::default()
    }
}

/// The bands a search's judgement falls in. Every winner the spike saw at
/// 0.5 or above in a tab was right (34 of 34), so that is `auto`; no wrong
/// winner was seen to tune `reject` on, so it is where most of the
/// probability lies elsewhere.
pub fn thresholds() -> BandThresholds {
    BandThresholds::new(0.2, 0.5).expect("0.2 is below 0.5, both within 0..1")
}

/// Asks Jev about `key` over `candidates`. Blocks, for up to what
/// [`config`] allows: never on the UI's sync path or the Api's hub thread.
pub fn ask(
    client: &JevClient,
    key: &SearchKey,
    candidates: &[Candidate],
) -> Result<Ranking, Unavailable> {
    let reply = client.ask(&request(key, candidates))?;
    Ranking::read(&reply, candidates).ok_or(Unavailable::Malformed)
}

/// Desktop search using the reservation owned by its worker through publication.
/// Uses exactly the same question and ranking reader as the headless path.
pub fn ask_with_work(
    client: &JevClient,
    key: &SearchKey,
    candidates: &[Candidate],
    work: &super::desktop::DesktopWork,
) -> Result<Ranking, Unavailable> {
    let reply = client.ask_with_work(&request(key, candidates), work)?;
    Ranking::read(&reply, candidates).ok_or(Unavailable::Malformed)
}

/// What `ask` returns, and `busy` when it panics instead: a search
/// thread runs its ask through this, so that whoever waits on the search
/// hears either way and a later search asks again.
pub fn caught(ask: impl FnOnce() -> Result<Ranking, Unavailable>) -> Result<Ranking, Unavailable> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(ask)).unwrap_or_else(|_| {
        log::warn!("search: asking Jev panicked; answered as busy");
        Err(Unavailable::Busy)
    })
}

/// What Jev answered for one search.
#[derive(Clone, Debug, PartialEq)]
pub struct Ranking {
    /// The model that answered.
    pub model: String,
    /// Every candidate's package id and probability, highest first, ties
    /// in catalogue order.
    pub ranked: Vec<(String, f64)>,
    /// The probability of `no_match`.
    pub no_match: f64,
}

impl Ranking {
    /// The ranking in `reply` to the question [`request`] asked about
    /// `candidates`; `None` without a Choice answer.
    pub fn read(reply: &JevReply, candidates: &[Candidate]) -> Option<Ranking> {
        let (_, Answer::Choice { probabilities, .. }) =
            reply.answers.iter().find(|(id, _)| id == "best")?
        else {
            return None;
        };
        let of = |option: &str| probabilities.iter().find(|(given, _)| given == option);
        let mut ranked: Vec<(String, f64)> = candidates
            .iter()
            .map(|candidate| {
                let p = of(candidate.option()).map_or(0.0, |(_, p)| *p);
                (candidate.id.clone(), p)
            })
            .collect();
        ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
        Some(Ranking {
            model: reply.model.clone(),
            ranked,
            no_match: of(NO_MATCH).map_or(0.0, |(_, p)| *p),
        })
    }

    /// Jev's picks: the packages it puts above `no_match`, highest first,
    /// at most five. None when `no_match` comes first.
    pub fn picks(&self) -> Vec<&str> {
        self.ranked
            .iter()
            .take_while(|(_, p)| *p > self.no_match)
            .take(MOST_PICKS)
            .map(|(id, _)| id.as_str())
            .collect()
    }

    /// The Choice's winner as a judgement: the package id or `no_match`,
    /// its probability, and the band [`thresholds`] put it in against
    /// [`candidate_rule`] or [`no_match_rule`]. Noul `exists` in the same reply
    /// never acts as an independent rule signal.
    pub fn judgement(&self, key: &SearchKey, candidates: &[Candidate]) -> JevJudgement<String> {
        let query = key.query.trim();
        let ascii = query.is_ascii();
        let (decision, p, verdict) = match self.ranked.first() {
            Some((id, p)) if *p > self.no_match => {
                let verdict = if query.is_empty() {
                    RuleVerdict::Unsure
                } else {
                    let mut winner_matches = false;
                    let mut other_matches = false;
                    for candidate in candidates {
                        if substring(query, &candidate.name, &candidate.description) {
                            if candidate.id == *id {
                                winner_matches = true;
                            } else {
                                other_matches = true;
                            }
                        }
                    }
                    candidate_rule(winner_matches, other_matches)
                };
                (id.clone(), *p, verdict)
            }
            _ => {
                let verdict = if query.is_empty() {
                    RuleVerdict::Unsure
                } else {
                    let any_matches = candidates
                        .iter()
                        .any(|c| substring(query, &c.name, &c.description));
                    no_match_rule(any_matches, ascii)
                };
                (NO_MATCH.to_owned(), self.no_match, verdict)
            }
        };
        thresholds().judge(decision, p, verdict)
    }
}

/// What the lexical rule says when Jev picks a candidate over `no_match`:
/// [`RuleVerdict::Yes`] when `winner_matches`, [`RuleVerdict::No`] when only
/// `other_matches` found a literal match among candidates in the same search,
/// and [`RuleVerdict::Unsure`] when zero candidates matched the query.
pub fn candidate_rule(winner_matches: bool, other_matches: bool) -> RuleVerdict {
    match (winner_matches, other_matches) {
        (true, _) => RuleVerdict::Yes,
        (false, true) => RuleVerdict::No,
        (false, false) => RuleVerdict::Unsure,
    }
}

/// What the lexical rule says when Jev picks `no_match`: [`RuleVerdict::No`]
/// if `any_matches` found a literal match among candidates, [`RuleVerdict::Yes`]
/// if zero candidates matched an `ascii` query, and [`RuleVerdict::Unsure`]
/// when zero candidates matched a non-ASCII query.
pub fn no_match_rule(any_matches: bool, ascii: bool) -> RuleVerdict {
    match (any_matches, ascii) {
        (true, _) => RuleVerdict::No,
        (false, true) => RuleVerdict::Yes,
        (false, false) => RuleVerdict::Unsure,
    }
}

/// Rankings by search, and the searches being asked with who waits on
/// each. `W` is a waiter: nothing for the library tabs, a reply to send
/// for the Api.
pub struct SearchCache<W> {
    entries: HashMap<SearchKey, Entry<W>>,
    kept: VecDeque<SearchKey>,
    version: u64,
}

enum Entry<W> {
    Asking(Vec<W>),
    Ranked(Ranking),
}

impl<W> Default for SearchCache<W> {
    fn default() -> SearchCache<W> {
        SearchCache {
            entries: HashMap::new(),
            kept: VecDeque::new(),
            version: 0,
        }
    }
}

impl<W> SearchCache<W> {
    /// The ranking kept for `key`, if one is.
    pub fn ranking(&self, key: &SearchKey) -> Option<&Ranking> {
        match self.entries.get(key)? {
            Entry::Ranked(ranking) => Some(ranking),
            Entry::Asking(_) => None,
        }
    }

    /// Adds `waiter` to those waiting on `key`; true when nobody was yet,
    /// and the caller is the one to ask. A ranking kept for `key` is asked
    /// again: callers look at [`ranking`](Self::ranking) first.
    pub fn wait(&mut self, key: SearchKey, waiter: W) -> bool {
        match self.entries.get_mut(&key) {
            Some(Entry::Asking(waiting)) => {
                waiting.push(waiter);
                false
            }
            _ => {
                self.entries.insert(key, Entry::Asking(vec![waiter]));
                true
            }
        }
    }

    /// Jev's answer for `key` has come: a ranking is kept, and the version
    /// moves on; a failure is not kept, so a later search asks again.
    /// Returns who was waiting.
    pub fn arrived(&mut self, key: &SearchKey, answer: &Result<Ranking, Unavailable>) -> Vec<W> {
        let waiting = match self.entries.remove(key) {
            Some(Entry::Asking(waiting)) => waiting,
            Some(ranked @ Entry::Ranked(_)) => {
                self.entries.insert(key.clone(), ranked);
                Vec::new()
            }
            None => Vec::new(),
        };
        if let Ok(ranking) = answer {
            self.entries
                .insert(key.clone(), Entry::Ranked(ranking.clone()));
            self.kept.retain(|kept| kept != key);
            self.kept.push_back(key.clone());
            while self.kept.len() > KEPT {
                if let Some(oldest) = self.kept.pop_front() {
                    self.entries.remove(&oldest);
                }
            }
            self.version += 1;
        }
        waiting
    }

    /// Moves on every time a ranking is kept: what a view of the results
    /// compares to know it is out of date.
    pub fn version(&self) -> u64 {
        self.version
    }
}

#[cfg(test)]
mod tests {
    use super::super::fake::{Fake, Reply};
    use super::*;
    use crate::dirs::AppDirs;
    use crate::secrets::Secret;

    fn effects() -> Vec<Candidate> {
        candidates(Catalogue::builtin(), Some(Kind::Effect))
    }

    /// A reply to the `best` Choice with `probabilities` by option id.
    fn reply(probabilities: &[(&str, f64)]) -> JevReply {
        let best = probabilities
            .iter()
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .expect("an option");
        JevReply {
            model: "jev-1.14.0".to_owned(),
            answers: vec![(
                "best".to_owned(),
                Answer::Choice {
                    choice: best.0.to_owned(),
                    confidence: 0.9,
                    probabilities: probabilities
                        .iter()
                        .map(|(id, p)| ((*id).to_owned(), *p))
                        .collect(),
                },
            )],
            input_tokens: 2563,
            seconds: 0.2,
        }
    }

    #[test]
    fn the_candidates_are_what_each_tab_shows() {
        let filters = candidates(Catalogue::builtin(), Some(Kind::Filter));
        assert!(!filters.is_empty());
        assert!(filters.iter().all(|c| c.kind == Kind::Filter));
        assert!(!filters.iter().any(|c| c.id == ADJUST_ID));
        let every = candidates(Catalogue::builtin(), None);
        let per_tab: usize = TAB_KINDS
            .iter()
            .map(|kind| candidates(Catalogue::builtin(), Some(*kind)).len())
            .sum();
        assert_eq!(every.len(), per_tab);
        assert!(!every.iter().any(|c| c.kind == Kind::Generator));
    }

    #[test]
    fn jev_is_asked_where_the_substring_search_cannot_answer() {
        let every: Vec<_> = Catalogue::builtin().packages().collect();
        let matches = |query: &str| {
            every
                .iter()
                .filter(|p| {
                    let meta = &p.manifest.effect;
                    substring(query, &meta.name, &meta.description)
                })
                .count()
        };
        for (query, found, asked) in [("馬賽克", 0, true), ("blur", 7, false), ("echo", 2, true)]
        {
            assert_eq!(matches(query), found, "{query}");
            assert_eq!(wants_jev(query, matches(query)), asked, "{query}");
        }
        assert!(substring("  BLUR ", "Gaussian Blur", ""));
    }

    #[test]
    fn a_search_asks_one_tab_with_the_fixed_model() {
        let folder = tempfile::tempdir().expect("scratch");
        let dirs = AppDirs::under(folder.path());
        let filters = candidates(Catalogue::builtin(), Some(Kind::Filter));
        // Jev answers every option it is offered.
        let mut probabilities: serde_json::Map<String, Value> = filters
            .iter()
            .map(|c| (c.option().to_owned(), Value::from(0.0)))
            .collect();
        probabilities.insert("warm".to_owned(), Value::from(0.97));
        probabilities.insert(NO_MATCH.to_owned(), Value::from(0.03));
        let answer = serde_json::json!({
            "model": "jev-1.14.0",
            "answers": {
                "best": {"type": "choice", "choice": "warm", "confidence": 0.9,
                         "probabilities": probabilities},
                "exists": {"type": "noul", "noul": 0.9}
            },
            "usage": {"input_tokens": 2000}
        });
        let fake = Fake::answering(vec![Reply::ok(answer.to_string())]);
        let client = JevClient::new(
            Some(Secret::new("ts_search").expect("key")),
            config(),
            &dirs,
        )
        .with_endpoint(&fake.url)
        .expect("loopback");
        let key = SearchKey::new(Some(Kind::Filter), " 暖色 ");
        let ranking = ask(&client, &key, &filters).expect("answered");
        assert_eq!(ranking.picks(), vec!["concat.warm"]);

        // Read as text: a parsed object would sort its keys.
        let body = String::from_utf8(fake.received()[0].body.clone()).expect("UTF-8");
        let sent: Value = serde_json::from_str(&body).expect("JSON");
        assert_eq!(sent["model"], "jev-1.14.0");
        assert_eq!(sent["state"]["search"], "暖色");
        let at = |text: &str, from: usize| {
            from + body[from..]
                .find(text)
                .unwrap_or_else(|| panic!("{text} after {from}"))
        };
        let mut last = 0;
        for field in ["context", "library_tab", "search", "catalogue"] {
            last = at(&format!("\"{field}\":"), last);
        }
        let expected: Vec<&str> = filters
            .iter()
            .map(Candidate::option)
            .chain([NO_MATCH])
            .collect();
        let offered = sent["questions"]["best"]["criteria"]
            .as_object()
            .expect("options");
        assert_eq!(offered.len(), expected.len());
        let mut last = at("\"best\":", 0);
        for option in &expected {
            last = at(&format!("\"{option}\":"), last);
        }
        assert!(!offered.contains_key("adjust"));
        assert!(
            sent["questions"]["best"]["criteria"]["warm"]
                .as_str()
                .is_some_and(|text| text.starts_with("Warm ("))
        );
    }

    #[test]
    fn jevs_picks_are_those_above_no_match() {
        let key = SearchKey::new(Some(Kind::Effect), "馬賽克");
        let found = Ranking::read(
            &reply(&[("pixelate", 0.99), ("zoom-blur", 0.004), (NO_MATCH, 0.006)]),
            &effects(),
        )
        .expect("a ranking");
        assert_eq!(found.picks(), vec!["concat.pixelate"]);
        let judgement = found.judgement(&key, &effects());
        assert_eq!(
            serde_json::to_value(&judgement).expect("JSON"),
            serde_json::json!({"decision": "concat.pixelate", "jevConfidence": 0.99, "jevBand": "review"})
        );

        let shaky = SearchKey::new(Some(Kind::Effect), "畫面晃動");
        let none = Ranking::read(
            &reply(&[("motion-blur", 0.42), (NO_MATCH, 0.54)]),
            &effects(),
        )
        .expect("a ranking");
        assert!(none.picks().is_empty());
        assert_eq!(none.judgement(&shaky, &effects()).decision, NO_MATCH);
    }

    #[test]
    // spectra-scenario: asset-search / Zero substring hits yield unsure rather than rejecting low-confidence candidates
    // spectra-scenario: asset-search / Another candidate matching substring counter-evidences a different winner
    // spectra-scenario: asset-search / Separated candidate and no_match rules match the decision matrix
    // spectra-scenario: asset-search / Separated candidate and no_match rules match the decision matrix / Separated lexical rule outcomes
    fn the_judgement_is_banded_against_the_substring_rule() {
        let judge = |kind: Option<Kind>, query: &str, answer: &[(&str, f64)]| {
            let group = candidates(Catalogue::builtin(), kind);
            Ranking::read(&reply(answer), &group)
                .expect("a ranking")
                .judgement(&SearchKey::new(kind, query), &group)
        };
        // Exact rows of `##### Example: Separated lexical rule outcomes`.
        let cases = [
            (
                Some(Kind::Filter),
                "vintage",
                &[("vintage", 1.0), (NO_MATCH, 0.0)][..],
                "concat.vintage",
                "auto",
            ),
            (
                Some(Kind::Transition),
                "crossfade",
                &[("dissolve", 0.99), (NO_MATCH, 0.01)][..],
                "concat.dissolve",
                "review",
            ),
            (
                Some(Kind::Transition),
                "crossfaid",
                &[("dissolve", 0.15), (NO_MATCH, 0.05)][..],
                "concat.dissolve",
                "review",
            ),
            (
                Some(Kind::Audio),
                "reverb",
                &[("hall", 0.52), (NO_MATCH, 0.01)][..],
                "concat.hall",
                "review",
            ),
            (
                Some(Kind::Audio),
                "reverb",
                &[("hall", 0.15), (NO_MATCH, 0.05)][..],
                "concat.hall",
                "reject",
            ),
            (
                Some(Kind::Effect),
                "pixel",
                &[("pixelate", 0.1), ("vignette", 0.15), (NO_MATCH, 0.05)][..],
                "concat.vignette",
                "reject",
            ),
            (
                Some(Kind::Effect),
                "camera shake",
                &[("pixelate", 0.1), (NO_MATCH, 0.89)][..],
                NO_MATCH,
                "auto",
            ),
            (
                Some(Kind::Effect),
                "blur",
                &[("pixelate", 0.1), (NO_MATCH, 0.15)][..],
                NO_MATCH,
                "reject",
            ),
            (
                Some(Kind::Effect),
                "blur",
                &[("pixelate", 0.1), (NO_MATCH, 0.90)][..],
                NO_MATCH,
                "review",
            ),
            (
                Some(Kind::Effect),
                "馬賽克",
                &[("pixelate", 0.99), (NO_MATCH, 0.01)][..],
                "concat.pixelate",
                "review",
            ),
            (
                Some(Kind::Effect),
                "畫面晃動",
                &[("motion-blur", 0.42), (NO_MATCH, 0.54)][..],
                NO_MATCH,
                "review",
            ),
        ];
        for (kind, query, answer, decision, band) in cases {
            let judgement = judge(kind, query, answer);
            assert_eq!(judgement.decision, decision, "{kind:?} / {query}");
            assert_eq!(
                serde_json::to_value(judgement.jev_band).expect("JSON"),
                band,
                "{kind:?} / {query}"
            );
        }
        // Built-in effects have no substring match for "mosaic", so 0 hits stay review.
        assert_eq!(
            judge(
                Some(Kind::Effect),
                "mosaic",
                &[("pixelate", 0.1), ("vignette", 0.15), (NO_MATCH, 0.05)],
            )
            .jev_band,
            super::super::JevBand::Review
        );
        // Trimmed empty or whitespace-only queries evaluate as Unsure -> review, never Yes/No.
        let fx = effects();
        for answer in [
            &[("pixelate", 0.99), (NO_MATCH, 0.01)][..],
            &[("pixelate", 0.1), (NO_MATCH, 0.89)][..],
            &[("pixelate", 0.1), (NO_MATCH, 0.15)][..],
        ] {
            let ranking = Ranking::read(&reply(answer), &fx).expect("a ranking");
            let untrimmed = SearchKey {
                kind: Some(Kind::Effect),
                query: "   ".to_owned(),
            };
            assert_eq!(
                ranking.judgement(&untrimmed, &fx).jev_band,
                super::super::JevBand::Review
            );
        }
        // Objective literal matches apply even for non-ASCII queries when a candidate actually matches.
        let zh_candidates = vec![
            Candidate {
                id: "concat.pixelate".into(),
                name: "Pixelate 馬賽克".into(),
                kind: Kind::Effect,
                category: "Distort".into(),
                description: "Pixelates".into(),
            },
            Candidate {
                id: "concat.vignette".into(),
                name: "Vignette".into(),
                kind: Kind::Effect,
                category: "Stylize".into(),
                description: "Darkens edges".into(),
            },
        ];
        let zh_key = SearchKey::new(Some(Kind::Effect), "馬賽克");
        assert_eq!(
            Ranking::read(
                &reply(&[("pixelate", 0.9), (NO_MATCH, 0.1)]),
                &zh_candidates
            )
            .unwrap()
            .judgement(&zh_key, &zh_candidates)
            .jev_band,
            super::super::JevBand::Auto
        );
        assert_eq!(
            Ranking::read(
                &reply(&[("vignette", 0.15), (NO_MATCH, 0.05)]),
                &zh_candidates
            )
            .unwrap()
            .judgement(&zh_key, &zh_candidates)
            .jev_band,
            super::super::JevBand::Reject
        );
        assert_eq!(
            Ranking::read(
                &reply(&[("pixelate", 0.1), (NO_MATCH, 0.15)]),
                &zh_candidates
            )
            .unwrap()
            .judgement(&zh_key, &zh_candidates)
            .jev_band,
            super::super::JevBand::Reject
        );
        // Exhaustive truth tables for both separated rule predicates.
        assert_eq!(candidate_rule(true, false), RuleVerdict::Yes);
        assert_eq!(candidate_rule(true, true), RuleVerdict::Yes);
        assert_eq!(candidate_rule(false, true), RuleVerdict::No);
        assert_eq!(candidate_rule(false, false), RuleVerdict::Unsure);
        assert_eq!(no_match_rule(false, true), RuleVerdict::Yes);
        assert_eq!(no_match_rule(false, false), RuleVerdict::Unsure);
        assert_eq!(no_match_rule(true, true), RuleVerdict::No);
        assert_eq!(no_match_rule(true, false), RuleVerdict::No);
    }

    #[test]
    // spectra-scenario: asset-search / Noul exists does not alter candidate or no_match bands
    fn noul_exists_does_not_alter_candidate_or_no_match_bands() {
        let fx = effects();
        let make_reply = |choice: &str, probs: &[(&str, f64)], exists: Option<f64>| {
            let mut answers = vec![(
                "best".to_owned(),
                Answer::Choice {
                    choice: choice.to_owned(),
                    confidence: 0.9,
                    probabilities: probs.iter().map(|(id, p)| ((*id).to_owned(), *p)).collect(),
                },
            )];
            if let Some(yes) = exists {
                answers.push(("exists".to_owned(), Answer::Noul { yes }));
            }
            JevReply {
                model: "jev-1.14.0".to_owned(),
                answers,
                input_tokens: 2563,
                seconds: 0.2,
            }
        };
        let mut expected_cand = None;
        let mut expected_none = None;
        for exists in [Some(0.99), Some(0.01), None] {
            let cand_r = make_reply("pixelate", &[("pixelate", 0.99), (NO_MATCH, 0.01)], exists);
            let cand_j = Ranking::read(&cand_r, &fx)
                .unwrap()
                .judgement(&SearchKey::new(Some(Kind::Effect), "馬賽克"), &fx);
            assert_eq!(cand_j.jev_band, super::super::JevBand::Review);
            if let Some(prev) = expected_cand.as_ref() {
                assert_eq!(&cand_j, prev);
            } else {
                expected_cand = Some(cand_j);
            }

            let none_r = make_reply(NO_MATCH, &[("motion-blur", 0.05), (NO_MATCH, 0.90)], exists);
            let none_j = Ranking::read(&none_r, &fx)
                .unwrap()
                .judgement(&SearchKey::new(Some(Kind::Effect), "畫面晃動"), &fx);
            assert_eq!(none_j.jev_band, super::super::JevBand::Review);
            if let Some(prev) = expected_none.as_ref() {
                assert_eq!(&none_j, prev);
            } else {
                expected_none = Some(none_j);
            }
        }
    }

    #[test]
    fn at_most_four_searches_ask_at_once() {
        let asking = Asking::default();
        let mut places: Vec<Place> = (0..MOST_ASKING).filter_map(|_| asking.take()).collect();
        assert_eq!(places.len(), MOST_ASKING);
        assert!(asking.take().is_none(), "a fifth falls back");
        places.pop();
        let held = asking.take().expect("the place given back");
        let panicked = std::thread::spawn(move || {
            let _held = held;
            panic!("a search thread that panics");
        });
        assert!(panicked.join().is_err());
        assert!(
            asking.take().is_some(),
            "a thread that panicked gave its place back"
        );
    }

    #[test]
    fn a_cache_asks_once_per_search_and_counts_what_it_keeps() {
        let mut cache: SearchCache<u8> = SearchCache::default();
        let key = SearchKey::new(Some(Kind::Effect), "馬賽克");
        assert!(cache.wait(key.clone(), 1), "the first asks");
        assert!(!cache.wait(key.clone(), 2), "the second waits on it");
        assert_eq!(cache.ranking(&key), None);
        assert_eq!(cache.version(), 0);

        assert_eq!(cache.arrived(&key, &Err(Unavailable::Timeout)), vec![1, 2]);
        assert_eq!(cache.version(), 0, "a failure is not kept");
        assert!(cache.wait(key.clone(), 3), "and is asked again");

        let ranking = Ranking::read(&reply(&[("pixelate", 0.99), (NO_MATCH, 0.01)]), &effects())
            .expect("a ranking");
        assert_eq!(cache.arrived(&key, &Ok(ranking.clone())), vec![3]);
        assert_eq!(cache.version(), 1);
        assert_eq!(cache.ranking(&key), Some(&ranking));

        for n in 0..KEPT {
            let other = SearchKey::new(Some(Kind::Audio), &format!("q{n}"));
            cache.wait(other.clone(), 0);
            cache.arrived(&other, &Ok(ranking.clone()));
        }
        assert_eq!(cache.version(), 1 + KEPT as u64);
        assert_eq!(cache.ranking(&key), None, "the oldest went");
    }
}
