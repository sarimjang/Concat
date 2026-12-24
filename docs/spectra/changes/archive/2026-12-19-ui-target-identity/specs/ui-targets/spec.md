## Purpose

Give interface elements a stable, evidence-based identity and an explicit visibility interval, so later work can say which target it means, when it can be seen, and when it cannot be told - without inventing an observation or leaking one that is not authorised.

## ADDED Requirements

### Requirement: Identity rests on more than one observation

The system SHALL identify a target from the observed text, shape proportion, relative position and agreement across adjacent frames, with a confidence and the evidence it used. It SHALL NOT treat one OCR string, a file name or a position alone as identity.

#### Scenario: Same shape, changed text is a conflict

- **GIVEN** a target whose outline is unchanged and whose text differs entirely
- **THEN** the result is Conflict with both readings, not a silent new or same target

### Requirement: Visibility is a half-open interval

The system SHALL report each target's visibility as half-open intervals `[start, end)`. A target that is occluded or leaves the frame SHALL end its interval, and no interval SHALL bridge a gap.

#### Scenario: Leaving and returning is two intervals

- **GIVEN** a target visible at [2, 4) and again at [8, 10)
- **THEN** it has two intervals and not one from 2 to 10

##### Example: Two visits

- **GIVEN** visible [2, 4) and [8, 10)
- **WHEN** the target is summarised
- **THEN** the intervals are exactly [2, 4) and [8, 10)

### Requirement: Ambiguity is refused, not resolved by order

When several visible targets share a name, the system SHALL return every candidate key and SHALL NOT choose the first one. The answer SHALL NOT depend on input order.

#### Scenario: Two buttons with one name

- **GIVEN** targets 7 and 8 both named Save
- **WHEN** Save is asked for
- **THEN** the result is Ambiguous with both 7 and 8, in either input order

### Requirement: An unauthorised target is not disclosed

The system SHALL return Unavailable for a target the caller is not allowed to see, without its key, text or position, and identically whether or not it exists elsewhere.

#### Scenario: A hidden target says nothing

- **GIVEN** a target that is not visible in this scope
- **THEN** the only answer is Unavailable

### Requirement: The same observations give the same targets

The system SHALL be deterministic for the same evidence version. Changed evidence SHALL give recomputed targets or a refusal, never the earlier answer unchanged.

#### Scenario: An old answer is not reused

- **GIVEN** targets made from an older evidence version
- **WHEN** they are requested against the current index
- **THEN** they are refused or recomputed
