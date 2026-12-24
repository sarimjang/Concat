// SPDX-License-Identifier: AGPL-3.0-or-later

//! One approved candidate applied in an isolated version, verified and kept.
//! Nothing here writes to the original project or publishes anything.

use crate::Command;
use crate::CommandError;
use crate::editor::Editor;
use crate::fine_cut::Veto;
use crate::model::Project;
use crate::release_identity::{Digest, Registry, Release};
use crate::render_checks::{Report, Status};

/// Why an isolated version could not take a plan.
#[derive(Debug, Clone)]
pub enum ApplyError {
    /// Nothing was supplied.
    Empty,
    /// A command was refused; the version and its history are unchanged.
    Refused(CommandError),
}

/// A private replay of one project, with its own undo history.
pub struct IsolatedVersion {
    editor: Editor,
    before: Project,
    steps: usize,
}

impl IsolatedVersion {
    /// Opens an isolated version of `project`; the original is borrowed and
    /// never changed.
    pub fn begin(project: &Project) -> Self {
        Self {
            editor: Editor::staged(project),
            before: project.clone(),
            steps: 0,
        }
    }

    /// The original, as it was when the version began.
    pub fn before(&self) -> &Project {
        &self.before
    }

    /// The isolated project as it stands now.
    pub fn preview(&self) -> &Project {
        self.editor.project()
    }

    /// Undo steps this version added.
    pub fn steps(&self) -> usize {
        self.steps
    }

    /// Whether one undo would take something back.
    pub fn can_undo(&self) -> bool {
        self.editor.can_undo()
    }

    /// Applies the commands as one undo step, or changes nothing.
    ///
    /// # Errors
    ///
    /// Returns [`ApplyError::Refused`] when any command is refused; the
    /// isolated version then keeps the state it had and adds no undo step.
    pub fn apply(&mut self, commands: Vec<Command>) -> Result<(), ApplyError> {
        if commands.is_empty() {
            return Err(ApplyError::Empty);
        }
        let command = if commands.len() == 1 {
            commands.into_iter().next().expect("one command")
        } else {
            // One batch is one undo step, and all of it lands or none does.
            Command::Batch { commands }
        };
        match self.editor.apply(command) {
            Ok(outcome) => {
                if outcome.applied {
                    self.steps += 1;
                }
                Ok(())
            }
            Err(error) => Err(ApplyError::Refused(error)),
        }
    }

    /// The isolated project, consumed when the version is set aside.
    pub fn into_project(self) -> Project {
        self.editor.project().clone()
    }

    /// Steps the isolated history back once. Returns whether anything moved.
    pub fn undo(&mut self) -> bool {
        if self.editor.undo() {
            self.steps = self.steps.saturating_sub(1);
            true
        } else {
            false
        }
    }
}

/// How an approval stands now. Whether a dated approval has expired is the
/// caller's decision: no clock is read here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApprovalState {
    /// Still the approved version.
    Current,
    /// Made against an older revision.
    Stale,
    /// Taken back by its owner.
    Revoked,
    /// Past its own date. The caller decides that; this crate has no clock.
    Expired,
}

/// One complete approval of one artifact.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Approval {
    /// Registry key of the approved release.
    pub key: u64,
    /// The complete release identity.
    pub release: Release,
    /// Digest of the artifact that was approved.
    pub artifact: Digest,
    /// Whether the approval still stands.
    pub state: ApprovalState,
}

/// The artifact that would be output, as identified by its producer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Artifact {
    /// Content digest of the artifact.
    pub digest: Digest,
    /// Size in bytes, kept so a same-size replacement is not mistaken.
    pub bytes: usize,
}

/// One version that passed approval and verification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Accepted {
    key: u64,
    release: Release,
    artifact: Digest,
}

impl Accepted {
    /// Registry key of the accepted release.
    pub fn key(&self) -> u64 {
        self.key
    }

    /// Its complete identity.
    pub fn release(&self) -> Release {
        self.release
    }

    /// Digest of the accepted artifact.
    pub fn artifact(&self) -> Digest {
        self.artifact
    }
}

