// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Read-only routing of text claims, video observations and platform
//! stats into three kinds that are never merged or relabelled.
//! A claim is never upgraded to an observation, engagement is never
//! turned into pacing, retention, understanding or audience
//! preference, and a claim with no matching observation is listed as
//! a missing shot instead of inventing a span.

use crate::video_evidence::EvidenceSpan;

/// The split version this build produces; older versions are refused.
pub const SPLIT_VERSION: u32 = 1;

/// The one closed source kind of an item.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SourceKind {
    /// From post, reply or other text.
    Claim,
    /// From a video-evidence span.
    Observation,
    /// From a platform field.
    Stat,
}

/// What text is allowed to support: topic and narrative only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClaimSupport {
    /// Topic and narrative; never pacing, retention, understanding
    /// or audience preference.
    TopicAndNarrative,
}

/// One text item supplied by the caller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClaimInput<'a> {
    /// Post the sentence came from.
    pub post_id: &'a str,
    /// The sentence itself.
    pub text: &'a str,
    /// Version of this item; must be [`SPLIT_VERSION`].
    pub version: u32,
    /// Caller-recorded human link to an observation occurrence.
    /// This module never pairs claims automatically; a linked claim
    /// stays a claim even when the occurrence is present.
    pub linked_occurrence: Option<&'a str>,
}

/// One platform field supplied by the caller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StatInput<'a> {
    /// The platform field, e.g. `likes`.
    pub field: &'a str,
    /// The counted value.
    pub value: u64,
    /// Version of this item; must be [`SPLIT_VERSION`].
    pub version: u32,
}

/// A routed text claim.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Claim {
    /// Always [`SourceKind::Claim`].
    pub kind: SourceKind,
    /// Post the sentence came from.
    pub post_id: String,
    /// The sentence itself.
    pub text: String,
    /// Version of this item.
    pub version: u32,
    /// Caller-recorded link, when supplied.
    pub linked_occurrence: Option<String>,
    /// Topic and narrative only.
    pub support: ClaimSupport,
}

/// A routed video observation, cited by its span occurrence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Observation {
    /// Always [`SourceKind::Observation`].
    pub kind: SourceKind,
    /// The span occurrence this observation came from.
    pub occurrence: String,
    /// The span's own version.
    pub version: u32,
    /// Transcript references carried by the span.
    pub transcript_refs: Vec<String>,
    /// UI reference ids carried by the span.
    pub ui_refs: Vec<String>,
    /// Per-channel speech cells carried by the span.
    pub channel_speech: Vec<Option<bool>>,
}

/// A routed platform stat.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stat {
    /// Always [`SourceKind::Stat`].
    pub kind: SourceKind,
    /// The platform field.
    pub field: String,
    /// The counted value.
    pub value: u64,
    /// Version of this item.
    pub version: u32,
}

/// A claim with no matching observation: a shot that is missing,
/// never a span this module invents.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissingShot {
    /// Post the claim came from.
    pub post_id: String,
    /// The claim sentence.
    pub text: String,
    /// Caller link that did not resolve, when supplied.
    pub linked_occurrence: Option<String>,
}

/// The routed split: three kinds kept apart, missing shots listed,
/// coverage marked, all in a fixed order at [`SPLIT_VERSION`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EvidenceSplit {
    version: u32,
    claims: Vec<Claim>,
    observations: Vec<Observation>,
    stats: Vec<Stat>,
    missing: Vec<MissingShot>,
    coverage_complete: bool,
}

impl EvidenceSplit {
    /// The split version this result was built at.
    pub fn version(&self) -> u32 {
        self.version
    }

    /// Every claim, in fixed `(post_id, text)` order.
    pub fn claims(&self) -> &[Claim] {
        &self.claims
    }

    /// Every observation, in fixed occurrence order (full payload
    /// tie-breakers, so input order never changes the result).
    pub fn observations(&self) -> &[Observation] {
        &self.observations
    }

