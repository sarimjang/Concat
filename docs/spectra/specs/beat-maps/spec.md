# beat-maps Specification

## Purpose

The beat-maps capability turns bounded mono PCM into a trustworthy, correctable map of source beats and their confidence. It exists so later social-editing work can align cuts, motion and music to detected beats instead of assuming a fixed BPM.

## Requirements

### Requirement: Bounded mono PCM analysis returns source beats
The system SHALL provide a deterministic pure Rust function `detect(pcm: &[i16], rate: u32) -> BeatMap` that analyses at most the first 120000 hop blocks (hop = max(1, rate/1000) samples) and searches periods of 4 to 4096 blocks. It SHALL NOT panic on any input. Beat positions SHALL be kept as raw `source_sample` indices and SHALL be exposed as `sourceTime` by `source_sample / rate`; `timelineTime` is out of scope.

#### Scenario: Regular pulse with a known offset
- **WHEN** rate is 1000 and 4000 samples hold single-sample pulses at 125 + 500k for k = 0..8 with amplitudes alternating 24000 and 12000
- **THEN** the map reports eight beats at exactly 125, 625, ..., 3625, the section period is 500 samples and the phase is 125 samples

##### Example: Known offset
- **GIVEN** the pulse train above
- **WHEN** detect runs
- **THEN** `beats[0].source_sample == 125` and `source_time(beats[0]) == Some(0.125)`

#### Scenario: First sample and final partial block
- **WHEN** eight pulses of amplitude -32768 occur every 24000 samples starting at zero in 168001 samples at 48000 Hz
- **THEN** all eight raw positions survive, including 0 and 168000

#### Scenario: Long input is bounded
- **WHEN** the PCM is longer than 120000 hop blocks
- **THEN** the result carries `Truncated` and its analysed end is the bounded sample, with no claim about later audio


<!-- @trace
source: audio-beat-map
updated: 2026-12-17
code:
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/lib.rs
-->

---
### Requirement: Strength and energy regions are reported
The system SHALL classify each beat as `Strong` or `Weak` from its onset level relative to the loudest detected beat, and SHALL report contiguous energy regions with start, exclusive end and mean level.

#### Scenario: Alternating loud and quiet pulses
- **WHEN** pulses alternate amplitude 24000 and 12000
- **THEN** the first beat is `Strong` and the second is `Weak`

#### Scenario: Energy region boundaries
- **WHEN** a loud block sits between quiet blocks
- **THEN** one energy region covers it with an exclusive end after its last sample

##### Example: One loud block
- **GIVEN** 4000 zero samples except samples 1000 to 1099 at level 20000
- **WHEN** detect runs at rate 1000
- **THEN** one energy region starts at sample 1000, ends exclusively at 1100 and has a positive mean level


<!-- @trace
source: audio-beat-map
updated: 2026-12-17
code:
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/lib.rs
-->

---
### Requirement: Confidence gates unreliable results
The system SHALL report confidence in 0..=1 and SHALL return no beats when the periodicity evidence is weak, fewer than three beats match the grid, or no onset is significant. Silence, irregular loud sound and an invalid rate SHALL each be reported with their own limitation instead of a fabricated fixed interval.

#### Scenario: Silence
- **WHEN** all samples are zero
- **THEN** beats are empty, confidence is 0 and `Silence` is present

#### Scenario: Loud but irregular sound
- **WHEN** equal-amplitude impulses occur at irregular positions
- **THEN** beats are empty and `Irregular` is present

#### Scenario: Invalid sample rate
- **WHEN** rate is 0
- **THEN** beats are empty and `InvalidRate` is present


<!-- @trace
source: audio-beat-map
updated: 2026-12-17
code:
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/lib.rs
-->

---
### Requirement: Tempo changes are represented by sections
The system SHALL fit local period and phase in sections rather than one fixed BPM for the whole input, and SHALL mark regions whose local evidence is insufficient as `TempoUnstable` without inventing beats there.

#### Scenario: Two stable tempos
- **WHEN** pulses run at period 500 and later at period 250
- **THEN** at least two sections report different `period_samples`, and every reported beat matches a real pulse

#### Scenario: Unstable region
- **WHEN** pulse spacing changes without a stable local period
- **THEN** the affected section carries `TempoUnstable` and no beats are fabricated in it


<!-- @trace
source: audio-beat-map
updated: 2026-12-17
code:
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/lib.rs
-->

---
### Requirement: Manual correction preserves the detection
The system SHALL keep detected beats and an optional manual correction separately. `effective_beats` SHALL return the correction when present and the detection otherwise, and a correction SHALL NOT alter the stored detection. A correction SHALL carry a monotonically increasing revision and an explicit empty list SHALL clear effective beats.

#### Scenario: Corrected map
- **WHEN** a caller corrects one beat position
- **THEN** `effective_beats` returns the corrected list, `detected` is unchanged and the correction source is `Manual` and successful consecutive corrections have revisions 1 and 2

#### Scenario: Reject invalid corrections
- **WHEN** correction encounters revision overflow, zero rate, samples outside the analysed range, duplicates, decreasing positions, nonfinite confidence or confidence outside the unit interval
- **THEN** correction fails without changing either detection or previous correction, and source time is absent for invalid rate or sample bounds


<!-- @trace
source: audio-beat-map
updated: 2026-12-17
code:
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/lib.rs
-->

---
### Requirement: Missed beats and timing deviation stay observable
The system SHALL NOT shift a beat to compensate for a missing pulse. Each reported beat SHALL sit on a real onset peak within one eighth of the detected period of its grid slot.

#### Scenario: One pulse removed
- **WHEN** one pulse of a regular train is absent
- **THEN** seven beats are reported at the remaining pulse samples and no beat moves into the gap

##### Example: Missed pulse
- **GIVEN** pulses at 125, 625, 1625, 2125, 2625, 3125, 3625
- **WHEN** detect runs at rate 1000
- **THEN** the reported samples equal that list

<!-- @trace
source: audio-beat-map
updated: 2026-12-17
code:
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/lib.rs
-->