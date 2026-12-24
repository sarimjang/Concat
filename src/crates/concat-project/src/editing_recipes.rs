//! Read-only recipe candidates for one observed interval. No edit authority.

use crate::Command;
use crate::editing_profile::{Profile, Scope};
use crate::editing_rules::{self, Context, Entry, Facts, Reason, Recipe, Rule, VersionError};
use crate::video_evidence::{SourceSpan, TimeSpan, VideoEvidenceIndex, Visibility};

/// Prerequisite for a proposed step, not permission to perform it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Capability {
    /// Native clip splitting.
    Split,
    /// Native constant speed.
    Speed,
    /// Static attention cue, revision given by the module descriptor.
    Focus(u32),
}

/// Native operations available to the recipe planner after host restrictions.
#[derive(Debug, Clone, Copy)]
pub struct Capabilities {
    split: bool,
    speed: bool,
    focus: Option<u32>,
}
impl Capabilities {
    /// This build's relevant operations, before host restrictions.
    pub fn native() -> Self {
        Self {
            split: true,
            speed: true,
            focus: None,
        }
    }
    /// Describe a hypothetical focus module. Does not register or enable it.
    pub fn describe_focus(self, revision: u32) -> Self {
        Self {
            focus: Some(revision),
            ..self
        }
    }
    /// Optional revision for description only. No module ships in this build.
    pub fn focus_revision(self) -> Option<u32> {
        self.focus
    }
    /// Remove an operation, never add one.
    pub fn without(mut self, op: Capability) -> Self {
        match op {
            Capability::Split => self.split = false,
            Capability::Speed => self.speed = false,
            Capability::Focus(revision) => {
                if self.focus == Some(revision) {
                    self.focus = None;
                }
            }
        }
        self
    }
    /// Check a command kind only, not its payload or applicability to a project.
    pub fn supports(self, command: &Command) -> bool {
        match command {
            Command::SplitClips { .. } => self.split,
            Command::SetClipSpeed { .. } => self.speed,
            _ => false,
        }
    }
}

/// An identity verified by the caller in the given output frame size, in pixels.
#[derive(Debug, Clone, Copy)]
pub struct Target<'a> {
    /// Revision in which identity was verified.
    pub version: u32,
    /// Occurrence in which identity was verified.
    pub occurrence: &'a str,
    /// Opaque UI reference, not a text label.
    pub id: &'a str,
    /// Output width and height, in pixels.
    pub frame: (u32, u32),
}

/// A request for advice, not a previously evaluated report.
#[derive(Debug, Clone, Copy)]
pub struct Request<'a> {
    /// Expected current advice catalog revision.
    pub catalog: u32,
    /// Document revision observed by the caller.
    pub version: u32,
    /// Advice to evaluate now.
    pub rule: Rule,
    /// Required recipe identity and exact revision.
    pub recipe: Recipe,
    /// Explicit confirmation that privacy prerequisites are satisfied.
    pub privacy_resolved: bool,
    /// Proposed integer multiplier for a wait only.
    pub speed: u8,
    /// Positive demonstration context, never inferred from a request for attention.
    pub demonstration: bool,
    /// Independently verified identity for attention only.
    pub target: Option<Target<'a>>,
}

/// One original occurrence, with no conversion between clocks.
#[derive(Debug, Clone, PartialEq)]
pub struct Anchor {
    /// Document revision.
    pub version: u32,
    /// Clip occurrence within that revision.
    pub occurrence: String,
    /// Media identity and observed source-time interval.
    pub source: SourceSpan,
    /// Observed timeline-time interval.
    pub timeline: TimeSpan,
}

