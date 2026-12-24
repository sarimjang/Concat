## Purpose

Give a failed verification one careful, bounded next step: repair only what is certain, check the whole result again, and hand over with everything kept when that does not work. A second try is never granted by a good review or a new version.

## ADDED Requirements

### Requirement: At most one repair per verification flow

The system SHALL allow one repair per verification flow, counting a failed repair as used. A later request in the same flow SHALL be refused even after another review or a new version.

#### Scenario: A second repair is refused

- **GIVEN** a flow that has already repaired once
- **WHEN** it asks again
- **THEN** it is refused as exhausted, whatever the latest review says

##### Example: Not reset by a new review

- **GIVEN** repair used at version 7 and a new review at version 8
- **WHEN** repair is requested at version 8
- **THEN** it is refused

### Requirement: Only a certain, authorised technical problem is repaired

The system SHALL repair only a problem with a unique, deterministic, authorised and reproducible fix in the same region and adjacent cut points. It SHALL NOT repair when privacy is blocked, when only a diagnostic guess exists, when several equivalent fixes exist, when the target is ambiguous, or when the fix would hide an operation result or a consent option.

#### Scenario: Privacy comes first

- **GIVEN** a blocked privacy check and a caption problem
- **THEN** no repair is made and the flow is handed over

#### Scenario: A fix that hides the result is not a fix

- **GIVEN** a caption moved out of the way that now covers the operation result
- **THEN** the repair is not accepted, the failed version is kept and the flow is handed over

### Requirement: Re-verification uses the same plan and thresholds

The system SHALL re-run the render check with the same plan and the same thresholds, compare the two reports and accept only when the original problem is gone and no new Blocked, Failed or Unchecked appears. It SHALL keep both reports and SHALL NOT recompute the old one.

#### Scenario: Still failing ends the attempt

- **GIVEN** a repaired version that still fails
- **THEN** no second repair is made and the original and accepted versions are unchanged

### Requirement: Every version is kept

The system SHALL keep the original before, each failed version with its report, and at most one accepted version. A failed version SHALL NOT be presented as accepted.

#### Scenario: One accepted at most

- **GIVEN** an accepted version
- **WHEN** another acceptance is recorded
- **THEN** it is refused

### Requirement: A changed version is refused and a replay changes nothing

The system SHALL refuse when the evidence or project version changed between diagnosis and repair. Applying the same repair twice SHALL leave the second attempt with nothing to change.

#### Scenario: Version changed in between

- **GIVEN** a diagnosis at one version and a repair at another
- **THEN** it is refused
