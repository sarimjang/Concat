// SPDX-License-Identifier: AGPL-3.0-or-later

//! Real beats in mono PCM, as a small bounded analysis.
//!
//! The analysis works in hop blocks of about one millisecond, keeps at most
//! 120000 blocks, and reports what it actually found instead of filling a
//! grid: an empty list is a valid answer for silence or sound without a
//! pulse. Beat positions stay raw sample indices; [`BeatMap::source_time`]
//! is the only conversion to `sourceTime`.

use concat_core::Rational;

/// The most hop blocks analysed, so cost stays bounded on long input.
const BLOCK_CAP: usize = 120_000;
/// The shortest period searched, in hop blocks.
const MIN_PERIOD: usize = 4;
/// The longest period searched, in hop blocks.
const MAX_PERIOD: usize = 4096;
/// Fewer matching beats than this is not a pulse.
const MIN_BEATS: usize = 3;
/// A weaker autocorrelation peak than this is not a pulse.
const MIN_PERIODICITY: f64 = 0.5;
/// A combined confidence below this is refused even when the grid matches.
const MIN_CONFIDENCE: f64 = 0.4;

/// A range of musical tempo, in beats per minute: a fitted period outside
/// it is an onset artefact, not a beat, and is left as an unstable stretch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TempoRange {
    /// The slowest tempo, inclusive.
    pub min_bpm: f64,
    /// The fastest tempo, inclusive.
    pub max_bpm: f64,
}

impl TempoRange {
    /// The range almost all music falls in: 20 to 400 beats per minute,
    /// from a very slow ballad to a fast drum solo.
    pub const MUSIC: TempoRange = TempoRange {
        min_bpm: 20.0,
        max_bpm: 400.0,
    };

    /// Every tempo: what [`detect_raw`] keeps.
    pub const UNBOUNDED: TempoRange = TempoRange {
        min_bpm: 0.0,
        max_bpm: f64::INFINITY,
    };

    /// Whether `period_samples` at `rate` Hz is a tempo in this range.
    pub fn holds(&self, period_samples: f64, rate: u32) -> bool {
        if period_samples <= 0.0 || !period_samples.is_finite() || rate == 0 {
            return false;
        }
        let bpm = 60.0 * f64::from(rate) / period_samples;
        (self.min_bpm..=self.max_bpm).contains(&bpm)
    }
}

/// A bounded beat map over one mono PCM slice.
#[derive(Clone, Debug, PartialEq)]
pub struct BeatMap {
    rate: u32,
    analysed_end: usize,
    sections: Vec<BeatSection>,
    detected: Vec<Beat>,
    energy_regions: Vec<EnergyRegion>,
    confidence: f64,
    limitations: Vec<Limitation>,
    correction: Option<Correction>,
}

/// One stretch of the analysed audio. An unknown period and phase mark
/// insufficient local evidence (`TempoUnstable`), not a grid to fill.
#[derive(Clone, Debug, PartialEq)]
pub struct BeatSection {
    /// First sample of the stretch.
    pub start_sample: usize,
    /// End of the stretch, exclusive.
    pub end_sample: usize,
    /// Samples between beats, when the stretch has a stable period.
    pub period_samples: Option<f64>,
    /// Grid offset in samples, even if the first pulse is absent.
    pub phase_samples: Option<usize>,
    /// How much this stretch is trusted, from 0 to 1.
    pub confidence: f64,
}

/// One detected beat.
#[derive(Clone, Debug, PartialEq)]
pub struct Beat {
    /// Raw sample index of the onset.
    pub source_sample: usize,
    /// Whether this beat is one of the loud ones.
    pub strength: Strength,
    /// How much this beat is trusted, from 0 to 1.
    pub confidence: f64,
}

/// The relative loudness of a beat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Strength {
    /// One of the loud beats.
    Strong,
    /// A quieter beat.
    Weak,
}

/// A contiguous stretch of significant level.
#[derive(Clone, Debug, PartialEq)]
pub struct EnergyRegion {
    /// First sample of the stretch.
    pub start_sample: usize,
    /// End of the stretch, exclusive.
    pub end_sample: usize,
    /// Mean absolute level across the stretch.
    pub mean_level: f64,
}

/// A caller's correction of a beat map.
#[derive(Clone, Debug, PartialEq)]
pub struct Correction {
    /// Version of the correction: 1 for the first, one more per success.
    pub revision: u64,
    /// The corrected beats.
    pub beats: Vec<Beat>,
    /// Where the correction came from.
    pub source: CorrectionSource,
}

/// Who made a correction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CorrectionSource {
    /// A person corrected the map by hand.
    Manual,
}

/// What a beat map could not establish.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limitation {
    /// The sample rate was zero, so nothing could be located.
    InvalidRate,
    /// Every sample was silent.
    Silence,
    /// Sound had energy but no stable pulse.
    Irregular,
    /// Only the bounded prefix was analysed.
    Truncated,
    /// A stretch changed tempo without stable local evidence.
    TempoUnstable,
    /// Too few beats matched the grid.
    TooFewBeats,
}

