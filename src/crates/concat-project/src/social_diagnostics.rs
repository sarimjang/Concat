// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Read-only tutorial diagnostics. A finding describes one observation,
//! not a retention estimate, a platform rule, or permission to edit.

use crate::editing_profile::{PlaybackSize, Profile, Scope};
use crate::editing_rules::{self, Context, Facts, Reason, Rule};
use crate::video_evidence::{EvidenceSpan, VideoEvidenceIndex, Visibility};

/// Revision of the diagnostic semantics, independent of the advice catalog.
pub const REVISION: u32 = 1;

/// A measurement on a particular target, never an editing instruction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Observation {
    /// Look for the first observed result.
    Reveal,
    /// Legibility and attention observations at the requested playback size.
    Cue {
        /// Measured glyph height at playback in pixels.
        height: u32,
        /// Minimum requested for this comparison, not a global threshold.
        minimum: u32,
        /// Whether the glyphs could be resolved when inspected directly.
        legible: Option<bool>,
        /// Whether an observer noticed the cue unaided.
        noticed: Option<bool>,
        /// Simultaneously emphasized targets, including this cue.
        emphasized: Option<u32>,
    },
    /// Prerequisite review for the intended audience.
    Context {
        /// Whether the reviewer is new to this workflow.
        newcomer: bool,
        /// Whether the necessary prerequisite was explained.
        introduced: Option<bool>,
    },
    /// Process requirement independently checked at this observation.
    Wait {
        /// Minimum duration considered long for this particular brief.
        minimum_seconds: f64,
        /// Whether the full original wait is required.
        necessary: Option<bool>,
    },
}

/// Position and provenance of observations from one playback review.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Probe<'a> {
    /// Expected evidence revision.
    pub version: u32,
    /// Clip instance, not the reusable media ID.
    pub occurrence: &'a str,
    /// S1 tick, not seconds.
    pub tick: u32,
    /// Verified UI reference within this occurrence.
    pub target: &'a str,
    /// Resolution of these measurements and S1 output-frame coordinates.
    pub size: PlaybackSize,
    /// Evidence observed at this position.
    pub observation: Observation,
}

/// Reason for declining to diagnose. No abstention authorizes changing timing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Abstain {
    /// Privacy not cleared for the evidence set.
    Privacy,
    /// Coverage or channel evidence is missing.
    Incomplete,
    /// Version, occurrence, scope or playback dimensions do not match.
    Binding,
    /// Missing or invalid timeline or source position.
    Position,
    /// No single verified visible target inside the output.
    Picture,
    /// Observation does not establish the requested fact.
    Unsupported,
    /// Current E0 rule or explicit protection vetoes pace advice.
    Rule(crate::editing_rules::Reason),
}

/// Possible issue or milestone to review, never a judgement about all viewers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Finding {
    /// The first observed result, not necessarily a late reveal.
    FirstResult,
    /// Small or blurred text at this size.
    Readability,
    /// A clear, isolated cue went unnoticed.
    MissedCue,
    /// Several targets compete for attention.
    Competition,
    /// A prerequisite is missing for a new viewer.
    MissingContext,
    /// A verified wait is long relative to the requested budget.
    ExcessWait,
}

/// What could be compared by a reviewer without modifying the edit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alternative {
    /// Compare a result-first opening with the present order.
    CompareOpening,
    /// Compare a more legible rendering.
    Enlarge,
    /// Compare an isolated static pointer.
    StaticCue,
    /// Compare a sequence with one highlighted target at a time.
    Separate,
    /// Compare a brief explanation of the prerequisite.
    Explain,
    /// Compare preserving the entire process at a faster rate.
    ComparePace,
}

/// A review point linked directly to the original S1 span.
#[derive(Debug, PartialEq)]
pub struct Diagnostic<'a> {
    /// Original half-open time bounds and independent evidence flags.
    pub span: &'a EvidenceSpan,
    /// Exact playback observation, including target and location.
    pub probe: Probe<'a>,
    /// Diagnostic rules revision.
    pub revision: u32,
    /// Advice catalog revision if consulted.
    pub catalog: Option<u32>,
    /// What the observation supports.
    pub finding: Finding,
    /// Non-destructive comparison, not a selected strategy.
    pub alternative: Alternative,
    /// Why this interpretation is plausible.
    pub reason: &'static str,
    /// A plausible different explanation to check.
    pub counterexample: &'static str,
    /// What the observation cannot establish.
    pub uncertainty: &'static str,
}

