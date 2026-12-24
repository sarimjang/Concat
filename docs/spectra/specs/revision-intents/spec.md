# revision-intents Specification

## Purpose

Turn "change this one thing and leave the rest" into a checkable difference before anything is applied: one instance, an explicit preserved set, and a whole-batch refusal when the request cannot be trusted.

## Requirements

### Requirement: A revision names one instance, what changes and what is preserved

The system SHALL accept a parent candidate with its release identity and plan version, exactly one occurrence instance, the items to change and the items to preserve. A request missing any of these SHALL be refused. The system SHALL describe a semantic difference and SHALL NOT apply it.

#### Scenario: A missing preserved set is refused

- **GIVEN** a request with no preserved items
- **THEN** it is refused with that reason


<!-- @trace
source: scoped-creative-revisions
updated: 2026-12-19
code:
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - .github/dependabot.yml
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/beat_map.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/editor.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/render_checks/sound.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/social_diagnostics.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/design_constraints/tests.rs
  - README.md
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/commands/properties.rs
  - handoff.md
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-core/src/shader.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/commands/mod.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/revision_intents.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->

---
### Requirement: A repeated request has an empty difference

When the requested change already holds in the parent candidate, the system SHALL return an empty difference rather than applying it again.

#### Scenario: Asking twice

- **GIVEN** a candidate already showing the requested change
- **WHEN** the same request is made
- **THEN** the difference is empty


<!-- @trace
source: scoped-creative-revisions
updated: 2026-12-19
code:
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - .github/dependabot.yml
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/beat_map.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/editor.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/render_checks/sound.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/social_diagnostics.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/design_constraints/tests.rs
  - README.md
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/commands/properties.rs
  - handoff.md
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-core/src/shader.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/commands/mod.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/revision_intents.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->

---
### Requirement: Stale, mismatched, ambiguous or conflicting requests are refused whole

The system SHALL refuse the entire request, with no partial result, when the parent is stale, a version does not match, a name is ambiguous between instances, or two changes conflict.

#### Scenario: One bad item refuses the batch

- **GIVEN** two valid items and one whose version does not match
- **THEN** nothing is returned as changed

#### Scenario: An ambiguous name is not the first match

- **GIVEN** two instances named Title
- **THEN** the request is refused as ambiguous, in either input order


<!-- @trace
source: scoped-creative-revisions
updated: 2026-12-19
code:
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - .github/dependabot.yml
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/beat_map.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/editor.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/render_checks/sound.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/social_diagnostics.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/design_constraints/tests.rs
  - README.md
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/commands/properties.rs
  - handoff.md
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-core/src/shader.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/commands/mod.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/revision_intents.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->

---
### Requirement: Preserved items do not change

The system SHALL refuse a request whose change would alter a preserved item, naming that item. It SHALL list only the dependencies affected by the change and SHALL mark unspecified, unaffected items as unchanged.

#### Scenario: A change that moves a preserved caption

- **GIVEN** a preserved caption and a change that would move it
- **THEN** the request is refused and the caption is named

##### Example: Light does not move the cut

- **GIVEN** a preserved cut at 12.0 seconds and a change from cool to warm light
- **THEN** the cut stays at 12.0 seconds and only the light entries differ


<!-- @trace
source: scoped-creative-revisions
updated: 2026-12-19
code:
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - .github/dependabot.yml
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/beat_map.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/editor.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/render_checks/sound.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/social_diagnostics.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/design_constraints/tests.rs
  - README.md
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/commands/properties.rs
  - handoff.md
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-core/src/shader.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/commands/mod.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/revision_intents.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->

---
### Requirement: An unauthorised instance is not disclosed

The system SHALL return Unavailable for an instance the caller is not allowed to see, without its key or name, identically whether or not it exists elsewhere.

#### Scenario: Hidden instance

- **GIVEN** an instance outside this scope
- **THEN** the only answer is Unavailable


<!-- @trace
source: scoped-creative-revisions
updated: 2026-12-19
code:
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - .github/dependabot.yml
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/beat_map.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/editor.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/render_checks/sound.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/social_diagnostics.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/design_constraints/tests.rs
  - README.md
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/commands/properties.rs
  - handoff.md
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-core/src/shader.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/commands/mod.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/revision_intents.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->

---
### Requirement: The same request gives the same difference

The system SHALL be deterministic for the same parent, items and versions. Changed input SHALL give a recomputed difference or a refusal, never the earlier one unchanged.

#### Scenario: A changed parent is recomputed

- **GIVEN** a difference for one parent version
- **WHEN** the parent version changes
- **THEN** it is recomputed or refused

<!-- @trace
source: scoped-creative-revisions
updated: 2026-12-19
code:
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - .github/dependabot.yml
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/beat_map.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/editor.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/render_checks/sound.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/social_diagnostics.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/design_constraints/tests.rs
  - README.md
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/commands/properties.rs
  - handoff.md
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-core/src/shader.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/commands/mod.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/revision_intents.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->