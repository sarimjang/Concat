// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! `jev.status`: whether Jev is in use, for an agent deciding what a tool
//! that embeds it will do. The answer is `concat_host::jev`'s, read from
//! the key's source and the usage file alone, so it is given on the Api's
//! own thread.

use concat_host::jev::{self, JevConfig, JevStatus, KeySource};

use crate::Api;

impl Api {
    /// Reads Jev's key from `source` from now on. An Api reads it only from
    /// `CONCAT_JEV_API_KEY` until told otherwise: the window, whose person
    /// saved the key, says [`KeySource::Saved`]; what an agent starts never
    /// should.
    pub fn read_jev_key_from(&mut self, source: KeySource) {
        self.jev_keys = source;
    }

    /// [`crate::Request::JevStatus`].
    pub(crate) fn jev_status(&self) -> JevStatus {
        jev::status(self.jev_keys, &JevConfig::default(), &self.dirs)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use concat_host::AppDirs;
    use concat_host::secrets::{Secret, save_jev_key};
    use serde_json::{Value, json};

    use super::*;
    use crate::{Reply, Request, Response};

    const KEY: &str = "ts_api_secret";

    fn api_with_saved_key() -> (Api, tempfile::TempDir) {
        let scratch = tempfile::tempdir().expect("scratch");
        let dirs = AppDirs {
            config: scratch.path().join("config"),
            data: scratch.path().join("data"),
        };
        save_jev_key(&dirs, &Secret::new(KEY).expect("a key")).expect("saved");
        (Api::with_dirs(dirs, Arc::new(|_| {})), scratch)
    }

    fn asked(api: &mut Api) -> Value {
        match api.dispatch(Request::JevStatus) {
            Response::Result(reply @ Reply::JevStatus(_)) => {
                serde_json::to_value(reply).expect("JSON")
            }
            Response::Result(_) => panic!("not a status"),
            Response::Error(error) => panic!("refused: {error}"),
        }
    }

    #[test]
    fn an_api_reads_the_saved_key_only_when_its_embedder_says_so() {
        let (mut api, _scratch) = api_with_saved_key();
        if std::env::var_os("CONCAT_JEV_API_KEY").is_none() {
            let headless = asked(&mut api);
            assert_eq!(
                (
                    &headless["state"],
                    &headless["reason"],
                    &headless["keySource"]
                ),
                (&json!("disabled"), &json!("no_key"), &json!("environment")),
                "{headless}"
            );
        }

        api.read_jev_key_from(KeySource::Saved);
        let window = asked(&mut api);
        assert_eq!(window["state"], "enabled", "{window}");
        assert_eq!(window["keySource"], "saved", "{window}");
        assert_eq!(window["model"], "jev-1.14.0", "{window}");
        assert!(!window.to_string().contains(KEY), "{window}");
    }

    #[test]
    fn version_lists_jev() {
        let (api, _scratch) = api_with_saved_key();
        assert!(api.version().capabilities.iter().any(|name| name == "jev"));
    }
}
