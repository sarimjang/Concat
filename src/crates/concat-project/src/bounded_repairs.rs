// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! One bounded repair after a failed render check, then re-verification
//! under the same plan. Nothing here edits a project or publishes.

use crate::render_checks::{Finding, Report, Status};

/// Plan and thresholds a repair is verified against: the same key must
/// come back for re-verification.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanKey {
    /// Caller-chosen identity of the check plan.
    pub id: String,
    /// Plan revision, shared with the report.
    pub version: u32,
    /// Pixel tolerance the plan checks with.
    pub tolerance: u8,
}

/// The before report, kept as it was; it is never recomputed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    /// Plan and thresholds the report came from.
    pub plan: PlanKey,
    /// Project version at diagnosis.
    pub project_version: u32,
    /// Identity of the checked output.
    pub report_id: String,
    /// Localized findings, in report order.
    pub findings: Vec<Finding>,
}

impl Snapshot {
    /// Most severe finding status, `Matched` when there is none.
    pub fn status(&self) -> Status {
        self.findings
            .iter()
            .map(|finding| finding.status)
            .max()
            .unwrap_or_default()
    }
}

/// What a kept version is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VersionKind {
    /// The original, before any repair.
    Before,
    /// A repaired version that did not pass re-verification.
    Failed,
    /// The one version that passed.
    Accepted,
}

/// One kept version with the report it was checked by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VersionRecord {
    /// Before, failed or accepted.
    pub kind: VersionKind,
    /// Kept report snapshot.
    pub snapshot: Snapshot,
}

/// A proposed repair of one finding, with the facts that make it certain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Repair {
    /// The one problem to fix.
    pub problem: Finding,
    /// The fix is authorised.
    pub authorised: bool,
    /// The fix is deterministic.
    pub deterministic: bool,
    /// The problem can be reproduced.
    pub reproducible: bool,
    /// There is a single solution.
    pub unique: bool,
    /// How many equivalent fixes exist.
    pub equivalent_fixes: usize,
    /// The target is ambiguous.
    pub target_ambiguous: bool,
    /// Only a diagnostic guess supports this, never a certain problem.
    pub diagnostic_guess_only: bool,
    /// The fix would cover the operation result.
    pub hides_result: bool,
    /// The fix would cover a consent option.
    pub hides_consent: bool,
    /// The fix stays in the problem's region and adjacent cut points.
    pub within_region: bool,
}

impl Repair {
    /// A certain, authorised proposal for `problem`; callers turn the
    /// facts that do not hold.
    pub fn for_problem(problem: Finding) -> Self {
        Self {
            problem,
            authorised: true,
            deterministic: true,
            reproducible: true,
            unique: true,
            equivalent_fixes: 1,
            target_ambiguous: false,
            diagnostic_guess_only: false,
            hides_result: false,
            hides_consent: false,
            within_region: true,
        }
    }
}

/// The one repair a flow may make, still to be re-verified.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ticket {
    /// Flow the ticket belongs to.
    pub flow_id: String,
    /// Attempt number within the flow.
    pub serial: u64,
    /// Problem the repair addresses.
    pub problem: Finding,
    /// Project version at diagnosis.
    pub version: u32,
    /// Plan and thresholds to re-verify with.
    pub plan: PlanKey,
}

/// Why a repair or its acceptance is refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The flow already used its one repair, failed or not.
    Exhausted,
    /// The flow was handed over and takes no further repair.
    HandedOver,
    /// Evidence or project version changed since diagnosis.
    VersionChanged {
        /// Version at diagnosis.
        expected: u32,
        /// Version supplied now.
        found: u32,
    },
    /// Re-verification was not asked for under the diagnosis plan.
    PlanChanged,
    /// A privacy check is blocked; only a person may proceed.
    PrivacyBlocked,
    /// The problem is absent from, or already matched in, the before report.
    NoProblem,
    /// The problem is not certain: unchecked, nondeterministic or not
    /// reproducible.
    NotCertain,
    /// Only a diagnostic guess exists; a guess never triggers a repair.
    SpeculativeOnly,
    /// The fix is not authorised.
    NotAuthorised,
    /// Several equivalent fixes, or an ambiguous target.
    AmbiguousFix,
    /// The fix leaves the problem's region and adjacent cut points.
    OutsideRegion,
    /// The fix would hide the operation result or a consent option.
    HidesProtected,
    /// The ticket is not the flow's outstanding repair.
    StaleTicket,
    /// An accepted version already stands.
    AlreadyAccepted,
}

