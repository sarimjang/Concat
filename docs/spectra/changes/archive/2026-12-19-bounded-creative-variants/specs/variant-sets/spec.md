## Purpose

Turn one request for many variants into a bounded, comparable set: nothing starts before the product and the budget are checked, every candidate keeps the same identity when the input is reordered, and one preview never stands for all.

## ADDED Requirements

### Requirement: The product and the budget are checked before anything starts

The system SHALL check the candidate product, the budget and the revocation state before producing any candidate. On overflow, over budget or a wholly revoked batch it SHALL refuse and report the numbers, with zero work started.

#### Scenario: Thirty fits, ten does not

- **GIVEN** 2 materials, 5 styles and 3 sizes
- **WHEN** the budget is at least 30
- **THEN** 30 candidates are produced
- **AND** with a budget of 10 the request is refused and none is produced

##### Example: The product

- **GIVEN** 2 materials × 5 styles × 3 sizes
- **THEN** the product is 30 and is reported before work starts

### Requirement: A candidate keeps one identity

The system SHALL give each candidate a stable identity from the seed, roles, style, size and duration. Reordering the input SHALL NOT change an identity, and no identity SHALL be a file name or a time.

#### Scenario: Reordering changes nothing

- **GIVEN** the same 30 candidates submitted in another order
- **THEN** each candidate pairs one to one with the first answer

### Requirement: A missing role isolates only what needs it

When one role is missing, the system SHALL mark only the candidates that use it as uncovered and SHALL keep the rest.

#### Scenario: One missing material

- **GIVEN** one of two materials missing
- **THEN** only the candidates of that material are uncovered

### Requirement: Previews are representative, and the rest is listed

The system SHALL choose at least one representative preview per style and size, SHALL list exceptions and uncovered groups, and SHALL NOT claim that one preview verified the others.

#### Scenario: A preview is not a verification

- **GIVEN** a preview of one representative
- **THEN** the other candidates are not reported as verified

### Requirement: Revocation or cancellation delivers nothing late

After a whole-batch revocation or a cancellation the system SHALL NOT deliver a late result and SHALL NOT return resources early.

#### Scenario: A cancelled batch delivers nothing

- **GIVEN** a cancelled batch and a result that finishes afterwards
- **THEN** the result is not delivered

### Requirement: Only candidates and preview requests are returned

The system SHALL return candidates and preview requests only, SHALL NOT submit a project, start an external service or export a batch, and SHALL be deterministic for the same input.

#### Scenario: Nothing is submitted

- **GIVEN** a completed set
- **THEN** no project, external service or export was started
