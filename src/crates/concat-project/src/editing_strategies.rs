// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Read-only tutorial strategies. Opening previews cite evidence; the body
//! retains its original order. No command, render or audience prediction.
use crate::editing_profile::Profile;
use crate::social_diagnostics::{self, Abstain, Diagnostic, Finding, Observation, Probe};
use crate::video_evidence::VideoEvidenceIndex;

/// The explicit choice for this comparison, not a persistent preference.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Opening {
    /// Preserve the recorded order.
    #[default]
    Original,
    /// Preview the first observed outcome.
    Result,
    /// Start with the missing prerequisite.
    Problem,
    /// Compare a verified expectation and the surprising actual result.
    Contrast,
}
/// Medium retained with each historical hypothesis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// Text informs topic and narrative only.
    Text,
    /// A comparable video observation is still not a causal estimate.
    Video,
}
/// Human-reviewed aggregate; no post, account token or raw comments needed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ObservationSource<'a> {
    /// Source identifier supplied by the authorized reviewer.
    pub origin: &'a str,
    /// Format at that source, not the requested export format.
    pub format: Format,
    /// Number of comparable observations.
    pub samples: u32,
    /// Limitations of the comparison.
    pub limits: &'a str,
    /// Topic or narrative hypothesis only.
    pub hypothesis: &'a str,
}
/// Independent style roles for a single treatment. No global preference.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Palette {
    /// Cool blue primary accent.
    #[default]
    Cool,
    /// Warm amber primary accent.
    Warm,
}
/// Illumination outside the operation area.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Light {
    /// Preserve original lighting.
    Off,
    /// Blue rim light.
    Rim,
    /// Amber bounce light.
    Bounce,
}
/// Type direction independent of the primary accent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Type {
    /// Technical labels.
    Mono,
    /// Humanist sans serif labels.
    Sans,
}
/// Role of a possible backing track.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sound {
    /// Original sound only.
    Original,
    /// Light rhythmic bed below speech.
    Pulse,
    /// Soft sustained tone below speech.
    Pad,
}
/// An adjustable set of roles for one shot, not a renderer preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Style {
    /// Single primary accent for the outline and headings.
    pub primary: Palette,
    /// Keep the spatial reference unless a verified treatment replaces it.
    pub composition: PictureRole,
    /// Optional light outside important content.
    pub light: Light,
    /// Type treatment for labels only.
    pub typography: Type,
    /// One cue role, never color alone.
    pub motion: Guide,
    /// Compare an intact faster process only with current E0 support.
    pub compare_pace: bool,
    /// Sound design intent, without touching source audio.
    pub sound: Sound,
}
/// How the picture relates to the operation space.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PictureRole {
    /// Fixed full context.
    Wide,
    /// Local detail with a return to the original view.
    DetailAndReturn,
    /// A labeled insert alongside the original.
    Alongside,
}
/// Optional per-brief overrides for the two variants.
#[derive(Default, Debug, Clone, Copy)]
pub struct Mix {
    /// Preferred primary accent for this comparison.
    pub primary: Palette,
    /// Override the selected variant's type direction.
    pub typography: Option<Type>,
    /// Override the selected variant's soundtrack direction, subject to reading protection.
    pub sound: Option<Sound>,
}
/// Reasons why optional input was not used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ignored {
    /// No permission to use this observation.
    Unauthorized,
    /// Missing source, samples, topic or limitations.
    Insufficient,
    /// Reference feature ingestion is unavailable for the requested version.
    ReferenceUnavailable(u32),
}
/// Local evidence supplied by a reviewer for this exact ordered set of steps.
#[derive(Debug, Clone, Copy, Default)]
pub struct Brief<'a> {
    /// Optional review and whether this use has permission.
    pub history: Option<(ObservationSource<'a>, bool)>,
    /// Optional reference revision requested by the creator.
    pub reference: Option<u32>,
    /// Current creative direction; only the explicit overrides are applied.
    pub mix: Mix,
    /// Preferred opening, subject to evidence and locks.
    pub opening: Opening,
    /// Independently confirmed counterexample: problem and result step indices.
    pub verified_contrast: Option<[usize; 2]>,
}
/// Independent review for this exact target and playback observation.
/// Supply only verified visible readings. Never supply masked text.
#[derive(Debug, Clone, Copy, Default)]
pub enum Detail<'a> {
    /// No additional evidence.
    #[default]
    None,
    /// The original can resolve the detail and the crop retains location and result.
    SafeCloseUp,
    /// Both readings independently verified on the same visible original.
    Readings(&'a str, &'a str),
    /// Cross-window sequence confirmed complete through this result.
    Workflow {
        /// Step containing the initial action.
        action: usize,
        /// Step containing the permission prompt.
        consent: usize,
    },
    /// Protected content, including text that must never be reconstructed.
    Masked,
}
/// Proposed picture. The recorded alternative always remains available.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Picture<'a> {
    /// Retain the original, with existing protections.
    Original,
    /// Keep the original pending a human check.
    Review,
    /// Compare a local enlargement that preserves context.
    CloseUp,
    /// Re-typeset the exact verified wording.
    Reflow(&'a str),
    /// Reference observed steps only; do not infer a click or delivery.
    Diagram([usize; 3]),
}
impl Picture<'_> {
    /// Required disclosure for non-original reconstructions.
    pub fn label(self) -> Option<&'static str> {
        match self {
            Self::Reflow(_) => Some("依實錄重排"),
            Self::Diagram(_) => Some("流程示意"),
            _ => None,
        }
    }
}
/// A non-color cue, not an animation command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Guide {
    /// Do not add emphasis.
    None,
    /// Static outline.
    Static,
    /// Light pointer.
    Light,
    /// Strong local outline without moving the viewport.
    Local,
    /// Show competing outlines separately.
    Separate,
}
/// One playback observation with its local teaching constraints.
#[derive(Debug, Clone, Copy)]
pub struct Step<'a> {
    /// S2 question on this exact occurrence, target and playback size.
    pub probe: Probe<'a>,
    /// All options and required context remain visible in the proposed treatment.
    pub options_intact: bool,
    /// Details reviewed for this particular probe only.
    pub detail: Detail<'a>,
    /// A consequential target, independent of its legibility.
    pub important: bool,
    /// Confirmed spare time after the full required reading interval.
    pub spare: bool,
}
/// Why an alternative cannot replace the recorded opening.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Veto {
    /// Explicit preservation requirements.
    Locked,
    /// No verified prerequisite gap.
    NoProblem,
    /// No verified first result.
    NoResult,
    /// No corroborated ordered counterexample.
    NoPair,
}
/// Evidence references are indices into the unchanged body, not timestamps.
#[derive(Debug, PartialEq, Eq)]
pub struct Openings {
    /// Problem-first evidence or refusal.
    pub problem: Result<usize, Veto>,
    /// Result-first evidence or refusal.
    pub result: Result<usize, Veto>,
    /// Matched contrast evidence or refusal.
    pub contrast: Result<[usize; 2], Veto>,
    /// Requested alternative or the original when unsupported.
    pub selected: Opening,
}
/// Whole-batch rejection; never proceed with an unchecked suffix.
#[derive(Debug, PartialEq, Eq)]
pub enum Block {
    /// S2 cannot establish a safe binding.
    Evidence(Abstain),
    /// At least one observation is needed.
    Empty,
    /// Overlapping or reversed timeline intervals.
    Order,
}
/// An uncut step including its original diagnostic or non-fatal veto.
#[derive(Debug, PartialEq)]
pub struct Treatment<'a> {
    /// The unchanged evidence and current rule outcome.
    pub diagnosis: Result<Diagnostic<'a>, Abstain>,
    /// Preferred picture, subject to validation before any use.
    pub picture: Picture<'a>,
    /// Preferred guidance, with a static outline as motion-free alternative.
    pub guide: Guide,
    /// Cool and warm alternatives respectively.
    pub variants: [Style; 2],
    /// The explicitly chosen combination, after safeguards.
    pub selected: Style,
    /// Original observation including its scope even on abstention.
    pub probe: Probe<'a>,
}
/// An immutable-input comparison, never an executable plan.
#[derive(Debug, PartialEq)]
pub struct Comparison<'a> {
    /// Strategy semantics revision.
    pub revision: u32,
    /// Choices and the evidence needed for each.
    pub openings: Openings,
    /// Every supplied step in the original order.
    pub body: Vec<Treatment<'a>>,
    /// Topic context only; never taken as a pacing or transition signal.
    pub history: Option<Result<ObservationSource<'a>, Ignored>>,
    /// Unavailable reference version, if one was requested.
    pub reference: Option<Ignored>,
    /// Original style wording for review, not a parsed command.
    pub direction: Option<&'a str>,
}
/// Evaluate against the current profile and evidence, not a cached finding.
///
/// # Errors
/// Fails atomically on privacy, incomplete or invalid anchors, or invalid order.
pub fn compare<'a>(
    profile: &Profile<'a>,
    index: &'a VideoEvidenceIndex,
    privacy_resolved: bool,
    brief: Brief<'a>,
    steps: &[Step<'a>],
) -> Result<Comparison<'a>, Block> {
    if !privacy_resolved || index.summary().sensitive {
        return Err(Block::Evidence(Abstain::Privacy));
    }
    if steps.is_empty() {
        return Err(Block::Empty);
    }
    let mut body = Vec::with_capacity(steps.len());
    let mut end = 0.;
    let mut last = None;
    for step in steps {
        let probe = step.probe;
        let diagnosis = social_diagnostics::diagnose(profile, index, privacy_resolved, probe);
        if let Err(e) = diagnosis
            && !matches!(e, Abstain::Unsupported | Abstain::Rule(_))
        {
            return Err(Block::Evidence(e));
        }
        let time = index
            .spans_at(probe.tick)
            .first()
            .and_then(|s| s.timeline)
            .ok_or(Block::Evidence(Abstain::Position))?;
        if time.start < end || last.is_some_and(|t| probe.tick <= t) {
            return Err(Block::Order);
        }
        end = time.end;
        last = Some(probe.tick);
        // S0 prohibitions are free text. Without a verified mapping to a
        // narrower region we cannot assume this target is exempt.
        let picture = if profile.prohibited().is_empty() {
            picture(step, diagnosis.as_ref().ok(), &body)
        } else {
            Picture::Review
        };
        let guide = guidance(
            step,
            diagnosis.as_ref().ok(),
            picture,
            profile.reduce_motion(),
        );
        let decorate = step.spare
            && !profile.reduce_motion()
            && picture == Picture::Original
            && diagnosis
                .as_ref()
                .is_ok_and(|d| !d.span.signals.reading && !d.span.signals.consent);
        let pace = picture != Picture::Review
            && diagnosis
                .as_ref()
                .is_ok_and(|d| d.finding == Finding::ExcessWait);
        let (variants, selected) = styles(brief.mix, picture, guide, decorate, pace);
        body.push(Treatment {
            probe,
            diagnosis,
            picture,
            guide,
            variants,
            selected,
        });
    }
    let locked =
        profile.lock_timing() || !profile.required().is_empty() || !profile.prohibited().is_empty();
    let openings = openings(brief, &body, locked);
    let history = brief.history.map(|(source, allowed)| {
        if !allowed {
            Err(Ignored::Unauthorized)
        } else if source.samples == 0
            || [source.origin, source.limits, source.hypothesis]
                .iter()
                .any(|s| s.trim().is_empty())
        {
            Err(Ignored::Insufficient)
        } else {
            Ok(source)
        }
    });
    Ok(Comparison {
        revision: 1,
        openings,
        body,
        history,
        reference: brief.reference.map(Ignored::ReferenceUnavailable),
        direction: profile.style(),
    })
}

