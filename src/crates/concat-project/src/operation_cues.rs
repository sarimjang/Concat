// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Read-only operation cues derived from observed S1 spans.
//!
//! A cue cites one observed operation only. It names no intent, causality or
//! understanding, writes no timeline and renders nothing.

use crate::mask_rect::MaskRect;
use crate::video_evidence::{EvidenceSpan, TickRange, TimeSpan, Visibility};

/// Revision of the cue semantics.
pub const REVISION: u32 = 1;

/// What was observed happening in the source span.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OperationKind {
    /// An input action was observed.
    Action,
    /// A consent screen was shown or requested.
    Consent,
    /// The window is reading time.
    Reading,
    /// The first result appears.
    FirstResult,
}

/// A step a cue needs before it may point at anything.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RequiredStep {
    /// The operation itself was observed.
    OperationObserved,
    /// The full request text was present to be read.
    RequestText,
    /// The consent options were shown.
    OptionsShown,
}

/// One plausible focus target, tied to the operation by the caller.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FocusCandidate<'a> {
    /// The `ui_refs` identifier in the observed span.
    pub target: &'a str,
    /// The observed `output-frame` rectangle for that target.
    pub rect: MaskRect,
    /// Whether this target is the one the operation acted on.
    pub related_to_operation: bool,
}

/// Everything one cue proposal rests on. Borrowed; never written back.
pub struct CueRequest<'a> {
    /// The single observed S1 span the cue cites.
    pub span: &'a EvidenceSpan,
    /// The operation kind the caller claims for this span.
    pub operation: OperationKind,
    /// Evidence version the caller expects.
    pub expected_version: u32,
    /// The one clip occurrence this cue belongs to.
    pub expected_occurrence: &'a str,
    /// The `timelineTime` interval that occurrence occupies.
    pub clip_timeline: TimeSpan,
    /// Plausible focus targets for a non-consent operation.
    pub focus_candidates: &'a [FocusCandidate<'a>],
    /// Caller-declared readable time in seconds; no hidden constant.
    pub declared_readable_seconds: f64,
    /// Time actually available in seconds. Animation is further capped
    /// by the time remaining in this occurrence from the operation's
    /// start, so an inflated value cannot schedule past the clip.
    pub available_seconds: f64,
    /// Critical steps independently confirmed present.
    pub present_steps: &'a [RequiredStep],
    /// Consent only: the request text to read first.
    pub request_focus: Option<FocusCandidate<'a>>,
    /// Consent only: every option shown, all of them kept.
    pub consent_options: &'a [FocusCandidate<'a>],
}

/// Where a cue sits in its sequence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CuePhase {
    /// Point at the operation's target.
    FocusOperation,
    /// Let the consent request be read in full.
    ReadRequest,
    /// Point at the consent options, after reading.
    PointAtOptions,
    /// Briefly emphasise the outline, then hold.
    EmphasiseOutline,
}

/// How strongly a cue presses on its target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Strength {
    /// A gentle guide.
    Gentle,
    /// A short, stronger emphasis.
    Emphasis,
}

/// Whether a cue moves or is a still outline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MotionKind {
    /// Animated within the declared readable time.
    Animated,
    /// No animation; the static alternative is used as-is.
    StaticOnly,
}

/// The form a static alternative takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StaticKind {
    /// A still outline on the target.
    StaticOutline,
}

/// An equivalent still shown instead of motion.
#[derive(Clone, Debug, PartialEq)]
pub struct StaticAlternative {
    /// Target the still outline marks.
    pub focus_target: String,
    /// Rectangle the still outline covers.
    pub rect: MaskRect,
    /// Form of the still alternative.
    pub kind: StaticKind,
}

/// When a cue stops and the picture returns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StopCondition {
    /// Hold for the declared readable time, then return.
    AfterDeclaredDwell {
        /// The declared readable time in seconds.
        seconds: f64,
    },
}

