# edit-plans Specification

## Purpose

Turn diagnosed evidence and a chosen strategy into a plan a person can read and compare before anything is applied. A plan says what each shot shows, why, what else was possible and what was refused, and it never writes to a project.

## Requirements

### Requirement: A plan is read-only and cites the evidence of every shot

The system SHALL produce an `EditPlan` from the supplied profile, evidence index, diagnostics and comparison without writing to a project, creating an isolated version, previewing or exporting. Each shot SHALL record its occurrence, source and timeline spans in the caller's clock, an optional focus, a motion guide, dwell, transition, the diagnostics it rests on, whether the composition is locked, and its provenance.

#### Scenario: Two openings from the same evidence

- **GIVEN** evidence that includes a first result and the steps that lead to it
- **WHEN** a plan is made
- **THEN** both the original-order and result-first plans are returned with the same set of steps in a different order, and no project is changed

##### Example: One result, two orders

- **GIVEN** spans [12, 15), [15, 18) carrying a first result and [18, 20)
- **WHEN** plans are made
- **THEN** both plans carry the same steps in different orders and the result-first plan's first shot cites FirstResult

#### Scenario: Result first needs result evidence

- **WHEN** no first result is evidenced
- **THEN** the result-first opening is refused with its reason and only the original-order plan is returned, never an invented result

##### Example: No result, no result-first plan

- **GIVEN** spans [12, 15) and [15, 17) with no first result
- **WHEN** planning
- **THEN** only the original-order plan is returned and the result-first opening is MissingResult


<!-- @trace
source: director-edit-plan
updated: 2026-12-18
code:
  - src/rust-toolchain.toml
  - src/crates/concat-core/src/frame.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - handoff.md
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/commands/mod.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/commands/clips.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/beat_map.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/edit_plans.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/commands/properties.rs
  - README.md
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/video_evidence.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/render_checks.rs
  - .github/ci-rust.toml
  - docs/research/2026-12-17-film-language/README.md
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: Never infer what the evidence does not say

The system SHALL NOT treat silence as permission to delete or speed up, SHALL NOT derive causality from order, SHALL NOT derive gaze from a box, geometry or occlusion, and SHALL NOT present a text claim as a measurement. A field with no observation SHALL be absent rather than zero or a default.

#### Scenario: A silent operation stays protected

- **GIVEN** a three-second silent stretch that shows an operation
- **WHEN** planning a speed-up
- **THEN** the shot is protected and kept at its pace, not sped up

#### Scenario: A box is a focus, not a gaze

- **GIVEN** an interface box at (10, 20) on one frame
- **WHEN** the shot is planned
- **THEN** the focus is that target and no gaze field is set

#### Scenario: A claim is not a measurement

- **GIVEN** a post that says the problem is fixed and no video evidence of the fix
- **WHEN** the post is turned into a storyboard
- **THEN** the sentence is in the claims, the evidence is empty, and the fix is listed as a missing shot


<!-- @trace
source: director-edit-plan
updated: 2026-12-18
code:
  - src/rust-toolchain.toml
  - src/crates/concat-core/src/frame.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - handoff.md
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/commands/mod.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/commands/clips.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/beat_map.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/edit_plans.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/commands/properties.rs
  - README.md
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/video_evidence.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/render_checks.rs
  - .github/ci-rust.toml
  - docs/research/2026-12-17-film-language/README.md
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: Refuse the whole plan when evidence is incomplete

The system SHALL refuse the entire plan when a step crosses occurrences, lies outside its clip, is reversed, uses a version or catalog other than the one supplied, or needs a critical step that is missing. It SHALL NOT return a partial plan, fill an endpoint or join unrelated observations.

#### Scenario: One bad step refuses everything

- **GIVEN** two valid steps and one step whose span ends after its clip
- **WHEN** the plan is checked
- **THEN** the plan is refused and no steps are returned

#### Scenario: Stale evidence is not reused

- **GIVEN** a comparison made against an older evidence version
- **WHEN** planning against the current index
- **THEN** the plan is refused rather than mixing the two


<!-- @trace
source: director-edit-plan
updated: 2026-12-18
code:
  - src/rust-toolchain.toml
  - src/crates/concat-core/src/frame.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - handoff.md
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/commands/mod.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/commands/clips.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/beat_map.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/edit_plans.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/commands/properties.rs
  - README.md
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/video_evidence.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/render_checks.rs
  - .github/ci-rust.toml
  - docs/research/2026-12-17-film-language/README.md
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: Alternatives survive with their verdicts

The system SHALL keep every alternative cut that was weighed, including refused and no-effect ones, with the reason it was not chosen. A refused alternative SHALL NOT become a required step.

#### Scenario: A vetoed alternative is still listed

- **GIVEN** an alternative named Tighten that the fine-cut veto refuses for overlapping a word
- **WHEN** the plan is returned
- **THEN** Tighten is listed with its veto and is absent from the required steps


<!-- @trace
source: director-edit-plan
updated: 2026-12-18
code:
  - src/rust-toolchain.toml
  - src/crates/concat-core/src/frame.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - handoff.md
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/commands/mod.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/commands/clips.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/beat_map.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/edit_plans.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/commands/properties.rs
  - README.md
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/video_evidence.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/render_checks.rs
  - .github/ci-rust.toml
  - docs/research/2026-12-17-film-language/README.md
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: The same evidence gives the same plan

The system SHALL be deterministic for the same inputs. When any cited evidence changes, the plan SHALL change or be refused; a previous plan SHALL NOT be returned as current.

#### Scenario: A changed span changes the answer

- **GIVEN** a plan made from an index whose only span ends at 18.0 seconds
- **WHEN** the same request is made after that span ends at 17.999 seconds
- **THEN** the plan is different or refused, and never the earlier plan unchanged

<!-- @trace
source: director-edit-plan
updated: 2026-12-18
code:
  - src/rust-toolchain.toml
  - src/crates/concat-core/src/frame.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - handoff.md
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/commands/mod.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/commands/clips.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/beat_map.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/edit_plans.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/commands/properties.rs
  - README.md
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/video_evidence.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/render_checks.rs
  - .github/ci-rust.toml
  - docs/research/2026-12-17-film-language/README.md
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->