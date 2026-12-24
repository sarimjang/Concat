# variant-sets Specification

## Purpose

Turn one request for many variants into a bounded, comparable set: nothing starts before the product and the budget are checked, every candidate keeps the same identity when the input is reordered, and one preview never stands for all.

## Requirements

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


<!-- @trace
source: bounded-creative-variants
updated: 2026-12-19
code:
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/revision_intents.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/source_map.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - .github/dependabot.yml
  - README.md
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/variant_sets.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/editing_profile.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/operation_cues.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/doc.rs
  - handoff.md
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->

---
### Requirement: A candidate keeps one identity

The system SHALL give each candidate a stable identity from the seed, roles, style, size and duration. Reordering the input SHALL NOT change an identity, and no identity SHALL be a file name or a time.

#### Scenario: Reordering changes nothing

- **GIVEN** the same 30 candidates submitted in another order
- **THEN** each candidate pairs one to one with the first answer


<!-- @trace
source: bounded-creative-variants
updated: 2026-12-19
code:
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/revision_intents.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/source_map.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - .github/dependabot.yml
  - README.md
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/variant_sets.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/editing_profile.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/operation_cues.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/doc.rs
  - handoff.md
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->

---
### Requirement: A missing role isolates only what needs it

When one role is missing, the system SHALL mark only the candidates that use it as uncovered and SHALL keep the rest.

#### Scenario: One missing material

- **GIVEN** one of two materials missing
- **THEN** only the candidates of that material are uncovered


<!-- @trace
source: bounded-creative-variants
updated: 2026-12-19
code:
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/revision_intents.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/source_map.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - .github/dependabot.yml
  - README.md
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/variant_sets.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/editing_profile.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/operation_cues.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/doc.rs
  - handoff.md
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->

---
### Requirement: Previews are representative, and the rest is listed

The system SHALL choose at least one representative preview per style and size, SHALL list exceptions and uncovered groups, and SHALL NOT claim that one preview verified the others.

#### Scenario: A preview is not a verification

- **GIVEN** a preview of one representative
- **THEN** the other candidates are not reported as verified


<!-- @trace
source: bounded-creative-variants
updated: 2026-12-19
code:
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/revision_intents.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/source_map.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - .github/dependabot.yml
  - README.md
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/variant_sets.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/editing_profile.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/operation_cues.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/doc.rs
  - handoff.md
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->

---
### Requirement: Revocation or cancellation delivers nothing late

After a whole-batch revocation or a cancellation the system SHALL NOT deliver a late result and SHALL NOT return resources early.

#### Scenario: A cancelled batch delivers nothing

- **GIVEN** a cancelled batch and a result that finishes afterwards
- **THEN** the result is not delivered


<!-- @trace
source: bounded-creative-variants
updated: 2026-12-19
code:
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/revision_intents.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/source_map.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - .github/dependabot.yml
  - README.md
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/variant_sets.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/editing_profile.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/operation_cues.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/doc.rs
  - handoff.md
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->

---
### Requirement: Only candidates and preview requests are returned

The system SHALL return candidates and preview requests only, SHALL NOT submit a project, start an external service or export a batch, and SHALL be deterministic for the same input.

#### Scenario: Nothing is submitted

- **GIVEN** a completed set
- **THEN** no project, external service or export was started

<!-- @trace
source: bounded-creative-variants
updated: 2026-12-19
code:
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/revision_intents.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/source_map.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - .github/dependabot.yml
  - README.md
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/variant_sets.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/editing_profile.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/operation_cues.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/doc.rs
  - handoff.md
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->