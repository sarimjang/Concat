// SPDX-License-Identifier: AGPL-3.0-or-later

//! Read-only mix proposals: speech stays clear, music ducks under it, cues
//! land on what is seen, and loudness is cited rather than recomputed.
//!
//! A proposal is review material. This module never applies a gain, writes a
//! timeline, synthesises music or claims what a listener will understand.

use crate::render_checks::Meter;
use crate::video_evidence::{EvidenceSpan, VideoEvidenceIndex};

/// The only revision of the mix semantics this build knows.
pub const CURRENT: u32 = 1;
/// Fade in of a cue proposal, in seconds.
pub const CUE_FADE_IN: f64 = 0.05;
/// Fade out of a cue proposal, in seconds.
pub const CUE_FADE_OUT: f64 = 0.1;
/// Tail kept after a cue, in seconds.
pub const CUE_TAIL: f64 = 0.1;

/// Which part of the mix something is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The voice.
    Speech,
    /// An independent music bed.
    Music,
    /// Effects and environment.
    Effect,
}

/// One declared part of the plan.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Track<'a> {
    /// Stable part identity.
    pub id: &'a str,
    /// What it is.
    pub part: Part,
    /// Where the sound comes from, when known.
    pub source: Option<&'a str>,
    /// Rights basis for using it, when known.
    pub rights: Option<&'a str>,
    /// Where it plays, half-open timeline seconds.
    pub span: (f64, f64),
}

/// Controls of a music duck, all declared by the caller.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Duck {
    /// The part the gain is applied to; only an independent music part is allowed.
    pub target: Part,
    /// Gain at the bottom of the duck, in dB.
    pub gain_db: f64,
    /// Ramp down before speech starts, in seconds.
    pub attack: f64,
    /// Ramp back after speech ends, in seconds.
    pub release: f64,
    /// Lowest gain the duck may reach, in dB.
    pub floor_db: f64,
    /// Fade of the proposal itself, in seconds.
    pub fade: f64,
}

/// One cue to place against a visible event.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cue {
    /// Timeline second of the visible operation or event.
    pub event: f64,
    /// Timeline second of the cue.
    pub cue: f64,
    /// What the sound is.
    pub kind: CueKind,
    /// How sure the cue's identity is, 0..=1.
    pub confidence: f64,
}

/// The four classes every cue is kept in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CueKind {
    /// Music score.
    Score,
    /// A sound of an operation.
    Operation,
    /// Room or environment.
    Ambience,
    /// A designed effect.
    Effect,
}

/// Everything one planning pass reads.
#[derive(Clone, Copy)]
pub struct Request<'a> {
    /// Revision of the mix semantics.
    pub version: u32,
    /// S1 evidence, for speech intervals.
    pub index: &'a VideoEvidenceIndex,
    /// Declared parts.
    pub tracks: &'a [Track<'a>],
    /// Only one mixed track exists, so parts cannot be separated.
    pub mixed: bool,
    /// Cues to place.
    pub cues: &'a [Cue],
    /// Duck controls.
    pub duck: Duck,
    /// Allowed integrated loudness interval, in LUFS.
    pub loudness: (f64, f64),
    /// True-peak ceiling, in dBTP.
    pub ceiling: f64,
    /// Independent meter result for this artifact, when there is one.
    pub meter: Option<Meter<'a>>,
    /// Identity of the artifact the meter measured.
    pub artifact: &'a str,
}

/// One reviewable candidate.
#[derive(Clone, Debug, PartialEq)]
pub enum Proposal {
    /// A gain envelope for an independent music part.
    Duck {
        /// The part it applies to; always music.
        part: Part,
        /// Effective bottom gain, in dB.
        gain_db: f64,
        /// Ramp down before speech, in seconds.
        attack: f64,
        /// Ramp back after speech, in seconds.
        release: f64,
        /// Lowest gain allowed, in dB.
        floor_db: f64,
        /// Timeline stretches the envelope covers, half-open.
        spans: Vec<(f64, f64)>,
        /// Fade of the proposal itself, in seconds.
        fade: f64,
    },
    /// A cue placed against an event.
    Cue {
        /// Its class.
        kind: CueKind,
        /// Event position.
        event: f64,
        /// Cue position.
        cue: f64,
        /// Signed cue minus event, in seconds.
        offset: f64,
        /// Fade in, in seconds.
        fade_in: f64,
        /// Fade out, in seconds.
        fade_out: f64,
        /// Tail kept after the cue, in seconds.
        tail: f64,
        /// Cue identity confidence.
        confidence: f64,
    },
}