/// What re-verification decided.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Original problem gone and nothing new wrong: accepted.
    Accepted {
        /// Identity of the accepted report.
        report_id: String,
    },
    /// Not accepted; the failed version is kept and the flow handed over.
    Failed {
        /// Identity of the failed report.
        report_id: String,
        /// The original problem is still there.
        original_remains: bool,
        /// Findings the before report did not have.
        new_findings: Vec<Finding>,
    },
}

/// One verification flow, keyed by the caller. The caller keeps one
/// `Flow` across later reviews and versions: nothing here resets the
/// repair count, so neither a new review nor a new version grants another.
#[derive(Debug)]
pub struct Flow {
    flow_id: String,
    used: bool,
    handed_over: bool,
    versions: Vec<VersionRecord>,
    outstanding: Option<u64>,
    issued: Option<Ticket>,
    next_serial: u64,
    recorded: Option<(Ticket, String, Outcome)>,
}

impl Flow {
    /// Opens a flow at `project_version` under `plan`, keeping `before`
    /// as the original.
    pub fn open(
        flow_id: impl Into<String>,
        project_version: u32,
        plan: PlanKey,
        before: &Report,
    ) -> Self {
        let snapshot = Snapshot {
            plan,
            project_version,
            report_id: before.id.clone(),
            findings: before.findings.clone(),
        };
        Self {
            flow_id: flow_id.into(),
            used: false,
            handed_over: false,
            versions: vec![VersionRecord {
                kind: VersionKind::Before,
                snapshot,
            }],
            outstanding: None,
            issued: None,
            next_serial: 1,
            recorded: None,
        }
    }

    /// Caller-chosen key of this flow.
    pub fn flow_id(&self) -> &str {
        &self.flow_id
    }

    /// Whether the one repair has been used, a failed repair included.
    pub fn repair_used(&self) -> bool {
        self.used
    }

    /// Whether the flow was handed to a person.
    pub fn handed_over(&self) -> bool {
        self.handed_over
    }

    /// The original version, as diagnosed.
    pub fn before(&self) -> &Snapshot {
        &self.versions[0].snapshot
    }

    /// Every kept version, oldest first: the before, each failure, and at
    /// most one accepted.
    pub fn versions(&self) -> &[VersionRecord] {
        &self.versions
    }

    /// The accepted version, when one was recorded. A failed version is
    /// never presented as accepted.
    pub fn accepted(&self) -> Option<&VersionRecord> {
        self.versions
            .iter()
            .find(|record| record.kind == VersionKind::Accepted)
    }

