# outcome-reviews Specification

## Purpose

Look back at what happened and say how much can honestly be concluded, keeping professional judgement, platform numbers and personal preference apart - and turn that into a retractable candidate for the next round, never a rewrite of this one.

## Requirements

### Requirement: Only comparable samples, with their gaps

The system SHALL select samples by account, platform, surface, topic, length, traffic and observation window, SHALL report the sample size, what is missing and the expected versus actual difference, and SHALL NOT invent an expectation when none was registered.

#### Scenario: No registered prediction, no expected value

- **GIVEN** no pre-registered prediction
- **THEN** the review reports actual values and no expected value


<!-- @trace
source: editing-outcome-review
updated: 2026-12-20
code:
  - src/crates/concat-project/src/experiment_plans.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/experiment_plans/tests.rs
  - src/crates/concat-project/src/doc.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/creative_discovery/tests.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - .github/workflows/mobile.yml
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - handoff.md
  - src/crates/concat-project/src/metric_history.rs
  - src/crates/concat-project/src/data_governance.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/release_metrics/tests.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/beat_map.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/variant_sets.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/import_records.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/release_metrics.rs
  - src/crates/concat-project/src/edit_plans.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/evidence_splits.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/mix_proposals.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-core/src/shader.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - README.md
  - src/crates/concat-project/src/outcome_reviews.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/creative_discovery.rs
  - src/crates/concat-project/src/outcome_reviews/tests.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/fine_cut.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/source_map.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/import_records/tests.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/metric_history/tests.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/editing_strategies.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: The strength of the conclusion is named

The system SHALL label a conclusion Causal only with a valid registered experiment, Correlated with comparable samples but no experiment, and Descriptive for a small sample or one viral post. It SHALL NOT present correlation as cause.

#### Scenario: One viral post is described

- **GIVEN** one post far above the others
- **THEN** the conclusion is Descriptive and no cause is claimed


<!-- @trace
source: editing-outcome-review
updated: 2026-12-20
code:
  - src/crates/concat-project/src/experiment_plans.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/experiment_plans/tests.rs
  - src/crates/concat-project/src/doc.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/creative_discovery/tests.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - .github/workflows/mobile.yml
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - handoff.md
  - src/crates/concat-project/src/metric_history.rs
  - src/crates/concat-project/src/data_governance.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/release_metrics/tests.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/beat_map.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/variant_sets.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/import_records.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/release_metrics.rs
  - src/crates/concat-project/src/edit_plans.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/evidence_splits.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/mix_proposals.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-core/src/shader.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - README.md
  - src/crates/concat-project/src/outcome_reviews.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/creative_discovery.rs
  - src/crates/concat-project/src/outcome_reviews/tests.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/fine_cut.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/source_map.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/import_records/tests.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/metric_history/tests.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/editing_strategies.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: Three assessments stay separate

The system SHALL keep professional judgement, platform metrics and creator preference apart. High engagement with a missing operation SHALL NOT become a professional rule, and a single preference SHALL be saved only with consent and SHALL NOT rewrite the original assessment.

#### Scenario: Engagement is not craft

- **GIVEN** high engagement and a missing operation
- **THEN** no professional rule is added and the gap is reported

#### Scenario: A preference needs consent

- **GIVEN** one preference without consent
- **THEN** it is not saved


<!-- @trace
source: editing-outcome-review
updated: 2026-12-20
code:
  - src/crates/concat-project/src/experiment_plans.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/experiment_plans/tests.rs
  - src/crates/concat-project/src/doc.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/creative_discovery/tests.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - .github/workflows/mobile.yml
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - handoff.md
  - src/crates/concat-project/src/metric_history.rs
  - src/crates/concat-project/src/data_governance.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/release_metrics/tests.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/beat_map.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/variant_sets.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/import_records.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/release_metrics.rs
  - src/crates/concat-project/src/edit_plans.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/evidence_splits.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/mix_proposals.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-core/src/shader.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - README.md
  - src/crates/concat-project/src/outcome_reviews.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/creative_discovery.rs
  - src/crates/concat-project/src/outcome_reviews/tests.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/fine_cut.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/source_map.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/import_records/tests.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/metric_history/tests.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/editing_strategies.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: Calibration is a retractable candidate for the next round

The system SHALL output a versioned calibration candidate that can be retracted, SHALL make it available to the next S3 only after confirmation, and SHALL NOT rewrite the current round's hypothesis.

#### Scenario: A retracted candidate is not used

- **GIVEN** a retracted calibration
- **THEN** it is not offered to S3