/// A value that was measured, or honestly was not.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Measured {
    /// No usable measurement.
    Unmeasured,
    /// The independent measurement for this artifact.
    Within(f64),
}

/// What could not be established.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limited {
    /// Only one mixed track exists.
    MixedTrack,
    /// Some speech channel is unknown.
    IncompleteSpeech,
    /// The meter belongs to another artifact.
    ForeignMeter,
    /// No meter was supplied.
    MissingMeasurement,
}

/// The candidates, and nothing applied.
#[derive(Clone, Debug, PartialEq)]
pub struct MixProposals {
    /// Revision planned.
    pub version: u32,
    /// Reviewable candidates in a fixed order.
    pub proposals: Vec<Proposal>,
    /// What the material could not support.
    pub limitations: Vec<Limited>,
    /// Integrated loudness as measured.
    pub loudness: Measured,
    /// True peak as measured.
    pub peak: Measured,
}

/// Why nothing was planned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Refusal {
    /// Another semantics revision.
    Version {
        /// The accepted revision.
        expected: u32,
        /// The supplied revision.
        found: u32,
    },
    /// No audio evidence at all.
    NoAudio,
    /// The music part has no source or rights.
    MusicWithoutRights,
    /// The duck would be applied to speech.
    SpeechDucked,
    /// The duck would be applied to a part that is not independent music.
    DuckTarget(Part),
    /// The plan's loudness bounds are not usable.
    Contract,
    /// Measured loudness is outside the allowed interval.
    OutOfRange {
        /// Measured LUFS.
        lufs: f64,
    },
    /// Measured true peak is above the ceiling.
    AboveCeiling {
        /// Measured dBTP.
        dbtp: f64,
    },
}

/// Plans the candidates of one request without applying any.
///
/// # Errors
///
/// Returns [`Refusal`] for another semantics revision, no audio evidence, an
/// unlicensed music part, a duck aimed at speech, an unusable loudness
/// contract, or a measured level outside the plan's limits.
pub fn plan(request: Request<'_>) -> Result<MixProposals, Refusal> {
    if request.version != CURRENT {
        return Err(Refusal::Version {
            expected: CURRENT,
            found: request.version,
        });
    }
    if request.tracks.is_empty() && request.meter.is_none() {
        return Err(Refusal::NoAudio);
    }
    match request.duck.target {
        Part::Music => {}
        Part::Speech => return Err(Refusal::SpeechDucked),
        other => return Err(Refusal::DuckTarget(other)),
    }
    let mut limitations = Vec::new();
    let (speech, incomplete) = speech_intervals(request.index);
    if incomplete {
        limitations.push(Limited::IncompleteSpeech);
    }
    let mut proposals = Vec::new();
    if let Some(music) = request
        .tracks
        .iter()
        .find(|track| track.part == Part::Music)
    {
        if music.source.is_none_or(|source| source.trim().is_empty())
            || music.rights.is_none_or(|rights| rights.trim().is_empty())
        {
            return Err(Refusal::MusicWithoutRights);
        }
        if request.mixed {
            limitations.push(Limited::MixedTrack);
        } else {
            let spans = duck_spans(&speech, music.span, request.duck);
            if !spans.is_empty() {
                proposals.push(Proposal::Duck {
                    part: Part::Music,
                    gain_db: request.duck.gain_db.max(request.duck.floor_db),
                    attack: request.duck.attack.max(0.0),
                    release: request.duck.release.max(0.0),
                    floor_db: request.duck.floor_db,
                    spans,
                    fade: request.duck.fade.max(0.0),
                });
            }
        }
    } else if request.mixed {
        limitations.push(Limited::MixedTrack);
    }
    for cue in request.cues {
        proposals.push(Proposal::Cue {
            kind: cue.kind,
            event: cue.event,
            cue: cue.cue,
            offset: cue.cue - cue.event,
            fade_in: CUE_FADE_IN,
            fade_out: CUE_FADE_OUT,
            tail: CUE_TAIL,
            confidence: cue.confidence.clamp(0.0, 1.0),
        });
    }
    let (loudness, peak) = measured(
        &mut limitations,
        request.meter,
        request.artifact,
        request.loudness,
        request.ceiling,
    )?;
    Ok(MixProposals {
        version: CURRENT,
        proposals,
        limitations,
        loudness,
        peak,
    })
}

