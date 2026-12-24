# continuity-candidates Specification

## Purpose

Compare two adjacent authorised windows and say what carries across the cut, what does not, and what cannot be told, offering a bounded alternative only when the evidence supports one. Geometry is a proxy, never proof of gaze, cause or understanding.

## Requirements

### Requirement: Compare only authorised, located windows in declared spaces

The system SHALL compare two windows that are authorised and located, SHALL declare the space and unit of each dimension, and SHALL refuse windows in different spaces. Dimensions SHALL be shape, position, direction, scale and colour. Each SHALL be Known with a value and tolerance, Missing with a reason, or Conflict with both readings; no dimension SHALL be filled with zero or a default.

#### Scenario: An occluded window is unknown

- **GIVEN** a window where the subject is occluded
- **THEN** the affected dimensions are Missing, not zero

#### Scenario: Two candidate subjects give no single answer

- **GIVEN** two visible subjects that could be the same object
- **THEN** the result is Conflict or Missing and never a silent first choice

##### Example: Same colour, different object

- **GIVEN** mean colour (12, 40, 90) in both windows but different object keys
- **WHEN** colour is compared
- **THEN** colour is Conflict with both readings, not Known equal


<!-- @trace
source: visual-continuity-planning
updated: 2026-12-18
code:
  - src/crates/concat-core/src/shader.rs
  - .github/dependabot.yml
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/commands/properties.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/source_map.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/fine_cut.rs
  - handoff.md
  - docs/research/2026-12-17-film-language/capability-map.md
  - docs/research/2026-12-18-threads-metrics/README.md
  - .github/ci-rust.toml
  - .github/workflows/ci.yml
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/beat_map.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/editor.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/video_evidence.rs
  - README.md
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/lib.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: Geometry alone is used only when it is sufficient

The system SHALL use geometry alone only when both windows are complete, in the same space and version, with one unambiguous target, no occlusion or crop, and the question is only whether the picture continues. A semantic relation such as match cut, morph or reverse shot SHALL require a confirmed concept from the creative-intent vocabulary. The system SHALL NOT infer gaze, causality or audience understanding from geometry.

#### Scenario: A hard cut with a shared shape is not a morph

- **GIVEN** concentric shapes with a colour change joined by a hard cut
- **THEN** the result is not reported as a morph

#### Scenario: A box is not a gaze

- **GIVEN** an interface box and no eye observation
- **THEN** gaze is absent unless both windows carry an observed gaze; the box is cited only as a focus


<!-- @trace
source: visual-continuity-planning
updated: 2026-12-18
code:
  - src/crates/concat-core/src/shader.rs
  - .github/dependabot.yml
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/commands/properties.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/source_map.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/fine_cut.rs
  - handoff.md
  - docs/research/2026-12-17-film-language/capability-map.md
  - docs/research/2026-12-18-threads-metrics/README.md
  - .github/ci-rust.toml
  - .github/workflows/ci.yml
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/beat_map.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/editor.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/video_evidence.rs
  - README.md
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/lib.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: Alternatives are bounded and never move the cut

The system SHALL offer the original cut and, within a fixed search bound, alternatives with their cost and the same five dimensions, each Missing(NotObserved) where the shifted boundary was never observed. It SHALL NOT move the actual cut, SHALL NOT propose an alternative that loses a unique operation or a consent screen, and SHALL keep the original when no alternative is better.

#### Scenario: No better alternative keeps the original

- **GIVEN** an original cut and alternatives that all score worse
- **THEN** the original is kept and the alternatives are listed with their reasons

#### Scenario: An alternative that loses a unique operation is refused

- **GIVEN** an alternative that would cut a one-time action
- **THEN** it is refused with that reason


<!-- @trace
source: visual-continuity-planning
updated: 2026-12-18
code:
  - src/crates/concat-core/src/shader.rs
  - .github/dependabot.yml
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/commands/properties.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/source_map.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/fine_cut.rs
  - handoff.md
  - docs/research/2026-12-17-film-language/capability-map.md
  - docs/research/2026-12-18-threads-metrics/README.md
  - .github/ci-rust.toml
  - .github/workflows/ci.yml
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/beat_map.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/editor.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/video_evidence.rs
  - README.md
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/lib.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: The same windows give the same candidates

The system SHALL be deterministic for the same evidence, concept and time base. A changed input SHALL give a recomputed answer or a refusal, never the earlier answer unchanged.

#### Scenario: An older answer is not reused

- **GIVEN** candidates made from an older evidence version
- **WHEN** the request is repeated against the current index
- **THEN** it is refused or recomputed

<!-- @trace
source: visual-continuity-planning
updated: 2026-12-18
code:
  - src/crates/concat-core/src/shader.rs
  - .github/dependabot.yml
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/commands/properties.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/source_map.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/fine_cut.rs
  - handoff.md
  - docs/research/2026-12-17-film-language/capability-map.md
  - docs/research/2026-12-18-threads-metrics/README.md
  - .github/ci-rust.toml
  - .github/workflows/ci.yml
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/beat_map.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/editor.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/video_evidence.rs
  - README.md
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/lib.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->