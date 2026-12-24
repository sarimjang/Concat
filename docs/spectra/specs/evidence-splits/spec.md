# evidence-splits Specification

## Purpose

Keep what a post says, what the video shows and what the platform counts apart, so a topic can be chosen from words while an edit is still made only from what was filmed. Nothing becomes evidence by being repeated in text.

## Requirements

### Requirement: Every item has exactly one source kind

The system SHALL classify each item as a Claim from text, an Observation from video evidence, or a Stat from a platform field, and SHALL NOT merge or relabel them. Each item SHALL cite its source and version.

#### Scenario: A sentence stays a claim

- **GIVEN** a post sentence and a transcript span
- **THEN** the sentence is a Claim and the span is an Observation, never both


<!-- @trace
source: topic-evidence-routing
updated: 2026-12-20
code:
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/beat_map.rs
  - .github/dependabot.yml
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/continuity_candidates.rs
  - README.md
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-project/src/data_governance.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - .github/ci-rust.toml
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/evidence_splits.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/release_identity.rs
  - .github/workflows/mobile.yml
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/variant_sets.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-core/src/shader.rs
  - .github/workflows/ci.yml
  - handoff.md
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/ui_targets/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: A claim never becomes a measurement

The system SHALL NOT turn text or engagement into visual pacing, retention, understanding or audience preference. Text SHALL support topic and narrative only.

#### Scenario: Likes are not retention

- **GIVEN** 1,200 likes
- **THEN** the result is a Stat with 1,200 and no retention claim

##### Example: A claimed fix

- **GIVEN** the sentence "the bug is fixed" and no video span
- **THEN** the claims hold that sentence, the observations are empty and the fix is a missing shot


<!-- @trace
source: topic-evidence-routing
updated: 2026-12-20
code:
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/beat_map.rs
  - .github/dependabot.yml
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/continuity_candidates.rs
  - README.md
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-project/src/data_governance.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - .github/ci-rust.toml
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/evidence_splits.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/release_identity.rs
  - .github/workflows/mobile.yml
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/variant_sets.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-core/src/shader.rs
  - .github/workflows/ci.yml
  - handoff.md
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/ui_targets/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: Missing evidence is listed, and a missing channel does not erase what is known

The system SHALL list a claim with no matching observation as a missing shot, SHALL NOT invent a span, and SHALL mark coverage incomplete when a channel is unknown without removing positive observations.

#### Scenario: Unknown speech keeps the picture evidence

- **GIVEN** an unknown speech channel and a visible UI span
- **THEN** coverage is incomplete and the UI span remains an Observation


<!-- @trace
source: topic-evidence-routing
updated: 2026-12-20
code:
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/beat_map.rs
  - .github/dependabot.yml
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/continuity_candidates.rs
  - README.md
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-project/src/data_governance.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - .github/ci-rust.toml
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/evidence_splits.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/release_identity.rs
  - .github/workflows/mobile.yml
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/variant_sets.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-core/src/shader.rs
  - .github/workflows/ci.yml
  - handoff.md
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/ui_targets/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: The split is deterministic and versioned

The system SHALL be deterministic for the same input, SHALL bind the result to a version, and SHALL refuse an older version rather than reuse it.

#### Scenario: An old split is not reused

- **GIVEN** a split of an older version
- **WHEN** it is requested as current
- **THEN** it is refused

<!-- @trace
source: topic-evidence-routing
updated: 2026-12-20
code:
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/beat_map.rs
  - .github/dependabot.yml
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/continuity_candidates.rs
  - README.md
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-project/src/data_governance.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - .github/ci-rust.toml
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/evidence_splits.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/release_identity.rs
  - .github/workflows/mobile.yml
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/variant_sets.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-core/src/shader.rs
  - .github/workflows/ci.yml
  - handoff.md
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/ui_targets/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->