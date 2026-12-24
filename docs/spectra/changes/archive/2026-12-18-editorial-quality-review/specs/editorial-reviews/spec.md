## Purpose

Say how good an edit is as a professional work, while keeping what was measured, what was judged and what is merely preferred strictly apart. The review advises; it never approves itself or changes a technical gate.

## ADDED Requirements

### Requirement: Every judgement cites its evidence and its kind

The system SHALL produce a review whose dimensions are pacing, readability, continuity, emphasis, sound and accessibility. Each judgement SHALL be one of Technical, Professional or Preference, SHALL cite the observation, diagnosis, comparison, rule or render report it rests on, and SHALL be Pass, Concern, Unknown or Conflict.

#### Scenario: A technical pass is not a professional pass

- **GIVEN** a matched render report and no diagnostic or strategy evidence
- **THEN** the technical layer is Pass and the professional layer is Unknown, never Pass

##### Example: Matched audio, no professional evidence

- **GIVEN** render report audio Matched and no S2 diagnosis
- **WHEN** the review is made
- **THEN** sound is Technical Pass and Professional Unknown

#### Scenario: A preference is recorded, not turned into a rule

- **GIVEN** a reviewer who prefers the warmer grade
- **THEN** it is a Preference with its reason and changes no rule, threshold or verdict

### Requirement: Absence of evidence is unknown, not a zero

The system SHALL report Unknown for a dimension with no observation, and SHALL NOT fill a missing value with zero or a default. It SHALL distinguish a conflict from a pass.

#### Scenario: A box is not a gaze

- **GIVEN** an interface box and no eye observation
- **THEN** the continuity dimension is Unknown for gaze, while the box is cited only as a focus

#### Scenario: Same colour, different object

- **GIVEN** two windows with the same average colour but different object identity
- **THEN** continuity is Conflict with both readings, not Pass

### Requirement: The review never approves itself or moves a gate

The review SHALL NOT produce a release identity or mark a version publishable, and SHALL NOT change a Q1 threshold. A professional verdict SHALL NOT override a blocked technical check.

#### Scenario: A blocked check outranks a good opinion

- **GIVEN** privacy Blocked and a professional Pass
- **THEN** the overall result is still blocked and not publishable

### Requirement: The same evidence gives the same review

The review SHALL be deterministic for the same inputs, bound to the evidence version, the render report identity and the strategy comparison version. Changed input SHALL give a recomputed review or a refusal, never the earlier review unchanged.

#### Scenario: An old review is not reused

- **GIVEN** a review made from an older evidence version
- **WHEN** it is requested against the current index
- **THEN** it is refused rather than returned as current