fn styles(
    mix: Mix,
    picture: Picture<'_>,
    motion: Guide,
    decorate: bool,
    compare_pace: bool,
) -> ([Style; 2], Style) {
    let composition = match picture {
        Picture::CloseUp => PictureRole::DetailAndReturn,
        Picture::Reflow(_) | Picture::Diagram(_) => PictureRole::Alongside,
        _ => PictureRole::Wide,
    };
    let variants = [Palette::Cool, Palette::Warm].map(|primary| {
        let (typography, light, sound) = match primary {
            Palette::Cool => (Type::Mono, Light::Rim, Sound::Pulse),
            Palette::Warm => (Type::Sans, Light::Bounce, Sound::Pad),
        };
        Style {
            primary,
            composition,
            light: if decorate { light } else { Light::Off },
            typography,
            motion,
            compare_pace,
            sound: if decorate { sound } else { Sound::Original },
        }
    });
    let mut selected = variants[usize::from(mix.primary == Palette::Warm)];
    selected.typography = mix.typography.unwrap_or(selected.typography);
    if decorate {
        selected.sound = mix.sound.unwrap_or(selected.sound);
    }
    (variants, selected)
}

fn picture<'a>(
    step: &Step<'a>,
    diagnosis: Option<&Diagnostic<'_>>,
    body: &[Treatment<'_>],
) -> Picture<'a> {
    if !step.options_intact || matches!(step.detail, Detail::Masked) {
        return Picture::Review;
    }
    if let Detail::Workflow { action, consent } = step.detail {
        // The compact three-event diagram is deliberately limited to a complete
        // contiguous chain. Never skip over an unchecked intermediate operation.
        let [.., first, second] = body else {
            return Picture::Review;
        };
        if action != body.len() - 2
            || consent != body.len() - 1
            || first.picture == Picture::Review
            || second.picture == Picture::Review
        {
            return Picture::Review;
        }
        if let (Ok(a), Ok(b), Some(c)) = (&first.diagnosis, &second.diagnosis, diagnosis)
            && a.span.signals.action
            && b.span.signals.consent
            && c.finding == Finding::FirstResult
            && a.span.range.end == b.span.range.start
            && b.span.range.end == c.span.range.start
        {
            return Picture::Diagram([action, consent, body.len()]);
        }
        return Picture::Review;
    }
    if diagnosis.is_some_and(|d| d.finding == Finding::Readability) {
        return match step.detail {
            Detail::SafeCloseUp
                if matches!(
                    step.probe.observation,
                    Observation::Cue {
                        legible: Some(true),
                        ..
                    }
                ) =>
            {
                Picture::CloseUp
            }
            Detail::Readings(a, b) if a == b && !a.trim().is_empty() => Picture::Reflow(a),
            _ => Picture::Review,
        };
    }
    Picture::Original
}

