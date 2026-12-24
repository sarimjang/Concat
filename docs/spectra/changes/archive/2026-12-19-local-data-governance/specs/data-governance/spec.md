## Purpose

Keep "stop asking" and "forget it" apart, and make forgetting provable: after a deletion nothing of that account is served, nothing reappears, and everything kept is named with a reason.

## ADDED Requirements

### Requirement: Revocation and deletion are different

The system SHALL treat revocation as stopping new requests and releasing claims while keeping history, and deletion as making a named account's originals, caches and derivatives unreachable. A close SHALL NOT be reported as a deletion.

#### Scenario: Closing is not deleting

- **GIVEN** an open project that is closed
- **THEN** its claim is released and its data is still there until a deletion

### Requirement: Deletion is scoped to one account

The system SHALL delete only the named account's data. It SHALL NOT delete another account's data and SHALL NOT delete the local finished product or the user's project files.

#### Scenario: Another account keeps its data

- **GIVEN** account A and account B with data
- **WHEN** A is deleted
- **THEN** B's data and the exported file are unchanged

### Requirement: Nothing is served after a deletion

After a deletion the system SHALL refuse every cache hit for that account and SHALL discard late or queued results instead of delivering them.

#### Scenario: A cache hit is refused

- **GIVEN** a cached fact for a deleted account
- **THEN** it is not returned

#### Scenario: A late result is dropped

- **GIVEN** a deletion and a result that finishes afterwards
- **THEN** the result is not delivered

### Requirement: Retention and exceptions are named

The system SHALL keep data only for a declared retention period and SHALL list every exception with its reason. It SHALL NOT use a hidden default.

#### Scenario: An exception is reported

- **GIVEN** a project the user asked to keep
- **THEN** the deletion reports it as kept with that reason

### Requirement: Deletion is idempotent and reports everything

Deleting the same account twice SHALL be the same as deleting it once, and no new work or reopen SHALL bring the data back. Every run SHALL report what was deleted, what was kept and why, and any failure.

#### Scenario: The second deletion changes nothing

- **GIVEN** a deleted account
- **WHEN** it is deleted again
- **THEN** the report is empty of new deletions and no data returns
