// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Timer-free production state shared by the UI wrapper and model tests.
use concat_effects::{Catalogue, manifest::Kind};
use concat_host::{
    dirs::AppDirs,
    jev::{
        JevClient, KeySource, Unavailable,
        desktop::{DesktopCapture, DesktopControl, DesktopWork, SearchConsumer},
        search::{self, Ranking, SearchCache, SearchKey},
    },
};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Version {
    pub generation: u64,
    pub enabled: bool,
    pub rankings: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct PauseId(u64);

type ClientCache = Arc<Mutex<Option<Arc<JevClient>>>>;

/// Owned until publication has finished, including the host GUI reservation.
pub(super) struct Request {
    pub key: SearchKey,
    pub capture: DesktopCapture,
    pub work: DesktopWork,
    identity: u64,
    client: ClientCache,
}

pub(super) struct State {
    control: Arc<DesktopControl>,
    generation: u64,
    cache: SearchCache<()>,
    client: ClientCache,
    pending: HashMap<SearchKey, u64>,
    edits: Vec<(SearchKey, bool)>,
    pause: u64,
    next_request: u64,
}

impl State {
    pub fn new(control: Arc<DesktopControl>) -> Self {
        let generation = control.snapshot().generation;
        Self {
            control,
            generation,
            cache: SearchCache::default(),
            client: Arc::new(Mutex::new(None)),
            pending: HashMap::new(),
            edits: Vec::new(),
            pause: 0,
            next_request: 0,
        }
    }

    fn synchronize(&mut self) {
        let snapshot = self.control.snapshot();
        if self.generation != snapshot.generation {
            self.generation = snapshot.generation;
            self.cache = SearchCache::default();
            self.client = Arc::new(Mutex::new(None));
            self.pending.clear();
            self.edits.clear();
            self.pause = self.pause.checked_add(1).expect("search pause exhausted");
        }
        if !snapshot.policy.enabled || snapshot.mutation_pending {
            self.edits.clear();
        }
    }

    /// Only an actual query edit may confer intent. Reads never do so.
    pub fn edited(&mut self, kind: Kind, query: &str, favourites: bool) -> Option<PauseId> {
        self.synchronize();
        self.pause = self.pause.checked_add(1).expect("search pause exhausted");
        let key = SearchKey::new(Some(kind), query);
        self.edits.retain(|(old, _)| old.kind != key.kind);
        let snapshot = self.control.snapshot();
        if snapshot.generation != self.generation
            || !snapshot.policy.enabled
            || snapshot.mutation_pending
        {
            return None;
        }
        if !favourites && !key.query.is_empty() {
            self.edits.push((key, favourites));
        }
        Some(PauseId(self.pause))
    }

    /// Reconcile current UI views without granting intent. Group/category/star
    /// actions may clear text between an edit and its timer firing.
    pub fn view(&mut self, kind: Kind, query: &str, favourites: bool) {
        let current = SearchKey::new(Some(kind), query);
        self.edits
            .retain(|(key, _)| key.kind != Some(kind) || (!favourites && *key == current));
    }

    pub fn current_pause(&mut self, pause: PauseId) -> bool {
        self.synchronize();
        pause == PauseId(self.pause)
    }

    pub fn ready(&mut self, pause: PauseId) -> Vec<Request> {
        if !self.current_pause(pause) {
            return Vec::new();
        }
        let mut requests = Vec::new();
        for (key, favourites) in &self.edits {
            if *favourites
                || key.query.is_empty()
                || self.cache.ranking(key).is_some()
                || self.pending.contains_key(key)
            {
                continue;
            }
            let candidates = search::candidates(Catalogue::builtin(), key.kind);
            let matches = candidates
                .iter()
                .filter(|c| search::substring(&key.query, &c.name, &c.description))
                .count();
            if candidates.is_empty() || !search::wants_jev(&key.query, matches) {
                continue;
            }
            let Ok(capture) = self.control.capture() else {
                continue;
            };
            if capture.generation() != self.generation {
                continue;
            }
            let Ok(work) = capture.reserve_search(SearchConsumer::Gui) else {
                continue;
            };
            self.next_request = self
                .next_request
                .checked_add(1)
                .expect("search request exhausted");
            let identity = self.next_request;
            self.pending.insert(key.clone(), identity);
            self.cache.wait(key.clone(), ());
            requests.push(Request {
                key: key.clone(),
                capture,
                work,
                identity,
                client: Arc::clone(&self.client),
            });
        }
        // An admitted attempt consumes its edit, including a failed answer.
        // Editing a different tab must not silently retry this tab later.
        self.edits
            .retain(|(key, _)| !requests.iter().any(|request| request.key == *key));
        requests
    }

    pub fn complete(&mut self, request: &Request, answer: Result<Ranking, Unavailable>) -> bool {
        self.synchronize();
        if request.capture.generation() != self.generation
            || request.capture.ensure_current().is_err()
            || !self.control.snapshot().policy.enabled
            || self.pending.get(&request.key) != Some(&request.identity)
        {
            return false;
        }
        self.pending.remove(&request.key);
        self.cache.arrived(&request.key, &answer);
        answer.is_ok()
    }

    pub fn ranking(&self, kind: Kind, query: &str) -> Option<&Ranking> {
        let snapshot = self.control.snapshot();
        if snapshot.generation != self.generation
            || !snapshot.policy.enabled
            || snapshot.mutation_pending
        {
            return None;
        }
        self.cache.ranking(&SearchKey::new(Some(kind), query))
    }

    pub fn version(&self) -> Version {
        let snapshot = self.control.snapshot();
        Version {
            generation: snapshot.generation,
            enabled: snapshot.policy.enabled && !snapshot.mutation_pending,
            rankings: if snapshot.generation == self.generation {
                self.cache.version()
            } else {
                0
            },
        }
    }
}

/// Run exclusively on a worker. Capture and reservation already exist before
/// any key I/O. The cache belongs to this generation; obsolete workers cannot
/// write into its replacement. Endpoint overrides remain loopback-only.
pub(super) fn run_worker(
    request: &Request,
    dirs: &AppDirs,
    endpoint: Option<&str>,
) -> Result<Ranking, Unavailable> {
    request.capture.ensure_current()?;
    let client = {
        let mut cached = request.client.lock().unwrap_or_else(|e| e.into_inner());
        request.capture.ensure_current()?;
        if let Some(client) = cached.as_ref() {
            Arc::clone(client)
        } else {
            let key = KeySource::Saved
                .key(dirs)
                .map_err(|error| {
                    // Preserve the existing non-secret storage diagnostic; the
                    // shelf itself still falls back without exposing key contents.
                    log::warn!("search: {error}");
                    Unavailable::NoKey
                })?
                .ok_or(Unavailable::NoKey)?;
            request.capture.ensure_current()?;
            let client = JevClient::new(Some(key), search::config(), dirs)
                .with_desktop(request.capture.clone());
            let client = match endpoint {
                Some(url) => client.with_endpoint(url).map_err(|_| Unavailable::Busy)?,
                None => client,
            };
            request.capture.ensure_current()?;
            let client = Arc::new(client);
            *cached = Some(Arc::clone(&client));
            client
        }
    };
    let candidates = search::candidates(Catalogue::builtin(), request.key.kind);
    let answer = search::ask_with_work(&client, &request.key, &candidates, &request.work);
    if matches!(answer, Err(Unavailable::NoKey)) {
        *request.client.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
    answer
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod worker_tests;
