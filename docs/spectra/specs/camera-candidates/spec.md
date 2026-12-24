# camera-candidates Specification

## Purpose

Plan how the camera could move, or stay still, for a shot that already has identified targets and a chosen strategy - without pretending a flat picture can be orbited, and without ever reporting a camera move that did not happen.

## Requirements

### Requirement: Source motion and added camera motion are separate

Every candidate SHALL report the motion already in the source and the motion the plan would add, separately, and SHALL name its kind: locked, follow, push-in, pull-out, pan, hold or return. A locked camera SHALL report exactly zero camera displacement and describe only the subject's movement in the frame. A push-in SHALL be marked digital, optical or dolly, and a flat enlargement SHALL never carry a dolly mark.

#### Scenario: A locked camera with a moving subject

- **GIVEN** a locked camera and a subject that moves 10 pixels
- **THEN** the camera displacement is 0 and the subject displacement is 10 pixels

##### Example: Locked, not orbiting

- **GIVEN** a locked camera and a subject circling another one
- **WHEN** the shot is planned
- **THEN** camera displacement is 0 and only the subject's positions are reported

#### Scenario: A digital push-in is not a dolly

- **GIVEN** a flat picture with no depth layers
- **WHEN** a push-in is planned
- **THEN** it is marked digital and never dolly


<!-- @trace
source: virtual-camera-planning
updated: 2026-12-19
code:
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/render_checks.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/editor.rs
  - README.md
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/ui_targets.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/soundtrack_assets.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/design_constraints.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-host/src/projects.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - handoff.md
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/editing_profile.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - .github/workflows/ci.yml
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/doc.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/continuity_candidates.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/commands/clips.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/beat_cuts.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: Flat material is never presented as a true orbit

With only two-dimensional layers the system SHALL describe an orbit as planar displacement or a perspective approximation, and SHALL refuse or offer a static composition when the layers are not enough. It SHALL NOT invent refractions or missing viewpoints.

#### Scenario: Too few layers is refused

- **GIVEN** a single pre-composited picture
- **WHEN** an orbit is requested
- **THEN** the result is a refusal naming the missing layers or a static composition, never an orbit


<!-- @trace
source: virtual-camera-planning
updated: 2026-12-19
code:
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/render_checks.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/editor.rs
  - README.md
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/ui_targets.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/soundtrack_assets.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/design_constraints.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-host/src/projects.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - handoff.md
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/editing_profile.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - .github/workflows/ci.yml
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/doc.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/continuity_candidates.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/commands/clips.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/beat_cuts.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: Only identified, visible and authorised targets are used

The system SHALL consume the target identity and half-open visibility from the interface-target index and SHALL NOT relocate or re-mask it. An ambiguous target SHALL fall back to an approved safe composition or stop; an unauthorised target SHALL NOT be returned, and its answer SHALL be the same as for one that does not exist.

#### Scenario: A lost target falls back

- **GIVEN** a target that is no longer visible
- **THEN** the plan falls back to a safe composition or stops

#### Scenario: An unauthorised target is not returned

- **GIVEN** a target the caller is not allowed to see
- **THEN** the only answer is Unavailable


<!-- @trace
source: virtual-camera-planning
updated: 2026-12-19
code:
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/render_checks.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/editor.rs
  - README.md
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/ui_targets.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/soundtrack_assets.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/design_constraints.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-host/src/projects.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - handoff.md
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/editing_profile.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - .github/workflows/ci.yml
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/doc.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/continuity_candidates.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/commands/clips.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/beat_cuts.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: Required context is kept or the candidate is refused

The system SHALL keep every consent option, masked content and the context needed for the target to be understood across aspect ratios, crops, flips, speed changes and captions. When it cannot, it SHALL refuse rather than push in, crop or cover.

#### Scenario: A consent option would be covered

- **GIVEN** a push-in that would cover one consent option
- **THEN** it is refused with that reason

##### Example: 4:3 in a 16:9 frame

- **GIVEN** 4:3 media fitted in a 16:9 frame and a target near the edge
- **WHEN** the push-in would crop the target's context
- **THEN** it is refused


<!-- @trace
source: virtual-camera-planning
updated: 2026-12-19
code:
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/render_checks.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/editor.rs
  - README.md
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/ui_targets.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/soundtrack_assets.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/design_constraints.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-host/src/projects.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - handoff.md
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/editing_profile.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - .github/workflows/ci.yml
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/doc.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/continuity_candidates.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/commands/clips.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/beat_cuts.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: Planning is bounded and deterministic

The system SHALL plan only candidates, SHALL report its resolution cap and cost, SHALL bound the number of candidates, and SHALL give the same result for the same input.

#### Scenario: A replay is the same

- **GIVEN** a request
- **WHEN** it is made twice
- **THEN** both results are equal

<!-- @trace
source: virtual-camera-planning
updated: 2026-12-19
code:
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/render_checks.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/editor.rs
  - README.md
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/ui_targets.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/soundtrack_assets.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/design_constraints.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-host/src/projects.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - handoff.md
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/editing_profile.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - .github/workflows/ci.yml
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/doc.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/continuity_candidates.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/commands/clips.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/beat_cuts.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->