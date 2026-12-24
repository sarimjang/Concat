## Purpose

Make every loss during import or migration visible and recoverable: nothing is dropped without a name, and what could not be read is kept in its own words.

## ADDED Requirements

### Requirement: Every loss is recorded

The system SHALL record one named entry for every record it discards or shortens during import, migration or settling. Each entry SHALL name the kind, the timeline, the original id, the reason, whether the original text was kept, and the next step. Entries SHALL NOT be merged into an unnamed total.

#### Scenario: A duplicate track is named

- **GIVEN** two tracks with id T1
- **WHEN** the project is opened
- **THEN** one entry names T1, the reason, and what happened to its clips

### Requirement: Unreadable records are kept in their own words

The system SHALL keep an unreadable record as its original text under a stable key, and SHALL NOT delete it.

#### Scenario: An unknown clip kind survives

- **GIVEN** a clip of an unknown kind with id ORPHAN
- **THEN** its original text is kept and an entry names ORPHAN

### Requirement: Field conflicts keep the old value and say so

When merging kept fields back, the system SHALL keep the earlier value on a key conflict and SHALL record the conflict. It SHALL NOT silently prefer the new value.

#### Scenario: A conflicting field is reported

- **GIVEN** a kept field futureKnob = 7 and a new value 9
- **THEN** 7 is kept and the conflict is recorded

### Requirement: A newer version is refused whole, with the file unchanged

The system SHALL refuse a document whose version is newer than this build knows, before settling it, and SHALL leave the file on disk unchanged.

#### Scenario: Version 3 is refused

- **GIVEN** a document of version 3
- **THEN** it is refused and its bytes are unchanged

### Requirement: The records reach the caller

The system SHALL return the entries to its caller. Writing them to a log SHALL NOT be the only place they appear.

#### Scenario: A caller reads the losses

- **GIVEN** an open with one dropped record
- **THEN** the caller receives that entry in the result

### Requirement: The records are deterministic

The system SHALL order entries by timeline, position and id, and SHALL give the same result for the same document.

#### Scenario: A replay is equal

- **GIVEN** the same document opened twice
- **THEN** both entry lists are equal