/// Check one observation without accepting an externally guessed timeline time.
///
/// # Errors
/// Returns an explicit abstention when no trustworthy interpretation is available.
pub fn diagnose<'a>(
    profile: &Profile<'_>,
    index: &'a VideoEvidenceIndex,
    privacy_resolved: bool,
    probe: Probe<'a>,
) -> Result<Diagnostic<'a>, Abstain> {
    let summary = index.summary();
    if !privacy_resolved || summary.sensitive {
        return Err(Abstain::Privacy);
    }
    if !summary.complete {
        return Err(Abstain::Incomplete);
    }
    let span = *index
        .spans_at(probe.tick)
        .first()
        .ok_or(Abstain::Position)?;
    if probe.version != span.version
        || probe.occurrence != span.occurrence
        || profile.playback_size() != Some(probe.size)
        || matches!(profile.scope(),Scope::Segment(id) if id!=span.occurrence)
    {
        return Err(Abstain::Binding);
    }
    let time = span.timeline.ok_or(Abstain::Position)?;
    let source = span.source.as_ref().ok_or(Abstain::Position)?;
    if source.media.trim().is_empty()
        || source.start < 0.
        || source.start >= source.end
        || time.start < 0.
        || time.start >= time.end
    {
        return Err(Abstain::Position);
    }
    let mut hits = span.ui_refs.iter().filter(|(id, _)| id == probe.target);
    let (_, r) = hits.next().ok_or(Abstain::Picture)?;
    if probe.target.trim().is_empty()
        || hits.next().is_some()
        || span.visibility != Visibility::Visible
        || !(0. <= r.x0
            && r.x0 < r.x1
            && r.x1 <= f64::from(probe.size.width)
            && 0. <= r.y0
            && r.y0 < r.y1
            && r.y1 <= f64::from(probe.size.height))
    {
        return Err(Abstain::Picture);
    }
    let (finding, alternative, reason, counterexample, uncertainty) = match probe.observation {
        Observation::Reveal => return reveal(index, span, probe),
        Observation::Cue {
            height,
            minimum,
            legible,
            noticed,
            emphasized,
        } => {
            if height == 0
                || minimum == 0
                || f64::from(height) > r.y1 - r.y0
                || minimum > probe.size.height
                || emphasized == Some(0)
            {
                return Err(Abstain::Unsupported);
            }
            if height < minimum || legible == Some(false) {
                (
                    Finding::Readability,
                    Alternative::Enlarge,
                    "Glyphs are below the brief's minimum or unresolved on inspection",
                    "An expert may recognize the icon without reading",
                    "Other playback sizes were not assessed",
                )
            } else if legible == Some(true) && noticed == Some(false) {
                match emphasized {
                    Some(1) => (
                        Finding::MissedCue,
                        Alternative::StaticCue,
                        "A readable isolated cue was missed",
                        "The cue may appear before its explanation",
                        "One observation does not establish general visibility",
                    ),
                    Some(2..) => (
                        Finding::Competition,
                        Alternative::Separate,
                        "Several simultaneous highlights accompanied a missed cue",
                        "The targets may need simultaneous comparison",
                        "Competition is a hypothesis, not measured causality",
                    ),
                    _ => return Err(Abstain::Unsupported),
                }
            } else {
                return Err(Abstain::Unsupported);
            }
        }
        Observation::Context {
            newcomer: true,
            introduced: Some(false),
        } if profile.audience().is_some_and(|a| !a.trim().is_empty()) => (
            Finding::MissingContext,
            Alternative::Explain,
            "A newcomer lacked a prerequisite that was not introduced",
            "Returning viewers may already know it",
            "The intended audience may differ from the reviewer",
        ),
        Observation::Wait {
            minimum_seconds,
            necessary: Some(false),
        } if !span.retimed
            && minimum_seconds.is_finite()
            && minimum_seconds > 0.
            && time.end - time.start >= minimum_seconds =>
        {
            check_pace(profile, span)?;
            (
                Finding::ExcessWait,
                Alternative::ComparePace,
                "Optional running time reached the brief's threshold",
                "Real elapsed time may itself be instructional",
                "No viewer drop-off is inferred",
            )
        }
        _ => return Err(Abstain::Unsupported),
    };
    let catalog = (finding == Finding::ExcessWait).then_some(editing_rules::CURRENT);
    Ok(Diagnostic {
        span,
        probe,
        revision: REVISION,
        catalog,
        finding,
        alternative,
        reason,
        counterexample,
        uncertainty,
    })
}

// Called only after the whole index passed privacy and completeness checks.
fn check_pace(profile: &Profile<'_>, span: &EvidenceSpan) -> Result<(), Abstain> {
    let s = &span.signals;
    let facts = Facts {
        privacy_resolved: true,
        complete: true,
        locked: profile.lock_timing()
            || !profile.required().is_empty()
            || !profile.prohibited().is_empty(),
        faster: profile.pace_up(),
        consent_prompt: s.consent,
        action: s.action,
        update: s.update || s.first_result,
        speech: s.channel_speech.contains(&Some(true)),
        reading: s.reading,
        context: if s.running && !s.deliberate_pause {
            Context::ContinuousWait
        } else {
            Context::Unknown
        },
        ..Facts::default()
    };
    let report = editing_rules::evaluate(editing_rules::CURRENT, &facts, &[Rule::Speed])
        .map_err(|_| Abstain::Unsupported)?;
    let outcome = report.outcomes.first().ok_or(Abstain::Unsupported)?;
    if outcome.reason != Reason::Eligible || outcome.recipe.is_none() {
        return Err(Abstain::Rule(outcome.reason));
    }
    Ok(())
}

fn reveal<'a>(
    index: &VideoEvidenceIndex,
    span: &'a EvidenceSpan,
    probe: Probe<'a>,
) -> Result<Diagnostic<'a>, Abstain> {
    if !span.signals.first_result {
        return Err(Abstain::Unsupported);
    }
    // S1 proves coverage of ticks, not adjacency of timeline intervals.
    // Walk by span boundaries so a long observation costs a single lookup.
    let mut tick = span.range.start;
    let mut boundary = span.timeline.ok_or(Abstain::Position)?.start;
    while tick > 0 {
        let earlier = *index
            .spans_at(tick - 1)
            .first()
            .ok_or(Abstain::Incomplete)?;
        let previous = earlier.timeline.ok_or(Abstain::Position)?;
        if previous.start < 0. || previous.start >= previous.end || previous.end != boundary {
            return Err(Abstain::Position);
        }
        if earlier.signals.first_result {
            return Err(Abstain::Unsupported);
        }
        boundary = previous.start;
        tick = earlier.range.start;
    }
    Ok(Diagnostic {
        span,
        probe,
        revision: REVISION,
        catalog: None,
        finding: Finding::FirstResult,
        alternative: Alternative::CompareOpening,
        reason: "First result marked in the observed picture",
        counterexample: "The preceding setup may be essential",
        uncertainty: "Timing does not establish viewer loss",
    })
}
#[cfg(test)]
mod tests;