    /// Asks for the flow's one repair of a certain problem.
    ///
    /// # Errors
    ///
    /// Returns the first refusal that applies; a refused repair that was
    /// never made does not spend the attempt, except that an exhausted or
    /// handed-over flow stays closed.
    pub fn request_repair(
        &mut self,
        at_version: u32,
        plan: &PlanKey,
        repair: &Repair,
    ) -> Result<Ticket, Refusal> {
        if self.used {
            return Err(Refusal::Exhausted);
        }
        if self.handed_over {
            return Err(Refusal::HandedOver);
        }
        let before = &self.versions[0].snapshot;
        // Privacy outranks every other question, including the caption
        // problem waiting behind it.
        if before.findings.iter().any(|f| f.status == Status::Blocked) {
            self.handed_over = true;
            return Err(Refusal::PrivacyBlocked);
        }
        if at_version != before.project_version {
            return Err(Refusal::VersionChanged {
                expected: before.project_version,
                found: at_version,
            });
        }
        if *plan != before.plan {
            return Err(Refusal::PlanChanged);
        }
        let problem = before.findings.iter().find(|f| {
            f.lane == repair.problem.lane
                && f.frame == repair.problem.frame
                && f.check == repair.problem.check
        });
        let refusal = match problem {
            None => Some(Refusal::NoProblem),
            Some(found) if found.status == Status::Matched => Some(Refusal::NoProblem),
            Some(found) if found.status != Status::Failed => Some(Refusal::NotCertain),
            Some(_) if repair.diagnostic_guess_only => Some(Refusal::SpeculativeOnly),
            Some(_) if !repair.authorised => Some(Refusal::NotAuthorised),
            Some(_) if !repair.deterministic || !repair.reproducible => Some(Refusal::NotCertain),
            Some(_)
                if !repair.unique || repair.equivalent_fixes != 1 || repair.target_ambiguous =>
            {
                Some(Refusal::AmbiguousFix)
            }
            Some(_) if repair.hides_result || repair.hides_consent => Some(Refusal::HidesProtected),
            Some(_) if !repair.within_region => Some(Refusal::OutsideRegion),
            Some(_) => None,
        };
        if let Some(refusal) = refusal {
            self.handed_over = true;
            return Err(refusal);
        }
        self.used = true;
        let serial = self.next_serial;
        self.next_serial += 1;
        self.outstanding = Some(serial);
        let ticket = Ticket {
            flow_id: self.flow_id.clone(),
            serial,
            problem: repair.problem,
            version: at_version,
            plan: plan.clone(),
        };
        self.issued = Some(ticket.clone());
        Ok(ticket)
    }

    /// Re-verifies the repaired version under the same plan and
    /// thresholds, keeping its report either way.
    ///
    /// # Errors
    ///
    /// Refuses a stale ticket, a changed plan or version, or a second
    /// acceptance. Replaying the same re-verification changes nothing.
    pub fn reverify(
        &mut self,
        ticket: &Ticket,
        after_version: u32,
        plan: &PlanKey,
        after: &Report,
    ) -> Result<Outcome, Refusal> {
        if let Some((recorded_ticket, report_id, outcome)) = &self.recorded
            && recorded_ticket == ticket
            && *report_id == after.id
        {
            return Ok(outcome.clone());
        }
        if self.accepted().is_some() {
            return Err(Refusal::AlreadyAccepted);
        }
        if self.outstanding != Some(ticket.serial)
            || self.issued.as_ref() != Some(ticket)
            || ticket.flow_id != self.flow_id
        {
            return Err(Refusal::StaleTicket);
        }
        if after_version != ticket.version {
            return Err(Refusal::VersionChanged {
                expected: ticket.version,
                found: after_version,
            });
        }
        if *plan != ticket.plan || after.version != ticket.plan.version {
            return Err(Refusal::PlanChanged);
        }
        let before_findings = &self.versions[0].snapshot.findings;
        let bad: Vec<Finding> = after
            .findings
            .iter()
            .copied()
            .filter(|f| f.status != Status::Matched)
            .collect();
        let original_remains = bad.iter().any(|f| {
            f.lane == ticket.problem.lane
                && f.frame == ticket.problem.frame
                && f.check == ticket.problem.check
        });
        let new_findings: Vec<Finding> = bad
            .iter()
            .copied()
            .filter(|f| !before_findings.contains(f))
            .collect();
        let accepted = bad.is_empty();
        let outcome = if accepted {
            Outcome::Accepted {
                report_id: after.id.clone(),
            }
        } else {
            Outcome::Failed {
                report_id: after.id.clone(),
                original_remains,
                new_findings,
            }
        };
        self.versions.push(VersionRecord {
            kind: if accepted {
                VersionKind::Accepted
            } else {
                VersionKind::Failed
            },
            snapshot: Snapshot {
                plan: ticket.plan.clone(),
                project_version: after_version,
                report_id: after.id.clone(),
                findings: after.findings.clone(),
            },
        });
        self.outstanding = None;
        if !accepted {
            self.handed_over = true;
        }
        self.recorded = Some((ticket.clone(), after.id.clone(), outcome.clone()));
        Ok(outcome)
    }
}

#[cfg(test)]
mod tests;