/// One candidate cue. A candidate only; never a timeline entry.
#[derive(Clone, Debug, PartialEq)]
pub struct OperationCue {
    /// Clip occurrence the source span belongs to.
    pub occurrence: String,
    /// Operation kind this cue cites.
    pub operation: OperationKind,
    /// Observed `timelineTime` interval of the operation.
    pub interval: TimeSpan,
    /// Observed tick range of the source span.
    pub range: TickRange,
    /// The single primary focus target, when present.
    pub focus_target: String,
    /// Rectangle of the primary focus target.
    pub focus_rect: MaskRect,
    /// Strength of this cue.
    pub strength: Strength,
    /// Phase of this cue in its sequence.
    pub phase: CuePhase,
    /// Animated or static-only presentation.
    pub motion: MotionKind,
    /// Seconds this cue dwells; never shortened to fit.
    pub dwell_seconds: f64,
    /// Seconds after the sequence start this cue begins.
    pub start_offset_seconds: f64,
    /// Stop condition for this cue.
    pub stop_condition: StopCondition,
    /// Equivalent static alternative.
    pub static_alternative: StaticAlternative,
    /// Whether the original composition returns afterwards.
    pub returns_to_original: bool,
}

/// A focus target that lost to the single primary focus.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DroppedFocus {
    /// Target that is not primary.
    pub target: String,
    /// Why it was dropped.
    pub reason: &'static str,
}

/// Candidate cues for one observed operation. Never a written timeline.
#[derive(Clone, Debug, PartialEq)]
pub struct CueSet {
    /// Cue semantics revision.
    pub revision: u32,
    /// Cues in sequence order; at most one primary focus per cue.
    pub cues: Vec<OperationCue>,
    /// Focus targets named and dropped, with reasons.
    pub dropped_focus: Vec<DroppedFocus>,
    /// Consent options kept, in caller order; empty otherwise.
    pub kept_options: Vec<String>,
    /// Whether any cue urges or implies consent. Always `false`.
    pub urges_consent: bool,
}

/// Why no cue is proposed. The whole proposal is refused; nothing is
/// partially returned, filled in or joined to another observation.
#[derive(Clone, Debug, PartialEq)]
pub enum Refusal {
    /// No usable observation: no timeline, or a blank occurrence.
    NoObservation,
    /// The span does not carry the claimed operation signal.
    OperationNotObserved {
        /// The claimed operation.
        operation: OperationKind,
    },
    /// No audible or visible change: no motion cue, and the operation is
    /// not thereby deletable.
    SilentOperation,
    /// The picture does not reach the output visibly.
    NotVisible(Visibility),
    /// The span belongs to another occurrence than the one requested.
    CrossesOccurrence {
        /// The requested occurrence.
        expected: String,
        /// The occurrence the span carries.
        found: String,
    },
    /// The span's interval lies outside the clip occurrence.
    OutsideClip {
        /// The span's interval.
        span: TimeSpan,
        /// The clip occurrence's interval.
        clip: TimeSpan,
    },
    /// A seconds interval is non-finite, negative or inverted.
    InvalidInterval,
    /// Declared or available readable time is unusable.
    InvalidReadingTime,
    /// A critical step was not confirmed present.
    MissingStep(RequiredStep),
    /// No focus target was supplied.
    NoFocusTarget,
    /// A focus target is blank, unobserved, or its rectangle disagrees
    /// with the observed span.
    InvalidFocusTarget {
        /// The refused target identifier.
        target: String,
    },
    /// The same focus target was supplied more than once.
    DuplicateFocusTarget {
        /// The duplicated target identifier.
        target: String,
    },
    /// The span belongs to another evidence version.
    VersionMismatch {
        /// Version the caller expects.
        expected: u32,
        /// Version the span carries.
        found: u32,
    },
}

