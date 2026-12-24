// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Library search's event-loop adapter. All disk/client/network work is on a
//! worker; the timer-free state owns generation, intent and cache decisions.
mod state;
pub(crate) use state::Version;

use super::{SHELF_KINDS, Studio};
use concat_host::jev::{
    Unavailable,
    desktop::DesktopControl,
    search::{self, Ranking},
};
use std::{sync::Arc, time::Duration};

const PAUSE: Duration = Duration::from_millis(400);

pub struct ShelfSearch {
    state: state::State,
    pause: slint::Timer,
    #[cfg(test)]
    endpoint: Option<String>,
    #[cfg(test)]
    admissions: usize,
}

impl ShelfSearch {
    pub fn new(control: Arc<DesktopControl>) -> Self {
        Self {
            state: state::State::new(control),
            pause: slint::Timer::default(),
            #[cfg(test)]
            endpoint: None,
            #[cfg(test)]
            admissions: 0,
        }
    }
    pub fn ranking(&self, kind: concat_effects::manifest::Kind, query: &str) -> Option<&Ranking> {
        self.state.ranking(kind, query)
    }
    pub(crate) fn version(&self) -> Version {
        self.state.version()
    }

    #[cfg(test)]
    pub(crate) fn use_loopback(&mut self, address: std::net::SocketAddr) {
        assert!(
            address.ip().is_loopback(),
            "test search endpoint must be loopback"
        );
        self.endpoint = Some(format!("http://{address}"));
    }
}

impl Studio {
    #[cfg(test)]
    pub(crate) fn search_test_endpoint(&mut self, address: std::net::SocketAddr) {
        self.search.use_loopback(address);
    }

    #[cfg(test)]
    pub(crate) fn search_test_admissions(&self) -> usize {
        self.search.admissions
    }

    #[cfg(test)]
    pub(crate) fn search_test_ranked(&self, shelf: usize, query: &str) -> bool {
        self.search.ranking(SHELF_KINDS[shelf], query).is_some()
    }

    /// Called only after an actual user edit, never from publish or navigation.
    pub(super) fn search_after_pause(&mut self, shelf: usize) {
        let view = &self.library[shelf];
        self.search.pause.stop();
        if let Some(pause) =
            self.search
                .state
                .edited(SHELF_KINDS[shelf], &view.query, view.favourites)
        {
            self.search
                .pause
                .start(slint::TimerMode::SingleShot, PAUSE, move || {
                    crate::host::Shell::with(|shell, _| {
                        shell.studio.borrow_mut().search_tabs(pause)
                    });
                });
        }
    }

    fn search_tabs(&mut self, pause: state::PauseId) {
        if !self.search.state.current_pause(pause) {
            return;
        }
        for (shelf, kind) in SHELF_KINDS.into_iter().enumerate() {
            let view = &self.library[shelf];
            self.search.state.view(kind, &view.query, view.favourites);
        }
        for request in self.search.state.ready(pause) {
            #[cfg(test)]
            {
                self.search.admissions += 1;
            }
            let request = Arc::new(request);
            let worker_request = Arc::clone(&request);
            let dirs = self.host.dirs.clone();
            #[cfg(test)]
            let endpoint = self.search.endpoint.clone();
            let spawned = std::thread::Builder::new()
                .name("concat desktop search".into())
                .spawn(move || {
                    #[cfg(test)]
                    let endpoint = endpoint.as_deref();
                    #[cfg(not(test))]
                    let endpoint = None;
                    let answer =
                        search::caught(|| state::run_worker(&worker_request, &dirs, endpoint));
                    crate::host::on_ui_retained(worker_request, move |request, studio, _, _| {
                        if let Err(why) = &answer {
                            log::debug!("search: Jev not used: {}", why.reason());
                        }
                        studio.search.state.complete(request, answer);
                    });
                });
            if let Err(error) = spawned {
                log::warn!("search: {error}");
                crate::host::on_ui_retained(request, |request, studio, _, _| {
                    studio
                        .search
                        .state
                        .complete(request, Err(Unavailable::Busy));
                });
            }
        }
    }
}
