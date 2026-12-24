## Purpose

Compare two adjacent authorised windows and say what carries across the cut, what does not, and what cannot be told, offering a bounded alternative only when the evidence supports one. Geometry is a proxy, never proof of gaze, cause or understanding.

## ADDED Requirements

### Requirement: Compare only authorised, located windows in declared spaces

The system SHALL compare two windows that are authorised and located, SHALL declare the space and unit of each dimension, and SHALL refuse windows in different spaces. Dimensions SHALL be shape, position, direction, scale and colour. Each SHALL be Known with a value and tolerance, Missing with a reason, or Conflict with both readings; no dimension SHALL be filled with zero or a default.

#### Scenario: An occluded window is unknown

- **GIVEN** a window where the subject is occluded
- **THEN** the affected dimensions are Missing, not zero

#### Scenario: Two candidate subjects give no single answer

- **GIVEN** two visible subjects that could be the same object
- **THEN** the result is Conflict or Missing and never a silent first choice

##### Example: Same colour, different object

- **GIVEN** mean colour (12, 40, 90) in both windows but different object keys
- **WHEN** colour is compared
- **THEN** colour is Conflict with both readings, not Known equal

### Requirement: Geometry alone is used only when it is sufficient

The system SHALL use geometry alone only when both windows are complete, in the same space and version, with one unambiguous target, no occlusion or crop, and the question is only whether the picture continues. A semantic relation such as match cut, morph or reverse shot SHALL require a confirmed concept from the creative-intent vocabulary. The system SHALL NOT infer gaze, causality or audience understanding from geometry.

#### Scenario: A hard cut with a shared shape is not a morph

- **GIVEN** concentric shapes with a colour change joined by a hard cut
- **THEN** the result is not reported as a morph

#### Scenario: A box is not a gaze

- **GIVEN** an interface box and no eye observation
- **THEN** gaze is Missing and the box is cited only as a focus

### Requirement: Alternatives are bounded and never move the cut

The system SHALL offer the original cut and, within a fixed search bound, alternatives with their cost and the same five dimensions. It SHALL NOT move the actual cut, SHALL NOT propose an alternative that loses a unique operation or a consent screen, and SHALL keep the original when no alternative is better.

#### Scenario: No better alternative keeps the original

- **GIVEN** an original cut and alternatives that all score worse
- **THEN** the original is kept and the alternatives are listed with their reasons

#### Scenario: An alternative that loses a unique operation is refused

- **GIVEN** an alternative that would cut a one-time action
- **THEN** it is refused with that reason

### Requirement: The same windows give the same candidates

The system SHALL be deterministic for the same evidence, concept and time base. A changed input SHALL give a recomputed answer or a refusal, never the earlier answer unchanged.

#### Scenario: An older answer is not reused

- **GIVEN** candidates made from an older evidence version
- **WHEN** the request is repeated against the current index
- **THEN** it is refused or recomputed