<!-- @trace
source: editing-outcome-review
updated: 2026-12-20
code:
  - src/crates/concat-project/src/experiment_plans.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/experiment_plans/tests.rs
  - src/crates/concat-project/src/doc.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/creative_discovery/tests.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - .github/workflows/mobile.yml
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - handoff.md
  - src/crates/concat-project/src/metric_history.rs
  - src/crates/concat-project/src/data_governance.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/release_metrics/tests.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/beat_map.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/variant_sets.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/import_records.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/release_metrics.rs
  - src/crates/concat-project/src/edit_plans.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/evidence_splits.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/mix_proposals.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-core/src/shader.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - README.md
  - src/crates/concat-project/src/outcome_reviews.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/creative_discovery.rs
  - src/crates/concat-project/src/outcome_reviews/tests.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/fine_cut.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/source_map.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/import_records/tests.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/metric_history/tests.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/editing_strategies.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: A prediction is shown only when it beat a baseline

The system SHALL show a prediction only when a later held-out sample beats an explicit baseline, and otherwise SHALL hide it with the reason.

#### Scenario: No improvement, no prediction

- **GIVEN** a held-out sample that does not beat the baseline
- **THEN** the prediction is hidden


<!-- @trace
source: editing-outcome-review
updated: 2026-12-20
code:
  - src/crates/concat-project/src/experiment_plans.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/experiment_plans/tests.rs
  - src/crates/concat-project/src/doc.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/creative_discovery/tests.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - .github/workflows/mobile.yml
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - handoff.md
  - src/crates/concat-project/src/metric_history.rs
  - src/crates/concat-project/src/data_governance.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/release_metrics/tests.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/beat_map.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/variant_sets.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/import_records.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/release_metrics.rs
  - src/crates/concat-project/src/edit_plans.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/evidence_splits.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/mix_proposals.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-core/src/shader.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - README.md
  - src/crates/concat-project/src/outcome_reviews.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/creative_discovery.rs
  - src/crates/concat-project/src/outcome_reviews/tests.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/fine_cut.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/source_map.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/import_records/tests.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/metric_history/tests.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/editing_strategies.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: Formats are grouped and editions are bound

The system SHALL group text, image, single video and mixed carousel separately, SHALL exclude data not bound to an edit version from video calibration, and, with text only, SHALL report a topic observation and mark video evidence insufficient.

#### Scenario: Text only is not video evidence

- **GIVEN** only text posts
- **THEN** the output is a topic observation and the video evidence is marked insufficient


<!-- @trace
source: editing-outcome-review
updated: 2026-12-20
code:
  - src/crates/concat-project/src/experiment_plans.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/experiment_plans/tests.rs
  - src/crates/concat-project/src/doc.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/creative_discovery/tests.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - .github/workflows/mobile.yml
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - handoff.md
  - src/crates/concat-project/src/metric_history.rs
  - src/crates/concat-project/src/data_governance.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/release_metrics/tests.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/beat_map.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/variant_sets.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/import_records.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/release_metrics.rs
  - src/crates/concat-project/src/edit_plans.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/evidence_splits.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/mix_proposals.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-core/src/shader.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - README.md
  - src/crates/concat-project/src/outcome_reviews.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/creative_discovery.rs
  - src/crates/concat-project/src/outcome_reviews/tests.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/fine_cut.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/source_map.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/import_records/tests.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/metric_history/tests.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/editing_strategies.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: The review is deterministic and versioned

The system SHALL order its output deterministically, SHALL give the same result for the same input, and SHALL refuse an older version.

#### Scenario: A replay is equal

- **GIVEN** the same input reviewed twice
- **THEN** both reviews are equal

<!-- @trace
source: editing-outcome-review
updated: 2026-12-20
code:
  - src/crates/concat-project/src/experiment_plans.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/experiment_plans/tests.rs
  - src/crates/concat-project/src/doc.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/creative_discovery/tests.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - .github/workflows/mobile.yml
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - handoff.md
  - src/crates/concat-project/src/metric_history.rs
  - src/crates/concat-project/src/data_governance.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/release_metrics/tests.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/beat_map.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/variant_sets.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/import_records.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/release_metrics.rs
  - src/crates/concat-project/src/edit_plans.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/evidence_splits.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/mix_proposals.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-core/src/shader.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - README.md
  - src/crates/concat-project/src/outcome_reviews.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/creative_discovery.rs
  - src/crates/concat-project/src/outcome_reviews/tests.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/fine_cut.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/source_map.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/import_records/tests.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/metric_history/tests.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/editing_strategies.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->