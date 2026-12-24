# social-diagnostics Specification

## Purpose

Explain potential tutorial editing problems at verified timeline positions without making edits or claiming audience outcomes.

## Requirements

### Requirement: Anchor a diagnostic in observed pictures

The diagnostic SHALL borrow a visible unique target from complete same-version evidence within the requested scope and playback size. It SHALL retain the original span, diagnostic revision, observation, reason, alternative, counterexample and uncertainty without editing the project or inferring platform performance.

#### Scenario: Locate the promised result

- **WHEN** the named target is present at the first observed result
- **THEN** return the original timeline position without moving or modifying the evidence; reject a later or unsupported claim of first display

##### Example: Tutorial reveal

- **GIVEN** version 7 and a result at tick 3 with timelineTime [32,34)
- **WHEN** querying the reveal against that visible target
- **THEN** return 32 seconds, not tick 3 as a time

#### Scenario: Abstain without a trustworthy anchor

- **WHEN** privacy is unresolved, evidence is sensitive, incomplete, stale, hidden, cropped, unmapped, ambiguous or outside the requested scope or size
- **THEN** return an explicit abstention instead of inventing a position


<!-- @trace
source: social-edit-diagnostics
updated: 2026-12-17
code:
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
-->

---
### Requirement: Explain competing causes without editing

The diagnostic SHALL separate small or blurred text, a missed clear cue, simultaneous emphasis, missing context for a newcomer and excess waiting using evidence appropriate to each question. A post total SHALL NOT imply retention or a penalty.

#### Scenario: Different evidence for the same complaint

- **WHEN** the same anchored picture has different reading, notice, attention or prerequisite observations
- **THEN** distinguish the four visual or context hypotheses with appropriate alternatives; missing or contradictory observations cannot confirm them

#### Scenario: A pause is not permission

- **WHEN** evaluating a long wait with reading, speech, consent, a lock, an action, an update, deliberate buildup, necessary or unknown waiting, silence alone or no faster intent
- **THEN** do not recommend speeding it up; only a long enough verified dispensable running interval eligible under the current rule can suggest a pace comparison

<!-- @trace
source: social-edit-diagnostics
updated: 2026-12-17
code:
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
-->