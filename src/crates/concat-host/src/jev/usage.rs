// SPDX-License-Identifier: AGPL-3.0-or-later
//! Read-only, credential-independent local usage projection.
use super::Spend;
use crate::AppDirs;

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct UsageSnapshot {
    pub month: String,
    pub spend: Option<Spend>,
}

impl UsageSnapshot {
    /// A terminal reader failure still has a known UTC month. No file or
    /// credential access is needed to produce this projection.
    pub fn unknown() -> Self {
        Self {
            month: super::ledger::month(std::time::SystemTime::now()),
            spend: None,
        }
    }
}

/// Reads only the local ledger, with one timestamp for its path and month.
/// A missing file means zero; an unreadable file preserves the month but
/// leaves spend unknown. Neither credentials nor a client are needed.
pub fn read_usage(dirs: &AppDirs, budget: f64) -> UsageSnapshot {
    read_usage_at(dirs, budget, std::time::SystemTime::now())
}

fn read_usage_at(dirs: &AppDirs, budget: f64, now: std::time::SystemTime) -> UsageSnapshot {
    UsageSnapshot {
        month: super::ledger::month(now),
        spend: super::month_spend_at(&super::ledger::Ledger::new(dirs), budget, now).ok(),
    }
}

#[cfg(test)]
mod tests {
    use super::super::ledger::{self, Ledger};
    use super::*;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    fn fixture_time() -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(1_767_225_600)
    }

    #[test]
    fn usage_unknown_has_current_utc_month_without_a_ledger() {
        let before = ledger::month(SystemTime::now());
        let usage = UsageSnapshot::unknown();
        let after = ledger::month(SystemTime::now());
        assert!(usage.month == before || usage.month == after);
        assert!(usage.spend.is_none());
    }

    #[test]
    fn usage_known_spend_is_readonly_and_independent_of_damaged_key() {
        let root = tempfile::tempdir().unwrap();
        let dirs = AppDirs::under(root.path());
        let now = fixture_time();
        let ledger = Ledger::new(&dirs);
        ledger.record(now, "jev-1.14.0", 1_000_001).unwrap();
        std::fs::create_dir_all(&dirs.config).unwrap();
        let secret_file = dirs.config.join("secrets.json");
        std::fs::write(&secret_file, "invalid fake credentials file").unwrap();
        let before = std::fs::read(ledger.file(now)).unwrap();
        let usage = read_usage_at(&dirs, 7.25, now);
        assert_eq!(usage.month, ledger::month(now));
        let spend = usage.spend.unwrap();
        assert_eq!(spend.month, usage.month);
        assert_eq!(spend.input_tokens, 1_000_001);
        assert!((spend.usd - 0.042000042).abs() < 1e-12);
        assert_eq!(spend.budget_usd, 7.25);
        assert_eq!(std::fs::read(ledger.file(now)).unwrap(), before);
        assert_eq!(
            std::fs::read_to_string(secret_file).unwrap(),
            "invalid fake credentials file"
        );
        assert!(!dirs.config.join("jev-policy.json").exists());
    }

    #[test]
    fn usage_preserves_existing_nano_usd_pricing() {
        for (tokens, expected) in [(1, 0.000000042), (1_000_000, 0.042)] {
            let root = tempfile::tempdir().unwrap();
            let dirs = AppDirs::under(root.path());
            let now = fixture_time();
            Ledger::new(&dirs)
                .record(now, "jev-1.14.0", tokens)
                .unwrap();
            let spend = read_usage_at(&dirs, 1.0, now).spend.unwrap();
            assert_eq!(spend.input_tokens, tokens);
            assert_eq!(spend.usd, expected);
        }
    }

    #[test]
    fn usage_missing_ledger_is_known_zero_without_creating_files() {
        let root = tempfile::tempdir().unwrap();
        let dirs = AppDirs::under(root.path());
        let now = fixture_time();
        let usage = read_usage_at(&dirs, 0.0, now);
        assert_eq!(usage.month, ledger::month(now));
        let spend = usage.spend.unwrap();
        assert_eq!(spend.input_tokens, 0);
        assert_eq!(spend.usd, 0.0);
        assert_eq!(spend.budget_usd, 0.0);
        assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 0);
    }

    #[test]
    fn usage_unknown_preserves_saved_budget_key_and_policy_generation() {
        let root = tempfile::tempdir().unwrap();
        let dirs = AppDirs::under(root.path());
        let control = super::super::DesktopControl::load(&dirs);
        control
            .save_policy(super::super::DesktopPolicy {
                enabled: true,
                monthly_budget_usd: 7.25,
            })
            .unwrap();
        let key = crate::secrets::Secret::new("ts_fake_unknown_usage_key").unwrap();
        crate::secrets::save_jev_key(&dirs, &key).unwrap();
        let before = control.snapshot();
        let policy_bytes = std::fs::read(dirs.config.join("jev-policy.json")).unwrap();
        let key_bytes = std::fs::read(dirs.config.join("secrets.json")).unwrap();
        let now = fixture_time();
        let file = Ledger::new(&dirs).file(now);
        std::fs::create_dir_all(&file).unwrap();
        for _ in 0..2 {
            let usage = read_usage_at(&dirs, before.policy.monthly_budget_usd, now);
            assert!(usage.spend.is_none(), "unreadable is not a zero estimate");
            assert_eq!(usage.month, ledger::month(now));
            assert_eq!(control.snapshot(), before);
            assert_eq!(control.snapshot().policy.monthly_budget_usd, 7.25);
            assert_eq!(
                std::fs::read(dirs.config.join("jev-policy.json")).unwrap(),
                policy_bytes
            );
            assert_eq!(
                std::fs::read(dirs.config.join("secrets.json")).unwrap(),
                key_bytes
            );
            assert!(
                !serde_json::to_string(&usage)
                    .unwrap()
                    .contains(key.expose())
            );
        }
        assert!(file.is_dir());
        assert_eq!(std::fs::read_dir(file).unwrap().count(), 0);
        // This reader has no transport/client input. UI budget display and a global
        // network-attempt observer are outside this component; do not annotate full THEN.
    }

    #[test]
    fn usage_unreadable_ledger_keeps_utc_month_and_does_not_repair_it() {
        let root = tempfile::tempdir().unwrap();
        let dirs = AppDirs::under(root.path());
        let now = fixture_time();
        let file = Ledger::new(&dirs).file(now);
        // A directory at the file path is reliably unreadable as a ledger,
        // including when tests run as root. Malformed TSV lines are skipped
        // by the existing ledger contract, not redefined as corruption here.
        std::fs::create_dir_all(&file).unwrap();
        let usage = read_usage_at(&dirs, 7.25, now);
        assert_eq!(usage.month, ledger::month(now));
        assert!(usage.spend.is_none());
        assert!(file.is_dir());
        assert_eq!(std::fs::read_dir(file).unwrap().count(), 0);
        assert!(!dirs.config.join("secrets.json").exists());
    }
}
