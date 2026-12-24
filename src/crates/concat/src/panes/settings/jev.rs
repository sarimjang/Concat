// SPDX-License-Identifier: AGPL-3.0-or-later
//! Pure settings lifecycle. No I/O, worker spawning, or native UI here.
//! Key text belongs exclusively to Slint's local draft. Its reset counter must
//! reset Field's draft/kept/history and reveal state, not merely external value.

use concat_host::jev::desktop::{
    DesktopControl, DesktopError, DesktopSnapshot, KeyMutation, PolicyMutation,
};
use concat_host::secrets::Secret;
use serde::Serialize;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Presence {
    Unknown,
    Absent,
    Present,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Problem {
    Read,
    InvalidBudget,
    InvalidKey,
    PolicyWrite,
    KeyWrite,
    Busy,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Outcome {
    Saved,
    Cleared,
    Failed(Problem),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Action {
    Enabled,
    Budget,
    SaveKey,
    ClearKey,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Operation {
    pub id: u64,
    pub epoch: u64,
    pub generation: u64,
    pub action: Action,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadStamp {
    pub epoch: u64,
    pub generation: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct CheckStamp {
    pub id: u64,
    pub epoch: u64,
    pub generation: u64,
}

/// Closed, payload-free vocabulary: never log server bodies or model names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum CheckOutcome {
    Success,
    KeyUnreadable,
    WorkerFailed,
    UserDisabled,
    NoKey,
    BudgetExceeded,
    BudgetUnknown,
    Busy,
    Offline,
    UntrustedCertificate,
    Timeout,
    Unauthorized,
    RateLimited,
    Overloaded,
    Rejected,
    ServerError,
    Malformed,
}
impl CheckOutcome {
    pub fn from_unavailable(error: concat_host::jev::Unavailable) -> Self {
        use concat_host::jev::Unavailable as U;
        match error {
            U::UserDisabled => Self::UserDisabled,
            U::NoKey => Self::NoKey,
            U::BudgetExceeded { .. } => Self::BudgetExceeded,
            U::BudgetUnknown => Self::BudgetUnknown,
            U::Busy => Self::Busy,
            U::Offline => Self::Offline,
            U::UntrustedCertificate => Self::UntrustedCertificate,
            U::Timeout => Self::Timeout,
            U::Unauthorized => Self::Unauthorized,
            U::RateLimited => Self::RateLimited,
            U::Overloaded => Self::Overloaded,
            U::Rejected { .. } => Self::Rejected,
            U::ServerError { .. } => Self::ServerError,
            U::Malformed => Self::Malformed,
        }
    }
    pub fn translation_key(self) -> &'static str {
        match self {
            Self::Success => "settings.jevCheckSuccess",
            Self::KeyUnreadable => "settings.jevCheckKeyUnreadable",
            Self::WorkerFailed => "settings.jevCheckWorkerFailed",
            Self::UserDisabled => "settings.jevCheckUserDisabled",
            Self::NoKey => "settings.jevCheckNoKey",
            Self::BudgetExceeded => "settings.jevCheckBudgetExceeded",
            Self::BudgetUnknown => "settings.jevCheckBudgetUnknown",
            Self::Busy => "settings.jevCheckBusy",
            Self::Offline => "settings.jevCheckOffline",
            Self::UntrustedCertificate => "settings.jevCheckUntrustedCertificate",
            Self::Timeout => "settings.jevCheckTimeout",
            Self::Unauthorized => "settings.jevCheckUnauthorized",
            Self::RateLimited => "settings.jevCheckRateLimited",
            Self::Overloaded => "settings.jevCheckOverloaded",
            Self::Rejected => "settings.jevCheckRejected",
            Self::ServerError => "settings.jevCheckServerError",
            Self::Malformed => "settings.jevCheckMalformed",
        }
    }
}

/// Serializable non-secret projection; no saved credential or replacement text.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct View {
    pub open: bool,
    pub epoch: u64,
    pub enabled: bool,
    pub budget: f64,
    pub budget_draft: f64,
    pub key_draft_present: bool,
    pub presence: Presence,
    pub usage: Option<concat_host::jev::UsageSnapshot>,
    pub pending: Option<Operation>,
    pub check_pending: Option<CheckStamp>,
    pub check_outcome: Option<CheckOutcome>,
    pub problem: Option<Problem>,
    pub outcome: Option<Outcome>,
    pub failure_latched: bool,
    pub draft_reset: u64,
}

/// Only this non-secret message type may later enter Debug-logged SettingsMsg.
#[derive(Clone, Debug)]
pub enum Event {
    DraftPresent(bool),
    /// Display validation feedback separately from a rejected budget edit.
    InputError(Problem),
    ReadFinished(ReadStamp, Result<Presence, Problem>),
    UsageFinished(ReadStamp, concat_host::jev::UsageSnapshot),
    Finished(Operation, Result<(), Problem>),
    CheckFinished(CheckStamp, CheckOutcome),
}

pub struct State {
    view: View,
    next_id: u64,
}
impl State {
    pub fn new(snapshot: DesktopSnapshot) -> Self {
        Self {
            view: View {
                open: false,
                epoch: 0,
                enabled: snapshot.policy.enabled,
                budget: snapshot.policy.monthly_budget_usd,
                budget_draft: snapshot.policy.monthly_budget_usd,
                key_draft_present: false,
                presence: Presence::Unknown,
                usage: None,
                pending: None,
                check_pending: None,
                check_outcome: None,
                problem: snapshot.error.map(problem),
                outcome: None,
                failure_latched: snapshot.failure_latched,
                draft_reset: 0,
            },
            next_id: 0,
        }
    }
    pub fn view(&self) -> View {
        self.view.clone()
    }
    fn check_available(&self) -> bool {
        self.view.open
            && !self.view.key_draft_present
            && self.view.pending.is_none()
            && self.view.check_pending.is_none()
    }
    pub fn check_enabled(&self, control: &Arc<DesktopControl>) -> bool {
        // The local pending stamp survives sheet close/reopen. Do not reserve
        // here: completion is published while its work is still retained, so a
        // slot probe would leave the freshly published button disabled forever.
        // begin_check performs the authoritative, global atomic reservation.
        self.check_available() && control.capture().is_ok()
    }
    pub fn begin_check(
        &mut self,
        control: &Arc<DesktopControl>,
    ) -> Option<(
        CheckStamp,
        concat_host::jev::desktop::DesktopCapture,
        concat_host::jev::desktop::DesktopWork,
    )> {
        if !self.check_available() {
            return None;
        }
        let capture = control.capture().ok()?;
        let work = capture.reserve_check().ok()?;
        self.next_id = self
            .next_id
            .checked_add(1)
            .expect("operation identity exhausted");
        let stamp = CheckStamp {
            id: self.next_id,
            epoch: self.view.epoch,
            generation: capture.generation(),
        };
        self.view.check_pending = Some(stamp);
        self.view.check_outcome = None;
        Some((stamp, capture, work))
    }
    pub fn open(&mut self, snapshot: DesktopSnapshot) -> ReadStamp {
        self.view.epoch = self
            .view
            .epoch
            .checked_add(1)
            .expect("sheet epoch exhausted");
        self.view.open = true;
        self.sync(snapshot);
        self.view.budget_draft = self.view.budget;
        self.view.presence = Presence::Unknown;
        self.view.usage = None;
        self.view.check_outcome = None;
        self.view.problem = snapshot.error.map(problem);
        self.view.outcome = None;
        self.reset_draft();
        ReadStamp {
            epoch: self.view.epoch,
            generation: snapshot.generation,
        }
    }
    /// Schedule a fresh read after mutation completion without reopening the
    /// sheet or disturbing a new local draft. Execute that read off-thread.
    pub fn read_stamp(&self, snapshot: DesktopSnapshot) -> Option<ReadStamp> {
        (self.view.open && self.view.pending.is_none() && !snapshot.mutation_pending).then_some(
            ReadStamp {
                epoch: self.view.epoch,
                generation: snapshot.generation,
            },
        )
    }
    pub fn close(&mut self) {
        self.view.open = false;
        self.reset_draft();
        self.view.problem = None;
        self.view.outcome = None;
        self.view.check_outcome = None;
        // Accepted operations and checks remain owned until completion, even hidden.
    }
    pub fn edit_budget(&mut self, budget: f64) -> Result<(), Problem> {
        if !budget.is_finite() || budget < 0.0 {
            return Err(Problem::InvalidBudget);
        }
        self.view.budget_draft = budget;
        Ok(())
    }
    pub fn event(&mut self, event: Event, snapshot: DesktopSnapshot) {
        match event {
            Event::DraftPresent(present) if self.view.open => self.view.key_draft_present = present,
            Event::InputError(error) if self.view.open && self.view.pending.is_none() => {
                self.view.problem = Some(error);
                self.view.outcome = None;
            }
            Event::ReadFinished(stamp, result)
                if self.view.open
                    && stamp.epoch == self.view.epoch
                    && stamp.generation == snapshot.generation
                    && !snapshot.mutation_pending
                    && self.view.pending.is_none() =>
            {
                self.sync(snapshot);
                // Housekeeping must not erase a newer input/mutation error.
                let replace_problem = matches!(self.view.problem, None | Some(Problem::Read));
                match result {
                    Ok(presence) => {
                        self.view.presence = presence;
                        if replace_problem {
                            self.view.problem = snapshot.error.map(problem);
                        }
                    }
                    Err(_) => {
                        self.view.presence = Presence::Unknown;
                        if replace_problem {
                            self.view.problem = Some(Problem::Read);
                        }
                    }
                }
            }
            Event::UsageFinished(stamp, usage)
                if self.view.open
                    && stamp.epoch == self.view.epoch
                    && stamp.generation == snapshot.generation
                    && !snapshot.mutation_pending
                    && self.view.pending.is_none() =>
            {
                self.sync(snapshot);
                self.view.usage = Some(usage);
                // Usage and key presence are independent housekeeping reads;
                // neither usage success nor failure replaces action feedback.
            }
            Event::CheckFinished(stamp, outcome) => {
                // Full identity comparison prevents a forged/late completion from
                // clearing ownership or replacing a newer result.
                if self.view.check_pending != Some(stamp) {
                    return;
                }
                self.view.check_pending = None;
                if self.view.open
                    && stamp.epoch == self.view.epoch
                    && stamp.generation == snapshot.generation
                    && !snapshot.mutation_pending
                {
                    self.view.check_outcome = Some(outcome);
                }
            }
            Event::Finished(op, result) => {
                let Some(accepted) = self.view.pending.filter(|pending| pending.id == op.id) else {
                    return;
                };
                self.view.pending = None;
                self.sync(snapshot);
                if !self.view.open
                    || accepted.epoch != self.view.epoch
                    || accepted.generation != snapshot.generation
                {
                    return;
                }
                let key = matches!(accepted.action, Action::SaveKey | Action::ClearKey);
                if key {
                    self.reset_draft();
                }
                match result {
                    Ok(()) => {
                        self.view.problem = None;
                        self.view.outcome = Some(if accepted.action == Action::ClearKey {
                            Outcome::Cleared
                        } else {
                            Outcome::Saved
                        });
                        if key {
                            self.view.presence = if accepted.action == Action::ClearKey {
                                Presence::Absent
                            } else {
                                Presence::Present
                            };
                        }
                    }
                    Err(error) => {
                        self.view.problem = Some(error);
                        self.view.outcome = Some(Outcome::Failed(error));
                        if key {
                            self.view.presence = Presence::Unknown;
                        }
                    }
                }
            }
            _ => {}
        }
    }
    pub fn begin_enabled(
        &mut self,
        control: &Arc<DesktopControl>,
        enabled: bool,
    ) -> Result<(Operation, PolicyMutation), Problem> {
        self.available()?;
        let ticket = control
            .begin_enabled(enabled)
            .map_err(|error| self.refused(error, control.snapshot()))?;
        let op = self.accept(Action::Enabled, ticket.generation(), control.snapshot());
        Ok((op, ticket))
    }
    pub fn begin_budget(
        &mut self,
        control: &Arc<DesktopControl>,
    ) -> Result<(Operation, PolicyMutation), Problem> {
        self.available()?;
        let ticket = control
            .begin_budget(self.view.budget_draft)
            .map_err(|error| self.refused(error, control.snapshot()))?;
        let op = self.accept(Action::Budget, ticket.generation(), control.snapshot());
        Ok((op, ticket))
    }
    pub fn begin_clear(
        &mut self,
        control: &Arc<DesktopControl>,
    ) -> Result<(Operation, KeyMutation), Problem> {
        self.available()?;
        let ticket = control
            .begin_key()
            .map_err(|error| self.refused(error, control.snapshot()))?;
        let op = self.accept(Action::ClearKey, ticket.generation(), control.snapshot());
        self.reset_draft();
        Ok((op, ticket))
    }
    fn available(&self) -> Result<(), Problem> {
        if self.view.pending.is_some() {
            Err(Problem::Busy)
        } else {
            Ok(())
        }
    }
    fn sync(&mut self, snapshot: DesktopSnapshot) {
        self.view.enabled = snapshot.policy.enabled;
        self.view.budget = snapshot.policy.monthly_budget_usd;
        self.view.failure_latched = snapshot.failure_latched;
    }
    fn reset_draft(&mut self) {
        self.view.key_draft_present = false;
        self.view.draft_reset = self
            .view
            .draft_reset
            .checked_add(1)
            .expect("draft reset exhausted");
    }
    fn accept(&mut self, action: Action, generation: u64, snapshot: DesktopSnapshot) -> Operation {
        self.next_id = self
            .next_id
            .checked_add(1)
            .expect("operation identity exhausted");
        let op = Operation {
            id: self.next_id,
            epoch: self.view.epoch,
            generation,
            action,
        };
        self.view.pending = Some(op);
        // Mutation invalidates display, not the old worker's reservation.
        self.view.check_outcome = None;
        self.view.problem = None;
        self.view.outcome = None;
        if matches!(action, Action::SaveKey | Action::ClearKey) {
            self.view.presence = Presence::Unknown;
        }
        self.sync(snapshot);
        op
    }
    fn refused(&mut self, error: DesktopError, snapshot: DesktopSnapshot) -> Problem {
        let error = problem(error);
        if !matches!(error, Problem::Busy | Problem::InvalidBudget) {
            self.sync(snapshot);
            self.view.problem = Some(error);
            self.view.outcome = Some(Outcome::Failed(error));
        }
        error
    }
}

/// Direct callback boundary, NOT a raw-String SettingsMsg variant. The future
/// worker owns Secret and KeyMutation; drop on dispatch failure must fail closed.
pub fn accept_key(
    state: &mut State,
    control: &Arc<DesktopControl>,
    text: &str,
) -> Result<(Operation, KeyMutation, Secret), Problem> {
    // Every submission discards local sensitive input, even a refused one;
    // this does not alter an already accepted operation's identity or status.
    state.reset_draft();
    state.available()?;
    // Claim before validation so even rejected explicit key replacement closes
    // admission. Busy refusal must leave the already accepted operation intact.
    let ticket = control
        .begin_key()
        .map_err(|error| state.refused(error, control.snapshot()))?;
    let op = state.accept(Action::SaveKey, ticket.generation(), control.snapshot());
    match Secret::new(text) {
        Ok(secret) => Ok((op, ticket, secret)),
        Err(_) => {
            drop(ticket);
            state.event(
                Event::Finished(op, Err(Problem::InvalidKey)),
                control.snapshot(),
            );
            Err(Problem::InvalidKey)
        }
    }
}

/// Worker adapter contract: arbitrary private callback errors never escape.
/// Invoke off the UI thread; the callback owns any Secret needed for the write.
pub fn run_key<E>(
    ticket: KeyMutation,
    write: impl FnOnce() -> Result<(), E>,
) -> Result<(), Problem> {
    ticket
        .run(|| write().map_err(|_| DesktopError::KeyWrite))
        .map_err(|_| Problem::KeyWrite)
}

/// Stable categories for policy-worker results; never forward error strings.
pub fn problem(error: DesktopError) -> Problem {
    match error {
        DesktopError::InvalidPolicy | DesktopError::Read => Problem::Read,
        DesktopError::Write | DesktopError::GenerationExhausted => Problem::PolicyWrite,
        DesktopError::KeyWrite => Problem::KeyWrite,
        DesktopError::InvalidBudget => Problem::InvalidBudget,
        DesktopError::Busy => Problem::Busy,
    }
}

#[cfg(test)]
mod tests;
