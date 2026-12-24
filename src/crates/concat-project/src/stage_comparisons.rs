// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Stage comparisons: blind preference, technical findings, measured cost
//! and failures reported side by side, never combined into one score.
//! Read-only: nothing here recomputes an upstream report, marks any stage
//! publishable, or declares a single winner.

use crate::release_identity::{Digest, Registry, Release};
use crate::render_checks::Status;

/// One stage as identified by its producer: a registered release identity
/// plus the reports already recorded for its artifact. This module reads
/// those reports; it never recomputes them.
#[derive(Debug, Clone, PartialEq)]
pub struct StageInput {
    /// Registry key of the release identity.
    pub key: u64,
    /// Complete release identity; its `artifact` is the artifact digest.
    pub release: Release,
    /// Whether the producer verified the artifact bytes.
    pub verified: bool,
    /// Recorded blind-preference votes for this stage; absent is unknown.
    pub blind_votes: Option<u32>,
    /// Recorded technical status (Q1); absent is unknown, not a pass.
    pub technical: Option<Status>,
    /// Measured wall-clock seconds; absent is Unknown, never zero.
    pub cost_seconds: Option<f64>,
    /// Measured bytes; absent is Unknown, never zero.
    pub cost_bytes: Option<u64>,
    /// Environment the cost was measured in, when recorded.
    pub environment: Option<String>,
    /// Recorded failures for this stage, kept verbatim.
    pub failures: Vec<String>,
    /// Clip order labels, when recorded.
    pub order: Vec<String>,
    /// Recorded output length in seconds, when measured.
    pub length_seconds: Option<f64>,
    /// Evidence that a change caused a difference; empty means none.
    pub causal_evidence: Vec<String>,
}

/// Why a comparison was refused. No partial comparison replaces it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// Missing key, project, digest or a malformed measurement.
    Incomplete,
    /// The artifact was not verified by its producer.
    Unverified,
    /// No release is registered under the stage key.
    UnknownRelease,
    /// The supplied release is not the registered identity.
    IdentityMismatch,
    /// The stages belong to different projects.
    DifferentProject,
}

/// A measured quantity, or Unknown when nothing was measured.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Measurement<T> {
    /// Measured value.
    Measured(T),
    /// No measurement was recorded; never reported as zero.
    Unknown,
}

/// Measured cost of one stage.
#[derive(Debug, Clone, PartialEq)]
pub struct Cost {
    /// Measured seconds, or Unknown.
    pub seconds: Measurement<f64>,
    /// Measured bytes, or Unknown.
    pub bytes: Measurement<u64>,
    /// Environment the measurement came from, when recorded.
    pub environment: Option<String>,
}

/// Whether a difference may be attributed to a cause.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Attribution {
    /// No causal evidence: the difference is only observed.
    Observed,
    /// Causal evidence supports the cause; the label says what it is.
    Attributed(String),
}

/// One observed difference between the two stages.
#[derive(Debug, Clone, PartialEq)]
pub struct Difference {
    /// What differs: `order` or `length`.
    pub kind: &'static str,
    /// First stage's value, in fixed stage order.
    pub first: String,
    /// Second stage's value, in fixed stage order.
    pub second: String,
    /// Whether cause may be claimed, and on what evidence.
    pub attribution: Attribution,
}

/// Blind human preference, recorded votes only. No significance is claimed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Preference {
    /// Votes recorded for the first stage in fixed order.
    pub first: Option<u32>,
    /// Votes recorded for the second stage in fixed order.
    pub second: Option<u32>,
    /// Registry key with more recorded votes, within this part only.
    /// This is not an overall winner.
    pub more_preferred_key: Option<u64>,
}

/// Technical findings, exactly as recorded upstream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Technical {
    /// First stage's recorded status, if any.
    pub first: Option<Status>,
    /// Second stage's recorded status, if any.
    pub second: Option<Status>,
}

/// Measured cost of both stages.
#[derive(Debug, Clone, PartialEq)]
pub struct CostReport {
    /// First stage's cost.
    pub first: Cost,
    /// Second stage's cost.
    pub second: Cost,
    /// Whether both costs came from the same recorded environment.
    pub comparable: bool,
}

/// Failures of both stages, kept verbatim including failed versions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailureReport {
    /// First stage's recorded failures.
    pub first: Vec<String>,
    /// Second stage's recorded failures.
    pub second: Vec<String>,
}

/// Two stages side by side in four separate parts. There is deliberately
/// no total score, no combined ranking and no winner field.
#[derive(Debug, Clone, PartialEq)]
pub struct Comparison {
    /// First stage in fixed order, its original report retained.
    pub first: StageInput,
    /// Second stage in fixed order, its original report retained.
    pub second: StageInput,
    /// Blind preference part.
    pub preference: Preference,
    /// Technical part.
    pub technical: Technical,
    /// Measured cost part.
    pub cost: CostReport,
    /// Failure part.
    pub failures: FailureReport,
    /// Observed differences, in fixed order.
    pub differences: Vec<Difference>,
    /// True when both stages share one artifact digest: an empty
    /// comparison with no preference and no differences.
    pub empty: bool,
}

