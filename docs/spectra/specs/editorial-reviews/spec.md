# editorial-reviews Specification

## Purpose

Say how good an edit is as a professional work, while keeping what was measured, what was judged and what is merely preferred strictly apart. The review advises; it never approves itself or changes a technical gate.

## Requirements

### Requirement: Every judgement cites its evidence and its kind

The system SHALL produce a review whose dimensions are pacing, readability, continuity, emphasis, sound and accessibility. Each judgement SHALL be one of Technical, Professional or Preference, SHALL cite the observation, diagnosis, comparison, rule or render report it rests on, and SHALL be Pass, Concern, Unknown or Conflict.

#### Scenario: A technical pass is not a professional pass

- **GIVEN** a matched render report and no diagnostic or strategy evidence
- **THEN** the technical layer is Pass and the professional layer is Unknown, never Pass

##### Example: Matched audio, no professional evidence

- **GIVEN** render report audio Matched and no S2 diagnosis
- **WHEN** the review is made
- **THEN** sound is Technical Pass and Professional Unknown

#### Scenario: A preference is recorded, not turned into a rule

- **GIVEN** a reviewer who prefers the warmer grade
- **THEN** it is a Preference with its reason and changes no rule, threshold or verdict


<!-- @trace
source: editorial-quality-review
updated: 2026-12-18
code:
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - handoff.md
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/fine_cut.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-host/src/projects.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/release_identity/tests.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/beat_map.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - docs/research/2026-12-17-film-language/README.md
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - README.md
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-core/src/frame.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-core/src/shader.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/editing_strategies.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/release_identity.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->

---
### Requirement: Absence of evidence is unknown, not a zero

The system SHALL report Unknown for a dimension with no observation, and SHALL NOT fill a missing value with zero or a default. It SHALL distinguish a conflict from a pass.

#### Scenario: A box is not a gaze

- **GIVEN** an interface box and no eye observation
- **THEN** the continuity dimension is Unknown for gaze, while the box is cited only as a focus

#### Scenario: Same colour, different object

- **GIVEN** two windows with the same average colour but different object identity
- **THEN** continuity is Conflict with both readings, not Pass


<!-- @trace
source: editorial-quality-review
updated: 2026-12-18
code:
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - handoff.md
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/fine_cut.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-host/src/projects.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/release_identity/tests.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/beat_map.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - docs/research/2026-12-17-film-language/README.md
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - README.md
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-core/src/frame.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-core/src/shader.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/editing_strategies.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/release_identity.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->

---
### Requirement: The review never approves itself or moves a gate

The review SHALL NOT produce a release identity or mark a version publishable, and SHALL NOT change a Q1 threshold. A professional verdict SHALL NOT override a blocked technical check.

#### Scenario: A blocked check outranks a good opinion

- **GIVEN** privacy Blocked and a professional Pass
- **THEN** the overall result is still blocked and not publishable


<!-- @trace
source: editorial-quality-review
updated: 2026-12-18
code:
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - handoff.md
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/fine_cut.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-host/src/projects.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/release_identity/tests.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/beat_map.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - docs/research/2026-12-17-film-language/README.md
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - README.md
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-core/src/frame.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-core/src/shader.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/editing_strategies.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/release_identity.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->

---
### Requirement: The same evidence gives the same review

The review SHALL be deterministic for the same inputs, bound to the evidence version, the render report identity and the strategy comparison version. Changed input SHALL give a recomputed review or a refusal, never the earlier review unchanged.

#### Scenario: An old review is not reused

- **GIVEN** a review made from an older evidence version
- **WHEN** it is requested against the current index
- **THEN** it is refused rather than returned as current

<!-- @trace
source: editorial-quality-review
updated: 2026-12-18
code:
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - handoff.md
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/fine_cut.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-host/src/projects.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/release_identity/tests.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/beat_map.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - docs/research/2026-12-17-film-language/README.md
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - README.md
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-core/src/frame.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-core/src/shader.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/editing_strategies.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/release_identity.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->