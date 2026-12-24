// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Outcome review: strata, wording, and revocable calibration candidates.
//!
//! Samples are reported side by side per format and per lane — professional
//! assessment, platform outcome and creator preference never merge. A
//! sample count, its missing actual / expected / operation counts and its
//! supplied `(expected, actual)` pairs travel together; a sample with no
//! prediction contributes no pair, because an expected value is never
//! invented from the actual one. Conclusions are labelled causal only for
//! registered, assigned, multi-sample strata, correlated for repeated
//! covariation, and descriptive otherwise — a single viral post, or high
//! engagement with no recorded operation, is descriptive and can never
//! become a professional rule. A prediction is shown only when holdout
//! samples beat an explicitly supplied baseline. Pure text informs topics
//! only and is marked as insufficient video evidence; unbound posts never
//! enter single-video calibration. Calibration candidates are revocable
//! and are not applied in the round that proposes them. Pure local
//! checks: no network, no account operation, no upstream code.

use std::collections::BTreeMap;

/// Semantics revision. Older (or unknown) inputs are refused.
pub const REVISION: u32 = 1;

/// Post format. Strata never cross formats, so a text post is never
/// attributed to a video edit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Format {
    /// Text only: topic observation, never video evidence.
    Text,
    /// Image post.
    Image,
    /// One video.
    SingleVideo,
    /// Mixed media.
    Mixed,
}

/// Assessment lane. The three lanes are reported separately and never feed
/// one another: platform engagement is not a professional assessment, and
/// a preference is not a rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Channel {
    /// Professional editing assessment.
    Professional,
    /// Platform outcome metrics.
    Platform,
    /// Creator preference, saved only with consent.
    Preference,
}

/// How strongly a conclusion may be worded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wording {
    /// Registered and assigned, over more than one sample: a cause may be
    /// claimed.
    Causal,
    /// Repeated covariation with a recorded operation, but no assignment.
    Correlated,
    /// Description only: a single sample, or missing operation / actual.
    Descriptive,
}

/// Whether a stratum holds usable single-video evidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoEvidence {
    /// Bound single-video samples exist in this stratum.
    Sufficient,
    /// No bound single-video samples, or a non-video format.
    Insufficient,
}

/// Lifecycle of a calibration candidate. A candidate is never applied in
/// the round that proposes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CandidateStatus {
    /// Proposed, not applied.
    Proposed,
    /// Withdrawn by its owner.
    Revoked,
}

/// One observed outcome, already parsed by the caller. `None` means the
/// source did not provide the field; it is never replaced with a guess.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sample {
    /// Semantics revision; must equal [`REVISION`].
    pub version: u32,
    /// Sample identifier within the review.
    pub id: String,
    /// Post format.
    pub format: Format,
    /// Assessment lane.
    pub channel: Channel,
    /// Bound release identity, or `None` for an unbound post. Unbound
    /// posts never enter single-video calibration.
    pub release: Option<u64>,
    /// Editing operation observed, when known. High engagement with
    /// `None` here can never become a professional rule.
    pub operation: Option<String>,
    /// Pre-registered expected outcome, when one was made. Without a
    /// prediction this stays `None`; nothing fills it in.
    pub expected: Option<u64>,
    /// Measured actual outcome, when provided.
    pub actual: Option<u64>,
    /// Model prediction on a holdout sample, when made.
    pub predicted: Option<u64>,
    /// Explicit baseline prediction on a holdout sample, when given.
    /// Without it no prediction is ever shown.
    pub baseline: Option<u64>,
    /// Whether this sample was reserved for evaluation.
    pub holdout: bool,
    /// Whether this sample received the registered treatment.
    pub assigned: bool,
    /// Whether a registration exists for this sample.
    pub registered: bool,
    /// Whether the creator consented to saving this sample. A single
    /// preference needs this consent before it is saved anywhere.
    pub consented: bool,
}

/// Why a sample or candidate was refused. Nothing is mutated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// Semantics revision other than [`REVISION`].
    StaleVersion,
    /// No sample identifier was given.
    BlankId,
    /// A blank operation was given instead of `None`.
    BadOperation,
    /// A release identity of zero was given.
    BadRelease,
    /// The identifier already holds a different sample.
    DuplicateId,
    /// A preference sample arrived without creator consent.
    MissingConsent,
}

/// Holdout prediction quality. Present only when the prediction beats the
/// explicit baseline on the holdout samples.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PredictionSummary {
    /// Holdout samples with prediction, baseline and actual.
    pub holdout_n: usize,
    /// Total absolute prediction error.
    pub predicted_error: u64,
    /// Total absolute baseline error.
    pub baseline_error: u64,
}