/// Why nothing may be output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutputRefusal {
    /// The approval is stale or revoked.
    NotCurrent(ApprovalState),
    /// The release key is not registered.
    Unknown,
    /// The release identity is not the registered one.
    Identity,
    /// The artifact is not the approved one.
    Artifact,
    /// Verification did not pass.
    Verification(Status),
}

/// A version kept because it failed, with its report.
#[derive(Debug)]
pub struct Failed {
    /// Why it failed.
    pub reason: OutputRefusal,
    /// The isolated project that failed.
    pub project: Project,
    /// The verification report, when one was made.
    pub report: Option<Report>,
}

/// One alternative that was weighed.
#[derive(Debug, Clone, PartialEq)]
pub struct Alternative {
    /// Name the reviewer saw.
    pub name: String,
    /// Why it was not chosen, when it was refused.
    pub veto: Option<Veto>,
}

/// The kept versions of one session: before, accepted and every failure.
#[derive(Debug)]
pub struct Versions {
    before: Project,
    accepted: Option<Accepted>,
    failed: Vec<Failed>,
    alternatives: Vec<Alternative>,
}

impl Versions {
    /// A session whose original is `before`.
    pub fn new(before: Project) -> Self {
        Self {
            before,
            accepted: None,
            failed: Vec::new(),
            alternatives: Vec::new(),
        }
    }

    /// The original, never replaced.
    pub fn before(&self) -> &Project {
        &self.before
    }

    /// The accepted version, when one was recorded.
    pub fn accepted(&self) -> Option<&Accepted> {
        self.accepted.as_ref()
    }

    /// Every kept failure, oldest first.
    pub fn failures(&self) -> &[Failed] {
        &self.failed
    }

    /// Every weighed alternative, including refused ones.
    pub fn alternatives(&self) -> &[Alternative] {
        &self.alternatives
    }

    /// Records the one accepted version. Returns false for an exact replay.
    pub fn recorded(&mut self, accepted: Accepted, alternative: &str) -> bool {
        if self.accepted.is_some() {
            return false;
        }
        let Some(listed) = self.alternatives.iter().find(|a| a.name == alternative) else {
            return false;
        };
        if listed.veto.is_some() {
            return false;
        }
        self.accepted = Some(accepted);
        true
    }

    /// Keeps a failed version and its report; never replaces the accepted one.
    pub fn failed(&mut self, failed: Failed) {
        self.failed.push(failed);
    }

    /// Lists an alternative with its verdict.
    pub fn weigh(&mut self, alternative: Alternative) {
        self.alternatives.push(alternative);
    }
}

/// Whether a verification report is a complete pass. Only `Matched` counts:
/// `Unchecked`, `Failed` and `Blocked` all block, and `Blocked` is the worst.
pub fn publishable(report: &Report) -> bool {
    report.status() == Status::Matched
}

/// Checks one approval, one artifact and one report before output.
///
/// # Errors
///
/// Refuses a stale or revoked approval, an unregistered or different
/// identity, a different artifact, or a verification that did not pass.
pub fn authorize(
    registry: &Registry,
    approval: &Approval,
    artifact: &Artifact,
    report: &Report,
) -> Result<Accepted, OutputRefusal> {
    if approval.state != ApprovalState::Current {
        return Err(OutputRefusal::NotCurrent(approval.state));
    }
    let Some(registered) = registry.get(approval.key) else {
        return Err(OutputRefusal::Unknown);
    };
    if *registered != approval.release {
        return Err(OutputRefusal::Identity);
    }
    if approval.artifact != approval.release.artifact
        || artifact.bytes == 0
        || approval.artifact != artifact.digest
    {
        return Err(OutputRefusal::Artifact);
    }
    let status = report.status();
    if status != Status::Matched {
        return Err(OutputRefusal::Verification(status));
    }
    Ok(Accepted {
        key: approval.key,
        release: approval.release,
        artifact: approval.artifact,
    })
}

#[cfg(test)]
mod tests;