/// Proposes candidate cues for one observed operation.
///
/// # Errors
///
/// Refuses the whole proposal, naming the reason, when the operation is
/// occluded or otherwise not visible, crosses occurrences, lies outside
/// its clip, has no observation, is silent, or is missing a critical step.
pub fn cues_for(request: &CueRequest<'_>) -> Result<CueSet, Refusal> {
    let declared = request.declared_readable_seconds;
    let available = request.available_seconds;
    if !declared.is_finite() || declared <= 0.0 || !available.is_finite() || available < 0.0 {
        return Err(Refusal::InvalidReadingTime);
    }
    if !valid_interval(request.clip_timeline) {
        return Err(Refusal::InvalidInterval);
    }
    let span = request.span;
    let Some(interval) = span.timeline else {
        return Err(Refusal::NoObservation);
    };
    if !valid_interval(interval) {
        return Err(Refusal::InvalidInterval);
    }
    if span.occurrence.trim().is_empty() {
        return Err(Refusal::NoObservation);
    }
    if span.version != request.expected_version {
        return Err(Refusal::VersionMismatch {
            expected: request.expected_version,
            found: span.version,
        });
    }
    if span.occurrence != request.expected_occurrence {
        return Err(Refusal::CrossesOccurrence {
            expected: request.expected_occurrence.to_string(),
            found: span.occurrence.clone(),
        });
    }
    if interval.start < request.clip_timeline.start || interval.end > request.clip_timeline.end {
        return Err(Refusal::OutsideClip {
            span: interval,
            clip: request.clip_timeline,
        });
    }
    if span.visibility != Visibility::Visible {
        return Err(Refusal::NotVisible(span.visibility));
    }
    let observed = match request.operation {
        OperationKind::Action => span.signals.action,
        OperationKind::Consent => span.signals.consent,
        OperationKind::Reading => span.signals.reading,
        OperationKind::FirstResult => span.signals.first_result,
    };
    if !observed {
        return Err(Refusal::OperationNotObserved {
            operation: request.operation,
        });
    }
    let signals = &span.signals;
    let audible = signals.weak_transient || signals.channel_speech.contains(&Some(true));
    let visible_change = signals.update || signals.first_result;
    if !visible_change && !audible {
        // Unmeasured speech is unknown, not observed silence (S1 semantics).
        let known_silence = !signals.channel_speech.is_empty()
            && signals
                .channel_speech
                .iter()
                .all(|channel| *channel == Some(false));
        return Err(if known_silence {
            Refusal::SilentOperation
        } else {
            Refusal::NoObservation
        });
    }
    let mut required = vec![RequiredStep::OperationObserved];
    if request.operation == OperationKind::Consent {
        required.push(RequiredStep::RequestText);
        required.push(RequiredStep::OptionsShown);
    }
    for step in required {
        if !request.present_steps.contains(&step) {
            return Err(Refusal::MissingStep(step));
        }
    }
    // The whole sequence must fit, not just one dwell: consent has three.
    let total_required = if request.operation == OperationKind::Consent {
        declared + declared + declared
    } else {
        declared
    };
    if !total_required.is_finite() {
        return Err(Refusal::InvalidReadingTime);
    }
    let remaining_in_clip = request.clip_timeline.end - interval.start;
    let motion = if available.min(remaining_in_clip) >= total_required {
        MotionKind::Animated
    } else {
        MotionKind::StaticOnly
    };
    if request.operation == OperationKind::Consent {
        let Some(request_focus) = request.request_focus else {
            return Err(Refusal::MissingStep(RequiredStep::RequestText));
        };
        if request.consent_options.is_empty() {
            return Err(Refusal::MissingStep(RequiredStep::OptionsShown));
        }
        let request_validated = validate_candidates(span, std::slice::from_ref(&request_focus))?;
        let options = validate_candidates(span, request.consent_options)?;
        // One neutral outline around every option: pointing at a single
        // option would steer toward it, so the group is the focus.
        let mut outline_rect = options[0].rect;
        for option in &options[1..] {
            outline_rect.x0 = outline_rect.x0.min(option.rect.x0);
            outline_rect.y0 = outline_rect.y0.min(option.rect.y0);
            outline_rect.x1 = outline_rect.x1.max(option.rect.x1);
            outline_rect.y1 = outline_rect.y1.max(option.rect.y1);
        }
        let primary = FocusCandidate {
            target: "consent-options",
            rect: outline_rect,
            related_to_operation: true,
        };
        let read = build_cue(
            span,
            request.operation,
            interval,
            &request_validated[0],
            Strength::Gentle,
            CuePhase::ReadRequest,
            motion,
            declared,
            0.0,
        );
        let point = build_cue(
            span,
            request.operation,
            interval,
            &primary,
            Strength::Gentle,
            CuePhase::PointAtOptions,
            motion,
            declared,
            declared,
        );
        let emphasise = build_cue(
            span,
            request.operation,
            interval,
            &primary,
            Strength::Emphasis,
            CuePhase::EmphasiseOutline,
            motion,
            declared,
            declared + declared,
        );
        return Ok(CueSet {
            revision: REVISION,
            cues: vec![read, point, emphasise],
            dropped_focus: Vec::new(),
            kept_options: options
                .iter()
                .map(|option| option.target.to_string())
                .collect(),
            urges_consent: false,
        });
    }
    let candidates = sorted(validate_candidates(span, request.focus_candidates)?);
    let Some((primary, rest)) = candidates.split_first() else {
        return Err(Refusal::NoFocusTarget);
    };
    let strength = match request.operation {
        OperationKind::Reading => Strength::Gentle,
        OperationKind::Action | OperationKind::Consent | OperationKind::FirstResult => {
            Strength::Emphasis
        }
    };
    let cue = build_cue(
        span,
        request.operation,
        interval,
        primary,
        strength,
        CuePhase::FocusOperation,
        motion,
        declared,
        0.0,
    );
    Ok(CueSet {
        revision: REVISION,
        cues: vec![cue],
        dropped_focus: rest
            .iter()
            .map(|dropped| DroppedFocus {
                target: dropped.target.to_string(),
                reason: "only one primary focus at a time",
            })
            .collect(),
        kept_options: Vec::new(),
        urges_consent: false,
    })
}

