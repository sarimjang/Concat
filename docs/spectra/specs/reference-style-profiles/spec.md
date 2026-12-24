# reference-style-profiles Specification

## Purpose

Learn what can be measured from a reference that was allowed to be studied, say what is only guessed, and give back a versioned description rather than a template to copy. One film is one film, not a style and not an audience.

## Requirements

### Requirement: Only an authorised reference is studied

The system SHALL accept a reference only with its source and rights recorded, SHALL NOT keep or redistribute its frames, and SHALL refuse one without rights.

#### Scenario: No rights, no study

- **GIVEN** a reference with no source or rights
- **THEN** it is refused and nothing is analysed


<!-- @trace
source: reference-style-analysis
updated: 2026-12-19
code:
  - .github/dependabot.yml
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-core/src/shader.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - .github/workflows/mobile.yml
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/source_map.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/beat_map.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/ui_targets.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/beat_cuts.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - handoff.md
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/commands/mask_track.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - README.md
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - .github/ci-rust.toml
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/bounded_repairs.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->

---
### Requirement: Measured and inferred are separate

Each feature SHALL be marked Measured or Inferred. A measured feature SHALL carry its sample count; an inferred one SHALL carry its reason and confidence. Missing observations SHALL be Unknown, never zero.

#### Scenario: A transition that is only guessed

- **GIVEN** a cut whose transition type cannot be observed
- **THEN** it is Inferred or Unknown, not Measured


<!-- @trace
source: reference-style-analysis
updated: 2026-12-19
code:
  - .github/dependabot.yml
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-core/src/shader.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - .github/workflows/mobile.yml
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/source_map.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/beat_map.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/ui_targets.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/beat_cuts.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - handoff.md
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/commands/mask_track.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - README.md
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - .github/ci-rust.toml
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/bounded_repairs.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->

---
### Requirement: One reference is not a style or an audience

The system SHALL report a distribution with its sample count and range, SHALL NOT state a general style from one reference, and SHALL NOT claim what an audience prefers.

#### Scenario: Ten shots are ten shots

- **GIVEN** ten shots
- **THEN** the profile reports their distribution with n = 10 and makes no claim about other films or viewers

##### Example: A median from ten shots

- **GIVEN** shot lengths 1.0, 1.0, 2.0, 2.0, 1.0, 1.0, 2.0, 2.0, 1.0, 2.0 seconds
- **WHEN** they are summarised
- **THEN** n = 10, the median is 1.5 seconds, and no general style is claimed


<!-- @trace
source: reference-style-analysis
updated: 2026-12-19
code:
  - .github/dependabot.yml
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-core/src/shader.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - .github/workflows/mobile.yml
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/source_map.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/beat_map.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/ui_targets.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/beat_cuts.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - handoff.md
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/commands/mask_track.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - README.md
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - .github/ci-rust.toml
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/bounded_repairs.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->

---
### Requirement: A profile is not a template

The system SHALL return features and their distributions only. It SHALL NOT return a per-shot sequence, a cut list or a timeline that can be applied.

#### Scenario: No sequence is returned

- **GIVEN** a studied reference
- **THEN** the result holds no per-shot sequence to replay


<!-- @trace
source: reference-style-analysis
updated: 2026-12-19
code:
  - .github/dependabot.yml
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-core/src/shader.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - .github/workflows/mobile.yml
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/source_map.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/beat_map.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/ui_targets.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/beat_cuts.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - handoff.md
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/commands/mask_track.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - README.md
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - .github/ci-rust.toml
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/bounded_repairs.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->

---
### Requirement: The profile is versioned and deterministic

The system SHALL give the same profile for the same reference and version, SHALL bind it to a version, and SHALL refuse an older one rather than reuse it.

#### Scenario: An old profile is not reused

- **GIVEN** a profile of an older version
- **WHEN** it is requested as current
- **THEN** it is refused

<!-- @trace
source: reference-style-analysis
updated: 2026-12-19
code:
  - .github/dependabot.yml
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-core/src/shader.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - .github/workflows/mobile.yml
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/source_map.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/beat_map.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/ui_targets.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/beat_cuts.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - handoff.md
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/commands/mask_track.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - README.md
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - .github/ci-rust.toml
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/bounded_repairs.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->