## Purpose

Make a claim about an edit's effect only after saying, in advance, what is being changed, what it is compared with, what would count as success or failure, and which numbers cannot answer the question at all.

## ADDED Requirements

### Requirement: A registration is complete before any result

The system SHALL require a hypothesis, exactly one variable, a control, success and failure conditions, a sample, one observation window and the registration time, plus the release identity and artifact digest. A registration missing any of these SHALL be refused.

#### Scenario: An incomplete registration is refused

- **GIVEN** a registration with no control
- **THEN** it is refused with that reason

### Requirement: A changed variable set is a new experiment

When anything other than the registered variable changes after registration, the system SHALL treat it as a different experiment and SHALL refuse to continue the old one without a new registration.

#### Scenario: Music changed after registering an opening test

- **GIVEN** a registered experiment whose only variable is the opening
- **WHEN** the music is also changed
- **THEN** the old registration cannot continue and a new one is required

##### Example: One variable only

- **GIVEN** hypothesis "result first raises first-3s retention", variable opening, control original, window 72 hours, two posts
- **WHEN** a second change touches music
- **THEN** the result is Refused::MoreThanOneVariable

### Requirement: Unavailable metrics are not zero

The system SHALL mark a metric the platform does not provide as NotEvaluable with its reason, SHALL NOT substitute zero, SHALL NOT treat views as completion, and SHALL NOT reconstruct a window from lifetime totals.

#### Scenario: Views are not completion

- **GIVEN** 1,200 views
- **THEN** completion is NotEvaluable, not 1,200 and not zero

#### Scenario: Lifetime is not a window

- **GIVEN** lifetime totals and a 72-hour window
- **THEN** the window values are NotEvaluable

### Requirement: Causal wording needs a registered, assigned comparison

The system SHALL allow causal wording only for a registered comparison with an assigned treatment; every other observation SHALL be marked descriptive.

#### Scenario: An unregistered comparison is descriptive

- **GIVEN** two posts with different openings and no registration
- **THEN** the result is descriptive and no cause is claimed

### Requirement: Registrations are bound to one identity and are deterministic

The system SHALL bind a registration to one release identity and artifact digest, SHALL refuse comparisons across projects, and SHALL give the same result for the same input with an older version refused.

#### Scenario: Another project is refused

- **GIVEN** a registration for project A and a result from project B
- **THEN** the comparison is refused
