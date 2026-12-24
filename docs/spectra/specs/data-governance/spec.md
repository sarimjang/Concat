# data-governance Specification

## Purpose

Keep "stop asking" and "forget it" apart, and make forgetting provable: after a deletion nothing of that account is served, nothing reappears, and everything kept is named with a reason.

## Requirements

### Requirement: Revocation and deletion are different

The system SHALL treat revocation as stopping new requests and releasing claims while keeping history, and deletion as making a named account's originals, caches and derivatives unreachable. A close SHALL NOT be reported as a deletion.

#### Scenario: Closing is not deleting

- **GIVEN** an open project that is closed
- **THEN** its claim is released and its data is still there until a deletion


<!-- @trace
source: local-data-governance
updated: 2026-12-19
code:
  - src/crates/concat-project/src/variant_sets.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/commands/clips.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/model.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/doc.rs
  - README.md
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/fine_cut.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - .github/workflows/mobile.yml
  - .github/dependabot.yml
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/editing_rules.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - .github/workflows/ci.yml
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/editor.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/commands/redaction.rs
  - handoff.md
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/data_governance.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/release_identity.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->

---
### Requirement: Deletion is scoped to one account

The system SHALL delete only the named account's data. It SHALL NOT delete another account's data and SHALL NOT delete the local finished product or the user's project files.

#### Scenario: Another account keeps its data

- **GIVEN** account A and account B with data
- **WHEN** A is deleted
- **THEN** B's data and the exported file are unchanged


<!-- @trace
source: local-data-governance
updated: 2026-12-19
code:
  - src/crates/concat-project/src/variant_sets.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/commands/clips.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/model.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/doc.rs
  - README.md
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/fine_cut.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - .github/workflows/mobile.yml
  - .github/dependabot.yml
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/editing_rules.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - .github/workflows/ci.yml
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/editor.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/commands/redaction.rs
  - handoff.md
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/data_governance.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/release_identity.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->

---
### Requirement: Nothing is served after a deletion

After a deletion the system SHALL refuse every cache hit for that account and SHALL discard late or queued results instead of delivering them.

#### Scenario: A cache hit is refused

- **GIVEN** a cached fact for a deleted account
- **THEN** it is not returned

#### Scenario: A late result is dropped

- **GIVEN** a deletion and a result that finishes afterwards
- **THEN** the result is not delivered


<!-- @trace
source: local-data-governance
updated: 2026-12-19
code:
  - src/crates/concat-project/src/variant_sets.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/commands/clips.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/model.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/doc.rs
  - README.md
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/fine_cut.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - .github/workflows/mobile.yml
  - .github/dependabot.yml
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/editing_rules.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - .github/workflows/ci.yml
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/editor.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/commands/redaction.rs
  - handoff.md
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/data_governance.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/release_identity.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->

---
### Requirement: Retention and exceptions are named

The system SHALL keep data only for a declared retention period and SHALL list every exception with its reason. It SHALL NOT use a hidden default.

#### Scenario: An exception is reported

- **GIVEN** a project the user asked to keep
- **THEN** the deletion reports it as kept with that reason


<!-- @trace
source: local-data-governance
updated: 2026-12-19
code:
  - src/crates/concat-project/src/variant_sets.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/commands/clips.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/model.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/doc.rs
  - README.md
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/fine_cut.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - .github/workflows/mobile.yml
  - .github/dependabot.yml
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/editing_rules.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - .github/workflows/ci.yml
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/editor.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/commands/redaction.rs
  - handoff.md
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/data_governance.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/release_identity.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->

---
### Requirement: Deletion is idempotent and reports everything

Deleting the same account twice SHALL be the same as deleting it once, and no new work or reopen SHALL bring the data back. Every run SHALL report what was deleted, what was kept and why, and any failure. A purge retried after an earlier deletion SHALL be reported as retried, never as a new deletion.

#### Scenario: The second deletion changes nothing

- **GIVEN** a deleted account
- **WHEN** it is deleted again
- **THEN** the report is empty of new deletions and no data returns

<!-- @trace
source: local-data-governance
updated: 2026-12-19
code:
  - src/crates/concat-project/src/variant_sets.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/commands/clips.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/model.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/doc.rs
  - README.md
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/fine_cut.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - .github/workflows/mobile.yml
  - .github/dependabot.yml
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/editing_rules.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - .github/workflows/ci.yml
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/editor.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/commands/redaction.rs
  - handoff.md
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/data_governance.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/release_identity.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->