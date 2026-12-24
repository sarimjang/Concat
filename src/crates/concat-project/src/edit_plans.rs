// SPDX-License-Identifier: AGPL-3.0-or-later

//! Read-only edit plans for one diagnosed comparison. No timeline authority.

use crate::editing_profile::{Profile, Scope};
use crate::editing_recipes::{Capabilities, Refusal, Request, expand};
use crate::editing_rules::{CURRENT, Reason, Recipe, Rule};
use crate::editing_strategies::{Comparison, Guide, Opening};
use crate::mask_rect::MaskRect;
use crate::model::Clip;
use crate::social_diagnostics::{Abstain, Finding};
use crate::source_map::engine_clip;
use crate::video_evidence::{SourceSpan, TimeSpan, VideoEvidenceIndex};
use concat_core::Rational;

/// Which opening a plan uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanKind {
    /// The recorded order.
    Original,
    /// The first evidenced result, then the recorded order.
    ResultFirst,
}

/// One named step a plan needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum StepName {
    /// Show one shot.
    Show,
    /// Play one shot faster.
    Speed,
    /// Show an attention cue.
    Focus,
}

/// A required or reviewed step, in plan order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlanStep {
    /// Index in the comparison body the step belongs to.
    pub step: usize,
    /// What the step does.
    pub name: StepName,
    /// Whether a plan cannot be made without it.
    pub required: bool,
}

/// The evidence one shot rests on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EvidenceRef {
    /// What the diagnosis found.
    pub finding: Finding,
    /// Why the finding is plausible.
    pub reason: &'static str,
    /// A different explanation to check.
    pub counterexample: &'static str,
    /// What the observation cannot establish.
    pub uncertainty: &'static str,
}

/// Where a shot's evidence came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Provenance {
    /// Evidence version.
    pub version: u32,
    /// Advice catalog consulted, when one was.
    pub catalog: Option<u32>,
    /// Diagnostic semantics revision, when a diagnosis supplied one.
    pub revision: Option<u32>,
}

/// What separates one shot from the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transition {
    /// No observed join.
    None,
    /// The shots touch, so the join is a cut.
    Cut,
}

/// The pace a shot is kept at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pace {
    /// As recorded.
    Original,
    /// A faster rate the evidence and capabilities support.
    Faster(u8),
}

/// One shot of a plan.
#[derive(Clone, Debug, PartialEq)]
pub struct Shot {
    /// Index in the comparison body.
    pub step: usize,
    /// Clip occurrence.
    pub occurrence: String,
    /// Observed source interval.
    pub source: SourceSpan,
    /// Observed timeline interval.
    pub timeline: TimeSpan,
    /// Verified interface target, when there is exactly one.
    pub focus: Option<MaskRect>,
    /// Attention guide from the strategy.
    pub motion: Guide,
    /// Length of the observed interval.
    pub dwell: Rational,
    /// Join with the previous shot.
    pub transition: Transition,
    /// Diagnostics this shot rests on.
    pub evidence: Vec<EvidenceRef>,
    /// Whether the composition is locked.
    pub locked: bool,
    /// Where the evidence came from.
    pub provenance: Provenance,
    /// Kept pace.
    pub pace: Pace,
    /// Controlling protection, when one stopped a faster pace.
    pub protected: Option<Reason>,
}

/// A cut that was weighed, with its verdict.
#[derive(Clone, Debug, PartialEq)]
pub struct AlternativeCut {
    /// Name shown to the reviewer.
    pub name: String,
    /// Step names the alternative would need.
    pub steps: Vec<String>,
    /// Estimated seconds it would save.
    pub expected_delta: Rational,
    /// Why it was not chosen, when it was refused.
    pub veto: Option<crate::fine_cut::Veto>,
    /// Whether it changes nothing.
    pub no_effect: bool,
}

/// One readable, non-executable plan.
#[derive(Clone, Debug, PartialEq)]
pub struct EditPlan {
    /// Which opening it uses.
    pub kind: PlanKind,
    /// Opening it represents.
    pub opening: Opening,
    /// Shots in plan order.
    pub shots: Vec<Shot>,
    /// Steps in plan order.
    pub steps: Vec<PlanStep>,
    /// Every weighed alternative, including refused and no-effect ones.
    pub alternatives: Vec<AlternativeCut>,
}

/// Why the result-first opening was not made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpeningVeto {
    /// No first result is evidenced.
    MissingResult,
    /// The creator locked the timing or the content.
    Locked,
}

/// Both openings for one comparison.
#[derive(Clone, Debug, PartialEq)]
pub struct PlanSet {
    /// The recorded order.
    pub original: EditPlan,
    /// The result-first opening, or why it is absent.
    pub result_first: Result<EditPlan, OpeningVeto>,
}

