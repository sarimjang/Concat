// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! `jev.status`: whether Jev is in use, for an agent deciding what a tool
//! that embeds it will do. The answer is `concat_host::jev`'s, read from
//! the key's source, usage file, and optional shared desktop policy, so it
//! is given on the Api's own thread.

use concat_host::jev::{self, JevConfig, JevStatus, KeySource};

use crate::Api;

impl Api {
    /// Selects credentials for an unbound legacy embedder. The default remains
    /// `CONCAT_JEV_API_KEY`; an agent-started headless API must not select Saved.
    /// Desktop windows use [`Self::use_jev_desktop`] instead: that binding owns
    /// policy and always selects Saved, regardless of this legacy setting.
    pub fn read_jev_key_from(&mut self, source: KeySource) {
        self.jev_keys = source;
    }

    /// Explicitly bind this API to the host's shared desktop control before use.
    /// Desktop status always uses saved credentials, regardless of legacy source selection.
    pub fn use_jev_desktop(&mut self, control: std::sync::Arc<jev::DesktopControl>) {
        self.jev_desktop = Some(control);
    }

    /// [`crate::Request::JevStatus`].
    pub(crate) fn jev_status(&self) -> JevStatus {
        match &self.jev_desktop {
            Some(control) => jev::desktop_status(control, &self.dirs),
            None => jev::status(self.jev_keys, &JevConfig::default(), &self.dirs),
        }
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

        std::fs::write(
            _scratch.path().join("config/jev-policy.json"),
            br#"{"enabled":false,"monthlyBudgetUsd":0}"#,
        )
        .unwrap();
        api.read_jev_key_from(KeySource::Saved);
        let window = asked(&mut api);
        assert_eq!(window["state"], "enabled", "{window}");
        assert_eq!(window["keySource"], "saved", "{window}");
        assert_eq!(window["model"], "jev-1.14.0", "{window}");
        assert!(!window.to_string().contains(KEY), "{window}");
    }

    #[test]
    // spectra-scenario: jev-mcp-tools / The window's API reads the saved key
    fn desktop_status_policy_two_apis_observe_shared_updates_without_recreation() {
        let (mut first, scratch) = api_with_saved_key();
        let dirs = AppDirs {
            config: scratch.path().join("config"),
            data: scratch.path().join("data"),
        };
        // Existing preferences and saved credentials do not constitute consent.
        std::fs::write(dirs.config.join("settings.json"), b"{}").unwrap();
        let control = Arc::new(jev::DesktopControl::load(&dirs));
        let mut second = Api::with_dirs(dirs, Arc::new(|_| {}));
        first.use_jev_desktop(Arc::clone(&control));
        second.use_jev_desktop(Arc::clone(&control));
        for (enabled, budget, expected) in [
            (false, 1.0, "user_disabled"),
            (true, 1.0, ""),
            (true, 0.0, "budget_exceeded"),
            (false, 0.04, "user_disabled"),
        ] {
            if enabled || budget != 1.0 {
                control
                    .save_policy(jev::DesktopPolicy {
                        enabled,
                        monthly_budget_usd: budget,
                    })
                    .unwrap();
            }
            for api in [&mut first, &mut second] {
                // Desktop binding must win even if legacy key-source selection changes.
                api.read_jev_key_from(KeySource::Environment);
                let value = asked(api);
                assert_eq!(value["keySource"], "saved", "{value}");
                assert_eq!(value["model"], "jev-1.14.0");
                assert_eq!(value["usage"]["budgetUsd"], json!(budget));
                assert_eq!(value["usage"]["inputTokens"], 0);
                assert_eq!(value["usage"]["usd"], 0.0);
                assert!(
                    value["usage"]["month"]
                        .as_str()
                        .is_some_and(|month| month.len() == 7 && month.as_bytes()[4] == b'-')
                );
                if expected.is_empty() {
                    assert_eq!(value["state"], "enabled");
                    assert!(value.get("reason").is_none());
                } else {
                    assert_eq!(value["state"], "disabled");
                    assert_eq!(value["reason"], expected);
                }
                assert!(!value.to_string().contains(KEY));
            }
        }
    }

    #[test]
    // spectra-scenario: jev-mcp-tools / Nothing set up
    // spectra-scenario: jev-mcp-tools / A headless API ignores a saved key
    // spectra-scenario: jev-mcp-tools / Headless ignores desktop switch
    fn headless_policy_unchanged_hermetic_environment() {
        const CHILD: &str = "CONCAT_JEV_STATUS_TEST_CHILD";
        if let Some(mode) = std::env::var_os(CHILD) {
            let (mut api, scratch) = api_with_saved_key();
            let config = scratch.path().join("config");
            // Keep the valid saved key: headless must ignore it literally, not
            // merely tolerate damaged storage. Also exercise an explicit off policy.
            std::fs::write(
                config.join("jev-policy.json"),
                br#"{"enabled":false,"monthlyBudgetUsd":0}"#,
            )
            .unwrap();
            let utc_month = || {
                let output = std::process::Command::new("/bin/date")
                    .env_clear()
                    .args(["-u", "+%Y-%m"])
                    .output()
                    .unwrap();
                assert!(output.status.success());
                String::from_utf8(output.stdout).unwrap().trim().to_owned()
            };
            for damaged in [false, true] {
                if damaged {
                    std::fs::remove_file(config.join("jev-policy.json")).unwrap();
                    std::fs::create_dir(config.join("jev-policy.json")).unwrap();
                    std::fs::write(config.join("secrets.json"), b"not json ts_secret_value")
                        .unwrap();
                }
                let before = utc_month();
                let value = asked(&mut api);
                let after = utc_month();
                let month = value["usage"]["month"].as_str().expect("UTC month");
                assert!(month == before || month == after, "{value}");
                let mut expected = json!({
                    "state": "disabled", "reason": "no_key", "keySource": "environment",
                    "model": "jev-1.14.0", "usage": {
                        "month": month, "inputTokens": 0, "usd": 0.0, "budgetUsd": 1.0
                    }
                });
                if mode == "key" {
                    expected["state"] = json!("enabled");
                    expected.as_object_mut().unwrap().remove("reason");
                }
                assert_eq!(value, expected);
                for secret in [KEY, "ts_hermetic_env", "ts_secret_value"] {
                    assert!(!value.to_string().contains(secret));
                }
                assert!(!scratch.path().join("data/jev-usage").exists());
            }
            return;
        }
        for mode in ["key", "absent"] {
            let home = tempfile::tempdir().unwrap();
            let mut child = std::process::Command::new(std::env::current_exe().unwrap());
            child
                .env_clear()
                .env("HOME", home.path())
                .env(CHILD, mode)
                .arg("--exact")
                .arg("jev::tests::headless_policy_unchanged_hermetic_environment");
            if mode == "key" {
                child.env("CONCAT_JEV_API_KEY", "ts_hermetic_env");
            }
            let mut child = child
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn()
                .unwrap();
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
            while child.try_wait().unwrap().is_none() {
                if std::time::Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    panic!("hermetic status child timed out");
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            let output = child.wait_with_output().unwrap();
            assert!(
                output.status.success(),
                "{}\n{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            assert!(
                String::from_utf8_lossy(&output.stdout).contains("1 passed"),
                "child test must actually run: {}",
                String::from_utf8_lossy(&output.stdout)
            );
        }
    }

    #[test]
    // spectra-scenario: jev-mcp-tools / The capability is listed
    fn version_lists_jev() {
        let (api, _scratch) = api_with_saved_key();
        assert!(api.version().capabilities.iter().any(|name| name == "jev"));
    }
}