/// Speech timeline intervals and whether any channel was unknown.
fn speech_intervals(index: &VideoEvidenceIndex) -> (Vec<(f64, f64)>, bool) {
    let mut speech = Vec::new();
    let mut incomplete = false;
    for span in spans(index) {
        let Some(window) = span.timeline else {
            continue;
        };
        if !window.start.is_finite()
            || !window.end.is_finite()
            || window.start < 0.0
            || window.start >= window.end
        {
            continue;
        }
        let mut positive = false;
        for channel in &span.signals.channel_speech {
            match channel {
                Some(true) => positive = true,
                Some(false) => {}
                None => incomplete = true,
            }
        }
        if positive {
            speech.push((window.start, window.end));
        }
    }
    (speech, incomplete)
}

/// Every span the index holds, walking past reported coverage gaps.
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

/// Music stretches to duck: each speech interval, widened by the ramps and
/// kept inside the music span, merged.
fn duck_spans(speech: &[(f64, f64)], music: (f64, f64), duck: Duck) -> Vec<(f64, f64)> {
    let attack = duck.attack.max(0.0);
    let release = duck.release.max(0.0);
    let mut spans: Vec<(f64, f64)> = speech
        .iter()
        .map(|&(start, end)| ((start - attack).max(music.0), (end + release).min(music.1)))
        .filter(|(start, end)| start < end)
        .collect();
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut merged: Vec<(f64, f64)> = Vec::new();
    for span in spans {
        match merged.last_mut() {
            Some(last) if span.0 <= last.1 => last.1 = last.1.max(span.1),
            _ => merged.push(span),
        }
    }
    merged
}

/// Loudness and true peak from the independent meter of this artifact.
fn measured(
    limitations: &mut Vec<Limited>,
    meter: Option<Meter<'_>>,
    artifact: &str,
    loudness: (f64, f64),
    ceiling: f64,
) -> Result<(Measured, Measured), Refusal> {
    let (low, high) = loudness;
    if !low.is_finite() || !high.is_finite() || high < low || !ceiling.is_finite() {
        return Err(Refusal::Contract);
    }
    let (lufs, dbtp) = match meter {
        Some(meter) if meter.id == artifact => (
            meter.lufs.filter(|value| value.is_finite()),
            meter.dbtp.filter(|value| value.is_finite()),
        ),
        Some(_) => {
            limitations.push(Limited::ForeignMeter);
            (None, None)
        }
        None => {
            limitations.push(Limited::MissingMeasurement);
            (None, None)
        }
    };
    let loudness = match lufs {
        Some(value) if (low..=high).contains(&value) => Measured::Within(value),
        Some(value) => return Err(Refusal::OutOfRange { lufs: value }),
        None => Measured::Unmeasured,
    };
    let peak = match dbtp {
        Some(value) if value <= ceiling => Measured::Within(value),
        Some(value) => return Err(Refusal::AboveCeiling { dbtp: value }),
        None => Measured::Unmeasured,
    };
    Ok((loudness, peak))
}

/// The gain this proposal applies to `part` at timeline second `at`.
///
/// Speech is never given a gain other than one: no proposal targets it.
pub fn gain_at(proposal: &Proposal, part: Part, at: f64) -> f64 {
    let Proposal::Duck {
        part: ducked,
        gain_db,
        attack,
        release,
        spans,
        ..
    } = proposal
    else {
        return 1.0;
    };
    if part != *ducked || !at.is_finite() {
        return 1.0;
    }
    let target = 10f64.powf(gain_db / 20.0);
    let mut gain: f64 = 1.0;
    for &(start, end) in spans {
        if at < start || at >= end {
            continue;
        }
        let into = at - start;
        let left = end - at;
        let ramp_in = if *attack > 0.0 {
            (into / attack).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let ramp_out = if *release > 0.0 {
            (left / release).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let weight = ramp_in.min(ramp_out);
        gain = gain.min(1.0 + weight * (target - 1.0));
    }
    gain
}

#[cfg(test)]
mod tests;
