// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Whether Jev is in use, told without the key and without a connection:
//! what `jev.status` answers an agent with.
//!
//! It reads where the key is kept and this month's usage file, and nothing
//! else. No client is made, so nothing is connected to and nothing is
//! written: the answer is a couple of small reads, quick enough for the
//! Api's one thread.

use serde::Serialize;

use super::{JevConfig, Spend, exhausted, ledger::Ledger, month_spend};
use crate::dirs::AppDirs;
use crate::secrets::{self, Secret, SecretsError};

/// Where a process takes the key from. The program that embeds the Api
/// decides: the window, opened by the person whose key it is, reads the
/// one they saved; anything an agent can start reads only the agent's own,
/// from the environment, so starting it does not lend out the person's.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum KeySource {
    /// `secrets.json` in the app's config folder.
    Saved,
    /// `CONCAT_JEV_API_KEY`, and never `secrets.json`.
    #[default]
    Environment,
}

impl KeySource {
    /// The key this source holds, if any.
    pub fn key(self, dirs: &AppDirs) -> Result<Option<Secret>, SecretsError> {
        match self {
            KeySource::Saved => secrets::load_jev_key(dirs),
            KeySource::Environment => Ok(secrets::jev_key_from_env()),
        }
    }
}

/// Whether Jev is in use, and on what terms.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JevStatus {
    /// In use, or why not.
    #[serde(flatten)]
    pub state: JevState,
    /// Where the key is looked for.
    pub key_source: KeySource,
    /// The model a request names.
    pub model: String,
    /// This month's spend; absent when the usage file cannot be read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usage: Option<Spend>,
}

/// In use, or not, and then why: `{"state": "disabled", "reason": ...}`.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum JevState {
    /// A request would be sent.
    Enabled,
    /// None would: a feature that embeds Jev does what it did before Jev.
    Disabled {
        /// Why.
        reason: Disabled,
    },
}

/// Why Jev is not in use.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Disabled {
    /// The effective desktop policy does not permit use.
    UserDisabled,
    /// `secrets.json` is there but cannot be read as the keys file.
    KeyUnreadable,
    /// No key is set where this process looks.
    NoKey,
    /// TypeSafe refused the key (HTTP 401) in this process, and no
    /// request with it has worked since.
    KeyRejected,
    /// This month's usage file is there but cannot be read, so the budget
    /// cannot be checked.
    BudgetUnknown,
    /// This month's spend has reached the budget.
    BudgetExceeded,
}

/// Jev's status for a process that takes its key from `source` and calls
/// as `config` says, keeping its usage in `dirs`.
pub fn status(source: KeySource, config: &JevConfig, dirs: &AppDirs) -> JevStatus {
    let key = source.key(dirs).map_err(|error| {
        log::warn!("jev: {error}, so Jev is not in use");
    });
    let usage = month_spend(&Ledger::new(dirs), config.monthly_budget_usd).ok();
    let reason = match (&key, &usage) {
        (Err(()), _) => Some(Disabled::KeyUnreadable),
        (Ok(None), _) => Some(Disabled::NoKey),
        (Ok(Some(key)), _) if super::refused(key) => Some(Disabled::KeyRejected),
        (Ok(Some(_)), None) => Some(Disabled::BudgetUnknown),
        (Ok(Some(_)), Some(spend)) if exhausted(spend, config.monthly_budget_usd) => {
            Some(Disabled::BudgetExceeded)
        }
        (Ok(Some(_)), Some(_)) => None,
    };
    JevStatus {
        state: reason.map_or(JevState::Enabled, |reason| JevState::Disabled { reason }),
        key_source: source,
        model: config.model.clone(),
        usage,
    }
}