fn valid_interval(interval: TimeSpan) -> bool {
    interval.start.is_finite()
        && interval.end.is_finite()
        && interval.start >= 0.0
        && interval.start < interval.end
}

fn validate_candidates<'a>(
    span: &EvidenceSpan,
    candidates: &'a [FocusCandidate<'a>],
) -> Result<Vec<FocusCandidate<'a>>, Refusal> {
    if candidates.is_empty() {
        return Err(Refusal::NoFocusTarget);
    }
    let mut validated = Vec::with_capacity(candidates.len());
    for candidate in candidates {
        if validated
            .iter()
            .any(|seen: &FocusCandidate<'a>| seen.target == candidate.target)
        {
            return Err(Refusal::DuplicateFocusTarget {
                target: candidate.target.to_string(),
            });
        }
        let rect = candidate.rect;
        let rect_valid = rect.x0.is_finite()
            && rect.y0.is_finite()
            && rect.x1.is_finite()
            && rect.y1.is_finite()
            && rect.x0 >= 0.0
            && rect.y0 >= 0.0
            && rect.x0 < rect.x1
            && rect.y0 < rect.y1;
        if candidate.target.trim().is_empty() || !rect_valid {
            return Err(Refusal::InvalidFocusTarget {
                target: candidate.target.to_string(),
            });
        }
        let mut observed = span
            .ui_refs
            .iter()
            .filter(|(id, _)| id == candidate.target)
            .map(|(_, observed_rect)| *observed_rect);
        let first = observed.next();
        match first {
            None => {
                return Err(Refusal::InvalidFocusTarget {
                    target: candidate.target.to_string(),
                });
            }
            Some(_) if observed.next().is_some() => {
                return Err(Refusal::DuplicateFocusTarget {
                    target: candidate.target.to_string(),
                });
            }
            Some(found) if found != rect => {
                return Err(Refusal::InvalidFocusTarget {
                    target: candidate.target.to_string(),
                });
            }
            Some(_) => {}
        }
        validated.push(*candidate);
    }
    Ok(validated)
}

fn sorted(mut candidates: Vec<FocusCandidate<'_>>) -> Vec<FocusCandidate<'_>> {
    candidates.sort_by(|a, b| {
        b.related_to_operation
            .cmp(&a.related_to_operation)
            .then_with(|| a.target.cmp(b.target))
    });
    candidates
}

fn build_cue(
    span: &EvidenceSpan,
    operation: OperationKind,
    interval: TimeSpan,
    focus: &FocusCandidate<'_>,
    strength: Strength,
    phase: CuePhase,
    motion: MotionKind,
    dwell_seconds: f64,
    start_offset_seconds: f64,
) -> OperationCue {
    OperationCue {
        occurrence: span.occurrence.clone(),
        operation,
        interval,
        range: span.range,
        focus_target: focus.target.to_string(),
        focus_rect: focus.rect,
        strength,
        phase,
        motion,
        dwell_seconds,
        start_offset_seconds,
        stop_condition: StopCondition::AfterDeclaredDwell {
            seconds: dwell_seconds,
        },
        static_alternative: StaticAlternative {
            focus_target: focus.target.to_string(),
            rect: focus.rect,
            kind: StaticKind::StaticOutline,
        },
        returns_to_original: true,
    }
}

#[cfg(test)]
mod tests;
