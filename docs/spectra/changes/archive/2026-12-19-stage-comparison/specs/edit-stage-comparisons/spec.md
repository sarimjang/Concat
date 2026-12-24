## Purpose

Put several edit stages side by side so a person can see where one is better, cheaper or broken - without ever pretending those are the same question. It compares only what it can identify and keeps every answer.

## ADDED Requirements

### Requirement: Stages are identified before they are compared

The system SHALL identify each stage by its release identity and artifact digest, and SHALL refuse stages from different projects or unverified artifacts. Two stages with the same artifact digest SHALL compare as empty, not as a preference.

#### Scenario: Same artifact is not a preference

- **GIVEN** stage A and stage B with the same artifact digest
- **THEN** the comparison is empty and no preference is reported

#### Scenario: Another project is refused

- **GIVEN** a stage from a different project
- **THEN** the comparison is refused with that reason

### Requirement: Four reports stay separate

The system SHALL report blind human preference, technical findings, measured cost and failures in four separate parts, and SHALL NOT combine them into one score or one ranking. Cost with no measurement SHALL be Unknown, never zero.

#### Scenario: A technical block is not a winner

- **GIVEN** stage A technically blocked and stage B passing, with a preference for A
- **THEN** the block is still reported and no single winner is declared

##### Example: Two stages, two lengths

- **GIVEN** stage A taking 10.0 seconds and stage B 8.0 seconds
- **WHEN** they are compared
- **THEN** the cost part shows 10.0 and 8.0 while preference and technical parts stay separate

### Requirement: A difference is attributed only with causal evidence

The system SHALL attribute a difference to a change only when the evidence supports cause. Otherwise it SHALL mark the difference as observed, with no cause claimed.

#### Scenario: Order is not cause

- **GIVEN** two stages that differ in order and in length
- **THEN** the length difference is reported without claiming the order caused it

### Requirement: Every report is kept and the result is deterministic

The system SHALL keep each stage's original report, including a failed one, SHALL NOT mark any stage publishable, and SHALL give the same result for the same input.

#### Scenario: A replay keeps the failure

- **GIVEN** a failed stage and a passing one
- **WHEN** the comparison is made twice
- **THEN** both results are equal and the failed report is still present