impl Comparison {
    /// A comparison never marks any stage publishable.
    pub fn publishable(&self) -> bool {
        false
    }
}

/// Compares two identified, verified stages of the same project.
///
/// Stages are ordered deterministically by registry key, then artifact
/// digest, so the result does not depend on argument order. Same artifact
/// digest compares as empty. Different projects, unverified artifacts
/// and identities the registry does not hold are refused.
///
/// # Errors
///
/// Returns the reason a stage could not be identified for comparison.
pub fn compare(
    registry: &Registry,
    first: &StageInput,
    second: &StageInput,
) -> Result<Comparison, Error> {
    validate(registry, first)?;
    validate(registry, second)?;
    if first.release.project != second.release.project {
        return Err(Error::DifferentProject);
    }
    // Fixed stage order: the result must not depend on argument order.
    let (first, second) = if stage_order_key(first) <= stage_order_key(second) {
        (first, second)
    } else {
        (second, first)
    };
    let empty = first.release.artifact == second.release.artifact;
    let preference = if empty {
        Preference {
            first: None,
            second: None,
            more_preferred_key: None,
        }
    } else {
        let more_preferred_key = match (first.blind_votes, second.blind_votes) {
            (Some(a), Some(b)) if a > b => Some(first.key),
            (Some(a), Some(b)) if b > a => Some(second.key),
            _ => None,
        };
        Preference {
            first: first.blind_votes,
            second: second.blind_votes,
            more_preferred_key,
        }
    };
    Ok(Comparison {
        technical: Technical {
            first: first.technical,
            second: second.technical,
        },
        cost: CostReport {
            comparable: first.environment == second.environment,
            first: cost_of(first),
            second: cost_of(second),
        },
        failures: FailureReport {
            first: first.failures.clone(),
            second: second.failures.clone(),
        },
        differences: if empty {
            Vec::new()
        } else {
            differences(first, second)
        },
        preference,
        empty,
        first: first.clone(),
        second: second.clone(),
    })
}

fn stage_order_key(stage: &StageInput) -> (u64, Digest, Digest, Digest, Digest) {
    (
        stage.key,
        stage.release.artifact,
        stage.release.snapshot,
        stage.release.media,
        stage.release.settings,
    )
}

fn validate(registry: &Registry, stage: &StageInput) -> Result<(), Error> {
    let measured = |value: Option<f64>| value.is_none_or(|value| value.is_finite() && value >= 0.0);
    let environment_ok = stage.environment.as_ref().is_none_or(|environment| {
        !environment.trim().is_empty() && !environment.chars().any(char::is_control)
    });
    if stage.key == 0
        || stage.release.project == 0
        || stage.release.artifact == [0; 32]
        || !measured(stage.cost_seconds)
        || !measured(stage.length_seconds)
        || !environment_ok
    {
        return Err(Error::Incomplete);
    }
    if !stage.verified {
        return Err(Error::Unverified);
    }
    match registry.get(stage.key) {
        None => Err(Error::UnknownRelease),
        Some(registered) if *registered != stage.release => Err(Error::IdentityMismatch),
        Some(_) => Ok(()),
    }
}

fn cost_of(stage: &StageInput) -> Cost {
    Cost {
        seconds: stage
            .cost_seconds
            .map_or(Measurement::Unknown, Measurement::Measured),
        bytes: stage
            .cost_bytes
            .map_or(Measurement::Unknown, Measurement::Measured),
        environment: stage.environment.clone(),
    }
}

fn differences(first: &StageInput, second: &StageInput) -> Vec<Difference> {
    // Causal evidence from either stage, in fixed stage order, deduplicated.
    let mut evidence: Vec<&str> = Vec::new();
    for item in first.causal_evidence.iter().chain(&second.causal_evidence) {
        if !evidence.contains(&item.as_str()) {
            evidence.push(item);
        }
    }
    let attribution = if evidence.is_empty() {
        Attribution::Observed
    } else {
        Attribution::Attributed(evidence.join("; "))
    };
    let mut differences = Vec::new();
    if !first.order.is_empty() && !second.order.is_empty() && first.order != second.order {
        differences.push(Difference {
            kind: "order",
            first: first.order.join(","),
            second: second.order.join(","),
            attribution: attribution.clone(),
        });
    }
    if let (Some(a), Some(b)) = (first.length_seconds, second.length_seconds)
        && a != b
    {
        differences.push(Difference {
            kind: "length",
            first: a.to_string(),
            second: b.to_string(),
            attribution,
        });
    }
    differences
}

#[cfg(test)]
mod tests;
