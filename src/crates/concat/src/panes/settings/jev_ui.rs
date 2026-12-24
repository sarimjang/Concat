// SPDX-License-Identifier: AGPL-3.0-or-later
//! Native adapter. Only typed, non-secret completions enter the activity log.
use super::jev::{self, Event, Presence, Problem, State};
use concat_host::{AppDirs, jev::desktop::DesktopControl, secrets};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

#[path = "jev/check.rs"]
mod check;

pub struct Adapter {
    pub state: State,
    pub budget_raw: String,
}
impl Adapter {
    pub fn new(control: &Arc<DesktopControl>) -> Self {
        let state = State::new(control.snapshot());
        let budget_raw = state.view().budget.to_string();
        Self { state, budget_raw }
    }
    pub fn open(&mut self, control: &Arc<DesktopControl>, dirs: AppDirs) {
        self.state.open(control.snapshot());
        self.budget_raw = self.state.view().budget.to_string();
        self.read(control, dirs);
    }
    pub fn read(&mut self, control: &Arc<DesktopControl>, dirs: AppDirs) {
        let snapshot = control.snapshot();
        let Some(stamp) = self.state.read_stamp(snapshot) else {
            return;
        };
        // Independent workers: damaged or slow credential storage must not
        // prevent the local ledger projection from reaching the UI.
        self.read_usage_with(
            control,
            dirs.clone(),
            stamp,
            snapshot.policy.monthly_budget_usd,
            |job| {
                std::thread::Builder::new()
                    .name("jev-usage".into())
                    .spawn(job)
                    .map(|_| ())
                    .map_err(|_| ())
            },
        );
        if std::thread::Builder::new()
            .name("jev-presence".into())
            .spawn(move || {
                let result = catch_unwind(AssertUnwindSafe(|| secrets::load_jev_key(&dirs)))
                    .map_err(|_| Problem::Read)
                    .and_then(|r| r.map_err(|_| Problem::Read))
                    .map(|key| {
                        if key.is_some() {
                            Presence::Present
                        } else {
                            Presence::Absent
                        }
                    });
                deliver(Event::ReadFinished(stamp, result));
            })
            .is_err()
        {
            self.state.event(
                Event::ReadFinished(stamp, Err(Problem::Read)),
                control.snapshot(),
            );
        }
    }
    fn read_usage_with(
        &mut self,
        control: &Arc<DesktopControl>,
        dirs: AppDirs,
        stamp: jev::ReadStamp,
        budget: f64,
        spawn: impl FnOnce(Box<dyn FnOnce() + Send>) -> Result<(), ()>,
    ) {
        if dispatch_usage(
            stamp,
            move || concat_host::jev::read_usage(&dirs, budget),
            deliver,
            spawn,
        )
        .is_err()
        {
            self.state.event(
                Event::UsageFinished(stamp, concat_host::jev::UsageSnapshot::unknown()),
                control.snapshot(),
            );
        }
    }
    pub fn enabled(&mut self, control: &Arc<DesktopControl>, value: bool) {
        match self.state.begin_enabled(control, value) {
            Ok((op, ticket)) => {
                self.dispatch(control, op, move || ticket.run().map_err(jev::problem))
            }
            Err(error) => self
                .state
                .event(Event::InputError(error), control.snapshot()),
        }
    }
    pub fn budget(&mut self, control: &Arc<DesktopControl>, raw: String) {
        self.budget_raw = raw;
        let valid = self
            .budget_raw
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite() && *v >= 0.0);
        let Some(value) = valid else {
            self.state.event(
                Event::InputError(Problem::InvalidBudget),
                control.snapshot(),
            );
            return;
        };
        if self.state.edit_budget(value).is_err() {
            return;
        }
        match self.state.begin_budget(control) {
            Ok((op, ticket)) => {
                self.dispatch(control, op, move || ticket.run().map_err(jev::problem))
            }
            Err(error) => self
                .state
                .event(Event::InputError(error), control.snapshot()),
        }
    }
    /// Called directly from Rust's Slint callback, never through SettingsMsg.
    pub fn save_key(&mut self, control: &Arc<DesktopControl>, dirs: AppDirs, text: &str) {
        match jev::accept_key(&mut self.state, control, text) {
            Ok((op, ticket, secret)) => self.dispatch(control, op, move || {
                jev::run_key(ticket, || secrets::save_jev_key(&dirs, &secret))
            }),
            Err(error) => self
                .state
                .event(Event::InputError(error), control.snapshot()),
        }
    }
    pub fn clear(&mut self, control: &Arc<DesktopControl>, dirs: AppDirs) {
        match self.state.begin_clear(control) {
            Ok((op, ticket)) => self.dispatch(control, op, move || {
                jev::run_key(ticket, || secrets::forget_jev_key(&dirs))
            }),
            Err(error) => self
                .state
                .event(Event::InputError(error), control.snapshot()),
        }
    }
    fn dispatch(
        &mut self,
        control: &Arc<DesktopControl>,
        op: jev::Operation,
        work: impl FnOnce() -> Result<(), Problem> + Send + 'static,
    ) {
        self.dispatch_with(control, op, work, |job| {
            std::thread::Builder::new()
                .name("jev-settings".into())
                .spawn(job)
                .map(|_| ())
                .map_err(|_| ())
        });
    }
    fn dispatch_with(
        &mut self,
        control: &Arc<DesktopControl>,
        op: jev::Operation,
        work: impl FnOnce() -> Result<(), Problem> + Send + 'static,
        spawn: impl FnOnce(Box<dyn FnOnce() + Send>) -> Result<(), ()>,
    ) {
        // A failed spawn drops its closure (and the owned ticket/Secret).
        let failure = if matches!(op.action, jev::Action::SaveKey | jev::Action::ClearKey) {
            Problem::KeyWrite
        } else {
            Problem::PolicyWrite
        };
        if spawn(Box::new(move || {
            let result = catch_unwind(AssertUnwindSafe(work)).unwrap_or(Err(failure));
            deliver(Event::Finished(op, result));
        }))
        .is_err()
        {
            self.state
                .event(Event::Finished(op, Err(failure)), control.snapshot());
        }
    }
    pub fn check(&mut self, control: &Arc<DesktopControl>, dirs: AppDirs) {
        let Some((stamp, capture, work)) = self.state.begin_check(control) else {
            return;
        };
        #[cfg(all(test, not(any(target_os = "android", target_os = "ios"))))]
        let endpoint = crate::jev_routing_tests::check_endpoint();
        #[cfg(not(all(test, not(any(target_os = "android", target_os = "ios")))))]
        let endpoint: Option<String> = None;
        let spawned = check::dispatch(
            work,
            move |work| check::run(&dirs, capture, work, endpoint.as_deref()),
            move |outcome, work| {
                // Ownership extends beyond handle(), through the bridge's final
                // UI publish. Vanished UI / failed scheduling drops work too.
                crate::host::on_ui_retained(work, move |_, studio, _, _| {
                    studio.handle(crate::panes::Msg::Settings(super::SettingsMsg::JevEvent(
                        Event::CheckFinished(stamp, outcome),
                    )));
                });
            },
            |job| {
                std::thread::Builder::new()
                    .name("jev-check".into())
                    .spawn(job)
                    .map(|_| ())
                    .map_err(|_| ())
            },
        );
        if spawned.is_err() {
            self.state.event(
                Event::CheckFinished(stamp, jev::CheckOutcome::WorkerFailed),
                control.snapshot(),
            );
        }
    }
    pub fn check_enabled(&self, control: &Arc<DesktopControl>) -> bool {
        self.state.check_enabled(control)
    }
    pub fn check_status(&self) -> String {
        let view = self.state.view();
        use crate::i18n::t;
        use jev::CheckOutcome as C;
        if view.check_pending.is_some() {
            return t("settings.jevCheckPending");
        }
        // The component already shows the draft prerequisite beside the button.
        if view.key_draft_present {
            return String::new();
        }
        match view.check_outcome {
            None => t("settings.jevCheckReady"),
            Some(C::Success) => t("settings.jevCheckSuccess"),
            Some(C::KeyUnreadable) => t("settings.jevCheckKeyUnreadable"),
            Some(C::WorkerFailed) => t("settings.jevCheckWorkerFailed"),
            Some(C::UserDisabled) => t("settings.jevCheckUserDisabled"),
            Some(C::NoKey) => t("settings.jevCheckNoKey"),
            Some(C::BudgetExceeded) => t("settings.jevCheckBudgetExceeded"),
            Some(C::BudgetUnknown) => t("settings.jevCheckBudgetUnknown"),
            Some(C::Busy) => t("settings.jevCheckBusy"),
            Some(C::Offline) => t("settings.jevCheckOffline"),
            Some(C::UntrustedCertificate) => t("settings.jevCheckUntrustedCertificate"),
            Some(C::Timeout) => t("settings.jevCheckTimeout"),
            Some(C::Unauthorized) => t("settings.jevCheckUnauthorized"),
            Some(C::RateLimited) => t("settings.jevCheckRateLimited"),
            Some(C::Overloaded) => t("settings.jevCheckOverloaded"),
            Some(C::Rejected) => t("settings.jevCheckRejected"),
            Some(C::ServerError) => t("settings.jevCheckServerError"),
            Some(C::Malformed) => t("settings.jevCheckMalformed"),
        }
    }
    pub fn model(&self) -> String {
        concat_host::jev::JevConfig::default().model
    }
    pub fn usage_month(&self) -> String {
        self.state.view().usage.map_or_else(
            || crate::i18n::t("settings.jevUsageLoading"),
            |usage| usage.month,
        )
    }
    pub fn usage_tokens(&self) -> String {
        match self.state.view().usage {
            None => crate::i18n::t("settings.jevUsageLoading"),
            Some(usage) => usage.spend.map_or_else(
                || crate::i18n::t("settings.jevUsageUnknown"),
                |spend| spend.input_tokens.to_string(),
            ),
        }
    }
    pub fn usage_cost(&self) -> String {
        match self.state.view().usage {
            None => crate::i18n::t("settings.jevUsageLoading"),
            Some(usage) => usage.spend.map_or_else(
                || crate::i18n::t("settings.jevUsageUnknown"),
                |spend| {
                    // The ledger prices in nano-USD: do not erase small spend
                    // by formatting it as cents. Trim only insignificant zeros.
                    format!("{:.9}", spend.usd)
                        .trim_end_matches('0')
                        .trim_end_matches('.')
                        .to_owned()
                },
            ),
        }
    }
    pub fn usage_budget(&self) -> String {
        self.state.view().budget.to_string()
    }
    pub fn completion_matches(&self, event: &Event) -> bool {
        match event {
            Event::Finished(op, _) => self
                .state
                .view()
                .pending
                .is_some_and(|pending| pending.id == op.id),
            _ => false,
        }
    }
    pub fn status(&self) -> String {
        let view = self.state.view();
        use crate::i18n::t;
        if view.pending.is_some() {
            t("settings.jevPending")
        } else if let Some(problem) = view.problem {
            match problem {
                Problem::Read => t("settings.jevReadError"),
                Problem::InvalidBudget => t("settings.jevBudgetError"),
                Problem::InvalidKey => t("settings.jevKeyError"),
                Problem::Busy => t("settings.jevPending"),
                _ => t("settings.jevWriteError"),
            }
        } else {
            match view.outcome {
                Some(jev::Outcome::Cleared) => t("settings.jevCleared"),
                Some(jev::Outcome::Saved) => t("settings.jevSaved"),
                Some(jev::Outcome::Failed(_)) => t("settings.jevWriteError"),
                None => t("settings.jevReady"),
            }
        }
    }
}
/// The usage worker alone is injectable; credential reads and check dispatch
/// retain their existing ownership and behavior.
fn dispatch_usage(
    stamp: jev::ReadStamp,
    read: impl FnOnce() -> concat_host::jev::UsageSnapshot + Send + 'static,
    complete: impl FnOnce(Event) + Send + 'static,
    spawn: impl FnOnce(Box<dyn FnOnce() + Send>) -> Result<(), ()>,
) -> Result<(), ()> {
    spawn(Box::new(move || {
        let usage = catch_unwind(AssertUnwindSafe(read))
            .unwrap_or_else(|_| concat_host::jev::UsageSnapshot::unknown());
        complete(Event::UsageFinished(stamp, usage));
    }))
}
fn deliver(event: Event) {
    crate::host::on_ui(move |studio, _, _| {
        studio.handle(crate::panes::Msg::Settings(super::SettingsMsg::JevEvent(
            event,
        )))
    });
}

