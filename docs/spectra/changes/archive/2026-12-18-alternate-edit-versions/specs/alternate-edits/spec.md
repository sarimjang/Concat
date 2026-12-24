## Purpose

Turn one approved candidate plan into one verified, revocable output. Nothing is applied outside an isolated version, nothing is output without a complete approval, and nothing that failed verification is presented as publishable.

## ADDED Requirements

### Requirement: A plan is applied only in an isolated version

The system SHALL apply a plan in an isolated project version, compiling the existing commands with the project's actual identifiers and the existing time mapping. On any partial failure it SHALL discard the isolated version, leave the original unchanged and add no undo step.

#### Scenario: One undo returns to before

- **GIVEN** an isolated version created from an original
- **WHEN** a reversible command is applied and then undone once
- **THEN** the isolated version equals the original and the original never changed

#### Scenario: A partial failure leaves nothing

- **GIVEN** a plan whose second command is refused
- **WHEN** it is applied
- **THEN** the isolated version is discarded, the original is unchanged and the undo count is unchanged

### Requirement: Only one approved version is output

The system SHALL output only a version whose complete release identity was approved: release key, parent, edit stage, project revision, edit snapshot, media, transcript digest, export settings and artifact digest. A stale, expired or revoked approval, an identity that does not match the artifact, or a candidate set presented as approval SHALL be refused with no artifact.

#### Scenario: A changed approval is not the approved one

- **GIVEN** an approved artifact
- **WHEN** one character changes or a file of the same size replaces it
- **THEN** the identity does not match and nothing is output

### Requirement: Any non-pass verification blocks the output

The system SHALL read the render report and SHALL treat Blocked, Failed and Unchecked as blocking, with Blocked first. It SHALL NOT change a threshold and SHALL NOT mark a version publishable when verification did not pass.

#### Scenario: Privacy blocks even when the preview passes

- **GIVEN** a passing preview and a blocked privacy check
- **THEN** the version is not publishable

#### Scenario: A failed region keeps the failed version

- **GIVEN** one frame region that fails
- **THEN** the output is refused and the failed version with its report is kept

### Requirement: Every version is kept with its verdict

The system SHALL keep the original before, the accepted version with its identity, and each failed version with its report. A refused alternative SHALL stay listed and SHALL NOT become the accepted version.

#### Scenario: A vetoed alternative stays out of the accepted version

- **GIVEN** an alternative refused by the fine-cut veto
- **WHEN** the accepted version is recorded
- **THEN** the alternative is still listed with its veto and is not the accepted version

### Requirement: The same plan replays without further change

The system SHALL be deterministic: applying the same plan twice SHALL leave the second application with nothing to change.

#### Scenario: A replay is a no-op

- **GIVEN** an applied and accepted plan
- **WHEN** the same plan is applied again
- **THEN** no further change is recorded
