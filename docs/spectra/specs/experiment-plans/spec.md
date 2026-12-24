# experiment-plans Specification

## Purpose

Make a claim about an edit's effect only after saying, in advance, what is being changed, what it is compared with, what would count as success or failure, and which numbers cannot answer the question at all.

## Requirements

### Requirement: A registration is complete before any result

The system SHALL require a hypothesis, exactly one variable, a control, success and failure conditions, a sample, one observation window and the registration time, plus the release identity and artifact digest. A registration missing any of these SHALL be refused.

#### Scenario: An incomplete registration is refused

- **GIVEN** a registration with no control
- **THEN** it is refused with that reason


<!-- @trace
source: pre-registered-experiments
updated: 2026-12-20
code:
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/rust-toolchain.toml
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/variant_sets.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/commands/mask_track.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/release_identity.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/data_governance.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/import_records/tests.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/design_constraints.rs
  - README.md
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - handoff.md
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-project/src/evidence_splits.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/ui_targets.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/experiment_plans.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-core/src/shader.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/experiment_plans/tests.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/import_records.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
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


<!-- @trace
source: pre-registered-experiments
updated: 2026-12-20
code:
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/rust-toolchain.toml
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/variant_sets.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/commands/mask_track.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/release_identity.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/data_governance.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/import_records/tests.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/design_constraints.rs
  - README.md
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - handoff.md
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-project/src/evidence_splits.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/ui_targets.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/experiment_plans.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-core/src/shader.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/experiment_plans/tests.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/import_records.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: Unavailable metrics are not zero

The system SHALL mark a metric the platform does not provide as NotEvaluable with its reason, SHALL NOT substitute zero, SHALL NOT treat views as completion, and SHALL NOT reconstruct a window from lifetime totals.

#### Scenario: Views are not completion

- **GIVEN** 1,200 views
- **THEN** completion is NotEvaluable, not 1,200 and not zero

#### Scenario: Lifetime is not a window

- **GIVEN** lifetime totals and a 72-hour window
- **THEN** the window values are NotEvaluable


<!-- @trace
source: pre-registered-experiments
updated: 2026-12-20
code:
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/rust-toolchain.toml
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/variant_sets.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/commands/mask_track.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/release_identity.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/data_governance.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/import_records/tests.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/design_constraints.rs
  - README.md
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - handoff.md
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-project/src/evidence_splits.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/ui_targets.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/experiment_plans.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-core/src/shader.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/experiment_plans/tests.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/import_records.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: Causal wording needs a registered, assigned comparison

The system SHALL allow causal wording only for a registered comparison with an assigned treatment; every other observation SHALL be marked descriptive.

#### Scenario: An unregistered comparison is descriptive

- **GIVEN** two posts with different openings and no registration
- **THEN** the result is descriptive and no cause is claimed


<!-- @trace
source: pre-registered-experiments
updated: 2026-12-20
code:
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/rust-toolchain.toml
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/variant_sets.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/commands/mask_track.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/release_identity.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/data_governance.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/import_records/tests.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/design_constraints.rs
  - README.md
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - handoff.md
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-project/src/evidence_splits.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/ui_targets.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/experiment_plans.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-core/src/shader.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/experiment_plans/tests.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/import_records.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: Registrations are bound to one identity and are deterministic

The system SHALL bind a registration to one release identity and artifact digest, SHALL refuse comparisons across projects, and SHALL give the same result for the same input with an older version refused.

#### Scenario: Another project is refused

- **GIVEN** a registration for project A and a result from project B
- **THEN** the comparison is refused

<!-- @trace
source: pre-registered-experiments
updated: 2026-12-20
code:
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/rust-toolchain.toml
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/variant_sets.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/commands/mask_track.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/release_identity.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/data_governance.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/import_records/tests.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/design_constraints.rs
  - README.md
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - handoff.md
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-project/src/evidence_splits.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/ui_targets.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/experiment_plans.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-core/src/shader.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/experiment_plans/tests.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/import_records.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->