/// Status from one effective desktop snapshot, without connecting or writing.
/// Disabled policy takes precedence without loading a credential.
pub fn desktop_status(control: &super::DesktopControl, dirs: &AppDirs) -> JevStatus {
    let snapshot = control.snapshot();
    let config = JevConfig {
        monthly_budget_usd: snapshot.policy.monthly_budget_usd,
        ..JevConfig::default()
    };
    if snapshot.policy.enabled {
        return status(KeySource::Saved, &config, dirs);
    }
    JevStatus {
        state: JevState::Disabled {
            reason: Disabled::UserDisabled,
        },
        key_source: KeySource::Saved,
        model: config.model,
        usage: month_spend(&Ledger::new(dirs), config.monthly_budget_usd).ok(),
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::time::SystemTime;

    use serde_json::json;

    use super::*;

    /// The key saved in the tests that save one.
    const KEY: &str = "ts_status_secret";

    fn scratch() -> (tempfile::TempDir, AppDirs) {
        let folder = tempfile::tempdir().expect("a scratch folder");
        let dirs = AppDirs::under(folder.path());
        (folder, dirs)
    }

    fn save_key(dirs: &AppDirs) {
        secrets::save_jev_key(dirs, &Secret::new(KEY).expect("a key")).expect("saved");
    }

    /// This month's usage file, holding one call of `tokens` input tokens.
    fn used(dirs: &AppDirs, tokens: u64) {
        let file = Ledger::new(dirs).file(SystemTime::now());
        std::fs::create_dir_all(file.parent().expect("a folder")).expect("the folder");
        std::fs::write(file, format!("1761955200\tjev-1.14.0\t{tokens}\n")).expect("written");
    }

    /// This month's usage file as a folder, which cannot be read as one.
    fn unreadable_usage(dirs: &AppDirs) {
        std::fs::create_dir_all(Ledger::new(dirs).file(SystemTime::now())).expect("a folder");
    }

    fn saved(dirs: &AppDirs) -> JevStatus {
        status(KeySource::Saved, &JevConfig::default(), dirs)
    }

    fn reason(status: &JevStatus) -> Option<Disabled> {
        match status.state {
            JevState::Enabled => None,
            JevState::Disabled { reason } => Some(reason),
        }
    }

    fn tree(root: &Path) -> Vec<PathBuf> {
        let mut found = Vec::new();
        let mut folders = vec![root.to_path_buf()];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(&folder).expect("listed") {
                let path = entry.expect("an entry").path();
                if path.is_dir() {
                    folders.push(path.clone());
                }
                found.push(path);
            }
        }
        found.sort();
        found
    }

    fn policy(enabled: bool, budget: f64) -> super::super::DesktopPolicy {
        super::super::DesktopPolicy {
            enabled,
            monthly_budget_usd: budget,
        }
    }

    #[test]
    // spectra-scenario: jev-mcp-tools / Desktop effective budget
    fn desktop_status_policy_budget_and_default_allowance() {
        let (_folder, dirs) = scratch();
        save_key(&dirs);
        used(&dirs, 1_000_000);
        let control = super::super::DesktopControl::load(&dirs);
        for (budget, expected) in [(0.04, Some(Disabled::BudgetExceeded)), (1.0, None)] {
            control.save_policy(policy(true, budget)).unwrap();
            let status = desktop_status(&control, &dirs);
            assert_eq!(reason(&status), expected);
            assert_eq!(status.model, "jev-1.14.0");
            assert_eq!(status.key_source, KeySource::Saved);
            let usage = status.usage.unwrap();
            assert_eq!(usage.input_tokens, 1_000_000);
            assert!((usage.usd - 0.042).abs() < 1e-12);
            assert_eq!(usage.budget_usd, budget);
        }
    }

    #[test]
    fn desktop_status_policy_off_pending_and_failure_precede_key_errors() {
        for key in ["missing", "corrupt", "saved"] {
            let (folder, dirs) = scratch();
            std::fs::create_dir_all(&dirs.config).unwrap();
            match key {
                "corrupt" => {
                    std::fs::write(dirs.config.join("secrets.json"), "not json ts_secret_value")
                        .unwrap()
                }
                "saved" => save_key(&dirs),
                _ => {}
            }
            used(&dirs, 1_000_000);
            let control = super::super::DesktopControl::load(&dirs);
            let check = || {
                let before = tree(folder.path());
                let status = desktop_status(&control, &dirs);
                assert_eq!(reason(&status), Some(Disabled::UserDisabled), "{key}");
                assert_eq!(status.key_source, KeySource::Saved);
                assert_eq!(status.model, "jev-1.14.0");
                assert_eq!(status.usage.unwrap().input_tokens, 1_000_000);
                let text = serde_json::to_string(&desktop_status(&control, &dirs)).unwrap();
                assert!(!text.contains(KEY) && !text.contains("ts_secret_value"));
                assert_eq!(tree(folder.path()), before);
            };
            check();
            control.save_policy(policy(true, 0.04)).unwrap();
            control
                .mutate_key(|| {
                    check();
                    Ok(())
                })
                .unwrap();
            assert!(
                control
                    .mutate_key(|| Err(super::super::DesktopError::KeyWrite))
                    .is_err()
            );
            check();
        }
    }

    #[test]
    fn desktop_status_policy_refused_key_precedes_unknown_budget() {
        let (_folder, dirs) = scratch();
        let key = Secret::new("ts_desktop_status_unique_refused").unwrap();
        secrets::save_jev_key(&dirs, &key).unwrap();
        unreadable_usage(&dirs);
        let control = super::super::DesktopControl::load(&dirs);
        control.save_policy(policy(true, 1.0)).unwrap();
        let print = super::super::fingerprint(&key);
        super::super::refused_keys(|keys| keys.push(print));
        let result = desktop_status(&control, &dirs);
        super::super::refused_keys(|keys| keys.retain(|entry| *entry != print));
        assert_eq!(reason(&result), Some(Disabled::KeyRejected));
        assert!(result.usage.is_none());
    }

    #[test]
    fn desktop_status_policy_fresh_status_creates_no_files() {
        let (folder, dirs) = scratch();
        let before = tree(folder.path());
        let control = super::super::DesktopControl::load(&dirs);
        let result = desktop_status(&control, &dirs);
        assert_eq!(tree(folder.path()), before);
        assert_eq!(reason(&result), Some(Disabled::UserDisabled));
    }

    #[test]
    fn nothing_set_up_is_disabled_for_want_of_a_key() {
        let (_folder, dirs) = scratch();
        let month = Ledger::new(&dirs)
            .file(SystemTime::now())
            .file_stem()
            .and_then(|stem| stem.to_str())
            .expect("a month")
            .to_owned();
        assert_eq!(
            serde_json::to_value(saved(&dirs)).expect("JSON"),
            json!({
                "state": "disabled",
                "reason": "no_key",
                "keySource": "saved",
                "model": "jev-1.14.0",
                "usage": {"month": month, "inputTokens": 0, "usd": 0.0, "budgetUsd": 1.0},
            })
        );
    }

    #[test]
    // spectra-scenario: jev-mcp-tools / A key and spend below the budget
    fn a_key_below_the_budget_is_enabled() {
        let (_folder, dirs) = scratch();
        save_key(&dirs);
        used(&dirs, 1_000_000);
        let status = saved(&dirs);
        let value = serde_json::to_value(&status).expect("JSON");
        assert_eq!(value["state"], "enabled");
        assert!(value.get("reason").is_none(), "{value}");
        let usage = status.usage.expect("usage");
        assert_eq!(usage.input_tokens, 1_000_000);
        assert!((usage.usd - 0.042).abs() < 1e-12, "{}", usage.usd);
    }

    #[test]
    // spectra-scenario: jev-mcp-tools / Each reason
    // spectra-scenario: jev-mcp-tools / Each reason / states and reasons
    fn each_reason_a_status_is_disabled() {
        type Setup = fn(&AppDirs);
        let damaged: Setup = |dirs| {
            std::fs::write(dirs.config.join("secrets.json"), "not json ts_secret_value")
                .expect("written");
        };
        let nothing: Setup = |_| {};
        let key_and_unreadable: Setup = |dirs| {
            save_key(dirs);
            unreadable_usage(dirs);
        };
        let key_and_spent: Setup = |dirs| {
            save_key(dirs);
            used(dirs, 30_000_000);
        };
        let rows: [(&str, Setup, Option<Disabled>, Option<u64>); 6] = [
            (
                "damaged keys file",
                damaged,
                Some(Disabled::KeyUnreadable),
                Some(0),
            ),
            ("no key", nothing, Some(Disabled::NoKey), Some(0)),
            (
                "no key, unreadable usage",
                unreadable_usage,
                Some(Disabled::NoKey),
                None,
            ),
            (
                "key, unreadable usage",
                key_and_unreadable,
                Some(Disabled::BudgetUnknown),
                None,
            ),
            (
                "key, budget spent",
                key_and_spent,
                Some(Disabled::BudgetExceeded),
                Some(30_000_000),
            ),
            ("key", save_key, None, Some(0)),
        ];
        for (case, setup, expected, tokens) in rows {
            let (_folder, dirs) = scratch();
            setup(&dirs);
            let control = super::super::DesktopControl::load(&dirs);
            control.save_policy(policy(true, 1.0)).unwrap();
            let desktop = desktop_status(&control, &dirs);
            assert_eq!(reason(&desktop), expected, "desktop: {case}");
            assert_eq!(
                desktop.usage.as_ref().map(|usage| usage.input_tokens),
                tokens,
                "desktop: {case}"
            );
            let status = saved(&dirs);
            assert_eq!(
                desktop, status,
                "desktop retains default reason order: {case}"
            );
            assert_eq!(reason(&status), expected, "{case}");
            assert_eq!(
                status.usage.as_ref().map(|usage| usage.input_tokens),
                tokens,
                "{case}"
            );
            let text = serde_json::to_string(&status).expect("JSON");
            assert!(
                !text.contains("ts_secret_value") && !text.contains(KEY),
                "{case}: {text}"
            );
        }
        let (_folder, dirs) = scratch();
        key_and_spent(&dirs);
        let spent = saved(&dirs).usage.expect("usage").usd;
        assert!((spent - 1.26).abs() < 1e-12, "{spent}");
    }

    #[test]
    fn an_environment_source_ignores_a_saved_key() {
        if std::env::var_os("CONCAT_JEV_API_KEY").is_some() {
            return;
        }
        let (_folder, dirs) = scratch();
        save_key(&dirs);
        let status = status(KeySource::Environment, &JevConfig::default(), &dirs);
        assert_eq!(reason(&status), Some(Disabled::NoKey));
        assert_eq!(status.key_source, KeySource::Environment);
    }

    #[test]
    fn a_status_writes_nothing() {
        for with_key in [false, true] {
            let (folder, dirs) = scratch();
            if with_key {
                save_key(&dirs);
            }
            let before = tree(folder.path());
            saved(&dirs);
            status(KeySource::Environment, &JevConfig::default(), &dirs);
            assert_eq!(tree(folder.path()), before, "with a key: {with_key}");
        }
    }
}
