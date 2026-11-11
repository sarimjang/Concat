// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The library tabs' search, with Jev on top of the substring search
//! (`concat_host::jev::search`).
//!
//! Jev is a network call, and the shelves are rebuilt on the UI's sync
//! path, so it is never asked from there: typing only restarts a timer;
//! once typing pauses, each tab's query that needs Jev is asked on a
//! thread of its own; the answer comes back to the event loop and into
//! the cache, whose version is in the shelf stamp, so the shelves are
//! rebuilt from it then. The shelves read the cache and nothing else.

use std::sync::Arc;
use std::time::Duration;

use concat_effects::Catalogue;
use concat_host::jev::search::{self, Ranking, SearchCache, SearchKey};
use concat_host::jev::{JevClient, Unavailable};

use super::{SHELF_KINDS, Studio};

/// How long typing pauses before a query is sent: the spike's answers
/// took 0.2-0.35 s, which suits a pause and not every key.
const PAUSE: Duration = Duration::from_millis(400);

/// What the library tabs' searches have of Jev.
#[derive(Default)]
pub struct ShelfSearch {
    cache: SearchCache<()>,
    pause: slint::Timer,
    client: Option<Arc<JevClient>>,
    /// The tabs' searches asking Jev now, at most `search::MOST_ASKING`.
    asking: search::Asking,
}

impl ShelfSearch {
    /// Jev's ranking for `query` in `kind`'s tab, if one has come.
    pub fn ranking(&self, kind: concat_effects::manifest::Kind, query: &str) -> Option<&Ranking> {
        self.cache.ranking(&SearchKey::new(Some(kind), query))
    }

    /// Moves on whenever a ranking comes: part of the shelf stamp.
    pub fn version(&self) -> u64 {
        self.cache.version()
    }
}

impl Studio {
    /// Typing went on: the tabs are searched once it pauses.
    pub(super) fn search_after_pause(&mut self) {
        self.search
            .pause
            .start(slint::TimerMode::SingleShot, PAUSE, || {
                crate::host::Shell::with(|shell, _| shell.studio.borrow_mut().search_tabs());
            });
    }

    /// Asks Jev about each tab's query that the substring search cannot
    /// answer, and that nobody has asked or is asking.
    fn search_tabs(&mut self) {
        for (shelf, kind) in SHELF_KINDS.into_iter().enumerate() {
            let view = &self.library[shelf];
            let key = SearchKey::new(Some(kind), &view.query);
            if view.favourites || key.query.is_empty() || self.search.cache.ranking(&key).is_some()
            {
                continue;
            }
            let candidates = search::candidates(Catalogue::builtin(), Some(kind));
            let matches = candidates
                .iter()
                .filter(|c| search::substring(&key.query, &c.name, &c.description))
                .count();
            if candidates.is_empty() || !search::wants_jev(&key.query, matches) {
                continue;
            }
            let Some(client) = self.jev_client() else {
                return;
            };
            if !self.search.cache.wait(key.clone(), ()) {
                continue;
            }
            let asked = key.clone();
            let Some(place) = self.search.asking.take() else {
                self.searched(&asked, Err(Unavailable::Busy));
                continue;
            };
            let spawned = std::thread::Builder::new()
                .name("concat search".to_owned())
                .spawn(move || {
                    let answer = search::caught(|| search::ask(&client, &key, &candidates));
                    drop(place);
                    crate::host::on_ui(move |studio, _, _| studio.searched(&key, answer));
                });
            if let Err(error) = spawned {
                log::warn!("search: {error}");
                self.searched(&asked, Err(Unavailable::Busy));
            }
        }
    }

    /// Jev answered a tab's search, or could not. The publish after it
    /// rebuilds the shelves when a ranking was kept.
    fn searched(&mut self, key: &SearchKey, answer: Result<Ranking, Unavailable>) {
        if let Err(why) = &answer {
            log::debug!("search: Jev not used: {}", why.reason());
            if matches!(why, Unavailable::NoKey) {
                self.search.client = None;
            }
        }
        self.search.cache.arrived(key, &answer);
    }

    /// The client the tabs ask Jev with, made with the key the person
    /// saved; none while there is no key, read again next time.
    fn jev_client(&mut self) -> Option<Arc<JevClient>> {
        match concat_host::secrets::load_jev_key(&self.host.dirs) {
            Ok(Some(key)) => Some(Arc::clone(self.search.client.get_or_insert_with(|| {
                Arc::new(JevClient::new(Some(key), search::config(), &self.host.dirs))
            }))),
            Ok(None) => {
                self.search.client = None;
                None
            }
            Err(error) => {
                log::warn!("search: {error}");
                self.search.client = None;
                None
            }
        }
    }
}
