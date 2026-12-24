# import-records Specification

## Purpose

Make every loss during import or migration visible and recoverable: nothing is dropped without a name, and what could not be read is kept in its own words.

## Requirements

### Requirement: Every loss is recorded

The system SHALL record one named entry for every record it discards or shortens during import, migration or settling. Each entry SHALL name the kind, the timeline, the original id, the reason, whether the original text was kept, and the next step. Entries SHALL NOT be merged into an unnamed total.

#### Scenario: A duplicate track is named

- **GIVEN** two tracks with id T1
- **WHEN** the project is opened
- **THEN** one entry names T1, the reason, and what happened to its clips


<!-- @trace
source: import-loss-records
updated: 2026-12-20
code:
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/editing_rules.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/edit_plans.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/import_records/tests.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/mix_proposals.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - README.md
  - src/crates/concat-project/src/ui_targets.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/data_governance.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-core/src/frame.rs
  - .github/workflows/build-app.yml
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - handoff.md
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/import_records.rs
  - src/crates/concat-project/src/evidence_splits.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/variant_sets.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/editor.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: Unreadable records are kept in their own words

The system SHALL keep an unreadable record as its original text under a stable key, and SHALL NOT delete it.

#### Scenario: An unknown clip kind survives

- **GIVEN** a clip of an unknown kind with id ORPHAN
- **THEN** its original text is kept and an entry names ORPHAN


<!-- @trace
source: import-loss-records
updated: 2026-12-20
code:
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/editing_rules.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/edit_plans.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/import_records/tests.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/mix_proposals.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - README.md
  - src/crates/concat-project/src/ui_targets.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/data_governance.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-core/src/frame.rs
  - .github/workflows/build-app.yml
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - handoff.md
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/import_records.rs
  - src/crates/concat-project/src/evidence_splits.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/variant_sets.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/editor.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: Field conflicts keep the old value and say so

When merging kept fields back, the system SHALL keep the earlier value on a key conflict and SHALL record the conflict. It SHALL NOT silently prefer the new value.

#### Scenario: A conflicting field is reported

- **GIVEN** a kept field futureKnob = 7 and a new value 9
- **THEN** 7 is kept and the conflict is recorded


<!-- @trace
source: import-loss-records
updated: 2026-12-20
code:
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/editing_rules.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/edit_plans.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/import_records/tests.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/mix_proposals.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - README.md
  - src/crates/concat-project/src/ui_targets.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/data_governance.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-core/src/frame.rs
  - .github/workflows/build-app.yml
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - handoff.md
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/import_records.rs
  - src/crates/concat-project/src/evidence_splits.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/variant_sets.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/editor.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: A newer version is refused whole, with the file unchanged

The system SHALL refuse a document whose version is newer than this build knows, before settling it, and SHALL leave the file on disk unchanged.

#### Scenario: Version 3 is refused

- **GIVEN** a document of version 3
- **THEN** it is refused and its bytes are unchanged


<!-- @trace
source: import-loss-records
updated: 2026-12-20
code:
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/editing_rules.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/edit_plans.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/import_records/tests.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/mix_proposals.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - README.md
  - src/crates/concat-project/src/ui_targets.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/data_governance.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-core/src/frame.rs
  - .github/workflows/build-app.yml
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - handoff.md
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/import_records.rs
  - src/crates/concat-project/src/evidence_splits.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/variant_sets.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/editor.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: The records reach the caller

The system SHALL return the entries to its caller. Writing them to a log SHALL NOT be the only place they appear.

#### Scenario: A caller reads the losses

- **GIVEN** an open with one dropped record
- **THEN** the caller receives that entry in the result


<!-- @trace
source: import-loss-records
updated: 2026-12-20
code:
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/editing_rules.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/edit_plans.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/import_records/tests.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/mix_proposals.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - README.md
  - src/crates/concat-project/src/ui_targets.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/data_governance.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-core/src/frame.rs
  - .github/workflows/build-app.yml
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - handoff.md
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/import_records.rs
  - src/crates/concat-project/src/evidence_splits.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/variant_sets.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/editor.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: The records are deterministic

The system SHALL order entries by timeline, position and id, and SHALL give the same result for the same document.

#### Scenario: A replay is equal

- **GIVEN** the same document opened twice
- **THEN** both entry lists are equal

<!-- @trace
source: import-loss-records
updated: 2026-12-20
code:
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/editing_rules.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/edit_plans.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/import_records/tests.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/mix_proposals.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - README.md
  - src/crates/concat-project/src/ui_targets.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/data_governance.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-core/src/frame.rs
  - .github/workflows/build-app.yml
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - handoff.md
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/import_records.rs
  - src/crates/concat-project/src/evidence_splits.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/variant_sets.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/editor.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->