fn guidance(
    step: &Step<'_>,
    diagnosis: Option<&Diagnostic<'_>>,
    picture: Picture<'_>,
    reduce: bool,
) -> Guide {
    let Some(d) = diagnosis else {
        return Guide::None;
    };
    if picture != Picture::Original
        || !matches!(d.finding, Finding::MissedCue | Finding::Competition)
    {
        return Guide::None;
    }
    if reduce || !step.spare || d.span.signals.reading {
        return Guide::Static;
    }
    if d.finding == Finding::Competition {
        return Guide::Separate;
    }
    let size = step.probe.size;
    if step.important && !d.span.signals.running && size.width.min(size.height) <= 360 {
        Guide::Local
    } else {
        Guide::Light
    }
}

fn openings(brief: Brief<'_>, body: &[Treatment<'_>], locked: bool) -> Openings {
    if locked {
        return Openings {
            problem: Err(Veto::Locked),
            result: Err(Veto::Locked),
            contrast: Err(Veto::Locked),
            selected: Opening::Original,
        };
    }
    let supports = |n: usize, f| {
        body.get(n).is_some_and(|row| {
            row.picture != Picture::Review && row.diagnosis.as_ref().is_ok_and(|d| d.finding == f)
        })
    };
    let problem = (0..body.len())
        .find(|&i| supports(i, Finding::MissingContext))
        .ok_or(Veto::NoProblem);
    let result = (0..body.len())
        .find(|&i| supports(i, Finding::FirstResult))
        .ok_or(Veto::NoResult);
    let contrast = brief
        .verified_contrast
        .filter(|&[a, b]| {
            a < b && supports(a, Finding::MissingContext) && supports(b, Finding::FirstResult)
        })
        .ok_or(Veto::NoPair);
    let selected = match brief.opening {
        Opening::Problem if problem.is_ok() => Opening::Problem,
        Opening::Result if result.is_ok() => Opening::Result,
        Opening::Contrast if contrast.is_ok() => Opening::Contrast,
        _ => Opening::Original,
    };
    Openings {
        problem,
        result,
        contrast,
        selected,
    }
}

#[cfg(test)]
mod tests;
