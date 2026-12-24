## Purpose

Turn operations that were actually seen into teaching cues a person can follow: what to look at, when to say it, how long to hold, and what to show instead. A cue is never evidence of understanding, and a consent screen is never pushed.

## ADDED Requirements

### Requirement: Every cue cites an observed operation

The system SHALL create a cue only from an observed operation span, recording its occurrence, operation kind, interval, focus target, strength, stop condition and a static alternative. It SHALL NOT infer intent, understanding or causality from picture motion or from order alone.

#### Scenario: A silent operation gets no motion cue

- **GIVEN** a silent operation with no audible or visible change
- **THEN** no motion cue is produced, and the operation is not treated as deletable

#### Scenario: One focus at a time

- **GIVEN** two plausible focus targets
- **THEN** at most one is primary, and the other is named as dropped with its reason

### Requirement: Consent is read before it is pointed at

For a consent screen the system SHALL order its cues as: let the request be read in full, then point at the options, then briefly emphasise the outline and hold. It SHALL keep every option, SHALL NOT mark an option before the request is readable, and SHALL NOT urge or imply that consent is expected.

#### Scenario: The request comes first

- **GIVEN** a consent screen with two options
- **THEN** the emphasis starts only after the request text has had its declared reading time, both options are kept, and no option is highlighted first

### Requirement: Dwell is readable and returns to the picture

The system SHALL give each cue at least the caller's declared readable time, SHALL omit the animation rather than speed it up when time is short, and SHALL return to the original composition afterwards.

#### Scenario: Short time drops the effect

- **GIVEN** less time than the declared reading time
- **THEN** the static alternative is used and no faster animation is produced

### Requirement: Incomplete evidence is refused

The system SHALL refuse a cue when the operation is occluded, crosses occurrences, lies outside its clip, has no observation or is missing a critical step, and SHALL name the reason. It SHALL NOT fill an endpoint or join unrelated observations.

#### Scenario: A crossed occurrence is refused

- **GIVEN** an operation whose span crosses two occurrences
- **THEN** it is refused with that reason and no cue is returned

### Requirement: Cues are candidates and deterministic

The system SHALL return candidates only, never a written timeline or a render, and SHALL be deterministic for the same input; changed evidence SHALL recompute or refuse.

#### Scenario: A replay is the same

- **GIVEN** a request
- **WHEN** it is made twice
- **THEN** both results are equal
