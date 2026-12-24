// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Reproducible, locally synthesised soundtrack assets.
//!
//! A different seed usually gives a different sound, but nothing guarantees
//! it: a one-step request has only finitely many outcomes, so two seeds can
//! render the same bytes. `f64::sin` is also the platform's: replay is byte
//! for byte on one platform, while another may differ in the last bits.
//!
//! A caller declares every musical parameter and the seed; this module
//! renders 16-bit PCM from its own oscillators and envelopes and returns
//! the asset plus its description. It never fetches or reads an external
//! sample, connects to a network, or places anything on a timeline.

/// The only revision of the soundtrack semantics this build knows.
pub const CURRENT: u32 = 1;
/// Fixed headroom the mix is scaled into, as a fraction of full scale.
pub const HEADROOM: f64 = 0.5;
/// Longest asset in seconds; longer requests are refused.
pub const MAX_DURATION_SEC: f64 = 30.0;
/// Most PCM frames rendered in one asset.
pub const MAX_FRAMES: usize = 1_440_000;
/// Most notes (melody steps times instruments) in one asset.
pub const MAX_NOTES: usize = 2048;
/// Where every asset comes from.
pub const ORIGIN: &str = "concat-project procedural synthesis (owned oscillators)";
/// Rights statement carried by every asset.
pub const RIGHTS: &str = "project-owned synthesis; no external sample";

/// One oscillator timbre the caller may layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Instrument {
    /// A single sine partial.
    Sine,
    /// A fundamental with decaying overtones.
    Harmonic,
}

/// Everything one synthesis pass reads; nothing is defaulted inside.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Request<'a> {
    /// Revision of the synthesis semantics.
    pub version: u32,
    /// Seed for the pseudo-random note sequence.
    pub seed: u64,
    /// Tempo in beats per minute.
    pub tempo_bpm: f64,
    /// Beats in one bar.
    pub beats_per_bar: u32,
    /// Number of bars.
    pub bars: u32,
    /// Melody steps per beat.
    pub steps_per_beat: u32,
    /// Samples per second, declared by the caller.
    pub sample_rate: u32,
    /// Channels: 1 (mono) or 2 (stereo).
    pub channels: u16,
    /// Timbre layers played together.
    pub instruments: &'a [Instrument],
    /// Per-note level in (0, 1].
    pub level: f64,
    /// An outside sample the caller named; always refused when present.
    pub external_sample: Option<&'a str>,
}

/// What one asset is made of, and where it came from.
#[derive(Clone, Debug, PartialEq)]
pub struct Description {
    /// Seed the asset was rendered from.
    pub seed: u64,
    /// Revision of the synthesis semantics.
    pub version: u32,
    /// Tempo in beats per minute.
    pub tempo_bpm: f64,
    /// Beats in one bar.
    pub beats_per_bar: u32,
    /// Number of bars.
    pub bars: u32,
    /// Melody steps per beat.
    pub steps_per_beat: u32,
    /// Samples per second.
    pub sample_rate: u32,
    /// Channels in the PCM.
    pub channels: u16,
    /// Timbre layers used.
    pub instruments: Vec<Instrument>,
    /// Per-note level.
    pub level: f64,
    /// Declared length in seconds.
    pub duration_sec: f64,
    /// PCM frames rendered.
    pub frames: usize,
    /// Notes rendered (steps times instruments).
    pub note_count: usize,
    /// Absolute peak after scaling, as a fraction of full scale.
    pub peak: f64,
    /// FNV-1a digest of the exact PCM bytes.
    pub byte_digest: u64,
    /// Canonical one-line summary of the parameters.
    pub parameter_summary: String,
    /// Where the asset came from.
    pub origin: &'static str,
    /// Rights statement for the asset.
    pub rights: &'static str,
}

/// A rendered soundtrack and its description. Returned only; never placed.
#[derive(Clone, Debug, PartialEq)]
pub struct Asset {
    pcm: Vec<u8>,
    description: Description,
}

impl Asset {
    /// The 16-bit PCM bytes, little-endian, interleaved by channel.
    pub fn pcm(&self) -> &[u8] {
        &self.pcm
    }

    /// The asset description.
    pub fn description(&self) -> &Description {
        &self.description
    }
}

