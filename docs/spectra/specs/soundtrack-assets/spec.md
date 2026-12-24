# soundtrack-assets Specification

## Purpose

Make music locally, reproducibly and with rights that are known: the same description always gives the same sound, and every asset says where it came from. It produces assets only; it never places them on a timeline.

## Requirements

### Requirement: The same description gives the same sound

The system SHALL produce identical PCM bytes for the same seed, parameters and version on the same platform and build, and SHALL record the seed, version, a summary of the parameters and a digest of the bytes. A different seed SHALL give a different sound except where the bounded outcome set makes two seeds render the same bytes; the recorded seed and digest identify the asset.

#### Scenario: A replay is byte for byte the same

- **GIVEN** seed 19, 120 beats per minute and a declared length
- **WHEN** the asset is made twice
- **THEN** both PCM buffers and their digests are equal

#### Scenario: Another seed is another sound

- **GIVEN** the same parameters with seed 20
- **THEN** the digest differs from seed 19


<!-- @trace
source: procedural-soundtrack
updated: 2026-12-19
code:
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/fine_cut.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-host/src/projects.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - .github/dependabot.yml
  - .github/ci-rust.toml
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/lib.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-core/src/shader.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - handoff.md
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - README.md
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/ui_targets.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - docs/research/2026-12-16-editing-contracts/README.md
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->

---
### Requirement: Only owned synthesis, with recorded rights

The system SHALL synthesise from its own oscillators and envelopes and SHALL NOT fetch, embed or read an external sample or connect to the network. Every asset SHALL carry an origin, a version and a rights statement.

#### Scenario: No external sample is used

- **GIVEN** a request naming an outside sample
- **THEN** it is refused, and nothing is downloaded


<!-- @trace
source: procedural-soundtrack
updated: 2026-12-19
code:
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/fine_cut.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-host/src/projects.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - .github/dependabot.yml
  - .github/ci-rust.toml
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/lib.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-core/src/shader.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - handoff.md
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - README.md
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/ui_targets.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - docs/research/2026-12-16-editing-contracts/README.md
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->

---
### Requirement: Bounded and without clipping

The system SHALL refuse a length or note count beyond its declared limit, and SHALL scale the mix to leave headroom instead of clipping. It SHALL report the peak it reached.

#### Scenario: Too long is refused

- **GIVEN** a length beyond the declared maximum
- **THEN** it is refused with that reason

#### Scenario: A loud mix does not clip

- **GIVEN** many notes at full level
- **WHEN** they are mixed
- **THEN** the absolute peak stays within the headroom and is reported


<!-- @trace
source: procedural-soundtrack
updated: 2026-12-19
code:
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/fine_cut.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-host/src/projects.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - .github/dependabot.yml
  - .github/ci-rust.toml
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/lib.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-core/src/shader.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - handoff.md
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - README.md
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/ui_targets.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - docs/research/2026-12-16-editing-contracts/README.md
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->

---
### Requirement: Assets are returned, never placed

The system SHALL return assets and their descriptions only. It SHALL NOT create a timeline item, a sound layer or an applied edit.

#### Scenario: Nothing is placed

- **GIVEN** a generated asset
- **THEN** no timeline or sound layer is changed

<!-- @trace
source: procedural-soundtrack
updated: 2026-12-19
code:
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/fine_cut.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-host/src/projects.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - .github/dependabot.yml
  - .github/ci-rust.toml
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/lib.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-core/src/shader.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - handoff.md
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - README.md
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/ui_targets.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - docs/research/2026-12-16-editing-contracts/README.md
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->