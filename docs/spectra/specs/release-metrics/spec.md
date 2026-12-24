# release-metrics Specification

## Purpose

Bring one authorised report at a time into a snapshot that can be compared with another, and refuse every comparison that would mix things that do not share a denominator, a traffic source or a window. What was not given stays unknown.

## Requirements

### Requirement: Only an authorised report is imported, keyed and deduplicated

The system SHALL import only an authorised local report, SHALL key a snapshot by release identity, metric window, capture time and source, and SHALL NOT count the same snapshot twice. A revision SHALL keep the earlier snapshot and its source.

#### Scenario: The same snapshot twice is one

- **GIVEN** the same release, window, capture time and source
- **WHEN** it is imported twice
- **THEN** one snapshot exists

#### Scenario: A revision keeps the old one

- **GIVEN** a later capture of the same release and window
- **THEN** both snapshots are kept and the later is marked latest


<!-- @trace
source: release-metric-import
updated: 2026-12-20
code:
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/variant_sets.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-host/src/projects.rs
  - .github/ci-rust.toml
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/import_records/tests.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - src/crates/concat-project/src/import_records.rs
  - src/crates/concat-project/src/experiment_plans/tests.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/release_metrics.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - handoff.md
  - src/crates/concat-project/src/editorial_reviews.rs
  - README.md
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/lib.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/release_metrics/tests.rs
  - src/rust-toolchain.toml
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/reference_style.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/data_governance.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/metric_history.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/data_governance/tests.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/experiment_plans.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/evidence_splits.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/metric_history/tests.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: Incomparable numbers are never mixed

The system SHALL refuse to add, average or rank values with different denominators, organic and paid traffic, or different window lengths such as 24 hours and 7 days.

#### Scenario: A 24-hour and a 7-day value are not averaged

- **GIVEN** one 24-hour and one 7-day value
- **THEN** they are not averaged and the refusal names the window


<!-- @trace
source: release-metric-import
updated: 2026-12-20
code:
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/variant_sets.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-host/src/projects.rs
  - .github/ci-rust.toml
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/import_records/tests.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - src/crates/concat-project/src/import_records.rs
  - src/crates/concat-project/src/experiment_plans/tests.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/release_metrics.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - handoff.md
  - src/crates/concat-project/src/editorial_reviews.rs
  - README.md
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/lib.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/release_metrics/tests.rs
  - src/rust-toolchain.toml
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/reference_style.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/data_governance.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/metric_history.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/data_governance/tests.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/experiment_plans.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/evidence_splits.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/metric_history/tests.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: What was not provided is unknown

The system SHALL record an unprovided share count, completion rate or retention curve as Unknown, SHALL NOT substitute zero, and SHALL NOT infer a per-second drop from a whole-video metric.

#### Scenario: Completion is unknown

- **GIVEN** views only
- **THEN** completion is Unknown, not zero and not views

#### Scenario: A whole metric is not a curve

- **GIVEN** an average of the whole video
- **THEN** no per-second curve is produced


<!-- @trace
source: release-metric-import
updated: 2026-12-20
code:
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/variant_sets.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-host/src/projects.rs
  - .github/ci-rust.toml
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/import_records/tests.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - src/crates/concat-project/src/import_records.rs
  - src/crates/concat-project/src/experiment_plans/tests.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/release_metrics.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - handoff.md
  - src/crates/concat-project/src/editorial_reviews.rs
  - README.md
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/lib.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/release_metrics/tests.rs
  - src/rust-toolchain.toml
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/reference_style.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/data_governance.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/metric_history.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/data_governance/tests.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/experiment_plans.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/evidence_splits.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/metric_history/tests.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: Conflicting values in one window keep their sources

When two sources disagree for the same release and window, the system SHALL keep both with their sources and SHALL mark them for review instead of choosing one.

#### Scenario: Two sources disagree

- **GIVEN** likes 12 from one source and 15 from another for the same window
- **THEN** both are kept and marked conflicting


<!-- @trace
source: release-metric-import
updated: 2026-12-20
code:
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/variant_sets.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-host/src/projects.rs
  - .github/ci-rust.toml
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/import_records/tests.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - src/crates/concat-project/src/import_records.rs
  - src/crates/concat-project/src/experiment_plans/tests.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/release_metrics.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - handoff.md
  - src/crates/concat-project/src/editorial_reviews.rs
  - README.md
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/lib.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/release_metrics/tests.rs
  - src/rust-toolchain.toml
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/reference_style.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/data_governance.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/metric_history.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/data_governance/tests.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/experiment_plans.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/evidence_splits.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/metric_history/tests.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: Account data and derived samples can be removed

The system SHALL remove a named account's imported snapshots and derived samples on request and SHALL report what was removed and what was kept.

#### Scenario: Removal is reported

- **GIVEN** imported snapshots for account A
- **WHEN** they are removed
- **THEN** they are gone and the report says what was kept


<!-- @trace
source: release-metric-import
updated: 2026-12-20
code:
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/variant_sets.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-host/src/projects.rs
  - .github/ci-rust.toml
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/import_records/tests.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - src/crates/concat-project/src/import_records.rs
  - src/crates/concat-project/src/experiment_plans/tests.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/release_metrics.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - handoff.md
  - src/crates/concat-project/src/editorial_reviews.rs
  - README.md
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/lib.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/release_metrics/tests.rs
  - src/rust-toolchain.toml
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/reference_style.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/data_governance.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/metric_history.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/data_governance/tests.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/experiment_plans.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/evidence_splits.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/metric_history/tests.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: An unbound post is for choosing a topic, not for measuring an edit

The system SHALL keep a historical post with no bound artifact in the topic pool only, and SHALL NOT use it as an edit's performance.

#### Scenario: No bound artifact, no edit result

- **GIVEN** a post not bound to an artifact
- **THEN** it cannot contribute an edit result


<!-- @trace
source: release-metric-import
updated: 2026-12-20
code:
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/variant_sets.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-host/src/projects.rs
  - .github/ci-rust.toml
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/import_records/tests.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - src/crates/concat-project/src/import_records.rs
  - src/crates/concat-project/src/experiment_plans/tests.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/release_metrics.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - handoff.md
  - src/crates/concat-project/src/editorial_reviews.rs
  - README.md
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/lib.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/release_metrics/tests.rs
  - src/rust-toolchain.toml
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/reference_style.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/data_governance.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/metric_history.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/data_governance/tests.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/experiment_plans.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/evidence_splits.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/metric_history/tests.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: The import is deterministic

The system SHALL order snapshots by release, window, capture time and source, and SHALL give the same result for the same input.

#### Scenario: A replay is equal

- **GIVEN** the same reports imported twice
- **THEN** both results are equal

<!-- @trace
source: release-metric-import
updated: 2026-12-20
code:
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/variant_sets.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-host/src/projects.rs
  - .github/ci-rust.toml
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/import_records/tests.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - src/crates/concat-project/src/import_records.rs
  - src/crates/concat-project/src/experiment_plans/tests.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/release_metrics.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - handoff.md
  - src/crates/concat-project/src/editorial_reviews.rs
  - README.md
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/lib.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/release_metrics/tests.rs
  - src/rust-toolchain.toml
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/reference_style.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/data_governance.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/metric_history.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/data_governance/tests.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/experiment_plans.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/evidence_splits.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/metric_history/tests.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->