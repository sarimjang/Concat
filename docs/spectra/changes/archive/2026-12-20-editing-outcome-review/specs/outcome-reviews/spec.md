## Purpose

Look back at what happened and say how much can honestly be concluded, keeping professional judgement, platform numbers and personal preference apart - and turn that into a retractable candidate for the next round, never a rewrite of this one.

## ADDED Requirements

### Requirement: Only comparable samples, with their gaps

The system SHALL select samples by account, platform, surface, topic, length, traffic and observation window, SHALL report the sample size, what is missing and the expected versus actual difference, and SHALL NOT invent an expectation when none was registered.

#### Scenario: No registered prediction, no expected value

- **GIVEN** no pre-registered prediction
- **THEN** the review reports actual values and no expected value

### Requirement: The strength of the conclusion is named

The system SHALL label a conclusion Causal only with a valid registered experiment, Correlated with comparable samples but no experiment, and Descriptive for a small sample or one viral post. It SHALL NOT present correlation as cause.

#### Scenario: One viral post is described

- **GIVEN** one post far above the others
- **THEN** the conclusion is Descriptive and no cause is claimed

### Requirement: Three assessments stay separate

The system SHALL keep professional judgement, platform metrics and creator preference apart. High engagement with a missing operation SHALL NOT become a professional rule, and a single preference SHALL be saved only with consent and SHALL NOT rewrite the original assessment.

#### Scenario: Engagement is not craft

- **GIVEN** high engagement and a missing operation
- **THEN** no professional rule is added and the gap is reported

#### Scenario: A preference needs consent

- **GIVEN** one preference without consent
- **THEN** it is not saved

### Requirement: Calibration is a retractable candidate for the next round

The system SHALL output a versioned calibration candidate that can be retracted, SHALL make it available to the next S3 only after confirmation, and SHALL NOT rewrite the current round's hypothesis.

#### Scenario: A retracted candidate is not used

- **GIVEN** a retracted calibration
- **THEN** it is not offered to S3

### Requirement: A prediction is shown only when it beat a baseline

The system SHALL show a prediction only when a later held-out sample beats an explicit baseline, and otherwise SHALL hide it with the reason.

#### Scenario: No improvement, no prediction

- **GIVEN** a held-out sample that does not beat the baseline
- **THEN** the prediction is hidden

### Requirement: Formats are grouped and editions are bound

The system SHALL group text, image, single video and mixed carousel separately, SHALL exclude data not bound to an edit version from video calibration, and, with text only, SHALL report a topic observation and mark video evidence insufficient.

#### Scenario: Text only is not video evidence

- **GIVEN** only text posts
- **THEN** the output is a topic observation and the video evidence is marked insufficient

### Requirement: The review is deterministic and versioned

The system SHALL order its output deterministically, SHALL give the same result for the same input, and SHALL refuse an older version.

#### Scenario: A replay is equal

- **GIVEN** the same input reviewed twice
- **THEN** both reviews are equal