/// Why a request was refused. Nothing is rendered on refusal.
#[derive(Clone, Debug, PartialEq)]
pub enum Error {
    /// The request revision is not the one this build knows.
    VersionMismatch {
        /// The revision this build knows.
        expected: u32,
        /// The revision the caller sent.
        found: u32,
    },
    /// The caller named an outside sample; only owned synthesis is used.
    ExternalSample,
    /// Tempo is not finite or outside the supported range.
    InvalidTempo {
        /// The refused tempo.
        bpm: f64,
    },
    /// Beats per bar is outside the supported range.
    InvalidBeatsPerBar {
        /// The refused value.
        beats_per_bar: u32,
    },
    /// Bars is outside the supported range.
    InvalidBars {
        /// The refused value.
        bars: u32,
    },
    /// Steps per beat is outside the supported range.
    InvalidStepsPerBeat {
        /// The refused value.
        steps_per_beat: u32,
    },
    /// Sample rate is outside the supported range.
    InvalidSampleRate {
        /// The refused value.
        sample_rate: u32,
    },
    /// Channel count is neither mono nor stereo.
    InvalidChannels {
        /// The refused value.
        channels: u16,
    },
    /// No instrument layer was declared.
    NoInstruments,
    /// The same instrument was declared twice.
    DuplicateInstrument {
        /// The duplicated layer.
        instrument: Instrument,
    },
    /// Per-note level is not finite or outside (0, 1].
    InvalidLevel {
        /// The refused value.
        level: f64,
    },
    /// The declared length exceeds the bounded maximum.
    TooLong {
        /// The refused length in seconds.
        duration_sec: f64,
        /// The longest allowed length in seconds.
        max_sec: f64,
    },
    /// The frame count exceeds the bounded maximum.
    TooManyFrames {
        /// The refused frame count.
        frames: usize,
        /// The most frames allowed.
        max_frames: usize,
    },
    /// The note count exceeds the bounded maximum.
    TooManyNotes {
        /// The refused note count.
        notes: usize,
        /// The most notes allowed.
        max_notes: usize,
    },
}