/// Why no plan can be supplied. No variant carries partial steps.
#[derive(Clone, Debug, PartialEq)]
pub enum PlanRefusal {
    /// Unresolved privacy: stop rather than pass the original through.
    Stop,
    /// No steps were supplied.
    Empty,
    /// A diagnostic abstained for a non-protection reason.
    Evidence(Abstain),
    /// A step is outside the clip, crosses occurrences, or is reversed.
    Binding,
    /// A step was made against another evidence version.
    Version {
        /// Version the index holds.
        expected: u32,
        /// Version the step was made against.
        found: u32,
    },
    /// No observation covers a step.
    Missing(u32),
    /// The requested speed cannot be planned.
    Recipe(Refusal),
}

/// Everything a plan needs, borrowed and unmodified.
pub struct Source<'a> {
    /// This session's intent.
    pub profile: &'a Profile<'a>,
    /// The one occurrence being planned.
    pub clip: &'a Clip,
    /// Observed evidence.
    pub index: &'a VideoEvidenceIndex,
    /// Whether privacy was cleared outside the evidence.
    pub privacy_resolved: bool,
    /// The diagnosed, chosen strategy for each step.
    pub comparison: &'a Comparison<'a>,
    /// Available native operations.
    pub caps: Capabilities,
    /// Requested faster rate, if any.
    pub speed: Option<u8>,
    /// Weighed cuts from upstream planners.
    pub alternatives: &'a [AlternativeCut],
}

/// One sentence of a post and the video evidence for it, if any.
pub struct Claim<'a> {
    /// The sentence as written.
    pub text: &'a str,
    /// Independent evidence that shows it, never the sentence itself.
    pub evidence: Option<&'a str>,
}

/// A post split into what it says, what is shown, and what is missing.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Storyboard<'a> {
    /// Every sentence, unchanged.
    pub claims: Vec<&'a str>,
    /// Only independently supplied evidence.
    pub evidence: Vec<&'a str>,
    /// Claims no evidence shows, as missing shots.
    pub missing: Vec<&'a str>,
}

