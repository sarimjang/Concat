# project-durability Specification

## Purpose

Keep a project's file whole and its content recoverable across a save that fails, a crash and an open by a build that does not understand everything in it. A save either leaves the previous file intact or a verified new one in place; an open never shortens a project without a named record and a copy of what it read.

## Requirements

### Requirement: A save is verified before it replaces the project file

After writing and flushing the new file, the system SHALL read it back and compare it byte for byte with what was meant to be written. A differing read SHALL be an error that names the read-back step, SHALL leave the project file unchanged and SHALL leave no temporary file behind.

#### Scenario: A read-back that differs changes nothing

- **GIVEN** a project file holding the last good save and a disk whose read returns one byte different
- **WHEN** the save runs
- **THEN** it returns an error naming the read-back, the project file's bytes are unchanged, and no temporary file remains

#### Scenario: A verified save replaces the file

- **WHEN** the read-back equals the written bytes
- **THEN** the new file becomes the project file and the save reports success

##### Example: A whole new save replaces a whole old one

- **GIVEN** a project file holding `{"name": "first"}`
- **WHEN** `{"name": "second"}` is saved and its read-back matches
- **THEN** the project file holds exactly `{"name": "second"}` and reading it returns that document


<!-- @trace
source: durable-project-save
updated: 2026-12-18
code:
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/video_evidence.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/model.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/fine_cut.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - docs/research/2026-12-17-film-language/README.md
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/render_checks/tests.rs
  - .github/workflows/mobile.yml
  - .github/ci-rust.toml
  - src/crates/concat-project/src/commands/mask_track.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/editing_rules.rs
  - README.md
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/lib.rs
  - handoff.md
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-core/src/frame.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/beat_map.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: The save before is kept and a failed save loses nothing

Before replacing the project file, the system SHALL keep the previous file as a recoverable copy. If that copy cannot be made, the save SHALL fail without replacing the project file.

#### Scenario: A failed save keeps the old file and its copy

- **GIVEN** a project saved once and a following save whose write fails halfway
- **WHEN** the save ends
- **THEN** the project file is still the first save, a copy of it exists, and no partial file is left


<!-- @trace
source: durable-project-save
updated: 2026-12-18
code:
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/video_evidence.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/model.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/fine_cut.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - docs/research/2026-12-17-film-language/README.md
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/render_checks/tests.rs
  - .github/workflows/mobile.yml
  - .github/ci-rust.toml
  - src/crates/concat-project/src/commands/mask_track.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/editing_rules.rs
  - README.md
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/lib.rs
  - handoff.md
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-core/src/frame.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/beat_map.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: A save that cannot replace is kept for the next open

When the rename is refused for longer than the retry window, the system SHALL keep the verified new file as a pending file, report it, and leave the project file intact. At the next open, a pending file that parses SHALL be adopted only when the project file is absent or unchanged since the save began; otherwise it SHALL be kept aside and reported.

#### Scenario: A pending save is adopted or kept aside

- **GIVEN** a pending file left by a refused rename
- **WHEN** the project is opened with the same project file bytes
- **THEN** the pending file becomes the project file
- **AND** when the project file changed in between, the pending file is kept beside it and named in a note


<!-- @trace
source: durable-project-save
updated: 2026-12-18
code:
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/video_evidence.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/model.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/fine_cut.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - docs/research/2026-12-17-film-language/README.md
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/render_checks/tests.rs
  - .github/workflows/mobile.yml
  - .github/ci-rust.toml
  - src/crates/concat-project/src/commands/mask_track.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/editing_rules.rs
  - README.md
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/lib.rs
  - handoff.md
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-core/src/frame.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/beat_map.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: The project file's name survives a power loss where the platform supports it

After the rename the system SHALL flush the containing directory where the platform allows it, and SHALL report where it cannot. It SHALL NOT claim durability it did not establish.

#### Scenario: A crash after the rename but before the folder flush

- **WHEN** the folder flush is injected to fail
- **THEN** the save reports the limitation and the previous copy or pending file can still restore the project

##### Example: Restored after a failed folder flush

