## Purpose

Learn what can be measured from a reference that was allowed to be studied, say what is only guessed, and give back a versioned description rather than a template to copy. One film is one film, not a style and not an audience.

## ADDED Requirements

### Requirement: Only an authorised reference is studied

The system SHALL accept a reference only with its source and rights recorded, SHALL NOT keep or redistribute its frames, and SHALL refuse one without rights.

#### Scenario: No rights, no study

- **GIVEN** a reference with no source or rights
- **THEN** it is refused and nothing is analysed

### Requirement: Measured and inferred are separate

Each feature SHALL be marked Measured or Inferred. A measured feature SHALL carry its sample count; an inferred one SHALL carry its reason and confidence. Missing observations SHALL be Unknown, never zero.

#### Scenario: A transition that is only guessed

- **GIVEN** a cut whose transition type cannot be observed
- **THEN** it is Inferred or Unknown, not Measured

### Requirement: One reference is not a style or an audience

The system SHALL report a distribution with its sample count and range, SHALL NOT state a general style from one reference, and SHALL NOT claim what an audience prefers.

#### Scenario: Ten shots are ten shots

- **GIVEN** ten shots
- **THEN** the profile reports their distribution with n = 10 and makes no claim about other films or viewers

##### Example: A median from ten shots

- **GIVEN** shot lengths 1.0, 1.0, 2.0, 2.0, 1.0, 1.0, 2.0, 2.0, 1.0, 2.0 seconds
- **WHEN** they are summarised
- **THEN** n = 10, the median is 1.5 seconds, and no general style is claimed

### Requirement: A profile is not a template

The system SHALL return features and their distributions only. It SHALL NOT return a per-shot sequence, a cut list or a timeline that can be applied.

#### Scenario: No sequence is returned

- **GIVEN** a studied reference
- **THEN** the result holds no per-shot sequence to replay

### Requirement: The profile is versioned and deterministic

The system SHALL give the same profile for the same reference and version, SHALL bind it to a version, and SHALL refuse an older one rather than reuse it.

#### Scenario: An old profile is not reused

- **GIVEN** a profile of an older version
- **WHEN** it is requested as current
- **THEN** it is refused
