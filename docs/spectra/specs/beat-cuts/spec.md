# beat-cuts Specification

## Purpose

Carry a detected beat onto the timeline only where it was really heard, and keep the original rhythm when the evidence is weak, missing or in conflict with something that matters more.

## Requirements

### Requirement: Only heard beats are mapped, through the existing time mapping

The system SHALL map a beat only when its source time lies inside a matching evidence span's half-open source range for the same media, and SHALL use the existing time mapping rather than adding an offset or dividing by speed. Reused media SHALL map once per occurrence. A beat exactly at a span's end SHALL NOT belong to it. Gaps, occluded or cropped regions and late results SHALL be dropped.

#### Scenario: A beat at the end is not in the span

- **GIVEN** a span with source range [2, 8) seconds and a beat at 8 seconds
- **WHEN** beats are mapped
- **THEN** that beat is not mapped into the span

#### Scenario: Reused media maps each occurrence

- **GIVEN** one media used at two timeline positions
- **WHEN** the same beat is mapped
- **THEN** each occurrence gets its own mapped position and keeps its occurrence identity

#### Scenario: A speed curve keeps the beat's identity

- **GIVEN** a clip with a speed curve and a beat inside it
- **WHEN** the beat is mapped
- **THEN** the position comes from the engine's mapping and the beat's source identity is unchanged


<!-- @trace
source: beat-cut-mapping
updated: 2026-12-18
code:
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/source_map.rs
  - README.md
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/commands/clips.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - .github/workflows/mobile.yml
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/release_identity.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/doc.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/commands/properties.rs
  - .github/workflows/ci.yml
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/editing_profile.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/editor.rs
  - .github/workflows/build-app.yml
  - handoff.md
  - src/crates/concat-project/src/beat_cuts/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->

---
### Requirement: Weak, absent or unstable beats do not force a cut

The system SHALL keep weak beats but weight them down, SHALL require several in a row or a person's confirmation before a cut, and SHALL add no hint when no beat is found, the section is unstable, the audio is silent, or mapping failed.

#### Scenario: A weak beat alone is not a cut

- **GIVEN** one weak beat and no other evidence
- **THEN** no cut is proposed, at most a hint

#### Scenario: Silence yields no hint

- **GIVEN** a silent stretch
- **THEN** no beat and no hint is produced for it


<!-- @trace
source: beat-cut-mapping
updated: 2026-12-18
code:
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/source_map.rs
  - README.md
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/commands/clips.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - .github/workflows/mobile.yml
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/release_identity.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/doc.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/commands/properties.rs
  - .github/workflows/ci.yml
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/editing_profile.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/editor.rs
  - .github/workflows/build-app.yml
  - handoff.md
  - src/crates/concat-project/src/beat_cuts/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->

---
### Requirement: A conflict is a hint, never a cut

When a beat falls on speech, a protected range, a one-time operation or the reading of a result, the system SHALL emit a hint only and SHALL NOT cut, speed up or inherit any consent or emphasis.

#### Scenario: Speech over a beat

- **GIVEN** a beat inside a spoken word
- **THEN** the output is a hint and no cut


<!-- @trace
source: beat-cut-mapping
updated: 2026-12-18
code:
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/source_map.rs
  - README.md
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/commands/clips.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - .github/workflows/mobile.yml
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/release_identity.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/doc.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/commands/properties.rs
  - .github/workflows/ci.yml
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/editing_profile.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/editor.rs
  - .github/workflows/build-app.yml
  - handoff.md
  - src/crates/concat-project/src/beat_cuts/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->

---
### Requirement: A section's period stays in the source domain

The system SHALL NOT use a section's source-domain period as a timeline period or clip fraction. Under a tempo change or a speed change, beat positions SHALL be recomputed rather than extrapolated from the period.

#### Scenario: A tempo change is not a timeline grid

- **GIVEN** two sections with periods 24,000 and 19,200 samples at 48 kHz
- **WHEN** a beat is mapped
- **THEN** its timeline position comes from the mapping, not from either period added step by step


<!-- @trace
source: beat-cut-mapping
updated: 2026-12-18
code:
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/source_map.rs
  - README.md
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/commands/clips.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - .github/workflows/mobile.yml
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/release_identity.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/doc.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/commands/properties.rs
  - .github/workflows/ci.yml
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/editing_profile.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/editor.rs
  - .github/workflows/build-app.yml
  - handoff.md
  - src/crates/concat-project/src/beat_cuts/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->

---
### Requirement: The same evidence gives the same hints

The system SHALL be deterministic for the same beat map version and evidence. A corrected beat map SHALL produce recomputed hints; an older version SHALL be refused rather than reused.

#### Scenario: A correction changes the answer

- **GIVEN** hints made from a beat map
- **WHEN** the beat map is corrected and the request is repeated
- **THEN** the hints are recomputed and the earlier ones are not returned as current

<!-- @trace
source: beat-cut-mapping
updated: 2026-12-18
code:
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/source_map.rs
  - README.md
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/commands/clips.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - .github/workflows/mobile.yml
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/release_identity.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/doc.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/commands/properties.rs
  - .github/workflows/ci.yml
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/editing_profile.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/editor.rs
  - .github/workflows/build-app.yml
  - handoff.md
  - src/crates/concat-project/src/beat_cuts/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->