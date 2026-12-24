# edit-stage-comparisons Specification

## Purpose

Put several edit stages side by side so a person can see where one is better, cheaper or broken - without ever pretending those are the same question. It compares only what it can identify and keeps every answer.

## Requirements

### Requirement: Stages are identified before they are compared

The system SHALL identify each stage by its release identity and artifact digest, and SHALL refuse stages from different projects or unverified artifacts. Two stages with the same artifact digest SHALL compare as empty, not as a preference.

#### Scenario: Same artifact is not a preference

- **GIVEN** stage A and stage B with the same artifact digest
- **THEN** the comparison is empty and no preference is reported

#### Scenario: Another project is refused

- **GIVEN** a stage from a different project
- **THEN** the comparison is refused with that reason


<!-- @trace
source: stage-comparison
updated: 2026-12-19
code:
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - handoff.md
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/beat_map.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/rust-toolchain.toml
  - .github/workflows/mobile.yml
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/edit_plans.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - README.md
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-host/src/projects.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/render_checks.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/revision_intents.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: Four reports stay separate

The system SHALL report blind human preference, technical findings, measured cost and failures in four separate parts, and SHALL NOT combine them into one score or one ranking. Cost with no measurement SHALL be Unknown, never zero.

#### Scenario: A technical block is not a winner

- **GIVEN** stage A technically blocked and stage B passing, with a preference for A
- **THEN** the block is still reported and no single winner is declared

##### Example: Two stages, two lengths

- **GIVEN** stage A taking 10.0 seconds and stage B 8.0 seconds
- **WHEN** they are compared
- **THEN** the cost part shows 10.0 and 8.0 while preference and technical parts stay separate


<!-- @trace
source: stage-comparison
updated: 2026-12-19
code:
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - handoff.md
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/beat_map.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/rust-toolchain.toml
  - .github/workflows/mobile.yml
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/edit_plans.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - README.md
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-host/src/projects.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/render_checks.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/revision_intents.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: A difference is attributed only with causal evidence

The system SHALL attribute a difference to a change only when the evidence supports cause. Otherwise it SHALL mark the difference as observed, with no cause claimed.

#### Scenario: Order is not cause

- **GIVEN** two stages that differ in order and in length
- **THEN** the length difference is reported without claiming the order caused it


<!-- @trace
source: stage-comparison
updated: 2026-12-19
code:
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - handoff.md
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/beat_map.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/rust-toolchain.toml
  - .github/workflows/mobile.yml
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/edit_plans.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - README.md
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-host/src/projects.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/render_checks.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/revision_intents.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: Every report is kept and the result is deterministic

The system SHALL keep each stage's original report, including a failed one, SHALL NOT mark any stage publishable, and SHALL give the same result for the same input.

#### Scenario: A replay keeps the failure

- **GIVEN** a failed stage and a passing one
- **WHEN** the comparison is made twice
- **THEN** both results are equal and the failed report is still present

<!-- @trace
source: stage-comparison
updated: 2026-12-19
code:
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - handoff.md
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/beat_map.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/rust-toolchain.toml
  - .github/workflows/mobile.yml
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/edit_plans.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - README.md
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-host/src/projects.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/render_checks.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/revision_intents.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->