/// Why a correction was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CorrectionError {
    /// The next revision would not fit in `u64`.
    RevisionOverflow,
    /// The map has no sample rate, so no position is readable.
    InvalidRate,
    /// A beat lies at or past `analysed_end`.
    OutOfRange {
        /// The refused sample.
        source_sample: usize,
    },
    /// Beats are not strictly increasing in sample order.
    NotAscending {
        /// The refused sample.
        source_sample: usize,
    },
    /// A beat's confidence is not finite.
    NonFiniteConfidence {
        /// The refused sample.
        source_sample: usize,
    },
    /// A beat's confidence is outside the unit interval.
    ConfidenceOutOfRange {
        /// The refused sample.
        source_sample: usize,
    },
}

impl BeatMap {
    /// Sample rate of the analysed PCM, in Hz.
    pub fn rate(&self) -> u32 {
        self.rate
    }

    /// The end of the analysed samples, exclusive; nothing after it is claimed.
    pub fn analysed_end(&self) -> usize {
        self.analysed_end
    }

    /// Local tempo estimates and the uncertain stretches between them.
    pub fn sections(&self) -> &[BeatSection] {
        &self.sections
    }

    /// The detected beats, in sample order.
    pub fn detected(&self) -> &[Beat] {
        &self.detected
    }

    /// Contiguous stretches of significant level.
    pub fn energy_regions(&self) -> &[EnergyRegion] {
        &self.energy_regions
    }

    /// How much the detected grid is trusted, from 0 to 1.
    pub fn confidence(&self) -> f64 {
        self.confidence
    }

    /// What the analysis could not establish.
    pub fn limitations(&self) -> &[Limitation] {
        &self.limitations
    }

    /// A caller's correction of the detected beats, when one was made.
    pub fn correction(&self) -> Option<&Correction> {
        self.correction.as_ref()
    }

    /// The beats in effect: the correction when one was made, else the detection.
    pub fn effective_beats(&self) -> &[Beat] {
        match &self.correction {
            Some(correction) => &correction.beats,
            None => &self.detected,
        }
    }

    /// A copy of this map with `beats` as a manual correction.
    ///
    /// The first correction is revision 1 and every later one adds one. An
    /// empty list is an explicit clear: the correction exists with no beats.
    ///
    /// # Errors
    ///
    /// Returns [`CorrectionError`] for a zero sample rate, a revision that
    /// cannot grow, a sample outside the analysed range, beats that are not
    /// strictly increasing, or a confidence that is not a finite value in
    /// `0..=1`. A refused correction changes nothing.
    pub fn corrected(&self, beats: Vec<Beat>) -> Result<Self, CorrectionError> {
        if self.rate == 0 {
            return Err(CorrectionError::InvalidRate);
        }
        let revision = match &self.correction {
            Some(correction) => correction
                .revision
                .checked_add(1)
                .ok_or(CorrectionError::RevisionOverflow)?,
            None => 1,
        };
        let mut previous = None;
        for beat in &beats {
            if beat.source_sample >= self.analysed_end {
                return Err(CorrectionError::OutOfRange {
                    source_sample: beat.source_sample,
                });
            }
            if previous.is_some_and(|last| beat.source_sample <= last) {
                return Err(CorrectionError::NotAscending {
                    source_sample: beat.source_sample,
                });
            }
            if !beat.confidence.is_finite() {
                return Err(CorrectionError::NonFiniteConfidence {
                    source_sample: beat.source_sample,
                });
            }
            if !(0.0..=1.0).contains(&beat.confidence) {
                return Err(CorrectionError::ConfidenceOutOfRange {
                    source_sample: beat.source_sample,
                });
            }
            previous = Some(beat.source_sample);
        }
        let mut corrected = self.clone();
        corrected.correction = Some(Correction {
            revision,
            beats,
            source: CorrectionSource::Manual,
        });
        Ok(corrected)
    }

    /// `sourceTime` of `beat`, in seconds, when it is inside the analysed range.
    pub fn source_time(&self, beat: &Beat) -> Option<f64> {
        if self.rate == 0 || beat.source_sample >= self.analysed_end {
            return None;
        }
        let sample = i64::try_from(beat.source_sample).ok()?;
        Some(Rational::new(sample, i64::from(self.rate)).as_f64())
    }
}

/// Finds real beats in `pcm`, sampled at `rate` Hz, within the tempo range
/// almost all music falls in ([`TempoRange::MUSIC`]): a fitted pulse faster
/// or slower than that is left as an unstable stretch, never reported as a
/// tempo.
///
/// Deterministic and total: any input returns a map, never a panic.
pub fn detect(pcm: &[i16], rate: u32) -> BeatMap {
    detect_within(pcm, rate, TempoRange::MUSIC)
}

/// Finds real beats in `pcm` with no tempo range: every period the
/// analysis can fit, however fast or slow. For testing the analysis
/// itself; [`detect`] is what a tempo reading should use.
///
/// Deterministic and total: any input returns a map, never a panic.
pub fn detect_raw(pcm: &[i16], rate: u32) -> BeatMap {
    detect_within(pcm, rate, TempoRange::UNBOUNDED)
}