/// One sample's supplied expected and actual outcomes, side by side.
/// Both stay optional exactly as supplied: no prediction means
/// `expected: None`, and the actual outcome is still reported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutcomeRow {
    /// Sample identifier.
    pub sample_id: String,
    /// Expected outcome, when a prediction was made.
    pub expected: Option<u64>,
    /// Actual outcome, when provided.
    pub actual: Option<u64>,
}

/// One format-and-channel stratum, reported in parallel with the others:
/// sample count, missing counts and supplied expected/actual pairs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stratum {
    /// Post format of the stratum.
    pub format: Format,
    /// Assessment lane of the stratum.
    pub channel: Channel,
    /// Total samples in the stratum.
    pub n: usize,
    /// Samples whose actual outcome is missing. Missing is not zero.
    pub missing_actual: usize,
    /// Samples with no expected outcome. No pair is fabricated for them.
    pub missing_expected: usize,
    /// Samples whose editing operation is missing.
    pub missing_operation: usize,
    /// `(expected, actual)` pairs where both were supplied, in sample
    /// identifier order.
    pub pairs: Vec<(u64, u64)>,
    /// Every sample's `(expected, actual)` as supplied, in identifier
    /// order — including actuals with no prediction.
    pub rows: Vec<OutcomeRow>,
    /// Holdout quality, only when it beats the explicit baseline.
    pub prediction: Option<PredictionSummary>,
    /// Wording this stratum may carry.
    pub wording: Wording,
    /// Whether usable single-video evidence exists here.
    pub video_evidence: VideoEvidence,
    /// Text strata inform topics only, never a video edit.
    pub topic_observation_only: bool,
}

/// One conclusion line, labelled by strength.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conclusion {
    /// Post format.
    pub format: Format,
    /// Assessment lane.
    pub channel: Channel,
    /// Samples behind the conclusion.
    pub n: usize,
    /// Strength of the claim: causal, correlated or descriptive.
    pub wording: Wording,
    /// Whether the stratum holds usable single-video evidence.
    pub video_evidence: VideoEvidence,
    /// Text-only conclusions carry this flag.
    pub topic_observation_only: bool,
}

/// A professional rule proposal, supported only by repeated professional
/// samples recording the same operation. Platform engagement and
/// preferences never produce one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleProposal {
    /// Post format.
    pub format: Format,
    /// Repeated operation.
    pub operation: String,
    /// Professional samples repeating it.
    pub n: usize,
}

/// A creator preference saved with consent. It stays in its own lane and
/// never rewrites a professional assessment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedPreference {
    /// Sample identifier.
    pub sample_id: String,
    /// Post format.
    pub format: Format,
    /// Preferred operation, when stated.
    pub operation: Option<String>,
}

/// A revocable calibration candidate for one bound single-video operation.
/// Proposing it does not apply it this round.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalibrationCandidate {
    /// Stable candidate identifier.
    pub id: String,
    /// Post format; always [`Format::SingleVideo`].
    pub format: Format,
    /// Operation to calibrate.
    pub operation: String,
    /// Bound single-video samples behind it.
    pub n: usize,
    /// Current lifecycle status.
    pub status: CandidateStatus,
}

/// One completed outcome review.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Review {
    /// Semantics revision reviewed under.
    pub version: u32,
    /// Strata in fixed format, then channel order.
    pub strata: Vec<Stratum>,
    /// One labelled conclusion per stratum, in stratum order.
    pub conclusions: Vec<Conclusion>,
    /// Professional rules supported by the professional lane alone.
    pub professional_rules: Vec<RuleProposal>,
    /// Consented preferences, in their own lane.
    pub saved_preferences: Vec<SavedPreference>,
    /// Calibration candidates and their status.
    pub candidates: Vec<CalibrationCandidate>,
    /// Calibrations applied in this round. Always zero: a candidate is
    /// proposed, never written back, in its own round.
    pub calibrations_applied_this_round: usize,
}

/// Collected outcome samples, kept in fixed order: format, channel, then
/// identifier. The same samples imported in any order review equal.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OutcomeReviews {
    samples: Vec<Sample>,
    candidates: Vec<CalibrationCandidate>,
}

fn bad_token(text: &str) -> bool {
    text.is_empty() || text.trim() != text || text.chars().any(char::is_control)
}

impl OutcomeReviews {
    /// An empty review collection.
    pub fn new() -> Self {
        Self::default()
    }

