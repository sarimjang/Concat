## Purpose

Plan how speech stays clear over music, how cues land on what is seen, and how loud the result is allowed to be - as reviewable candidates that cite measurements and refuse when the material cannot support them.

## ADDED Requirements

### Requirement: Speech is protected and never ducked

The system SHALL identify speech from the evidence index's per-channel speech flags and SHALL treat an unknown channel as incomplete coverage, never as silence. It SHALL NOT apply ducking, compression or gain to a speech part, and SHALL refuse a proposal that would. It SHALL NOT infer speech from weak transients.

#### Scenario: Pure narration has no music to duck

- **GIVEN** speech and no independent music
- **THEN** no music-gain candidate is produced

#### Scenario: Ducking leaves the speech samples unchanged

- **GIVEN** speech at [2, 4) and an independent music part
- **WHEN** ducking is proposed
- **THEN** every speech sample is unchanged, the gain falls before 2, returns after 4 and never goes below the declared floor

### Requirement: Only an independent music part is ducked, and only with rights

The system SHALL propose music gain, attack, release, a minimum gain and fades only for an independent music part. It SHALL return a limitation, not a duck, when only one mixed track exists, and SHALL refuse music with no source or rights.

#### Scenario: A mixed track is a limitation

- **GIVEN** one mixed stereo track
- **THEN** the result is a limitation and no duck is proposed

#### Scenario: Music with no rights is refused

- **GIVEN** a music part with no source or rights
- **THEN** it is refused with that reason

### Requirement: Cues land on what is seen

The system SHALL place each cue at the visible operation or event it belongs to, with a fade in and out and a tail, and SHALL classify every candidate as score, operation sound, ambience or effect, keeping its source, time domain and confidence.

#### Scenario: A cue one frame off names the place

- **GIVEN** an operation at one timeline position
- **WHEN** the cue is one frame away
- **THEN** the result points at the cue and the operation and says they differ

### Requirement: Loudness and peak are checked against the actual measurement

The system SHALL check a proposal against the plan's LUFS range and true-peak ceiling using the render report's measured values. A missing measurement SHALL be reported as unmeasured, never matched or zero. A proposal outside the range or above the ceiling SHALL be refused.

#### Scenario: No measurement is unmeasured

- **GIVEN** no render report
- **THEN** loudness and peak are Unmeasured, not Matched

#### Scenario: Above the ceiling is refused

- **GIVEN** a measured true peak above the plan's ceiling
- **THEN** the proposal is refused

#### Scenario: A foreign meter is not adopted

- **GIVEN** a meter identity that is not the report's
- **THEN** it is Unmeasured and the foreign value is not used

### Requirement: Only candidates are returned, deterministically

The system SHALL return candidates, reasons and limitations only, never an applied edit or a written timeline. The same inputs SHALL give the same result; changed measurements or evidence SHALL recompute or refuse.

#### Scenario: A replay is the same

- **GIVEN** a request
- **WHEN** it is made twice
- **THEN** both results are equal