/// Finds real beats in `pcm`, keeping only stretches whose fitted period
/// is a tempo `range` holds.
fn detect_within(pcm: &[i16], rate: u32, range: TempoRange) -> BeatMap {
    let mut map = BeatMap {
        rate,
        analysed_end: 0,
        sections: Vec::new(),
        detected: Vec::new(),
        energy_regions: Vec::new(),
        confidence: 0.0,
        limitations: Vec::new(),
        correction: None,
    };
    if rate == 0 {
        map.limitations.push(Limitation::InvalidRate);
        return map;
    }
    let hop = (rate as usize / 1000).max(1);
    let cap_samples = BLOCK_CAP.saturating_mul(hop);
    let analysed = pcm.len().min(cap_samples);
    map.analysed_end = analysed;
    if analysed < pcm.len() {
        map.limitations.push(Limitation::Truncated);
    }
    if analysed == 0 {
        map.limitations.push(Limitation::Silence);
        return map;
    }

    // Keep sums so the region mean counts only actual samples, while
    // the onset envelope can normalise a final short block by a full hop.
    // `unsigned_abs` keeps i16::MIN safe.
    let blocks = analysed.div_ceil(hop);
    let mut energy = Vec::with_capacity(blocks);
    for window in pcm[..analysed].chunks(hop) {
        let sum: u64 = window
            .iter()
            .map(|sample| u64::from(sample.unsigned_abs()))
            .sum();
        energy.push(sum);
    }

    // Contiguous stretches of significant level, at a tenth of the loudest
    // block; the last short block ends at the analysed end.
    let block_level = |i: usize| energy[i] as f64 / (analysed - i * hop).min(hop) as f64;
    let peak_level = (0..blocks).map(block_level).fold(0.0, f64::max);
    if peak_level > 0.0 {
        let threshold = peak_level * 0.1;
        let mut block = 0;
        while block < blocks {
            if block_level(block) < threshold {
                block += 1;
                continue;
            }
            let first = block;
            let mut sum = 0.0;
            while block < blocks && block_level(block) >= threshold {
                sum += energy[block] as f64;
                block += 1;
            }
            let end_sample = block.saturating_mul(hop).min(analysed);
            map.energy_regions.push(EnergyRegion {
                start_sample: first * hop,
                end_sample,
                mean_level: sum / (end_sample - first * hop) as f64,
            });
        }
    }

    // A beat is a rise in level; before the first block is silence.
    let mut onset = vec![0.0f64; blocks];
    let mut loudest = 0.0f64;
    let mut before = 0.0;
    for (block, &sum) in energy.iter().enumerate() {
        let level = sum as f64 / hop as f64;
        onset[block] = (level - before).max(0.0);
        loudest = loudest.max(onset[block]);
        before = level;
    }
    if loudest == 0.0 {
        map.limitations.push(Limitation::Silence);
        return map;
    }

    let active: Vec<_> = (0..blocks).filter(|&i| onset[i] > 0.0).collect();
    if active.len() < MIN_BEATS {
        map.limitations.push(Limitation::TooFewBeats);
        return map;
    }

    // All segmentation stays in block coordinates. Convert only at the
    // section boundary, never feed a sample offset back into a block scan.
    let mut cursor = 0;
    let mut levels = Vec::new();
    for run in local_runs(&active) {
        let Some(fit) = fit_grid(&onset[run.start..run.end]) else {
            continue;
        };
        let period = fit.lag * hop;
        // A pulse far outside music is an onset pattern, not a beat: the
        // stretch is left unstable rather than given a tempo no one plays.
        if !range.holds(period as f64, rate) {
            continue;
        }
        let phase = (run.start + fit.phase) % fit.lag;
        let mut offsets = Vec::new();
        let mut hits = Vec::with_capacity(fit.hits.len());
        for (at, peak) in fit.hits {
            let block = run.start + at;
            let sample = pulse_sample(pcm, block, hop, analysed);
            if block % fit.lag == phase {
                offsets.push(sample % hop);
            }
            hits.push((sample, peak));
        }
        offsets.sort_unstable();
        let Some(&offset) = offsets.get(offsets.len() / 2) else {
            continue;
        };
        let phase_samples = phase * hop + offset;
        // Block matching is only a candidate search. Check the actual peak
        // against the nearest grid slot before accepting the section.
        hits.retain(|&(sample, _)| {
            let distance = (sample % period).abs_diff(phase_samples);
            distance.min(period - distance) <= period / 8
        });
        if hits.len() < MIN_BEATS {
            if !map.limitations.contains(&Limitation::TooFewBeats) {
                map.limitations.push(Limitation::TooFewBeats);
            }
            continue;
        }
        let on_ratio = hits.len() as f64 / fit.active as f64;
        let confidence = (fit.periodicity * on_ratio).clamp(0.0, 1.0);
        if confidence < MIN_CONFIDENCE || on_ratio < 0.6 {
            continue;
        }
        levels.extend(hits);
        let start = if run.start == active[0] && run.start <= 2 * fit.lag {
            0
        } else {
            run.start
        };
        let end = if run.end == active[active.len() - 1] + 1 && blocks - run.end <= 2 * fit.lag {
            blocks
        } else {
            run.end
        };
        if cursor < start {
            // Adjacent tempos may share a pivot pulse. Assign it once and
            // carry the first grid to the next one only across a normal gap.
            if let Some(previous) = map.sections.last_mut()
                && start - cursor < fit.lag.max(run.lag)
                && !onset[cursor..start].iter().any(|&x| x > 0.0)
            {
                previous.end_sample = start * hop;
            } else {
                map.uncertain(cursor * hop, start * hop);
            }
        }
        map.sections.push(BeatSection {
            start_sample: start * hop,
            end_sample: end.saturating_mul(hop).min(analysed),
            period_samples: Some(period as f64),
            phase_samples: Some(phase_samples),
            confidence,
        });
        cursor = end;
    }
    if cursor < blocks {
        map.uncertain(cursor * hop, analysed);
    }
    if levels.is_empty() {
        map.limitations.push(Limitation::Irregular);
    }
    map.confidence = map
        .sections
        .iter()
        .map(|s| s.confidence * (s.end_sample - s.start_sample) as f64 / analysed as f64)
        .sum::<f64>()
        .min(1.0);
    let loudest_beat = levels.iter().map(|&(_, peak)| peak).fold(0.0, f64::max);
    for (source_sample, peak) in levels {
        map.detected.push(Beat {
            source_sample,
            strength: if peak >= 0.7 * loudest_beat {
                Strength::Strong
            } else {
                Strength::Weak
            },
            confidence: (peak / loudest_beat).clamp(0.0, 1.0),
        });
    }
    map
}

