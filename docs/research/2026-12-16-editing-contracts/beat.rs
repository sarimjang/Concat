//! A small, dependency-free pulse detector for mono `i16` PCM.
//!
//! It is a research module, not a finished feature: it works in the sample
//! domain, fits one period and one phase for the whole slice, and reports
//! nothing when the evidence is weak.
//!
//! Limits, on purpose:
//! - Analysis runs on blocks of `rate / 1000` samples (at least one), so a
//!   beat is located to within one block; only the first 120 000 blocks are
//!   analysed.
//! - Periods from 4 to 4096 blocks are searched.
//! - One period and one phase are fitted for the whole slice: a tempo
//!   change is not followed.
//! - At least three pulses must match the grid, and most onsets must sit on
//!   it; otherwise the result is empty.

/// One detected pulse, at a raw sample index of the input.
pub struct Beat {
    /// Index into the PCM slice where the pulse starts.
    pub sample: usize,
    /// Whether this pulse is one of the loud ones.
    pub strong: bool,
}

/// Finds a steady pulse in `pcm`, sampled at `rate` Hz.
///
/// Returns an empty list for no pulse, an invalid rate, or loud but
/// irregular sound.
pub fn detect(pcm: &[i16], rate: u32) -> Vec<Beat> {
    const MIN_PERIOD: usize = 4;
    const MAX_PERIOD: usize = 4096;
    const MIN_BEATS: usize = 3;
    const MIN_PERIODICITY: f64 = 0.5;
    const ON_RATIO: f64 = 0.6;
    const BLOCK_CAP: usize = 120_000;

    if rate == 0 || pcm.is_empty() {
        return Vec::new();
    }
    let hop = (rate as usize / 1000).max(1);
    let blocks = pcm.len().div_ceil(hop).min(BLOCK_CAP);
    if blocks < MIN_PERIOD * MIN_BEATS {
        return Vec::new();
    }

    // Mean absolute level of each block, then only its rises: a pulse is
    // where the level jumps, not where it is high.
    let mut energy = Vec::with_capacity(blocks);
    // A partial final block has the same denominator (silence outside the clip).
    for window in pcm.chunks(hop).take(blocks) {
        let sum: u64 = window.iter().map(|s| u64::from(s.unsigned_abs())).sum();
        energy.push(sum as f64 / hop as f64);
    }
    let mut onset = vec![0.0f64; blocks];
    onset[0] = energy[0];
    for i in 1..blocks {
        onset[i] = (energy[i] - energy[i - 1]).max(0.0);
    }
    if onset.iter().all(|&v| v == 0.0) {
        return Vec::new();
    }

    // Normalised autocorrelation picks the period; no period is assumed.
    let max_period = (blocks / 3).min(MAX_PERIOD);
    if max_period < MIN_PERIOD {
        return Vec::new();
    }
    let mut scores = vec![0.0f64; max_period + 1];
    let mut best = 0.0f64;
    for lag in MIN_PERIOD..=max_period {
        let (mut dot, mut left, mut right) = (0.0, 0.0, 0.0);
        for i in 0..blocks - lag {
            dot += onset[i] * onset[i + lag];
            left += onset[i] * onset[i];
            right += onset[i + lag] * onset[i + lag];
        }
        let score = if left > 0.0 && right > 0.0 {
            dot / (left.sqrt() * right.sqrt())
        } else {
            0.0
        };
        scores[lag] = score;
        best = best.max(score);
    }
    if best < MIN_PERIODICITY {
        return Vec::new();
    }
    // The shortest lag nearly as good as the best is the pulse itself,
    // not a multiple of it.
    let Some(lag) = (MIN_PERIOD..=max_period).find(|&l| scores[l] >= 0.75 * best) else {
        return Vec::new();
    };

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
        return Vec::new();
    }

    // One pulse per grid slot, at the strongest onset near it.
    let tolerance = (lag / 8).max(1);
    let mut found: Vec<(usize, f64)> = Vec::new();
    let mut slot = phase;
    while slot < blocks {
        let lo = slot.saturating_sub(tolerance);
        let hi = (slot + tolerance + 1).min(blocks);
        let mut peak = 0.0;
        let mut at = slot;
        for i in lo..hi {
            if onset[i] > peak {
                peak = onset[i];
                at = i;
            }
        }
        if peak > 0.0 {
            found.push((at, peak));
        }
        slot += lag;
    }

    // A few coincidences are not a pulse: most onsets must sit on the grid.
    let loudest = onset.iter().cloned().fold(0.0, f64::max);
    let onsets = onset.iter().filter(|&&v| v >= 0.1 * loudest).count();
    found.retain(|&(_, v)| v >= 0.1 * loudest);
    if found.len() < MIN_BEATS || found.len() as f64 / (onsets.max(1) as f64) < ON_RATIO {
        return Vec::new();
    }

    let loudest_beat = found.iter().map(|&(_, v)| v).fold(0.0, f64::max);
    found
        .into_iter()
        .map(|(at, v)| Beat {
            sample: at * hop,
            strong: v >= 0.7 * loudest_beat,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 1000;

    fn impulses(len: usize, positions: &[usize], amps: &[i16]) -> Vec<i16> {
        let mut pcm = vec![0i16; len];
        for (i, &p) in positions.iter().enumerate() {
            pcm[p] = amps[i % amps.len()];
        }
        pcm
    }

    fn samples(beats: &[Beat]) -> Vec<usize> {
        beats.iter().map(|b| b.sample).collect()
    }

    #[test]
    fn finds_the_documented_pulse_train() {
        let positions: Vec<usize> = (0..8).map(|k| 125 + 500 * k).collect();
        let pcm = impulses(4000, &positions, &[24000, 12000]);
        let beats = detect(&pcm, RATE);
        assert_eq!(samples(&beats), positions);
        assert!(beats[0].strong, "the first pulse is the loud one");
        assert!(!beats[1].strong, "the second is half as loud");
    }

    #[test]
    fn follows_a_moved_first_beat() {
        let positions: Vec<usize> = (0..8).map(|k| 200 + 500 * k).collect();
        let pcm = impulses(4000, &positions, &[20000]);
        assert_eq!(samples(&detect(&pcm, RATE)), positions);
    }

    #[test]
    fn includes_first_sample_and_partial_final_block() {
        // 48 kHz: first beat at the boundary, last block contains one sample.
        let positions: Vec<usize> = (0..8).map(|k| k * 24_000).collect();
        let pcm = impulses(168_001, &positions, &[i16::MIN]);
        assert_eq!(samples(&detect(&pcm, 48_000)), positions);
    }

    #[test]
    fn silence_has_no_beats() {
        assert!(detect(&vec![0i16; 4000], RATE).is_empty());
    }

    #[test]
    fn invalid_rate_has_no_beats() {
        let pcm = impulses(4000, &[125, 625, 1125, 1625], &[20000]);
        assert!(detect(&pcm, 0).is_empty());
    }

    #[test]
    fn irregular_loud_sound_has_no_beats() {
        let positions = [
            80, 137, 401, 512, 940, 967, 1500, 2010, 2380, 2905, 3200, 3650,
        ];
        let pcm = impulses(4000, &positions, &[22000]);
        assert!(
            detect(&pcm, RATE).is_empty(),
            "energy without a pattern is not a beat"
        );
    }

    #[test]
    fn a_missed_pulse_is_missed_not_shifted() {
        let positions = [125, 625, 1625, 2125, 2625, 3125, 3625];
        let pcm = impulses(4000, &positions, &[20000]);
        let beats = detect(&pcm, RATE);
        assert_eq!(samples(&beats), positions);
    }

    #[test]
    fn tempo_change_is_not_followed() {
        // Documented limitation: one period fits the whole slice, so only
        // pulses that happen to sit on that grid are reported.
        let positions = [125, 625, 1125, 1625, 1875, 2125, 2375, 2625];
        let pcm = impulses(4000, &positions, &[20000]);
        let beats = detect(&pcm, RATE);
        assert!(!beats.is_empty());
        assert!(
            beats.iter().all(|b| positions.contains(&b.sample)),
            "reported pulses are real ones: {:?}",
            samples(&beats)
        );
        assert!(
            beats.len() < positions.len(),
            "the changed tempo is not fully followed"
        );
    }
}
