// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Pre-registered experiments: a claim is stated before any result exists.
//! Registration fixes one variable, a control, success and failure, a
//! sample, one observation window and the release identity it binds to.
//! Metrics the platform does not provide stay `NotEvaluable`, never zero;
//! `views` is never completion and lifetime totals never reconstruct a
//! window. Pure local checks: no network, no account, no statistics claim.

/// Registration semantics revision. Older (or unknown) inputs are refused.
pub const REVISION: u32 = 1;

/// The one facet an experiment is allowed to change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Facet {
    /// How the edit opens.
    Opening,
    /// The backing music.
    Music,
    /// Total length.
    Length,
}

/// A platform metric an experiment may ask about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Metric {
    /// Plays or displays; never a completion count.
    Views,
    /// Counted likes.
    Likes,
    /// Counted replies.
    Replies,
    /// Counted reposts.
    Reposts,
    /// Counted quotes.
    Quotes,
    /// Counted shares.
    Shares,
    /// Completions; no Threads field measures this.
    Completion,
}

/// Where a metric value was actually measured.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// Measured inside the registered window; zero here is a real zero.
    InWindow(u64),
    /// Lifetime cumulative total, with no window breakdown.
    Lifetime(u64),
    /// The platform does not provide this metric.
    Unavailable,
}

/// A metric that cannot answer the registered question, with its reason.
/// Deliberately distinct from a measured zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotEvaluable {
    /// The metric that cannot be evaluated.
    pub field: Metric,
    /// Why it cannot be evaluated.
    pub why: &'static str,
}

/// An evaluated metric: a real window value, or an honest abstention.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetricValue {
    /// Measured inside the registered window.
    Evaluable(u64),
    /// Not measurable from what was supplied.
    NotEvaluable(NotEvaluable),
}

/// How strongly a result may be worded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wording {
    /// Registered and assigned: a cause may be claimed.
    Causal,
    /// Anything else: description only, no cause claimed.
    Descriptive,
}

/// A complete pre-registration, bound to one release identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Experiment {
    /// Registration semantics revision; must equal [`REVISION`].
    pub version: u32,
    /// Project the registration belongs to; comparisons never cross projects.
    pub project: u64,
    /// What the changed variable is expected to do.
    pub hypothesis: String,
    /// The single variable this experiment changes.
    pub variable: Facet,
    /// The unchanged comparison arm.
    pub control: String,
    /// The result that would confirm the hypothesis.
    pub success: String,
    /// The result that would refute it.
    pub failure: String,
    /// Number of posts in the sample.
    pub samples: u32,
    /// The one observation window, in hours, for every arm.
    pub window_hours: u64,
    /// Registration time in positive Unix seconds, before any result.
    pub registered_at: i64,
    /// Release identity key this registration binds to.
    pub release: u64,
    /// Digest of the registered artifact; all zeroes denote missing evidence.
    pub artifact: [u8; 32],
}

/// One observed metric offered for evaluation against a registration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Outcome {
    /// Project the observation came from.
    pub project: u64,
    /// The metric that was measured.
    pub metric: Metric,
    /// Where the value was measured.
    pub source: Source,
    /// Window the value was measured over, in hours.
    pub window_hours: u64,
    /// Whether this arm received the registered treatment.
    pub assigned: bool,
}

/// The evaluated value plus the wording it may carry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Evaluated {
    /// The window value, or why there is none.
    pub value: MetricValue,
    /// Causal only for a registered, assigned, evaluable comparison.
    pub wording: Wording,
}

/// Why a registration or comparison was refused. Nothing is mutated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// Registration semantics revision other than [`REVISION`].
    StaleVersion,
    /// No hypothesis was registered.
    MissingHypothesis,
    /// No control arm was registered.
    MissingControl,
    /// No success condition was registered.
    MissingSuccess,
    /// No failure condition was registered.
    MissingFailure,
    /// No sample size was registered.
    MissingSample,
    /// No observation window was registered.
    MissingWindow,
    /// No registration time was registered.
    MissingRegistrationTime,
    /// No project, release identity or artifact digest was registered.
    MissingIdentity,
    /// Work changed more than the one registered variable.
    MoreThanOneVariable,
    /// The observation belongs to a different project.
    DifferentProject,
}