impl BeatMap {
    fn uncertain(&mut self, start_sample: usize, end_sample: usize) {
        if !self.limitations.contains(&Limitation::TempoUnstable) {
            self.limitations.push(Limitation::TempoUnstable);
        }
        self.sections.push(BeatSection {
            start_sample,
            end_sample,
            period_samples: None,
            phase_samples: None,
            confidence: 0.0,
        });
    }
}

struct Run {
    start: usize,
    end: usize,
    lag: usize,
}

// Slide over actual onsets, not a fixed fraction of the file. Adjacent
// windows sharing a period and phase support one candidate. A doubled
// interval can bridge one missing pulse, but cannot establish a grid.
fn local_runs(active: &[usize]) -> Vec<Run> {
    let mut runs: Vec<Run> = Vec::new();
    let mut first = 0;
    for (i, window) in active.windows(MIN_BEATS).enumerate() {
        let lag = window[1] - window[0];
        if !(MIN_PERIOD..=MAX_PERIOD).contains(&lag) || window[2] - window[1] != lag {
            continue;
        }
        if let Some(last) = runs.last_mut()
            && last.lag == lag
            && window[0] < last.end
        {
            last.end = window[2] + 1;
            first = i + 3;
            continue;
        }
        if i < first {
            continue;
        }
        let mut left = i;
        while left > first && [lag, 2 * lag].contains(&(active[left] - active[left - 1])) {
            left -= 1;
        }
        if let Some(last) = runs.last_mut()
            && last.lag == lag
            && left == first
            && active[left] + 1 - last.end == 2 * lag
        {
            last.end = window[2] + 1;
        } else {
            runs.push(Run {
                start: active[left],
                end: window[2] + 1,
                lag,
            });
        }
        first = i + 3;
    }
    if let Some(last) = runs.last_mut() {
        for &at in &active[first..] {
            if ![last.lag, 2 * last.lag].contains(&(at + 1 - last.end)) {
                break;
            }
            last.end = at + 1;
        }
    }
    runs
}

struct Grid {
    active: usize,
    lag: usize,
    phase: usize,
    hits: Vec<(usize, f64)>,
    periodicity: f64,
}

fn fit_grid(onset: &[f64]) -> Option<Grid> {
    let blocks = onset.len();
    let max_period = (blocks / 2).min(MAX_PERIOD);

    // Normalised autocorrelation of the onset envelope: the period is
    // measured, never assumed. Sparse onsets are paired directly; dense ones
    // take the full lag scan.
    let mut prefix = vec![0.0f64; blocks + 1];
    for (i, &value) in onset.iter().enumerate() {
        prefix[i + 1] = prefix[i] + value * value;
    }
    let total = prefix[blocks];
    let active: Vec<usize> = (0..blocks).filter(|&i| onset[i] > 0.0).collect();
    let mut scores = vec![0.0f64; max_period + 1];
    if active.len() <= 512 {
        let mut dots = vec![0.0f64; max_period + 1];
        for (a, &i) in active.iter().enumerate() {
            for &j in &active[a + 1..] {
                let lag = j - i;
                if lag > max_period {
                    break;
                }
                if lag >= MIN_PERIOD {
                    dots[lag] += onset[i] * onset[j];
                }
            }
        }
        for lag in MIN_PERIOD..=max_period {
            let left = prefix[blocks - lag];
            let right = total - prefix[lag];
            if left > 0.0 && right > 0.0 {
                scores[lag] = dots[lag] / (left.sqrt() * right.sqrt());
            }
        }
    } else {
        for lag in MIN_PERIOD..=max_period {
            let mut dot = 0.0;
            for (a, b) in onset[..blocks - lag].iter().zip(&onset[lag..]) {
                dot += a * b;
            }
            let left = prefix[blocks - lag];
            let right = total - prefix[lag];
            if left > 0.0 && right > 0.0 {
                scores[lag] = dot / (left.sqrt() * right.sqrt());
            }
        }
    }
    let best = scores.iter().cloned().fold(0.0, f64::max);
    if best < MIN_PERIODICITY {
        return None;
    }
    // The shortest lag nearly as good as the best is the pulse itself, not a
    // multiple of it; alternating amplitudes lower the true lag's score.
    let lag = (MIN_PERIOD..=max_period).find(|&l| scores[l] >= 0.75 * best)?;

    // Phase: the grid that gathers the most onset mass.
    let mut phase = 0;
    let mut mass = 0.0;
    for p in 0..lag {
        let mut sum = 0.0;
        let mut k = p;
        while k < blocks {
            sum += onset[k];
            k += lag;
        }
        if sum > mass {
            mass = sum;
            phase = p;
        }
    }
    if mass == 0.0 {
        return None;
    }

    // One beat per grid slot, at the strongest onset near it.
    let tolerance = lag / 8;
    let mut found: Vec<(usize, f64)> = Vec::new();
    let mut slot = phase;
    while slot < blocks {
        let low = slot.saturating_sub(tolerance);
        let high = (slot + tolerance + 1).min(blocks);
        let mut peak = 0.0;
        let mut at = slot;
        for (offset, &value) in onset[low..high].iter().enumerate() {
            if value > peak {
                peak = value;
                at = low + offset;
            }
        }
        if peak > 0.0 {
            found.push((at, peak));
        }
        slot += lag;
    }

    Some(Grid {
        active: active.len(),
        lag,
        phase,
        hits: found,
        periodicity: best,
    })
}