- **GIVEN** the rename done, the project file holding `{"name": "second"}` and the previous copy holding `{"name": "first"}`
- **WHEN** the folder flush fails
- **THEN** the save reports the limitation, the project file still holds `{"name": "second"}`, and the previous copy still holds `{"name": "first"}`


<!-- @trace
source: durable-project-save
updated: 2026-12-18
code:
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/video_evidence.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/model.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/fine_cut.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - docs/research/2026-12-17-film-language/README.md
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/render_checks/tests.rs
  - .github/workflows/mobile.yml
  - .github/ci-rust.toml
  - src/crates/concat-project/src/commands/mask_track.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/editing_rules.rs
  - README.md
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/lib.rs
  - handoff.md
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-core/src/frame.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/beat_map.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: Opening keeps what this build cannot read

The system SHALL keep unknown fields and unreadable records across a save, and SHALL record a named note for every record it drops or shortens. A project version newer than this build knows SHALL be refused with the project file unchanged. An open SHALL NOT be followed by an automatic save that overwrites content that was not fully read.

#### Scenario: Unknown fields survive a save

- **GIVEN** a clip carrying an unknown field with value 7 and an unknown clip kind
- **WHEN** the project is opened and saved
- **THEN** the field still has value 7 and the unreadable record is still present or kept as its original text with a note

#### Scenario: A settle drop is recorded, not silent

- **GIVEN** a project with a duplicated track id and a clip pointing at a missing track
- **WHEN** the project is opened
- **THEN** it opens with one named note per dropped item and no file on disk is shortened before an explicit save

#### Scenario: A newer version is refused whole

- **GIVEN** a project file whose version is 3
- **WHEN** it is opened
- **THEN** it is refused and the project file's bytes are unchanged


<!-- @trace
source: durable-project-save
updated: 2026-12-18
code:
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/video_evidence.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/model.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/fine_cut.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - docs/research/2026-12-17-film-language/README.md
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/render_checks/tests.rs
  - .github/workflows/mobile.yml
  - .github/ci-rust.toml
  - src/crates/concat-project/src/commands/mask_track.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/editing_rules.rs
  - README.md
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/lib.rs
  - handoff.md
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-core/src/frame.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/beat_map.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: The file as opened is kept before the first save

Before the first save of a session, automatic or not, the system SHALL keep the bytes read at open as a separate copy. An existing copy SHALL never be replaced; a new one SHALL take the next name.

#### Scenario: An opened copy precedes an autosave

- **GIVEN** a project opened and a timer that would autosave
- **WHEN** the first autosave runs
- **THEN** a copy equal to the bytes read at open already exists, and a second open adds a numbered copy rather than replacing it


<!-- @trace
source: durable-project-save
updated: 2026-12-18
code:
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/video_evidence.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/model.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/fine_cut.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - docs/research/2026-12-17-film-language/README.md
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/render_checks/tests.rs
  - .github/workflows/mobile.yml
  - .github/ci-rust.toml
  - src/crates/concat-project/src/commands/mask_track.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/editing_rules.rs
  - README.md
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/lib.rs
  - handoff.md
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-core/src/frame.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/beat_map.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: An older snapshot never replaces a newer one in one process

An in-process save whose snapshot is older than one already written SHALL be refused as superseded. Cross-process order SHALL be documented as relying on the project lock, and SHALL NOT be claimed as exactly once.

#### Scenario: Out-of-order completion

- **GIVEN** two saves from one process, the newer finishing first
- **WHEN** the older one completes
- **THEN** the older one is refused and the file keeps the newer content

<!-- @trace
source: durable-project-save
updated: 2026-12-18
code:
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/video_evidence.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/model.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/fine_cut.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - docs/research/2026-12-17-film-language/README.md
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/render_checks/tests.rs
  - .github/workflows/mobile.yml
  - .github/ci-rust.toml
  - src/crates/concat-project/src/commands/mask_track.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/editing_rules.rs
  - README.md
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/lib.rs
  - handoff.md
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-core/src/frame.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/beat_map.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->