# bounded-repairs Specification

## Purpose

Give a failed verification one careful, bounded next step: repair only what is certain, check the whole result again, and hand over with everything kept when that does not work. A second try is never granted by a good review or a new version.

## Requirements

### Requirement: At most one repair per verification flow

The system SHALL allow one repair per verification flow, counting a failed repair as used. A later request in the same flow SHALL be refused even after another review or a new version.

#### Scenario: A second repair is refused

- **GIVEN** a flow that has already repaired once
- **WHEN** it asks again
- **THEN** it is refused as exhausted, whatever the latest review says

##### Example: Not reset by a new review

- **GIVEN** repair used at version 7 and a new review at version 8
- **WHEN** repair is requested at version 8
- **THEN** it is refused


<!-- @trace
source: repair-and-reverify
updated: 2026-12-19
code:
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/source_map.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - README.md
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/design_constraints.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/lib.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/alternate_edits.rs
  - .github/workflows/ci.yml
  - src/crates/concat-core/src/frame.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - .github/dependabot.yml
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/editing_profile.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/rust-toolchain.toml
  - .github/workflows/mobile.yml
  - handoff.md
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/editing_rules.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/fine_cut/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: Only a certain, authorised technical problem is repaired

The system SHALL repair only a problem with a unique, deterministic, authorised and reproducible fix in the same region and adjacent cut points. It SHALL NOT repair when privacy is blocked, when only a diagnostic guess exists, when several equivalent fixes exist, when the target is ambiguous, or when the fix would hide an operation result or a consent option.

#### Scenario: Privacy comes first

- **GIVEN** a blocked privacy check and a caption problem
- **THEN** no repair is made and the flow is handed over

#### Scenario: A fix that hides the result is not a fix

- **GIVEN** a caption moved out of the way that now covers the operation result
- **THEN** the repair is not accepted, the failed version is kept and the flow is handed over


<!-- @trace
source: repair-and-reverify
updated: 2026-12-19
code:
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/source_map.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - README.md
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/design_constraints.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/lib.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/alternate_edits.rs
  - .github/workflows/ci.yml
  - src/crates/concat-core/src/frame.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - .github/dependabot.yml
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/editing_profile.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/rust-toolchain.toml
  - .github/workflows/mobile.yml
  - handoff.md
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/editing_rules.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/fine_cut/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: Re-verification uses the same plan and thresholds

The system SHALL re-run the render check with the same plan and the same thresholds, compare the two reports and accept only when the original problem is gone and no new Blocked, Failed or Unchecked appears. It SHALL keep both reports and SHALL NOT recompute the old one.

#### Scenario: Still failing ends the attempt

- **GIVEN** a repaired version that still fails
- **THEN** no second repair is made and the original and accepted versions are unchanged


<!-- @trace
source: repair-and-reverify
updated: 2026-12-19
code:
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/source_map.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - README.md
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/design_constraints.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/lib.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/alternate_edits.rs
  - .github/workflows/ci.yml
  - src/crates/concat-core/src/frame.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - .github/dependabot.yml
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/editing_profile.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/rust-toolchain.toml
  - .github/workflows/mobile.yml
  - handoff.md
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/editing_rules.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/fine_cut/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: Every version is kept

The system SHALL keep the original before, each failed version with its report, and at most one accepted version. A failed version SHALL NOT be presented as accepted.

#### Scenario: One accepted at most

- **GIVEN** an accepted version
- **WHEN** another acceptance is recorded
- **THEN** it is refused


<!-- @trace
source: repair-and-reverify
updated: 2026-12-19
code:
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/source_map.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - README.md
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/design_constraints.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/lib.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/alternate_edits.rs
  - .github/workflows/ci.yml
  - src/crates/concat-core/src/frame.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - .github/dependabot.yml
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/editing_profile.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/rust-toolchain.toml
  - .github/workflows/mobile.yml
  - handoff.md
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/editing_rules.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/fine_cut/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: A changed version is refused and a replay changes nothing

The system SHALL refuse when the evidence or project version changed between diagnosis and repair. Applying the same repair twice SHALL leave the second attempt with nothing to change.

#### Scenario: Version changed in between

- **GIVEN** a diagnosis at one version and a repair at another
- **THEN** it is refused

<!-- @trace
source: repair-and-reverify
updated: 2026-12-19
code:
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/source_map.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - README.md
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/design_constraints.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/lib.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/alternate_edits.rs
  - .github/workflows/ci.yml
  - src/crates/concat-core/src/frame.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - .github/dependabot.yml
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/editing_profile.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/rust-toolchain.toml
  - .github/workflows/mobile.yml
  - handoff.md
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/editing_rules.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/fine_cut/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->