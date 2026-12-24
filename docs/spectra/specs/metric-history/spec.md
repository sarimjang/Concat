# metric-history Specification

## Purpose

Keep every imported number honest about where it came from and when, so a missing value is never read as zero and a later capture corrects an earlier one without erasing it.

## Requirements

### Requirement: Every value has a state, a source and a time

The system SHALL record each metric as Observed with its source and capture time, Carried with the entry it came from, or Missing with a reason. It SHALL NOT represent a missing value as zero.

#### Scenario: A prefilled share is missing

- **GIVEN** a share count of 0 that the tool prefilled and no captured value
- **THEN** it is Missing, not Observed(0)

#### Scenario: A real zero is observed

- **GIVEN** a platform reply of 0 with a capture time
- **THEN** it is Observed(0)


<!-- @trace
source: ak-history-corrections
updated: 2026-12-20
code:
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/data_governance.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/edit_plans.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/revision_intents.rs
  - README.md
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/metric_history/tests.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/design_constraints.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/variant_sets.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - docs/research/2026-12-17-film-language/README.md
  - handoff.md
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/video_evidence.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/experiment_plans/tests.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - .github/workflows/ci.yml
  - .github/ci-rust.toml
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/experiment_plans.rs
  - src/crates/concat-project/src/evidence_splits.rs
  - src/crates/concat-project/src/import_records/tests.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/metric_history.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/import_records.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->

---
### Requirement: A later capture corrects without erasing

The system SHALL keep every capture of the same account, post, metric and window, SHALL mark the latest, and SHALL NOT overwrite an earlier one.

#### Scenario: Two captures are both kept

- **GIVEN** likes 12 at time T1 and 15 at T2
- **THEN** the history holds both and the latest is 15

##### Example: A correction

- **GIVEN** 12 then 15
- **THEN** the values are [12, 15] and the current value is 15


<!-- @trace
source: ak-history-corrections
updated: 2026-12-20
code:
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/data_governance.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/edit_plans.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/revision_intents.rs
  - README.md
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/metric_history/tests.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/design_constraints.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/variant_sets.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - docs/research/2026-12-17-film-language/README.md
  - handoff.md
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/video_evidence.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/experiment_plans/tests.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - .github/workflows/ci.yml
  - .github/ci-rust.toml
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/experiment_plans.rs
  - src/crates/concat-project/src/evidence_splits.rs
  - src/crates/concat-project/src/import_records/tests.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/metric_history.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/import_records.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->

---
### Requirement: Old fields map by name and unknown fields are kept

The system SHALL map old fields through a documented table, SHALL keep unknown fields, and SHALL NOT silently drop a field.

#### Scenario: An unknown field survives

- **GIVEN** a field futureCount in an old export
- **THEN** it is kept with its value


<!-- @trace
source: ak-history-corrections
updated: 2026-12-20
code:
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/data_governance.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/edit_plans.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/revision_intents.rs
  - README.md
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/metric_history/tests.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/design_constraints.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/variant_sets.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - docs/research/2026-12-17-film-language/README.md
  - handoff.md
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/video_evidence.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/experiment_plans/tests.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - .github/workflows/ci.yml
  - .github/ci-rust.toml
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/experiment_plans.rs
  - src/crates/concat-project/src/evidence_splits.rs
  - src/crates/concat-project/src/import_records/tests.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/metric_history.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/import_records.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->

---
### Requirement: Identity is the account and the post, not a file or a time

The system SHALL key a metric by account and post id, SHALL treat a file name and a timestamp as provenance only, and SHALL keep two accounts with the same post id apart.

#### Scenario: Same post id, two accounts

- **GIVEN** post 42 under account A and under account B
- **THEN** they are two histories, not one


<!-- @trace
source: ak-history-corrections
updated: 2026-12-20
code:
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/data_governance.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/edit_plans.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/revision_intents.rs
  - README.md
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/metric_history/tests.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/design_constraints.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/variant_sets.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - docs/research/2026-12-17-film-language/README.md
  - handoff.md
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/video_evidence.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/experiment_plans/tests.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - .github/workflows/ci.yml
  - .github/ci-rust.toml
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/experiment_plans.rs
  - src/crates/concat-project/src/evidence_splits.rs
  - src/crates/concat-project/src/import_records/tests.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/metric_history.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/import_records.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->

---
### Requirement: A lifetime value does not fill a window

The system SHALL refuse to place a lifetime total in an observation window and SHALL mark a window value Missing when the source time is unknown.

#### Scenario: Lifetime is not a window

- **GIVEN** a lifetime total and a 72-hour window
- **THEN** the window value is Missing


<!-- @trace
source: ak-history-corrections
updated: 2026-12-20
code:
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/data_governance.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/edit_plans.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/revision_intents.rs
  - README.md
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/metric_history/tests.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/design_constraints.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/variant_sets.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - docs/research/2026-12-17-film-language/README.md
  - handoff.md
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/video_evidence.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/experiment_plans/tests.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - .github/workflows/ci.yml
  - .github/ci-rust.toml
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/experiment_plans.rs
  - src/crates/concat-project/src/evidence_splits.rs
  - src/crates/concat-project/src/import_records/tests.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/metric_history.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/import_records.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->

---
### Requirement: The history is deterministic

The system SHALL order entries by time and source, and SHALL give the same result for the same input.

#### Scenario: A replay is equal

- **GIVEN** the same export read twice
- **THEN** both histories are equal

<!-- @trace
source: ak-history-corrections
updated: 2026-12-20
code:
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/data_governance.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/edit_plans.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/revision_intents.rs
  - README.md
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/metric_history/tests.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/design_constraints.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/variant_sets.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - docs/research/2026-12-17-film-language/README.md
  - handoff.md
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/video_evidence.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/experiment_plans/tests.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - .github/workflows/ci.yml
  - .github/ci-rust.toml
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/experiment_plans.rs
  - src/crates/concat-project/src/evidence_splits.rs
  - src/crates/concat-project/src/import_records/tests.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/metric_history.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/import_records.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->