#[cfg(test)]
#[path = "jev_ui/usage_tests.rs"]
mod usage_tests;
#[cfg(test)]
mod widget_tests;

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (AppDirs, Arc<DesktopControl>, Adapter) {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "concat-jev-adapter-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        std::fs::create_dir(&root).unwrap();
        let dirs = AppDirs {
            config: root.clone(),
            data: root,
        };
        let control = Arc::new(DesktopControl::load(&dirs));
        let mut adapter = Adapter::new(&control);
        adapter.state.open(control.snapshot());
        (dirs, control, adapter)
    }
    #[test]
    fn invalid_raw_budget_never_submits_previous_valid_draft() {
        let (dirs, control, mut adapter) = fixture();
        adapter.state.edit_budget(12.0).unwrap();
        let before = control.snapshot();
        adapter.budget(&control, "not a number".into());
        assert_eq!(adapter.state.view().problem, Some(Problem::InvalidBudget));
        assert!(adapter.state.view().pending.is_none());
        assert_eq!(before.generation, control.snapshot().generation);
        std::fs::remove_dir_all(dirs.config).unwrap();
    }
    #[test]
    fn failed_dispatch_drops_owned_key_ticket_and_clears_busy() {
        let (dirs, control, mut adapter) = fixture();
        let reset = adapter.state.view().draft_reset;
        let (op, ticket, secret) =
            jev::accept_key(&mut adapter.state, &control, "fake-test-key").unwrap();
        adapter.dispatch_with(
            &control,
            op,
            move || {
                jev::run_key(ticket, || {
                    drop(secret);
                    Ok::<_, ()>(())
                })
            },
            |job| {
                drop(job);
                Err(())
            },
        );
        let view = adapter.state.view();
        assert!(view.pending.is_none());
        assert!(view.draft_reset > reset);
        assert_eq!(view.problem, Some(Problem::KeyWrite));
        assert!(control.snapshot().failure_latched);
        assert!(!dirs.config.join("secrets.json").exists());
        std::fs::remove_dir_all(dirs.config).unwrap();
    }
    #[test]
    fn readonly_presence_error_is_unknown_and_does_not_change_policy() {
        let (dirs, control, mut adapter) = fixture();
        let before = control.snapshot();
        let stamp = adapter.state.read_stamp(before).unwrap();
        adapter.state.event(
            Event::ReadFinished(stamp, Err(Problem::Read)),
            control.snapshot(),
        );
        assert_eq!(adapter.state.view().presence, Presence::Unknown);
        assert_eq!(adapter.state.view().problem, Some(Problem::Read));
        assert_eq!(control.snapshot().generation, before.generation);
        assert_eq!(control.snapshot().policy, before.policy);
        std::fs::remove_dir_all(dirs.config).unwrap();
    }
    #[test]
    fn draft_hint_is_not_duplicated_in_check_status() {
        let (dirs, control, mut adapter) = fixture();
        adapter
            .state
            .event(Event::DraftPresent(true), control.snapshot());
        assert!(!adapter.check_enabled(&control));
        assert!(adapter.check_status().is_empty());
        std::fs::remove_dir_all(dirs.config).unwrap();
    }
    #[test]
    fn ignored_completion_does_not_request_another_presence_read() {
        let (dirs, control, mut adapter) = fixture();
        let (op, ticket) = adapter.state.begin_enabled(&control, true).unwrap();
        let mut stale = op;
        stale.id += 1;
        assert!(!adapter.completion_matches(&Event::Finished(stale, Ok(()))));
        assert!(adapter.completion_matches(&Event::Finished(op, Ok(()))));
        drop(ticket);
        adapter.state.event(
            Event::Finished(op, Err(Problem::PolicyWrite)),
            control.snapshot(),
        );
        assert!(!adapter.completion_matches(&Event::Finished(op, Ok(()))));
        std::fs::remove_dir_all(dirs.config).unwrap();
    }
    #[test]
    fn restart_notice_shipped_copy_matches_the_visible_settings_binding() {
        // Read the actual shipped catalogue, not a duplicate test-only locale.
        // Exact copy protects all four lifecycle promises in both languages.
        for (code, expected) in [
            (
                "en",
                "A policy-load or accepted settings-change failure blocks AI requests in this process. This failure-disable is not saved. Restart reloads the policy on disk and may restore the last saved enabled state; a corrupt policy stays disabled. Successfully saving a valid policy clears the failure. Restart other Concat processes to apply changes there.",
            ),
            (
                "zh-TW",
                "載入政策或已接受的設定變更失敗時，本程序會封鎖 AI 請求；此失敗停用狀態不會儲存。重新啟動會重新載入磁碟上的政策，可能恢復上次儲存的啟用狀態；政策損毀時仍會停用。成功儲存有效政策可解除失敗狀態。其他 Concat 程序需重新啟動才會套用變更。",
            ),
        ] {
            let (_, json) = crate::i18n::BUILT_IN
                .iter()
                .find(|(locale, _)| *locale == code)
                .unwrap();
            let catalog: serde_json::Value = serde_json::from_str(json).unwrap();
            assert_eq!(
                catalog["settings.jevRestart"].as_str(),
                Some(expected),
                "{code}"
            );
        }
        // Pin the actual conditional Text binding inside JevSettings and its
        // caller, rather than merely finding the translation key somewhere.
        let component = include_str!("../../../ui/dialogs/jev-settings.slint")
            .split_once("export component JevSettings inherits VerticalLayout {")
            .unwrap()
            .1;
        assert!(component.contains("if root.restart: Text { text: I18n.t(\"settings.jevRestart\"); color: Theme.fg-dim; wrap: word-wrap; }"));
        let settings = include_str!("../../../ui/dialogs/settings.slint");
        let instance = settings
            .split_once("if root.data.open && root.data.tab == 8 && !root.phone: JevSettings {")
            .unwrap()
            .1
            .split_once('}')
            .unwrap()
            .0;
        assert!(instance.contains("restart: root.data.jev-restart;"));
    }
    #[test]
    fn logged_events_and_projection_have_no_key_payload() {
        let text = include_str!("../settings.rs");
        let enum_body = text
            .split("pub enum SettingsMsg {")
            .nth(1)
            .unwrap()
            .split("/// The Version page's index")
            .next()
            .unwrap();
        assert!(!enum_body.contains("JevSaveKey"));
        assert!(!enum_body.contains("JevBudget"));
        assert!(enum_body.contains("JevEvent(jev::Event)"));
        let projection = include_str!("jev.rs")
            .split("pub struct View {")
            .nth(1)
            .unwrap()
            .split('}')
            .next()
            .unwrap();
        assert!(!projection.contains("String"));
        assert!(!projection.contains("Secret"));
    }
}
