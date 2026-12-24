// SPDX-License-Identifier: AGPL-3.0-or-later

//! Read-only mapping of heard beats onto timeline cut candidates.
//!
//! A beat is placed only where it was really heard: its `sourceTime` must
//! fall inside a visible evidence span of the same media occurrence, and the
//! timeline position comes from the existing engine mapping, never from
//! arithmetic on speed or from a section's source-domain period. Weak,
//! missing or conflicting evidence keeps the original rhythm and produces
//! at most a hint. Nothing here writes to a project.

use crate::beat_map::{Beat, BeatMap, BeatSection, Strength};
use crate::model::Clip;
use crate::source_map::engine_clip;
use crate::video_evidence::{EvidenceSpan, SignalFlags, VideoEvidenceIndex, Visibility};
use concat_core::Rational;

/// The only beat-map evidence revision accepted for new hints.
pub const CURRENT: u32 = 1;
/// How many weak beats in a row before one of them may become a cut.
pub const WEAK_RUN: usize = 3;
/// Weight multiplier for a weak beat's confidence.
const WEAK_WEIGHT: f64 = 0.5;

/// What to map: one version of B1 evidence, S1 spans and the clips they show.
pub struct Request<'a> {
    /// Detected beats, read through [`BeatMap::effective_beats`].
    pub beats: &'a BeatMap,
    /// Revision of the beat evidence and of the spans; an older one is
    /// refused. Both are read in the same revision space.
    pub version: u32,
    /// Same-version span index.
    pub index: &'a VideoEvidenceIndex,
    /// Occurrences to map, each with its own identity and placement.
    pub clips: &'a [Clip],
    /// A person confirmed the weak beats at these positions.
    pub confirmed: bool,
}

/// Mapped beats, in beat order, and within one beat in the order of
/// [`Request::clips`].
#[derive(Clone, Debug, PartialEq)]
pub struct BeatCuts {
    /// Beat evidence revision that produced these hints.
    pub version: u32,
    /// Every heard beat that could be placed.
    pub cuts: Vec<Cut>,
    /// Beats that could not be placed, in beat order.
    pub dropped: Vec<Dropped>,
}

/// One placed beat.
#[derive(Clone, Debug, PartialEq)]
pub struct Cut {
    /// Index in [`BeatMap::effective_beats`].
    pub beat: usize,
    /// The occurrence that plays it.
    pub occurrence: String,
    /// `sourceTime` seconds, unchanged from B1.
    pub source_time: f64,
    /// `timelineTime` seconds from the engine mapping.
    pub timeline_time: f64,
    /// B1's own strength.
    pub strength: Strength,
    /// B1's confidence, weighted down for a weak beat.
    pub confidence: f64,
    /// Whether this may be cut or only pointed at.
    pub decision: Decision,
}

/// What a placed beat may do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    /// A beat with enough support to propose a cut.
    Cut,
    /// A position to point at, never a cut.
    Hint(Hint),
}

/// Why a placed beat is only a hint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hint {
    /// A weak beat without enough neighbours or confirmation.
    WeakAlone,
    /// Speech overlaps the beat.
    Speech,
    /// A protected range overlaps the beat.
    Protected,
    /// A one-time operation overlaps the beat.
    OneTimeOperation,
    /// A result is being read.
    ReadingResult,
}

/// A beat that could not be placed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dropped {
    /// Index in [`BeatMap::effective_beats`].
    pub beat: usize,
    /// The occurrence that failed, when one was tried.
    pub occurrence: Option<String>,
    /// Why it was dropped.
    pub reason: Drop,
}

/// Why a beat could not be placed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drop {
    /// B1 gives no readable source time.
    NoSourceTime,
    /// No span of the clip's occurrence covers this media.
    NoSpan,
    /// A span exists but is occluded, cropped or unknown.
    NotVisible,
    /// The source time is outside every span's source range.
    OutsideSource,
    /// The engine position is outside the span's timeline range.
    OutsideTimeline,
    /// The beat's section has no stable period.
    UnstableSection,
}

/// Why no hints were produced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// An older beat evidence revision.
    Stale {
        /// The accepted revision.
        expected: u32,
        /// The supplied revision.
        found: u32,
    },
    /// A revision this build does not know.
    Unknown {
        /// The supplied revision.
        found: u32,
    },
}