/// Declarative intent; no native command or live clip handle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Keep the process, surrounding context and all choices visible.
    Preserve,
    /// Isolate the interval without deleting footage.
    Isolate,
    /// Propose a constant multiplier on that interval.
    Speed(u8),
    /// Static attention cue bound to one verified reference.
    StaticFocus(String),
    /// Leave time for reading the options.
    Read,
    /// Return to the unmodified picture.
    Return,
}
/// A fallback for review only; never applied automatically.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Alternative {
    /// Keep the process at its original speed.
    OriginalSpeed,
    /// Keep the original framing without an attention cue.
    StablePicture,
}
/// Items a downstream reviewer must verify.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Review {
    /// Check source continuity and original context.
    Continuity,
    /// Protect speech and the adjoining audio.
    Speech,
    /// Check the displayed speed against actual timing.
    SpeedLabel,
    /// All choices remain visible and readable.
    Options,
    /// Confirm target identity throughout the cue.
    Visibility,
}
/// Review material only. Actual edits require a separate authorized compiler.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    /// Advice catalog used.
    pub catalog: u32,
    /// Rule provenance, prerequisites, vetoes and counterexample.
    pub rule: Entry,
    /// Matched declaration.
    pub recipe: Recipe,
    /// Original evidence binding.
    pub anchor: Anchor,
    /// Capabilities that must still be available before compilation.
    pub requires: &'static [Capability],
    /// Ordered, non-executable candidate steps.
    pub steps: Vec<Step>,
    /// Permitted alternative, not an automatic substitution.
    pub alternative: Alternative,
    /// Mandatory downstream checks.
    pub review: &'static [Review],
    /// True for a hypothetical module rather than native support.
    pub description_only: bool,
    /// Planning weight, not a runtime estimate.
    pub cost: u8,
}
/// Why no candidate can be supplied. No variant carries partial steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// The requested rules are stale or unknown.
    Catalog(VersionError),
    /// A controlling protection or an ineligible suggestion.
    Advice(Reason),
    /// No single matching visible unretimed occurrence.
    Binding,
    /// The requested declaration does not match current advice.
    Recipe,
    /// A prerequisite is unavailable.
    Missing(Capability),
    /// The requested rate would be invalid or clamped.
    Speed,
    /// The supplied focus descriptor has an incompatible revision.
    ModuleRevision(u32),
    /// A fragment includes itself on this path.
    Cycle,
    /// Too many nested fragments.
    Depth,
    /// Too many emitted steps.
    Steps,
    /// The planning weight exceeds the permitted budget.
    Cost,
}

enum Part<'a> {
    Include(&'a [Part<'a>]),
    Emit(Step),
}
fn unfold(parts: &[Part<'_>]) -> Result<(Vec<Step>, u8), Refusal> {
    fn visit<'a>(
        parts: &'a [Part<'a>],
        path: &mut Vec<&'a [Part<'a>]>,
        steps: &mut Vec<Step>,
        cost: &mut u8,
    ) -> Result<(), Refusal> {
        if path.iter().any(|&ancestor| std::ptr::eq(ancestor, parts)) {
            return Err(Refusal::Cycle);
        }
        if path.len() == 4 {
            return Err(Refusal::Depth);
        }
        path.push(parts);
        for part in parts {
            match part {
                Part::Include(child) => visit(child, path, steps, cost)?,
                Part::Emit(step) => {
                    if steps.len() == 8 {
                        return Err(Refusal::Steps);
                    }
                    *cost += if matches!(step, Step::StaticFocus(_)) {
                        4
                    } else {
                        1
                    };
                    if *cost > 16 {
                        return Err(Refusal::Cost);
                    }
                    steps.push(step.clone());
                }
            }
        }
        path.pop();
        Ok(())
    }
    let mut steps = Vec::new();
    let mut cost = 0;
    visit(parts, &mut Vec::new(), &mut steps, &mut cost)?;
    Ok((steps, cost))
}

impl Target<'_> {
    fn matches(self, span: &crate::video_evidence::EvidenceSpan) -> bool {
        if self.id.trim().is_empty()
            || self.version != span.version
            || self.occurrence != span.occurrence
        {
            return false;
        }
        let mut hits = span.ui_refs.iter().filter(|(id, _)| id == self.id);
        let Some((_, r)) = hits.next() else {
            return false;
        };
        hits.next().is_none()
            && 0. <= r.x0
            && r.x0 < r.x1
            && r.x1 <= f64::from(self.frame.0)
            && 0. <= r.y0
            && r.y0 < r.y1
            && r.y1 <= f64::from(self.frame.1)
    }
}

// S1 has already checked finite seconds and non-overlapping tick ranges.
// Walk complete windows by their exclusive ends, never tick by tick.
fn bind<'a>(
    index: &VideoEvidenceIndex,
    version: u32,
    scope: Scope<'_>,
    mut target: Option<Target<'a>>,
) -> Result<(Anchor, Option<&'a str>), Refusal> {
    let mut tick = 0;
    let mut anchor: Option<Anchor> = None;
    while let Some(&span) = index.spans_at(tick).first() {
        let source = span.source.as_ref().ok_or(Refusal::Binding)?;
        let timeline = span.timeline.ok_or(Refusal::Binding)?;
        if span.version != version
            || span.retimed
            || span.visibility != Visibility::Visible
            || matches!(scope,Scope::Segment(id) if id!=span.occurrence)
            || source.media.trim().is_empty()
            || source.start < 0.
            || source.start >= source.end
            || timeline.start < 0.
            || timeline.start >= timeline.end
        {
            return Err(Refusal::Binding);
        }
        if let Some(a) = &mut anchor {
            if a.occurrence != span.occurrence
                || a.source.media != source.media
                || a.source.end != source.start
                || a.timeline.end != timeline.start
            {
                return Err(Refusal::Binding);
            }
            a.source.end = source.end;
            a.timeline.end = timeline.end;
        } else {
            anchor = Some(Anchor {
                version,
                occurrence: span.occurrence.clone(),
                source: source.clone(),
                timeline,
            });
        }
        target = target.filter(|t| t.matches(span));
        tick = span.range.end;
    }
    Ok((anchor.ok_or(Refusal::Binding)?, target.map(|t| t.id)))
}

