# operation-cues Specification

## Purpose

Turn operations that were actually seen into teaching cues a person can follow: what to look at, when to say it, how long to hold, and what to show instead. A cue is never evidence of understanding, and a consent screen is never pushed.

## Requirements

### Requirement: Every cue cites an observed operation

The system SHALL create a cue only from an observed operation span, recording its occurrence, operation kind, interval, focus target, strength, stop condition and a static alternative. It SHALL NOT infer intent, understanding or causality from picture motion or from order alone.

#### Scenario: A silent operation gets no motion cue

- **GIVEN** a silent operation with no audible or visible change
- **THEN** no motion cue is produced, and the operation is not treated as deletable

#### Scenario: One focus at a time

- **GIVEN** two plausible focus targets
- **THEN** at most one is primary, and the other is named as dropped with its reason


<!-- @trace
source: tutorial-operation-cues
updated: 2026-12-19
code:
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/commands/mod.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/render_checks.rs
  - handoff.md
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - README.md
  - .github/dependabot.yml
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/rust-toolchain.toml
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/model.rs
  - .github/workflows/build-app.yml
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - .github/workflows/mobile.yml
  - docs/research/2026-12-18-threads-metrics/README.md
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/lib.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/editorial_reviews.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->

---
### Requirement: Consent is read before it is pointed at

For a consent screen the system SHALL order its cues as: let the request be read in full, then point at the options, then briefly emphasise the outline and hold. It SHALL keep every option, SHALL NOT mark an option before the request is readable, and SHALL NOT urge or imply that consent is expected.

#### Scenario: The request comes first

- **GIVEN** a consent screen with two options
- **THEN** the emphasis starts only after the request text has had its declared reading time, both options are kept, and no option is highlighted first


<!-- @trace
source: tutorial-operation-cues
updated: 2026-12-19
code:
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/commands/mod.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/render_checks.rs
  - handoff.md
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - README.md
  - .github/dependabot.yml
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/rust-toolchain.toml
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/model.rs
  - .github/workflows/build-app.yml
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - .github/workflows/mobile.yml
  - docs/research/2026-12-18-threads-metrics/README.md
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/lib.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/editorial_reviews.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->

---
### Requirement: Dwell is readable and returns to the picture

The system SHALL give each cue at least the caller's declared readable time, SHALL omit the animation rather than speed it up when time is short, and SHALL return to the original composition afterwards.

#### Scenario: Short time drops the effect

- **GIVEN** less time than the declared reading time
- **THEN** the static alternative is used and no faster animation is produced


<!-- @trace
source: tutorial-operation-cues
updated: 2026-12-19
code:
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/commands/mod.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/render_checks.rs
  - handoff.md
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - README.md
  - .github/dependabot.yml
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/rust-toolchain.toml
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/model.rs
  - .github/workflows/build-app.yml
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - .github/workflows/mobile.yml
  - docs/research/2026-12-18-threads-metrics/README.md
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/lib.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/editorial_reviews.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->

---
### Requirement: Incomplete evidence is refused

The system SHALL refuse a cue when the operation is occluded, crosses occurrences, lies outside its clip, has no observation or is missing a critical step, and SHALL name the reason. It SHALL NOT fill an endpoint or join unrelated observations.

#### Scenario: A crossed occurrence is refused

- **GIVEN** an operation whose span crosses two occurrences
- **THEN** it is refused with that reason and no cue is returned


<!-- @trace
source: tutorial-operation-cues
updated: 2026-12-19
code:
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/commands/mod.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/render_checks.rs
  - handoff.md
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - README.md
  - .github/dependabot.yml
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/rust-toolchain.toml
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/model.rs
  - .github/workflows/build-app.yml
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - .github/workflows/mobile.yml
  - docs/research/2026-12-18-threads-metrics/README.md
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/lib.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/editorial_reviews.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->

---
### Requirement: Cues are candidates and deterministic

The system SHALL return candidates only, never a written timeline or a render, and SHALL be deterministic for the same input; changed evidence SHALL recompute or refuse.

#### Scenario: A replay is the same

- **GIVEN** a request
- **WHEN** it is made twice
- **THEN** both results are equal

<!-- @trace
source: tutorial-operation-cues
updated: 2026-12-19
code:
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/commands/mod.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/render_checks.rs
  - handoff.md
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - README.md
  - .github/dependabot.yml
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/rust-toolchain.toml
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/model.rs
  - .github/workflows/build-app.yml
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - .github/workflows/mobile.yml
  - docs/research/2026-12-18-threads-metrics/README.md
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/lib.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/editorial_reviews.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->