/// The loudest sample of `block`, so a beat is not rounded to a hop start.
fn pulse_sample(pcm: &[i16], block: usize, hop: usize, analysed: usize) -> usize {
    let start = block * hop;
    let end = start.saturating_add(hop).min(analysed);
    let mut at = start;
    let mut level = 0u16;
    for (offset, &sample) in pcm[start..end].iter().enumerate() {
        let value = sample.unsigned_abs();
        if value > level {
            level = value;
            at = start + offset;
        }
    }
    at
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pulses(len: usize, positions: &[usize], amplitudes: &[i16]) -> Vec<i16> {
        let mut pcm = vec![0i16; len];
        for (i, &at) in positions.iter().enumerate() {
            pcm[at] = amplitudes[i % amplitudes.len()];
        }
        pcm
    }

    fn samples(map: &BeatMap) -> Vec<usize> {
        map.detected().iter().map(|b| b.source_sample).collect()
    }

    #[test]
    fn finds_regular_pulses_with_known_offset() {
        // spectra-scenario: beat-maps / Regular pulse with a known offset
        // spectra-scenario: beat-maps / Regular pulse with a known offset / Known offset
        let positions: Vec<usize> = (0..8).map(|k| 125 + 500 * k).collect();
        let pcm = pulses(4000, &positions, &[24000, 12000]);
        let map = detect(&pcm, 1000);
        assert_eq!(samples(&map), positions);
        assert_eq!(map.sections().len(), 1);
        assert_eq!(map.sections()[0].period_samples, Some(500.0));
        assert_eq!(map.sections()[0].phase_samples, Some(125));
        assert_eq!(map.source_time(&map.detected()[0]), Some(0.125));
    }

    #[test]
    fn keeps_the_first_sample_and_the_final_partial_block() {
        // spectra-scenario: beat-maps / First sample and final partial block
        let positions: Vec<usize> = (0..8).map(|k| 24_000 * k).collect();
        let pcm = pulses(168_001, &positions, &[i16::MIN]);
        let map = detect(&pcm, 48_000);
        assert_eq!(samples(&map), positions);
        assert_eq!(map.analysed_end(), 168_001);
    }

    /// 192 samples at 48 kHz is 4 ms, 15,000 BPM: dense onsets can fit
    /// that grid, but it is not a beat, and the map must not offer it.
    #[test]
    fn a_pulse_too_fast_for_music_is_not_a_tempo() {
        let positions: Vec<usize> = (0..3000).map(|k| 192 * k).collect();
        let pcm = pulses(48_000 * 12, &positions, &[24000, 12000]);
        let map = detect(&pcm, 48_000);
        assert!(
            map.sections()
                .iter()
                .all(|section| section.period_samples != Some(192.0)),
            "a 4 ms pulse is not a beat: {:?}",
            map.sections()
        );
        assert!(map.limitations().contains(&Limitation::TempoUnstable));
    }

    #[test]
    fn includes_the_shortest_period_at_the_lower_bound() {
        let positions = [0, 4, 8];
        let pcm = pulses(12, &positions, &[20000]);
        let map = detect_raw(&pcm, 1000);
        assert_eq!(samples(&map), positions.to_vec());
        assert_eq!(map.sections()[0].period_samples, Some(4.0));
    }

    #[test]
    fn keeps_sub_block_positions_and_normalises_the_last_block() {
        let positions: Vec<usize> = (0..8).map(|k| 7 + 24_000 * k).collect();
        let pcm = pulses(168_008, &positions, &[20000]);
        let map = detect(&pcm, 48_000);
        assert_eq!(samples(&map), positions);
        assert_eq!(map.sections()[0].phase_samples, Some(7));
        assert!(
            map.detected()
                .iter()
                .all(|b| b.strength == Strength::Strong),
            "the short last block is not louder than the others"
        );
    }

    #[test]
    fn phase_uses_the_grid_even_when_the_first_beat_is_missing() {
        let positions: Vec<_> = (1..8).map(|k| 125 + 500 * k).collect();
        let map = detect(&pulses(4000, &positions, &[24000]), 1000);
        assert_eq!(samples(&map), positions);
        assert_eq!(map.sections()[0].phase_samples, Some(125));
    }

    #[test]
    fn alternating_pulses_are_strong_then_weak() {
        // spectra-scenario: beat-maps / Alternating loud and quiet pulses
        let positions: Vec<usize> = (0..8).map(|k| 125 + 500 * k).collect();
        let map = detect(&pulses(4000, &positions, &[24000, 12000]), 1000);
        let strengths: Vec<Strength> = map.detected().iter().map(|b| b.strength).collect();
        assert_eq!(
            strengths,
            vec![
                Strength::Strong,
                Strength::Weak,
                Strength::Strong,
                Strength::Weak,
                Strength::Strong,
                Strength::Weak,
                Strength::Strong,
                Strength::Weak
            ]
        );
    }

    #[test]
    fn one_loud_block_is_one_energy_region() {
        // spectra-scenario: beat-maps / Energy region boundaries
        // spectra-scenario: beat-maps / Energy region boundaries / One loud block
        let mut pcm = vec![0i16; 4000];
        pcm[1000..1100].fill(20000);
        let map = detect(&pcm, 1000);
        assert_eq!(map.energy_regions().len(), 1);
        let region = &map.energy_regions()[0];
        assert_eq!(region.start_sample, 1000);
        assert_eq!(region.end_sample, 1100);
        assert_eq!(region.mean_level, 20000.0);
    }

    #[test]
    fn silence_has_no_beats_and_no_confidence() {
        // spectra-scenario: beat-maps / Silence
        let map = detect(&vec![0i16; 4000], 1000);
        assert!(map.detected().is_empty());
        assert_eq!(map.confidence(), 0.0);
        assert!(map.limitations().contains(&Limitation::Silence));
    }

    #[test]
    fn invalid_rate_is_reported() {
        // spectra-scenario: beat-maps / Invalid sample rate
        let map = detect(&[1, 2, 3], 0);
        assert!(map.detected().is_empty());
        assert!(map.limitations().contains(&Limitation::InvalidRate));
    }

    #[test]
    fn irregular_loud_sound_is_refused() {
        // spectra-scenario: beat-maps / Loud but irregular sound
        let positions = [
            80, 137, 401, 512, 940, 967, 1500, 2010, 2380, 2905, 3200, 3650,
        ];
        let map = detect(&pulses(4000, &positions, &[22000]), 1000);
        assert!(map.detected().is_empty());
        assert!(map.limitations().contains(&Limitation::Irregular));
    }

    #[test]
    fn weak_periodicity_is_refused() {
        let positions = [100, 600, 1300, 2400, 2500, 3900];
        let map = detect(&pulses(4000, &positions, &[20000]), 1000);
        assert!(map.detected().is_empty());
        assert!(map.limitations().contains(&Limitation::Irregular));
    }

    #[test]
    fn two_beats_are_not_enough() {
        let map = detect(&pulses(4000, &[125, 625], &[20000]), 1000);
        assert!(map.detected().is_empty());
        assert!(map.limitations().contains(&Limitation::TooFewBeats));
    }

    #[test]
    fn two_stable_tempos_make_two_sections() {
        // spectra-scenario: beat-maps / Two stable tempos
        let mut positions = Vec::new();
        for k in 0..5 {
            positions.push(125 + 500 * k);
        }
        for k in 0..12 {
            positions.push(2375 + 250 * k);
        }
        let map = detect(&pulses(5500, &positions, &[20000]), 1000);
        assert!(map.detected().len() >= 3);
        assert_eq!(samples(&map), positions);
        for hop in [1, 48] {
            let scaled: Vec<_> = positions.iter().map(|p| p * hop).collect();
            let scaled_map = detect(&pulses(5500 * hop, &scaled, &[20000]), 1000 * hop as u32);
            assert_eq!(samples(&scaled_map), scaled);
            let sections = scaled_map.sections();
            assert_eq!(sections.len(), 2);
            assert_eq!(sections[0].end_sample, sections[1].start_sample);
            assert_eq!(sections[1].end_sample, 5500 * hop);
            for (s, period) in sections.iter().zip([500 * hop, 250 * hop]) {
                assert_eq!(s.period_samples, Some(period as f64));
                assert_eq!(s.phase_samples, Some(125 * hop));
                assert!(
                    scaled
                        .iter()
                        .filter(|at| (s.start_sample..s.end_sample).contains(at))
                        .count()
                        >= 3
                );
            }
        }
        assert!(
            map.detected()
                .iter()
                .all(|b| positions.contains(&b.source_sample))
        );
        let periods: Vec<f64> = map
            .sections()
            .iter()
            .filter_map(|s| s.period_samples)
            .collect();
        assert!(
            periods.iter().any(|&p| (p - 500.0).abs() < 1.0),
            "slow section: {periods:?}"
        );
        assert!(
            periods.iter().any(|&p| (p - 250.0).abs() < 1.0),
            "fast section: {periods:?}"
        );
    }

    #[test]
    fn an_unstable_region_is_marked() {
        // spectra-scenario: beat-maps / Unstable region
        let mut positions = Vec::new();
        for k in 0..5 {
            positions.push(125 + 500 * k);
        }
        positions.extend([2300, 2400, 2450, 2600]);
        for k in 0..5 {
            positions.push(2900 + 500 * k);
        }
        let map = detect(&pulses(5500, &positions, &[20000]), 1000);
        assert!(map.limitations().contains(&Limitation::TempoUnstable));
        assert!(map.sections().iter().any(|s| s.period_samples.is_none()));
        let gap = map
            .sections()
            .iter()
            .find(|s| s.period_samples.is_none())
            .unwrap();
        assert!(gap.start_sample <= 2300 && gap.end_sample > 2600);
        assert!(gap.phase_samples.is_none());
        assert_eq!(
            samples(&map),
            [125, 625, 1125, 1625, 2125, 2900, 3400, 3900, 4400, 4900]
        );
        assert!(
            map.detected()
                .iter()
                .all(|b| positions.contains(&b.source_sample))
        );
    }

    #[test]
    fn a_silent_gap_is_not_a_tempo_estimate() {
        let positions = [0, 500, 1000, 1500, 9000, 9500, 10000, 10500];
        let map = detect(&pulses(11000, &positions, &[20000]), 1000);
        assert_eq!(samples(&map), positions);
        assert!(
            map.sections().iter().any(|s| s.period_samples.is_none()
                && s.start_sample <= 4000
                && s.end_sample > 8000)
        );
        assert!(map.limitations().contains(&Limitation::TempoUnstable));
    }

    // spectra-scenario: beat-maps / Corrected map
    #[test]
    fn corrections_keep_the_detection_and_count_revisions() {
        let positions: Vec<usize> = (0..8).map(|k| 125 + 500 * k).collect();
        let map = detect(&pulses(4000, &positions, &[24000, 12000]), 1000);
        let detection = map.detected().to_vec();
        assert_eq!(map.effective_beats(), detection);
        let mut single_edit = detection.clone();
        single_edit[0].source_sample = 130;
        let edited = map.corrected(single_edit.clone()).unwrap();
        assert_eq!(edited.effective_beats(), single_edit);
        assert_eq!(edited.detected(), detection);
        assert_eq!(map.effective_beats(), detection);
        let beat = |source_sample: usize, confidence: f64| Beat {
            source_sample,
            strength: Strength::Strong,
            confidence,
        };
        let first = map
            .corrected(vec![beat(130, 1.0)])
            .expect("first correction");
        assert_eq!(first.effective_beats().len(), 1);
        assert_eq!(first.effective_beats()[0].source_sample, 130);
        assert_eq!(first.detected(), detection.as_slice());
        assert_eq!(first.correction().map(|c| c.revision), Some(1));
        assert_eq!(
            first.correction().map(|c| c.source),
            Some(CorrectionSource::Manual)
        );

        let second = first
            .corrected(vec![beat(140, 0.5)])
            .expect("second correction");
        assert_eq!(second.correction().map(|c| c.revision), Some(2));
        assert_eq!(second.effective_beats()[0].source_sample, 140);
        assert_eq!(second.detected(), detection.as_slice());

        let cleared = second.corrected(Vec::new()).expect("clear");
        assert!(cleared.effective_beats().is_empty());
        assert_eq!(cleared.detected(), detection.as_slice());
        assert_eq!(cleared.correction().map(|c| c.revision), Some(3));
    }

    // spectra-scenario: beat-maps / Reject invalid corrections
    #[test]
    fn invalid_corrections_are_refused() {
        let positions: Vec<usize> = (0..8).map(|k| 125 + 500 * k).collect();
        let map = detect(&pulses(4000, &positions, &[24000, 12000]), 1000);
        let base = map.clone();
        let beat = |source_sample: usize, confidence: f64| Beat {
            source_sample,
            strength: Strength::Strong,
            confidence,
        };
        let cases = [
            (
                vec![beat(0, 1.0), beat(100, f64::INFINITY)],
                CorrectionError::NonFiniteConfidence { source_sample: 100 },
            ),
            (
                vec![beat(100, -0.01)],
                CorrectionError::ConfidenceOutOfRange { source_sample: 100 },
            ),
            (
                vec![beat(200, 1.0), beat(200, 1.0)],
                CorrectionError::NotAscending { source_sample: 200 },
            ),
            (
                vec![beat(200, 1.0), beat(100, 1.0)],
                CorrectionError::NotAscending { source_sample: 100 },
            ),
            (
                vec![beat(4000, 1.0)],
                CorrectionError::OutOfRange {
                    source_sample: 4000,
                },
            ),
            (
                vec![beat(100, f64::NAN)],
                CorrectionError::NonFiniteConfidence { source_sample: 100 },
            ),
            (
                vec![beat(100, 1.5)],
                CorrectionError::ConfidenceOutOfRange { source_sample: 100 },
            ),
        ];
        let prior = map.corrected(vec![beat(0, 0.0), beat(3999, 1.0)]).unwrap();
        let saved = prior.clone();
        for (beats, expected) in cases {
            assert_eq!(prior.corrected(beats.clone()), Err(expected.clone()));
            assert_eq!(prior, saved);
            assert_eq!(map.corrected(beats), Err(expected));
            assert_eq!(map, base);
        }

        let silent = detect(&[0i16; 10], 0);
        assert_eq!(
            silent.corrected(Vec::new()),
            Err(CorrectionError::InvalidRate)
        );
        assert_eq!(
            silent.source_time(&beat(0, 1.0)),
            None,
            "no source time without a rate"
        );
        assert_eq!(
            map.source_time(&beat(4000, 1.0)),
            None,
            "no source time past the analysed range"
        );

        let mut maxed = map.clone();
        maxed.correction = Some(Correction {
            revision: u64::MAX,
            beats: Vec::new(),
            source: CorrectionSource::Manual,
        });
        let before = maxed.clone();
        assert_eq!(
            maxed.corrected(Vec::new()),
            Err(CorrectionError::RevisionOverflow)
        );
        assert_eq!(maxed, before);
    }

    // spectra-scenario: beat-maps / One pulse removed
    // spectra-scenario: beat-maps / One pulse removed / Missed pulse
    #[test]
    fn a_missed_pulse_is_not_filled_or_shifted() {
        let positions = [125, 625, 1625, 2125, 2625, 3125, 3625];
        let map = detect(&pulses(4000, &positions, &[20000]), 1000);
        assert_eq!(samples(&map), positions.to_vec());
    }

    #[test]
    fn any_single_missing_pulse_leaves_the_other_seven_in_place() {
        for missing in 0..8 {
            let positions: Vec<_> = (0..8)
                .filter(|k| *k != missing)
                .map(|k| 125 + 500 * k)
                .collect();
            let map = detect(&pulses(4000, &positions, &[20000]), 1000);
            assert_eq!(samples(&map), positions, "missing {missing}");
            assert_eq!(map.sections()[0].phase_samples, Some(125));
        }
    }

    #[test]
    fn sub_block_peak_must_match_the_grid_in_samples() {
        // Four 48-sample hops per period: accept 24 samples, not 25.
        let positions = [0, 192, 408, 601, 768, 960];
        let map = detect_raw(&pulses(1008, &positions, &[20000]), 48000);
        assert_eq!(samples(&map), [0, 192, 408, 768, 960]);
        assert_eq!(map.sections()[0].phase_samples, Some(0));
        assert_eq!(map.sections()[0].period_samples, Some(192.0));
        assert!((0.0..=1.0).contains(&map.confidence()));
        assert!(
            map.detected()
                .iter()
                .all(|b| (0.0..=1.0).contains(&b.confidence))
        );
    }

    #[test]
    fn out_of_tolerance_peaks_cannot_supply_the_third_beat() {
        let map = detect_raw(&pulses(432, &[0, 192, 425], &[20000]), 48000);
        assert!(map.detected().is_empty());
        assert!(map.limitations().contains(&Limitation::TooFewBeats));
    }

    #[test]
    fn partial_energy_region_mean_uses_only_real_samples() {
        let map = detect(&[20000; 49], 48000);
        let region = &map.energy_regions()[0];
        assert_eq!((region.start_sample, region.end_sample), (0, 49));
        assert_eq!(region.mean_level, 20000.0);
    }

    #[test]
    fn beats_stay_within_an_eighth_of_the_period() {
        let positions: Vec<usize> = (0..10).map(|k| 100 + 250 * k).collect();
        let map = detect(&pulses(3000, &positions, &[20000]), 1000);
        let period = map.sections()[0].period_samples.expect("a period");
        for beat in map.detected() {
            let nearest = positions
                .iter()
                .map(|&p| p.abs_diff(beat.source_sample))
                .min()
                .expect("a position");
            assert!(
                nearest as f64 <= period / 8.0,
                "beat {} is off by {nearest}",
                beat.source_sample
            );
        }
    }

    #[test]
    fn repeated_runs_agree() {
        let positions: Vec<usize> = (0..8).map(|k| 125 + 500 * k).collect();
        let pcm = pulses(4000, &positions, &[24000, 12000]);
        assert_eq!(detect(&pcm, 1000), detect(&pcm, 1000));
    }

    #[test]
    fn dense_scan_and_both_period_limits_preserve_the_samples() {
        for (period, count) in [(4, 525), (4096, 5)] {
            let positions: Vec<_> = (0..count).map(|i| period * i).collect();
            let pcm = pulses(period * count, &positions, &[22000]);
            let map = detect_raw(&pcm, 1000);
            assert_eq!(samples(&map), positions);
            assert_eq!(map.sections()[0].period_samples, Some(period as f64));
            assert_eq!(map.sections()[0].phase_samples, Some(0));
        }
    }

    #[test]
    fn bounds_a_long_input() {
        // spectra-scenario: beat-maps / Long input is bounded
        let positions: Vec<usize> = (0..150).map(|k| 1000 * k).collect();
        let pcm = pulses(150_000, &positions, &[20000]);
        let map = detect(&pcm, 1000);
        assert_eq!(map.analysed_end(), 120_000);
        assert!(map.limitations().contains(&Limitation::Truncated));
        assert!(map.detected().iter().all(|b| b.source_sample < 120_000));
        assert_eq!(map.detected().len(), 120);
        assert_eq!(map.sections().last().unwrap().end_sample, 120_000);
        assert!(
            map.sections()
                .iter()
                .all(|s| s.start_sample < s.end_sample && s.end_sample <= map.analysed_end())
        );
        assert!(
            map.energy_regions()
                .iter()
                .all(|r| r.end_sample <= map.analysed_end())
        );
        let mut outside = map.detected()[0].clone();
        outside.source_sample = 120_000;
        assert_eq!(map.source_time(&outside), None);
        assert_eq!(
            map.corrected(vec![outside]),
            Err(CorrectionError::OutOfRange {
                source_sample: 120_000
            })
        );
    }
}