    /// Record one sample. Returns true only when a new sample was
    /// recorded; an exact replay changes nothing.
    ///
    /// # Errors
    /// Refuses a stale semantics revision, a blank identifier, a blank
    /// (rather than absent) operation, a zero release identity, or an
    /// identifier already holding a different sample, before recording
    /// anything.
    pub fn add(&mut self, sample: &Sample) -> Result<bool, Refused> {
        if sample.version != REVISION {
            return Err(Refused::StaleVersion);
        }
        if bad_token(&sample.id) {
            return Err(Refused::BlankId);
        }
        if sample.operation.as_deref().is_some_and(bad_token) {
            return Err(Refused::BadOperation);
        }
        if sample.release == Some(0) {
            return Err(Refused::BadRelease);
        }
        // A preference is saved only with consent, so the refusal sits
        // at this saving boundary, not at reporting time.
        if sample.channel == Channel::Preference && !sample.consented {
            return Err(Refused::MissingConsent);
        }
        if let Some(kept) = self.samples.iter().find(|item| item.id == sample.id) {
            return if kept == sample {
                Ok(false)
            } else {
                Err(Refused::DuplicateId)
            };
        }
        self.samples.push(sample.clone());
        self.samples
            .sort_by(|a, b| (a.format, a.channel, &a.id).cmp(&(b.format, b.channel, &b.id)));
        Ok(true)
    }

    /// Total recorded samples.
    pub fn len(&self) -> usize {
        self.samples.len()
    }

    /// Whether nothing has been recorded.
    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    /// Review the collected samples into parallel strata, labelled
    /// conclusions, professional rules, consented preferences and the
    /// current calibration candidates. Pure: reviewing never mutates the
    /// samples, and no candidate is applied here.
    pub fn review(&self) -> Review {
        let mut grouped: BTreeMap<(Format, Channel), Vec<&Sample>> = BTreeMap::new();
        for sample in &self.samples {
            grouped
                .entry((sample.format, sample.channel))
                .or_default()
                .push(sample);
        }
        let mut strata = Vec::with_capacity(grouped.len());
        for ((format, channel), items) in &grouped {
            let topic_observation_only = *format == Format::Text;
            let video_evidence =
                if *format == Format::SingleVideo && items.iter().any(|s| s.release.is_some()) {
                    VideoEvidence::Sufficient
                } else {
                    VideoEvidence::Insufficient
                };
            strata.push(Stratum {
                format: *format,
                channel: *channel,
                n: items.len(),
                missing_actual: items.iter().filter(|s| s.actual.is_none()).count(),
                missing_expected: items.iter().filter(|s| s.expected.is_none()).count(),
                missing_operation: items.iter().filter(|s| s.operation.is_none()).count(),
                // Only pairs where both sides were supplied. A sample
                // with no prediction contributes no pair.
                pairs: items
                    .iter()
                    .filter_map(|s| match (s.expected, s.actual) {
                        (Some(expected), Some(actual)) => Some((expected, actual)),
                        _ => None,
                    })
                    .collect(),
                rows: items
                    .iter()
                    .map(|s| OutcomeRow {
                        sample_id: s.id.clone(),
                        expected: s.expected,
                        actual: s.actual,
                    })
                    .collect(),
                prediction: prediction_for(items),
                wording: wording_for(items),
                video_evidence,
                topic_observation_only,
            });
        }
        let conclusions = strata
            .iter()
            .map(|item| Conclusion {
                format: item.format,
                channel: item.channel,
                n: item.n,
                wording: item.wording,
                video_evidence: item.video_evidence,
                topic_observation_only: item.topic_observation_only,
            })
            .collect();
        Review {
            version: REVISION,
            strata,
            conclusions,
            professional_rules: self.professional_rules(),
            saved_preferences: self
                .samples
                .iter()
                .filter(|s| s.channel == Channel::Preference && s.consented)
                .map(|s| SavedPreference {
                    sample_id: s.id.clone(),
                    format: s.format,
                    operation: s.operation.clone(),
                })
                .collect(),
            candidates: self.candidates.clone(),
            calibrations_applied_this_round: 0,
        }
    }

    /// Professional rules come only from the professional lane: the same
    /// operation recorded with a measured actual on at least two
    /// professional samples. Platform engagement — however high, and
    /// whatever operation (or lack of one) it carries — preferences, and
    /// pure text (topic observations only) never produce a rule.
    fn professional_rules(&self) -> Vec<RuleProposal> {
        let mut counts: BTreeMap<(Format, String), usize> = BTreeMap::new();
        for sample in &self.samples {
            if sample.channel != Channel::Professional
                || sample.format == Format::Text
                || sample.actual.is_none()
            {
                continue;
            }
            if let Some(operation) = &sample.operation {
                *counts
                    .entry((sample.format, operation.clone()))
                    .or_default() += 1;
            }
        }
        counts
            .into_iter()
            .filter(|(_, n)| *n >= 2)
            .map(|((format, operation), n)| RuleProposal {
                format,
                operation,
                n,
            })
            .collect()
    }

