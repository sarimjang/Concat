## Purpose

Keep what a post says, what the video shows and what the platform counts apart, so a topic can be chosen from words while an edit is still made only from what was filmed. Nothing becomes evidence by being repeated in text.

## ADDED Requirements

### Requirement: Every item has exactly one source kind

The system SHALL classify each item as a Claim from text, an Observation from video evidence, or a Stat from a platform field, and SHALL NOT merge or relabel them. Each item SHALL cite its source and version.

#### Scenario: A sentence stays a claim

- **GIVEN** a post sentence and a transcript span
- **THEN** the sentence is a Claim and the span is an Observation, never both

### Requirement: A claim never becomes a measurement

The system SHALL NOT turn text or engagement into visual pacing, retention, understanding or audience preference. Text SHALL support topic and narrative only.

#### Scenario: Likes are not retention

- **GIVEN** 1,200 likes
- **THEN** the result is a Stat with 1,200 and no retention claim

##### Example: A claimed fix

- **GIVEN** the sentence "the bug is fixed" and no video span
- **THEN** the claims hold that sentence, the observations are empty and the fix is a missing shot

### Requirement: Missing evidence is listed, and a missing channel does not erase what is known

The system SHALL list a claim with no matching observation as a missing shot, SHALL NOT invent a span, and SHALL mark coverage incomplete when a channel is unknown without removing positive observations.

#### Scenario: Unknown speech keeps the picture evidence

- **GIVEN** an unknown speech channel and a visible UI span
- **THEN** coverage is incomplete and the UI span remains an Observation

### Requirement: The split is deterministic and versioned

The system SHALL be deterministic for the same input, SHALL bind the result to a version, and SHALL refuse an older version rather than reuse it.

#### Scenario: An old split is not reused

- **GIVEN** a split of an older version
- **WHEN** it is requested as current
- **THEN** it is refused
