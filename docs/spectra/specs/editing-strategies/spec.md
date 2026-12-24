# editing-strategies Specification

## Purpose

Compare evidence-backed tutorial openings, presentation and style without editing or claiming audience outcomes.

## Requirements

### Requirement: Compare supported openings

The system SHALL evaluate result-first, problem-first and counterintuitive contrast against fresh social diagnostics, preserve every body step in source presentation order and explain unavailable alternatives. It SHALL honor a supported explicit choice, otherwise retain the original opening. No strategy authorizes editing or infers causation.

#### Scenario: Match evidence to an opening

- **WHEN** a newcomer lacks context before a verified first result
- **THEN** cite each corresponding step for problem and result, require an explicitly verified ordered pair for contrast and reject missing, inverted or mismatched pairs; timing locks or explicit carry constraints prevent reordering

##### Example: Contrast with a control

- **GIVEN** version 7 at 640 by 360 with missing context at timelineTime [0,4) and first result at [4,8)
- **WHEN** contrast is requested with verified step indices 0 and 1
- **THEN** offer all three openings and select contrast without moving either interval; without the pair retain the original opening

#### Scenario: Fail closed on invalid observations

- **WHEN** privacy is unresolved, evidence is sensitive or incomplete, binding is stale, location or picture is invalid, steps are empty, reversed or overlapping
- **THEN** refuse the entire comparison without a partial candidate; privacy takes priority


<!-- @trace
source: editing-strategies
updated: 2026-12-17
code:
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/lib.rs
-->

---
### Requirement: Choose a presentation per step

The system SHALL retain the original alternative and protect operation space, results, reading and all consent choices. It SHALL NOT reveal masked text or invent actions, receipts or outcomes.

#### Scenario: Prefer readability to emphasis

- **WHEN** a target is too small or blurred at playback size
- **THEN** enlarge only resolvable detail with surrounding context intact; otherwise reflow only independently confirmed exact visible text with the label 依實錄重排; conflicting, uncertain or masked evidence requires review, never guessed text

##### Example: Preserve the permission wording

- **GIVEN** an unresolved 8 pixel label with minimum 12 at 640 by 360 and preserved options
- **WHEN** two verified readings agree on Allow once
- **THEN** propose 依實錄重排 with Allow once; replacing one reading with Always allow leaves the original pending review

#### Scenario: Preserve workflow and choices

- **WHEN** a cross-window explanation is requested
- **THEN** label the ordered observed action, consent and first result 流程示意 only for a complete verified sequence with choices intact; missing steps, incomplete options or uncertain order require review and Completed alone cannot imply receipt

#### Scenario: Calibrate attention and pace

- **WHEN** a clear cue was missed or several highlights competed
- **THEN** compare static, light and local emphasis by importance and playback size, separate competing highlights, prefer static under reduced motion and never use consent intensity on a wait; preserve a clear original, keep rule vetoes and cite the current catalog for optional wait comparisons


<!-- @trace
source: editing-strategies
updated: 2026-12-17
code:
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/lib.rs
-->

---
### Requirement: Separate style from evidence

The system SHALL offer versioned mixable cool and warm roles for composition, light, typography, motion, pace and sound without assuming history. Creative choices SHALL NOT mutate the diagnostics.

#### Scenario: Protect reading before decoration

- **WHEN** the brief requests a style with reduced motion or insufficient reading room
- **THEN** preserve content and one primary color and cue role per variant, remove conflicting decoration and keep a non-color static alternative; changing a role leaves the other roles and evidence intact

#### Scenario: Constrain optional sources

- **WHEN** optional historical or reference evidence is supplied
- **THEN** keep format, origin, comparable sample count and limitations only for authorized usable observations; text can support topic or narrative hypotheses only, not visual timing; expose refusal for unsupported reference versions and work without either source

<!-- @trace
source: editing-strategies
updated: 2026-12-17
code:
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/lib.rs
-->