    /// Every stat, in fixed `(field, value)` order.
    pub fn stats(&self) -> &[Stat] {
        &self.stats
    }

    /// Claims with no matching observation, in fixed order.
    pub fn missing(&self) -> &[MissingShot] {
        &self.missing
    }

    /// Whether every supplied observation's speech channels are
    /// known. This measures speech coverage only: it can be true
    /// while [`Self::missing`] is non-empty, because a claim with
    /// no matching observation is a missing shot, not a coverage gap.
    pub fn coverage_complete(&self) -> bool {
        self.coverage_complete
    }

    /// Whether coverage is incomplete because a channel is unknown
    /// (or no observation was supplied). Positive observations are
    /// still kept.
    pub fn coverage_incomplete(&self) -> bool {
        !self.coverage_complete
    }

    /// Whether this split claims retention. It never does.
    pub fn claims_retention(&self) -> bool {
        false
    }

    /// Whether this split claims visual pacing. It never does.
    pub fn claims_pacing(&self) -> bool {
        false
    }

    /// Whether this split claims understanding. It never does.
    pub fn claims_understanding(&self) -> bool {
        false
    }

    /// Whether this split claims audience preference. It never does.
    pub fn claims_audience_preference(&self) -> bool {
        false
    }
}

/// Why a split was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitError {
    /// A claim has no post id.
    MissingPostId,
    /// A claim has no text.
    MissingText,
    /// A stat has no field.
    MissingStatField,
    /// A span occurrence (or a caller link to one) is blank.
    MissingOccurrence,
    /// The requested or found version is not [`SPLIT_VERSION`].
    VersionMismatch {
        /// The version this build produces.
        expected: u32,
        /// The version that was requested or found.
        found: u32,
    },
}