/// Maps heard beats onto timeline positions without editing anything.
///
/// # Errors
///
/// Returns [`Refusal::Stale`] for an older beat evidence or span revision
/// and [`Refusal::Unknown`] for one this build does not know.
pub fn map(request: Request<'_>) -> Result<BeatCuts, Refusal> {
    if request.version < CURRENT {
        return Err(Refusal::Stale {
            expected: CURRENT,
            found: request.version,
        });
    }
    if request.version > CURRENT {
        return Err(Refusal::Unknown {
            found: request.version,
        });
    }
    let observed = spans(request.index);
    for span in &observed {
        if span.version < request.version {
            return Err(Refusal::Stale {
                expected: request.version,
                found: span.version,
            });
        }
        if span.version > request.version {
            return Err(Refusal::Unknown {
                found: span.version,
            });
        }
    }
    let beats = request.beats.effective_beats();
    let runs = weak_runs(beats);
    let mut cuts = Vec::new();
    let mut dropped = Vec::new();
    for (number, beat) in beats.iter().enumerate() {
        let Some(source_time) = request.beats.source_time(beat) else {
            dropped.push(Dropped {
                beat: number,
                occurrence: None,
                reason: Drop::NoSourceTime,
            });
            continue;
        };
        if section_at(request.beats.sections(), beat.source_sample)
            .is_none_or(|section| section.period_samples.is_none())
        {
            dropped.push(Dropped {
                beat: number,
                occurrence: None,
                reason: Drop::UnstableSection,
            });
            continue;
        }
        let weak = beat.strength == Strength::Weak;
        for clip in request.clips {
            let (mut on_span, mut on_visible, mut on_source) = (false, false, false);
            let mut placed = 0;
            let engine = engine_clip(clip);
            for span in &observed {
                if span.occurrence != clip.id {
                    continue;
                }
                let Some(media) = span.source.as_ref() else {
                    continue;
                };
                if media.media != clip.media_id {
                    continue;
                }
                on_span = true;
                if span.visibility != Visibility::Visible {
                    continue;
                }
                on_visible = true;
                if !(media.start <= source_time && source_time < media.end) {
                    continue;
                }
                on_source = true;
                let Some(source) = Rational::approximate(source_time) else {
                    continue;
                };
                let Some(timeline) = engine.timeline_time_of(source) else {
                    continue;
                };
                let timeline = timeline.as_f64();
                let Some(window) = span.timeline else {
                    continue;
                };
                if !(window.start <= timeline && timeline < window.end) {
                    continue;
                }
                placed += 1;
                let decision = match hint(&span.signals) {
                    Some(hint) => Decision::Hint(hint),
                    None if weak && !request.confirmed && runs[number] < WEAK_RUN => {
                        Decision::Hint(Hint::WeakAlone)
                    }
                    None => Decision::Cut,
                };
                cuts.push(Cut {
                    beat: number,
                    occurrence: clip.id.clone(),
                    source_time,
                    timeline_time: timeline,
                    strength: beat.strength,
                    confidence: if beat.strength == Strength::Weak {
                        beat.confidence * WEAK_WEIGHT
                    } else {
                        beat.confidence
                    },
                    decision,
                });
            }
            if placed == 0 {
                let reason = if !on_span {
                    Drop::NoSpan
                } else if !on_visible {
                    Drop::NotVisible
                } else if !on_source {
                    Drop::OutsideSource
                } else {
                    Drop::OutsideTimeline
                };
                dropped.push(Dropped {
                    beat: number,
                    occurrence: Some(clip.id.clone()),
                    reason,
                });
            }
        }
    }
    Ok(BeatCuts {
        version: request.version,
        cuts,
        dropped,
    })
}

/// Every span the index holds, in ascending tick order.
///
/// A tick with no span is skipped by jumping to the end of its reported gap,
/// so a span after an unsampled stretch is still reached. Each turn strictly
/// advances `tick` and `tick` never passes the index's expected end, so the
/// walk ends within one turn per span plus one per gap.
fn spans(index: &VideoEvidenceIndex) -> Vec<&EvidenceSpan> {
    let gaps = index.coverage_gaps();
    let mut all = Vec::new();
    let mut tick = 0;
    let mut gap = 0;
    loop {
        if let Some(&span) = index.spans_at(tick).first() {
            all.push(span);
            tick = span.range.end;
            continue;
        }
        while gap < gaps.len() && gaps[gap].end <= tick {
            gap += 1;
        }
        match gaps.get(gap) {
            Some(cover) if cover.start <= tick && tick < cover.end => tick = cover.end,
            _ => break,
        }
    }
    all
}

/// The section that holds `sample`, half-open.
fn section_at(sections: &[BeatSection], sample: usize) -> Option<&BeatSection> {
    sections
        .iter()
        .find(|section| section.start_sample <= sample && sample < section.end_sample)
}

/// For each beat, the length of the consecutive weak run it belongs to.
fn weak_runs(beats: &[Beat]) -> Vec<usize> {
    let mut runs = vec![0; beats.len()];
    let mut start = 0;
    while start < beats.len() {
        if beats[start].strength != Strength::Weak {
            start += 1;
            continue;
        }
        let mut end = start;
        while end < beats.len() && beats[end].strength == Strength::Weak {
            end += 1;
        }
        for slot in &mut runs[start..end] {
            *slot = end - start;
        }
        start = end;
    }
    runs
}

/// Why a placed beat is only a hint, if it is.
///
/// A conflict never inherits consent or emphasis; it only names the reason.
fn hint(signals: &SignalFlags) -> Option<Hint> {
    if signals.sensitive || signals.consent {
        Some(Hint::Protected)
    } else if signals.channel_speech.contains(&Some(true)) {
        Some(Hint::Speech)
    } else if signals.action {
        Some(Hint::OneTimeOperation)
    } else if signals.reading || signals.first_result || signals.update {
        Some(Hint::ReadingResult)
    } else {
        None
    }
}

#[cfg(test)]
mod tests;