/// Check that a registration is complete. A missing field refuses it
/// before any result can be attached.
///
/// # Errors
/// Returns the first missing piece, in field order, or a stale version.
pub fn register(experiment: &Experiment) -> Result<(), Refused> {
    if experiment.version != REVISION {
        return Err(Refused::StaleVersion);
    }
    if blank(&experiment.hypothesis) {
        return Err(Refused::MissingHypothesis);
    }
    if blank(&experiment.control) {
        return Err(Refused::MissingControl);
    }
    if blank(&experiment.success) {
        return Err(Refused::MissingSuccess);
    }
    if blank(&experiment.failure) {
        return Err(Refused::MissingFailure);
    }
    if experiment.samples == 0 {
        return Err(Refused::MissingSample);
    }
    if experiment.window_hours == 0 {
        return Err(Refused::MissingWindow);
    }
    if experiment.registered_at <= 0 {
        return Err(Refused::MissingRegistrationTime);
    }
    if experiment.project == 0 || experiment.release == 0 || experiment.artifact == [0; 32] {
        return Err(Refused::MissingIdentity);
    }
    Ok(())
}

fn blank(text: &str) -> bool {
    text.trim().is_empty()
}

/// Check that continuing work still changes only the registered variable.
///
/// # Errors
/// Returns [`Refused::MoreThanOneVariable`] when the changed facets hold
/// anything besides the registered variable: a new experiment.
pub fn continue_with(experiment: &Experiment, changed: &[Facet]) -> Result<(), Refused> {
    register(experiment)?;
    if changed.iter().any(|facet| *facet != experiment.variable) {
        return Err(Refused::MoreThanOneVariable);
    }
    Ok(())
}

/// Completion inferred from a view count. Views count plays or displays,
/// never completions, so completion is always not evaluable here.
pub fn completion_from_views(_views: u64) -> MetricValue {
    MetricValue::NotEvaluable(NotEvaluable {
        field: Metric::Completion,
        why: "views counts plays or displays, never completions",
    })
}

/// Evaluate one observation against a registration.
///
/// # Errors
/// Refuses an incomplete or stale registration and another project's data.
pub fn evaluate(experiment: &Experiment, outcome: &Outcome) -> Result<Evaluated, Refused> {
    register(experiment)?;
    if outcome.project != experiment.project {
        return Err(Refused::DifferentProject);
    }
    if outcome.window_hours != experiment.window_hours {
        return Ok(Evaluated {
            value: MetricValue::NotEvaluable(NotEvaluable {
                field: outcome.metric,
                why: "measured over a different window than the registered window",
            }),
            wording: Wording::Descriptive,
        });
    }
    match outcome.source {
        Source::InWindow(value) => Ok(Evaluated {
            value: MetricValue::Evaluable(value),
            wording: if outcome.assigned {
                Wording::Causal
            } else {
                Wording::Descriptive
            },
        }),
        Source::Lifetime(_) => Ok(Evaluated {
            value: MetricValue::NotEvaluable(NotEvaluable {
                field: outcome.metric,
                why: "lifetime totals cannot reconstruct the registered window",
            }),
            wording: Wording::Descriptive,
        }),
        Source::Unavailable => Ok(Evaluated {
            value: MetricValue::NotEvaluable(NotEvaluable {
                field: outcome.metric,
                why: "the platform does not provide this metric",
            }),
            wording: Wording::Descriptive,
        }),
    }
}

/// The wording a comparison may carry: causal only when a valid
/// registration exists and this arm was assigned the treatment.
///
/// # Errors
/// Refuses a malformed registration instead of calling it registered.
pub fn wording_for(
    experiment: Option<&Experiment>,
    assigned_treatment: bool,
) -> Result<Wording, Refused> {
    match experiment {
        None => Ok(Wording::Descriptive),
        Some(experiment) => {
            register(experiment)?;
            Ok(if assigned_treatment {
                Wording::Causal
            } else {
                Wording::Descriptive
            })
        }
    }
}

#[cfg(test)]
mod tests;