/// Routes claims, spans and stats at [`SPLIT_VERSION`]. The version
/// binds the split and the claim/stat items; a span's own version is
/// cited as provenance on its observation and is not required to
/// equal [`SPLIT_VERSION`]. Source citations are preserved exactly
/// as supplied (trimming is only a blank check, never a rewrite).
///
/// # Errors
///
/// Returns [`SplitError::VersionMismatch`] for a stale item version,
/// [`SplitError::MissingPostId`], [`SplitError::MissingText`],
/// [`SplitError::MissingStatField`] or [`SplitError::MissingOccurrence`]
/// for a blank source citation. A refused split produces nothing.
pub fn split(
    claims: &[ClaimInput<'_>],
    spans: &[EvidenceSpan],
    stats: &[StatInput<'_>],
) -> Result<EvidenceSplit, SplitError> {
    split_versioned(claims, spans, stats, SPLIT_VERSION)
}

/// Routes only when `version` is [`SPLIT_VERSION`]; an older (or
/// newer) version is refused rather than reused.
///
/// # Errors
///
/// Returns [`SplitError::VersionMismatch`] for any other version, and
/// the same errors as [`split`] otherwise.
pub fn split_versioned(
    claims: &[ClaimInput<'_>],
    spans: &[EvidenceSpan],
    stats: &[StatInput<'_>],
    version: u32,
) -> Result<EvidenceSplit, SplitError> {
    if version != SPLIT_VERSION {
        return Err(SplitError::VersionMismatch {
            expected: SPLIT_VERSION,
            found: version,
        });
    }
    for claim in claims {
        if claim.version != SPLIT_VERSION {
            return Err(SplitError::VersionMismatch {
                expected: SPLIT_VERSION,
                found: claim.version,
            });
        }
        if claim.post_id.trim().is_empty() {
            return Err(SplitError::MissingPostId);
        }
        if claim.text.trim().is_empty() {
            return Err(SplitError::MissingText);
        }
        if claim
            .linked_occurrence
            .is_some_and(|occurrence| occurrence.trim().is_empty())
        {
            return Err(SplitError::MissingOccurrence);
        }
    }
    for span in spans {
        if span.occurrence.trim().is_empty() {
            return Err(SplitError::MissingOccurrence);
        }
    }
    for stat in stats {
        if stat.version != SPLIT_VERSION {
            return Err(SplitError::VersionMismatch {
                expected: SPLIT_VERSION,
                found: stat.version,
            });
        }
        if stat.field.trim().is_empty() {
            return Err(SplitError::MissingStatField);
        }
    }

    let mut routed_claims: Vec<Claim> = claims
        .iter()
        .map(|claim| Claim {
            kind: SourceKind::Claim,
            post_id: claim.post_id.to_owned(),
            text: claim.text.to_owned(),
            version: claim.version,
            linked_occurrence: claim
                .linked_occurrence
                .map(|occurrence| occurrence.to_owned()),
            support: ClaimSupport::TopicAndNarrative,
        })
        .collect();
    routed_claims.sort_by(|a, b| {
        a.post_id
            .cmp(&b.post_id)
            .then_with(|| a.text.cmp(&b.text))
            .then_with(|| a.linked_occurrence.cmp(&b.linked_occurrence))
    });

    let mut observations: Vec<Observation> = spans
        .iter()
        .map(|span| Observation {
            kind: SourceKind::Observation,
            occurrence: span.occurrence.to_owned(),
            version: span.version,
            transcript_refs: span.transcript_refs.clone(),
            ui_refs: span.ui_refs.iter().map(|(id, _)| id.clone()).collect(),
            channel_speech: span.signals.channel_speech.clone(),
        })
        .collect();
    observations.sort_by(|a, b| {
        a.occurrence
            .cmp(&b.occurrence)
            .then_with(|| a.version.cmp(&b.version))
            .then_with(|| a.transcript_refs.cmp(&b.transcript_refs))
            .then_with(|| a.ui_refs.cmp(&b.ui_refs))
            .then_with(|| a.channel_speech.cmp(&b.channel_speech))
    });

    let mut routed_stats: Vec<Stat> = stats
        .iter()
        .map(|stat| Stat {
            kind: SourceKind::Stat,
            field: stat.field.to_owned(),
            value: stat.value,
            version: stat.version,
        })
        .collect();
    routed_stats.sort_by(|a, b| a.field.cmp(&b.field).then_with(|| a.value.cmp(&b.value)));

    // No automatic pairing: a claim is missing unless its caller-
    // recorded occurrence was actually supplied. A resolved link
    // never relabels the claim and never creates an observation.
    let missing: Vec<MissingShot> = routed_claims
        .iter()
        .filter(|claim| match &claim.linked_occurrence {
            Some(occurrence) => !observations
                .iter()
                .any(|observation| &observation.occurrence == occurrence),
            None => true,
        })
        .map(|claim| MissingShot {
            post_id: claim.post_id.clone(),
            text: claim.text.clone(),
            linked_occurrence: claim.linked_occurrence.clone(),
        })
        .collect();

    let coverage_complete = !spans.is_empty()
        && spans.iter().all(|span| {
            !span.signals.channel_speech.is_empty()
                && span
                    .signals
                    .channel_speech
                    .iter()
                    .all(|cell| cell.is_some())
        });

    Ok(EvidenceSplit {
        version: SPLIT_VERSION,
        claims: routed_claims,
        observations,
        stats: routed_stats,
        missing,
        coverage_complete,
    })
}

/// Refuses a split that is not at [`SPLIT_VERSION`], so an old split
/// is never silently reused as current.
///
/// # Errors
///
/// Returns [`SplitError::VersionMismatch`] for any other version.
pub fn ensure_current(split: &EvidenceSplit) -> Result<(), SplitError> {
    if split.version == SPLIT_VERSION {
        Ok(())
    } else {
        Err(SplitError::VersionMismatch {
            expected: SPLIT_VERSION,
            found: split.version,
        })
    }
}

#[cfg(test)]
mod tests;
