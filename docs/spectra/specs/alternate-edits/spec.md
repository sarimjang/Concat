# alternate-edits Specification

## Purpose

Turn one approved candidate plan into one verified, revocable output. Nothing is applied outside an isolated version, nothing is output without a complete approval, and nothing that failed verification is presented as publishable.

## Requirements

### Requirement: A plan is applied only in an isolated version

The system SHALL apply a plan in an isolated project version, compiling the existing commands with the project's actual identifiers and the existing time mapping. On any partial failure it SHALL discard the isolated version, leave the original unchanged and add no undo step.

#### Scenario: One undo returns to before

- **GIVEN** an isolated version created from an original
- **WHEN** a reversible command is applied and then undone once
- **THEN** the isolated version equals the original and the original never changed

#### Scenario: A partial failure leaves nothing

- **GIVEN** a plan whose second command is refused
- **WHEN** it is applied
- **THEN** the isolated version is discarded, the original is unchanged and the undo count is unchanged


<!-- @trace
source: alternate-edit-versions
updated: 2026-12-18
code:
  - src/crates/concat-project/src/commands/redaction.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/rust-toolchain.toml
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/fine_cut.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - handoff.md
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - README.md
  - .github/workflows/mobile.yml
  - docs/research/2026-12-17-film-language/capability-map.md
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-host/src/projects.rs
  - .github/workflows/ci.yml
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-core/src/shader.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/commands/properties.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/source_map.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: Only one approved version is output

The system SHALL output only a version whose complete release identity was approved: release key, parent, edit stage, project revision, edit snapshot, media, transcript digest, export settings and artifact digest. A stale, expired or revoked approval, an identity that does not match the artifact, or a candidate set presented as approval SHALL be refused with no artifact.

#### Scenario: A changed approval is not the approved one

- **GIVEN** an approved artifact
- **WHEN** one character changes or a file of the same size replaces it
- **THEN** the identity does not match and nothing is output


<!-- @trace
source: alternate-edit-versions
updated: 2026-12-18
code:
  - src/crates/concat-project/src/commands/redaction.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/rust-toolchain.toml
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/fine_cut.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - handoff.md
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - README.md
  - .github/workflows/mobile.yml
  - docs/research/2026-12-17-film-language/capability-map.md
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-host/src/projects.rs
  - .github/workflows/ci.yml
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-core/src/shader.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/commands/properties.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/source_map.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: Any non-pass verification blocks the output

The system SHALL read the render report and SHALL treat Blocked, Failed and Unchecked as blocking, with Blocked first. It SHALL NOT change a threshold and SHALL NOT mark a version publishable when verification did not pass.

#### Scenario: Privacy blocks even when the preview passes

- **GIVEN** a passing preview and a blocked privacy check
- **THEN** the version is not publishable

#### Scenario: A failed region keeps the failed version

- **GIVEN** one frame region that fails
- **THEN** the output is refused and the failed version with its report is kept


<!-- @trace
source: alternate-edit-versions
updated: 2026-12-18
code:
  - src/crates/concat-project/src/commands/redaction.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/rust-toolchain.toml
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/fine_cut.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - handoff.md
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - README.md
  - .github/workflows/mobile.yml
  - docs/research/2026-12-17-film-language/capability-map.md
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-host/src/projects.rs
  - .github/workflows/ci.yml
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-core/src/shader.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/commands/properties.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/source_map.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: Every version is kept with its verdict

The system SHALL keep the original before, the accepted version with its identity, and each failed version with its report. A refused alternative SHALL stay listed and SHALL NOT become the accepted version.

#### Scenario: A vetoed alternative stays out of the accepted version

- **GIVEN** an alternative refused by the fine-cut veto
- **WHEN** the accepted version is recorded
- **THEN** the alternative is still listed with its veto and is not the accepted version


<!-- @trace
source: alternate-edit-versions
updated: 2026-12-18
code:
  - src/crates/concat-project/src/commands/redaction.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/rust-toolchain.toml
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/fine_cut.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - handoff.md
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - README.md
  - .github/workflows/mobile.yml
  - docs/research/2026-12-17-film-language/capability-map.md
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-host/src/projects.rs
  - .github/workflows/ci.yml
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-core/src/shader.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/commands/properties.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/source_map.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: The same plan replays without further change

The system SHALL be deterministic: applying the same plan twice SHALL leave the second application with nothing to change.

#### Scenario: A replay is a no-op

- **GIVEN** an applied and accepted plan
- **WHEN** the same plan is applied again
- **THEN** no further change is recorded

<!-- @trace
source: alternate-edit-versions
updated: 2026-12-18
code:
  - src/crates/concat-project/src/commands/redaction.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/rust-toolchain.toml
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/fine_cut.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - handoff.md
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - README.md
  - .github/workflows/mobile.yml
  - docs/research/2026-12-17-film-language/capability-map.md
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-host/src/projects.rs
  - .github/workflows/ci.yml
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-core/src/shader.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/commands/properties.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/source_map.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->