/// Render one soundtrack asset from its declared seed and parameters.
///
/// # Errors
/// Refuses an unknown version, any named external sample, out-of-range
/// parameters, and lengths or note counts beyond the declared bounds.
/// Nothing is fetched, read from disk, or placed on a timeline.
pub fn synthesize(request: &Request<'_>) -> Result<Asset, Error> {
    if request.version != CURRENT {
        return Err(Error::VersionMismatch {
            expected: CURRENT,
            found: request.version,
        });
    }
    if request.external_sample.is_some() {
        return Err(Error::ExternalSample);
    }
    if !request.tempo_bpm.is_finite() || !(40.0..=240.0).contains(&request.tempo_bpm) {
        return Err(Error::InvalidTempo {
            bpm: request.tempo_bpm,
        });
    }
    if !(1..=16).contains(&request.beats_per_bar) {
        return Err(Error::InvalidBeatsPerBar {
            beats_per_bar: request.beats_per_bar,
        });
    }
    if !(1..=256).contains(&request.bars) {
        return Err(Error::InvalidBars { bars: request.bars });
    }
    if !(1..=8).contains(&request.steps_per_beat) {
        return Err(Error::InvalidStepsPerBeat {
            steps_per_beat: request.steps_per_beat,
        });
    }
    if !(8000..=48000).contains(&request.sample_rate) {
        return Err(Error::InvalidSampleRate {
            sample_rate: request.sample_rate,
        });
    }
    if !(1..=2).contains(&request.channels) {
        return Err(Error::InvalidChannels {
            channels: request.channels,
        });
    }
    if request.instruments.is_empty() {
        return Err(Error::NoInstruments);
    }
    for (index, instrument) in request.instruments.iter().enumerate() {
        if request.instruments[..index].contains(instrument) {
            return Err(Error::DuplicateInstrument {
                instrument: *instrument,
            });
        }
    }
    if !request.level.is_finite() || !(0.0..=1.0).contains(&request.level) || request.level == 0.0 {
        return Err(Error::InvalidLevel {
            level: request.level,
        });
    }

    let total_beats =
        usize::try_from(request.bars).unwrap_or(usize::MAX) * request.beats_per_bar as usize;
    let total_steps = total_beats * request.steps_per_beat as usize;
    let note_count = total_steps * request.instruments.len();
    if note_count > MAX_NOTES {
        return Err(Error::TooManyNotes {
            notes: note_count,
            max_notes: MAX_NOTES,
        });
    }
    let duration_sec = total_beats as f64 * 60.0 / request.tempo_bpm;
    if duration_sec > MAX_DURATION_SEC {
        return Err(Error::TooLong {
            duration_sec,
            max_sec: MAX_DURATION_SEC,
        });
    }
    let frames_f = (duration_sec * f64::from(request.sample_rate)).round();
    if frames_f > MAX_FRAMES as f64 || frames_f < 1.0 {
        return Err(Error::TooManyFrames {
            frames: frames_f.max(0.0) as usize,
            max_frames: MAX_FRAMES,
        });
    }
    let frames = frames_f as usize;

    let mut rng = SplitMix64 {
        state: request.seed ^ 0xa076_1d64_78bd_642f,
    };
    let mut mix = vec![0.0f64; frames];
    let steps_per_bar = request.beats_per_bar as usize * request.steps_per_beat as usize;
    for step in 0..total_steps {
        let degree = (rng.next_u64() % SCALE_SEMITONES.len() as u64) as usize;
        let jitter = (rng.next_u64() % 1000) as f64 / 1000.0;
        let downbeat = step % steps_per_bar == 0;
        let velocity = if downbeat { 1.0 } else { 0.75 + 0.25 * jitter };
        let frequency = 220.0 * 2f64.powf(SCALE_SEMITONES[degree] / 12.0);
        let start = step * frames / total_steps;
        let end = (step + 1) * frames / total_steps;
        for instrument in request.instruments {
            for (offset, value) in mix[start..end].iter_mut().enumerate() {
                let phase = offset as f64 / (end - start).max(1) as f64;
                let seconds = offset as f64 / f64::from(request.sample_rate);
                let envelope = (phase / 0.10)
                    .min(1.0)
                    .min(((1.0 - phase) / 0.25).clamp(0.0, 1.0));
                *value +=
                    request.level * velocity * envelope * wave(*instrument, frequency, seconds);
            }
        }
    }

    let unscaled_peak = mix.iter().fold(0.0f64, |peak, value| peak.max(value.abs()));
    let scale = if unscaled_peak > HEADROOM {
        HEADROOM / unscaled_peak
    } else {
        1.0
    };
    let mut pcm = Vec::with_capacity(frames * request.channels as usize * 2);
    let mut peak = 0i32;
    for value in &mix {
        let sample = (value * scale * 32767.0).round().clamp(-32768.0, 32767.0) as i32;
        peak = peak.max(sample.abs());
        for _ in 0..request.channels {
            pcm.extend_from_slice(&(sample as i16).to_le_bytes());
        }
    }

    let byte_digest = digest_of(&pcm);
    let parameter_summary = format!(
        "seed={};version={};bpm={};beats_per_bar={};bars={};steps_per_beat={};sample_rate={};channels={};level={};instruments={:?}",
        request.seed,
        request.version,
        request.tempo_bpm,
        request.beats_per_bar,
        request.bars,
        request.steps_per_beat,
        request.sample_rate,
        request.channels,
        request.level,
        request.instruments,
    );
    Ok(Asset {
        pcm,
        description: Description {
            seed: request.seed,
            version: request.version,
            tempo_bpm: request.tempo_bpm,
            beats_per_bar: request.beats_per_bar,
            bars: request.bars,
            steps_per_beat: request.steps_per_beat,
            sample_rate: request.sample_rate,
            channels: request.channels,
            instruments: request.instruments.to_vec(),
            level: request.level,
            duration_sec,
            frames,
            note_count,
            peak: f64::from(peak) / 32768.0,
            byte_digest,
            parameter_summary,
            origin: ORIGIN,
            rights: RIGHTS,
        },
    })
}

/// Pentatonic offsets from the 220 Hz base, in semitones.
const SCALE_SEMITONES: [f64; 9] = [0.0, 2.0, 4.0, 7.0, 9.0, 12.0, 14.0, 16.0, 19.0];

/// SplitMix64: a small deterministic generator, stable across platforms.
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut value = self.state;
        value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        value ^ (value >> 31)
    }
}

fn wave(instrument: Instrument, frequency: f64, seconds: f64) -> f64 {
    let tau = std::f64::consts::TAU;
    match instrument {
        Instrument::Sine => (tau * frequency * seconds).sin(),
        Instrument::Harmonic => {
            let fundamental = (tau * frequency * seconds).sin();
            let second = 0.5 * (tau * 2.0 * frequency * seconds).sin();
            let third = 0.25 * (tau * 3.0 * frequency * seconds).sin();
            let fourth = 0.125 * (tau * 4.0 * frequency * seconds).sin();
            (fundamental + second + third + fourth) / 1.875
        }
    }
}

fn digest_of(pcm: &[u8]) -> u64 {
    let mut digest: u64 = 0xcbf2_9ce4_8422_2325;
    for &byte in pcm {
        digest ^= u64::from(byte);
        digest = digest.wrapping_mul(0x0000_0100_0000_01b3);
    }
    digest
}

#[cfg(test)]
mod tests;