/// Plans both openings from one diagnosed comparison.
///
/// # Errors
///
/// Refuses the whole set on unresolved privacy, a missing or mismatched
/// observation, a step outside the clip, or a requested speed that cannot
/// be planned. No partial plan is returned.
pub fn plan(source: Source<'_>) -> Result<PlanSet, PlanRefusal> {
    let Source {
        profile,
        clip,
        index,
        privacy_resolved,
        comparison,
        caps,
        speed,
        alternatives,
    } = source;
    // Privacy stops before any other failure, even an empty batch.
    if !privacy_resolved || index.summary().sensitive {
        return Err(PlanRefusal::Stop);
    }
    if comparison.body.is_empty() {
        return Err(PlanRefusal::Empty);
    }
    if matches!(profile.scope(), Scope::Segment(id) if id != clip.id) {
        return Err(PlanRefusal::Binding);
    }
    let engine = engine_clip(clip);
    let locked =
        profile.lock_timing() || !profile.required().is_empty() || !profile.prohibited().is_empty();

    let mut shots = Vec::with_capacity(comparison.body.len());
    let mut previous_end: Option<Rational> = None;
    for (step, treatment) in comparison.body.iter().enumerate() {
        let probe = treatment.probe;
        let covering = index.spans_at(probe.tick);
        let span = covering
            .first()
            .copied()
            .ok_or(PlanRefusal::Missing(probe.tick))?;
        if span.version != probe.version {
            return Err(PlanRefusal::Version {
                expected: span.version,
                found: probe.version,
            });
        }
        if span.occurrence != clip.id || probe.occurrence != clip.id {
            return Err(PlanRefusal::Binding);
        }
        let timeline = span.timeline.ok_or(PlanRefusal::Binding)?;
        let source = span.source.as_ref().ok_or(PlanRefusal::Binding)?;
        let start = Rational::approximate(timeline.start).ok_or(PlanRefusal::Binding)?;
        let end = Rational::approximate(timeline.end).ok_or(PlanRefusal::Binding)?;
        let source_start = Rational::approximate(source.start).ok_or(PlanRefusal::Binding)?;
        let source_end = Rational::approximate(source.end).ok_or(PlanRefusal::Binding)?;
        let mapped_end = if end == engine.start + engine.duration {
            Some(engine.source_start + engine.source_duration())
        } else {
            engine.source_time_at(end)
        };
        if source.media != clip.media_id
            || start < engine.start
            || end > engine.start + engine.duration
            || source_start < engine.source_start
            || source_end > engine.source_start + engine.source_duration()
            || start >= end
            || source_start >= source_end
            || engine.source_time_at(start) != Some(source_start)
            || mapped_end != Some(source_end)
        {
            return Err(PlanRefusal::Binding);
        }

        let dwell =
            Rational::approximate(timeline.end - timeline.start).ok_or(PlanRefusal::Binding)?;
        let transition = match previous_end {
            Some(previous) if previous == start => Transition::Cut,
            _ => Transition::None,
        };
        previous_end = Some(end);

        let mut targets = span
            .ui_refs
            .iter()
            .filter(|(id, _)| id == probe.target)
            .map(|(_, rect)| *rect);
        let focus = match (targets.next(), targets.next()) {
            (Some(rect), None) => Some(rect),
            _ => None,
        };

        let evidence = treatment
            .diagnosis
            .as_ref()
            .ok()
            .map(|diagnosis| EvidenceRef {
                finding: diagnosis.finding,
                reason: diagnosis.reason,
                counterexample: diagnosis.counterexample,
                uncertainty: diagnosis.uncertainty,
            })
            .into_iter()
            .collect();
        let mut protected = match treatment.diagnosis {
            Err(Abstain::Rule(reason)) => Some(reason),
            Err(other) => return Err(PlanRefusal::Evidence(other)),
            Ok(_) => None,
        };
        let mut pace = Pace::Original;
        if let Some(rate) = speed
            && let Ok(diagnosis) = &treatment.diagnosis
            && diagnosis.finding == Finding::ExcessWait
        {
            let request = Request {
                catalog: CURRENT,
                version: probe.version,
                rule: Rule::Speed,
                recipe: Recipe::RetainWait(1),
                privacy_resolved: true,
                speed: rate,
                demonstration: false,
                target: None,
            };
            match expand(profile, index, request, caps) {
                Ok(_) => pace = Pace::Faster(rate),
                Err(Refusal::Advice(reason)) => protected = Some(reason),
                Err(other) => return Err(PlanRefusal::Recipe(other)),
            }
        }
        let diagnosis = treatment.diagnosis.as_ref().ok();
        shots.push(Shot {
            step,
            occurrence: span.occurrence.clone(),
            source: (*source).clone(),
            timeline,
            focus,
            motion: treatment.guide,
            dwell,
            transition,
            evidence,
            locked,
            provenance: Provenance {
                version: probe.version,
                catalog: diagnosis.and_then(|diagnosis| diagnosis.catalog),
                revision: diagnosis.map(|diagnosis| diagnosis.revision),
            },
            pace,
            protected,
        });
    }

    let alternatives = alternatives.to_vec();
    let original = EditPlan {
        kind: PlanKind::Original,
        opening: Opening::Original,
        steps: steps_for(&shots),
        shots: shots.clone(),
        alternatives: alternatives.clone(),
    };
    let result_first = match shots.iter().position(|shot| {
        shot.evidence
            .iter()
            .any(|line| line.finding == Finding::FirstResult)
    }) {
        Some(_) if locked => Err(OpeningVeto::Locked),
        Some(at) => {
            let mut reordered = shots;
            let moved = reordered.remove(at);
            reordered.insert(0, moved);
            Ok(EditPlan {
                kind: PlanKind::ResultFirst,
                opening: Opening::Result,
                steps: steps_for(&reordered),
                shots: reordered,
                alternatives,
            })
        }
        None => Err(OpeningVeto::MissingResult),
    };
    Ok(PlanSet {
        original,
        result_first,
    })
}

/// The steps of one plan, in shot order.
fn steps_for(shots: &[Shot]) -> Vec<PlanStep> {
    let mut steps = Vec::new();
    for shot in shots {
        steps.push(PlanStep {
            step: shot.step,
            name: StepName::Show,
            required: true,
        });
        if matches!(shot.pace, Pace::Faster(_)) {
            steps.push(PlanStep {
                step: shot.step,
                name: StepName::Speed,
                required: true,
            });
        }
        if shot.motion != Guide::None {
            steps.push(PlanStep {
                step: shot.step,
                name: StepName::Focus,
                required: false,
            });
        }
    }
    steps
}

/// Splits a post into claims, independently evidenced items, and missing
/// shots. Claim text never becomes evidence.
pub fn storyboard<'a>(claims: &[Claim<'a>]) -> Storyboard<'a> {
    let mut board = Storyboard::default();
    for claim in claims {
        board.claims.push(claim.text);
        match claim.evidence {
            Some(evidence) if !evidence.trim().is_empty() => board.evidence.push(evidence),
            _ => board.missing.push(claim.text),
        }
    }
    board
}

#[cfg(test)]
mod tests;