/// Evaluate current advice for one complete observation window.
///
/// A privacy stop takes precedence over version errors and all alternatives.
pub fn expand(
    profile: &Profile<'_>,
    index: &VideoEvidenceIndex,
    request: Request<'_>,
    caps: Capabilities,
) -> Result<Plan, Refusal> {
    let s = index.summary();
    let binding = bind(index, request.version, profile.scope(), request.target);
    let context = if s.deliberate_pause {
        Context::Unknown
    } else if request.demonstration {
        Context::Demonstration
    } else if s.running {
        Context::ContinuousWait
    } else {
        Context::Unknown
    };
    let facts = Facts {
        privacy_resolved: request.privacy_resolved && !s.sensitive,
        locked: profile.lock_timing()
            || !profile.required().is_empty()
            || !profile.prohibited().is_empty(),
        complete: s.complete,
        consent_prompt: s.consent,
        action: s.action,
        update: s.first_result || s.update,
        speech: s.speech_activity,
        reading: s.reading,
        context,
        faster: profile.pace_up(),
        visible_verified_target: request.demonstration && matches!(&binding, Ok((_, Some(_)))),
        reduce_motion: profile.reduce_motion(),
    };
    let catalog = if facts.privacy_resolved {
        request.catalog
    } else {
        editing_rules::CURRENT
    };
    let report =
        editing_rules::evaluate(catalog, &facts, &[request.rule]).map_err(Refusal::Catalog)?;
    let outcome = report.outcomes.first().ok_or(Refusal::Recipe)?;
    let recipe = outcome.recipe.ok_or(Refusal::Advice(outcome.reason))?;
    if recipe != request.recipe {
        return Err(Refusal::Recipe);
    }
    let rule = *editing_rules::catalog()
        .iter()
        .find(|entry| entry.rule == outcome.rule)
        .ok_or(Refusal::Recipe)?;
    let (anchor, target) = binding?;
    use Part::{Emit, Include};
    const KEEP: &[Part<'static>] = &[Emit(Step::Preserve)];
    match recipe {
        Recipe::RetainWait(1) => {
            if !caps.split {
                return Err(Refusal::Missing(Capability::Split));
            }
            if !caps.speed {
                return Err(Refusal::Missing(Capability::Speed));
            }
            if request.speed <= 1 || f64::from(request.speed) > crate::model::ranges::MAX_SPEED {
                return Err(Refusal::Speed);
            }
            let (steps, cost) = unfold(&[
                Include(KEEP),
                Emit(Step::Isolate),
                Emit(Step::Speed(request.speed)),
            ])?;
            Ok(Plan {
                catalog: report.version,
                rule,
                recipe,
                anchor,
                requires: &[Capability::Split, Capability::Speed],
                steps,
                alternative: Alternative::OriginalSpeed,
                review: &[Review::Continuity, Review::Speech, Review::SpeedLabel],
                description_only: false,
                cost,
            })
        }
        Recipe::HighlightOperation(1) => {
            let id = target.ok_or(Refusal::Advice(Reason::TargetMissing))?;
            match caps.focus_revision() {
                None => return Err(Refusal::Missing(Capability::Focus(1))),
                Some(1) => (),
                Some(other) => return Err(Refusal::ModuleRevision(other)),
            }
            let (steps, cost) = unfold(&[
                Include(KEEP),
                Emit(Step::StaticFocus(id.into())),
                Emit(Step::Read),
                Emit(Step::Return),
            ])?;
            Ok(Plan {
                catalog: report.version,
                rule,
                recipe,
                anchor,
                requires: &[Capability::Focus(1)],
                steps,
                alternative: Alternative::StablePicture,
                review: &[Review::Continuity, Review::Options, Review::Visibility],
                description_only: true,
                cost,
            })
        }
        _ => Err(Refusal::Recipe),
    }
}

#[cfg(test)]
mod tests;
