## Purpose

Keep every imported number honest about where it came from and when, so a missing value is never read as zero and a later capture corrects an earlier one without erasing it.

## ADDED Requirements

### Requirement: Every value has a state, a source and a time

The system SHALL record each metric as Observed with its source and capture time, Carried with the entry it came from, or Missing with a reason. It SHALL NOT represent a missing value as zero.

#### Scenario: A prefilled share is missing

- **GIVEN** a share count of 0 that the tool prefilled and no captured value
- **THEN** it is Missing, not Observed(0)

#### Scenario: A real zero is observed

- **GIVEN** a platform reply of 0 with a capture time
- **THEN** it is Observed(0)

### Requirement: A later capture corrects without erasing

The system SHALL keep every capture of the same account, post, metric and window, SHALL mark the latest, and SHALL NOT overwrite an earlier one.

#### Scenario: Two captures are both kept

- **GIVEN** likes 12 at time T1 and 15 at T2
- **THEN** the history holds both and the latest is 15

##### Example: A correction

- **GIVEN** 12 then 15
- **THEN** the values are [12, 15] and the current value is 15

### Requirement: Old fields map by name and unknown fields are kept

The system SHALL map old fields through a documented table, SHALL keep unknown fields, and SHALL NOT silently drop a field.

#### Scenario: An unknown field survives

- **GIVEN** a field futureCount in an old export
- **THEN** it is kept with its value

### Requirement: Identity is the account and the post, not a file or a time

The system SHALL key a metric by account and post id, SHALL treat a file name and a timestamp as provenance only, and SHALL keep two accounts with the same post id apart.

#### Scenario: Same post id, two accounts

- **GIVEN** post 42 under account A and under account B
- **THEN** they are two histories, not one

### Requirement: A lifetime value does not fill a window

The system SHALL refuse to place a lifetime total in an observation window and SHALL mark a window value Missing when the source time is unknown.

#### Scenario: Lifetime is not a window

- **GIVEN** a lifetime total and a 72-hour window
- **THEN** the window value is Missing

### Requirement: The history is deterministic

The system SHALL order entries by time and source, and SHALL give the same result for the same input.

#### Scenario: A replay is equal

- **GIVEN** the same export read twice
- **THEN** both histories are equal
