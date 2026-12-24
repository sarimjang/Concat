## Purpose

Bring one authorised report at a time into a snapshot that can be compared with another, and refuse every comparison that would mix things that do not share a denominator, a traffic source or a window. What was not given stays unknown.

## ADDED Requirements

### Requirement: Only an authorised report is imported, keyed and deduplicated

The system SHALL import only an authorised local report, SHALL key a snapshot by release identity, metric window, capture time and source, and SHALL NOT count the same snapshot twice. A revision SHALL keep the earlier snapshot and its source.

#### Scenario: The same snapshot twice is one

- **GIVEN** the same release, window, capture time and source
- **WHEN** it is imported twice
- **THEN** one snapshot exists

#### Scenario: A revision keeps the old one

- **GIVEN** a later capture of the same release and window
- **THEN** both snapshots are kept and the later is marked latest

### Requirement: Incomparable numbers are never mixed

The system SHALL refuse to add, average or rank values with different denominators, organic and paid traffic, or different window lengths such as 24 hours and 7 days.

#### Scenario: A 24-hour and a 7-day value are not averaged

- **GIVEN** one 24-hour and one 7-day value
- **THEN** they are not averaged and the refusal names the window

### Requirement: What was not provided is unknown

The system SHALL record an unprovided share count, completion rate or retention curve as Unknown, SHALL NOT substitute zero, and SHALL NOT infer a per-second drop from a whole-video metric.

#### Scenario: Completion is unknown

- **GIVEN** views only
- **THEN** completion is Unknown, not zero and not views

#### Scenario: A whole metric is not a curve

- **GIVEN** an average of the whole video
- **THEN** no per-second curve is produced

### Requirement: Conflicting values in one window keep their sources

When two sources disagree for the same release and window, the system SHALL keep both with their sources and SHALL mark them for review instead of choosing one.

#### Scenario: Two sources disagree

- **GIVEN** likes 12 from one source and 15 from another for the same window
- **THEN** both are kept and marked conflicting

### Requirement: Account data and derived samples can be removed

The system SHALL remove a named account's imported snapshots and derived samples on request and SHALL report what was removed and what was kept.

#### Scenario: Removal is reported

- **GIVEN** imported snapshots for account A
- **WHEN** they are removed
- **THEN** they are gone and the report says what was kept

### Requirement: An unbound post is for choosing a topic, not for measuring an edit

The system SHALL keep a historical post with no bound artifact in the topic pool only, and SHALL NOT use it as an edit's performance.

#### Scenario: No bound artifact, no edit result

- **GIVEN** a post not bound to an artifact
- **THEN** it cannot contribute an edit result

### Requirement: The import is deterministic

The system SHALL order snapshots by release, window, capture time and source, and SHALL give the same result for the same input.

#### Scenario: A replay is equal

- **GIVEN** the same reports imported twice
- **THEN** both results are equal