    /// Propose calibration candidates for bound single-video operations
    /// repeated on at least two platform samples with a recorded actual
    /// outcome. Unbound posts never enter video calibration, and a
    /// revoked candidate is not resurrected. Proposing writes nothing
    /// back: every candidate stays [`CandidateStatus::Proposed`] and no
    /// calibration is applied this round.
    ///
    /// Returns the still-proposed candidates, in operation order.
    pub fn propose_calibration(&mut self) -> Vec<CalibrationCandidate> {
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        for sample in &self.samples {
            if sample.channel == Channel::Platform
                && sample.format == Format::SingleVideo
                && sample.release.is_some()
                && sample.actual.is_some()
                && let Some(operation) = &sample.operation
            {
                *counts.entry(operation.clone()).or_default() += 1;
            }
        }
        for (operation, n) in counts {
            if n < 2 {
                continue;
            }
            let id = format!("single-video:{operation}");
            match self.candidates.iter_mut().find(|item| item.id == id) {
                // Refresh the count of a still-proposed candidate; a
                // revoked one is never resurrected.
                Some(candidate) if candidate.status == CandidateStatus::Proposed => {
                    candidate.n = n;
                }
                Some(_) => {}
                None => self.candidates.push(CalibrationCandidate {
                    id,
                    format: Format::SingleVideo,
                    operation,
                    n,
                    status: CandidateStatus::Proposed,
                }),
            }
        }
        // Fixed order across calls: candidates added in later rounds do
        // not trail earlier ones.
        self.candidates.sort_by(|a, b| a.id.cmp(&b.id));
        self.candidates
            .iter()
            .filter(|item| item.status == CandidateStatus::Proposed)
            .cloned()
            .collect()
    }

    /// Revoke one proposed candidate by identifier. Returns true only
    /// when a proposed candidate was withdrawn; an unknown or already
    /// revoked identifier changes nothing.
    pub fn revoke_candidate(&mut self, id: &str) -> Result<bool, Refused> {
        match self.candidates.iter_mut().find(|item| item.id == id) {
            Some(candidate) if candidate.status == CandidateStatus::Proposed => {
                candidate.status = CandidateStatus::Revoked;
                Ok(true)
            }
            _ => Ok(false),
        }
    }
}

/// The wording a stratum may carry. Causal needs registration, assignment,
/// a recorded operation and a measured actual on every sample, over more
/// than one sample with varying actuals — so a single viral post, and
/// identical repeats with no variation, are descriptive. Repeated
/// covariation (recorded operations whose actuals vary) is correlated.
/// Anything else, including high engagement with a missing operation,
/// is descriptive.
fn wording_for(items: &[&Sample]) -> Wording {
    if items.len() <= 1 {
        return Wording::Descriptive;
    }
    // Covariation needs variation: identical repeats prove nothing moves.
    let mut distinct_actuals: Vec<u64> = Vec::new();
    for actual in items.iter().filter_map(|s| s.actual) {
        if !distinct_actuals.contains(&actual) {
            distinct_actuals.push(actual);
        }
    }
    if items
        .iter()
        .all(|s| s.registered && s.assigned && s.operation.is_some() && s.actual.is_some())
        && distinct_actuals.len() >= 2
    {
        return Wording::Causal;
    }
    let repeated = items
        .iter()
        .filter(|s| s.operation.is_some() && s.actual.is_some())
        .count();
    if repeated >= 2 && distinct_actuals.len() >= 2 {
        Wording::Correlated
    } else {
        Wording::Descriptive
    }
}

/// Holdout quality over samples carrying prediction, explicit baseline and
/// actual. Shown only when the prediction's total error is strictly
/// smaller than the baseline's; with no complete holdout sample, or no
/// win, there is nothing to show.
fn prediction_for(items: &[&Sample]) -> Option<PredictionSummary> {
    let mut holdout_n = 0usize;
    let mut predicted_error: u128 = 0;
    let mut baseline_error: u128 = 0;
    for sample in items {
        if !sample.holdout {
            continue;
        }
        let (Some(predicted), Some(baseline), Some(actual)) =
            (sample.predicted, sample.baseline, sample.actual)
        else {
            continue;
        };
        holdout_n += 1;
        predicted_error += u128::from(predicted.abs_diff(actual));
        baseline_error += u128::from(baseline.abs_diff(actual));
    }
    if holdout_n == 0 || predicted_error >= baseline_error {
        return None;
    }
    Some(PredictionSummary {
        holdout_n,
        predicted_error: u64::try_from(predicted_error).ok()?,
        baseline_error: u64::try_from(baseline_error).ok()?,
    })
}

#[cfg(test)]
mod tests;
