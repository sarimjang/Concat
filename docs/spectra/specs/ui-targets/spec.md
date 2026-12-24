# ui-targets Specification

## Purpose

Give interface elements a stable, evidence-based identity and an explicit visibility interval, so later work can say which target it means, when it can be seen, and when it cannot be told - without inventing an observation or leaking one that is not authorised.

## Requirements

### Requirement: Identity rests on more than one observation

The system SHALL identify a target from the observed text, shape proportion, relative position and agreement across adjacent frames, with a confidence and the evidence it used. It SHALL NOT treat one OCR string, a file name or a position alone as identity.

#### Scenario: Same shape, changed text is a conflict

- **GIVEN** a target whose outline is unchanged and whose text differs entirely
- **THEN** the result is Conflict with both readings, not a silent new or same target


<!-- @trace
source: ui-target-identity
updated: 2026-12-19
code:
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-core/src/shader.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/source_map.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/commands/properties.rs
  - README.md
  - src/crates/concat-project/src/operation_cues/tests.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/commands/clips.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-host/src/projects.rs
  - handoff.md
  - .github/workflows/ci.yml
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/model.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/commands/mod.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/editor.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/fine_cut.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/rust-toolchain.toml
  - src/crates/concat-core/src/frame.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/operation_cues.rs
  - .github/ci-rust.toml
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: Visibility is a half-open interval

The system SHALL report each target's visibility as half-open intervals `[start, end)`. A target that is occluded or leaves the frame SHALL end its interval, and no interval SHALL bridge a gap.

#### Scenario: Leaving and returning is two intervals

- **GIVEN** a target visible at [2, 4) and again at [8, 10)
- **THEN** it has two intervals and not one from 2 to 10

##### Example: Two visits

- **GIVEN** visible [2, 4) and [8, 10)
- **WHEN** the target is summarised
- **THEN** the intervals are exactly [2, 4) and [8, 10)


<!-- @trace
source: ui-target-identity
updated: 2026-12-19
code:
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-core/src/shader.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/source_map.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/commands/properties.rs
  - README.md
  - src/crates/concat-project/src/operation_cues/tests.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/commands/clips.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-host/src/projects.rs
  - handoff.md
  - .github/workflows/ci.yml
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/model.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/commands/mod.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/editor.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/fine_cut.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/rust-toolchain.toml
  - src/crates/concat-core/src/frame.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/operation_cues.rs
  - .github/ci-rust.toml
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: Ambiguity is refused, not resolved by order

When several visible targets share a name, the system SHALL return every candidate key and SHALL NOT choose the first one. The answer SHALL NOT depend on input order.

#### Scenario: Two buttons with one name

- **GIVEN** targets 7 and 8 both named Save
- **WHEN** Save is asked for
- **THEN** the result is Ambiguous with both 7 and 8, in either input order


<!-- @trace
source: ui-target-identity
updated: 2026-12-19
code:
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-core/src/shader.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/source_map.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/commands/properties.rs
  - README.md
  - src/crates/concat-project/src/operation_cues/tests.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/commands/clips.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-host/src/projects.rs
  - handoff.md
  - .github/workflows/ci.yml
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/model.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/commands/mod.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/editor.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/fine_cut.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/rust-toolchain.toml
  - src/crates/concat-core/src/frame.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/operation_cues.rs
  - .github/ci-rust.toml
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: An unauthorised target is not disclosed

The system SHALL return Unavailable for a target the caller is not allowed to see, without its key, text or position, and identically whether or not it exists elsewhere.

#### Scenario: A hidden target says nothing

- **GIVEN** a target that is not visible in this scope
- **THEN** the only answer is Unavailable


<!-- @trace
source: ui-target-identity
updated: 2026-12-19
code:
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-core/src/shader.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/source_map.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/commands/properties.rs
  - README.md
  - src/crates/concat-project/src/operation_cues/tests.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/commands/clips.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-host/src/projects.rs
  - handoff.md
  - .github/workflows/ci.yml
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/model.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/commands/mod.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/editor.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/fine_cut.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/rust-toolchain.toml
  - src/crates/concat-core/src/frame.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/operation_cues.rs
  - .github/ci-rust.toml
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: The same observations give the same targets

The system SHALL be deterministic for the same evidence version. Changed evidence SHALL give recomputed targets or a refusal, never the earlier answer unchanged.

#### Scenario: An old answer is not reused

- **GIVEN** targets made from an older evidence version
- **WHEN** they are requested against the current index
- **THEN** they are refused or recomputed

<!-- @trace
source: ui-target-identity
updated: 2026-12-19
code:
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-core/src/shader.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/source_map.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/commands/properties.rs
  - README.md
  - src/crates/concat-project/src/operation_cues/tests.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/commands/clips.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-host/src/projects.rs
  - handoff.md
  - .github/workflows/ci.yml
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/model.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/commands/mod.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/editor.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/fine_cut.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/rust-toolchain.toml
  - src/crates/concat-core/src/frame.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/operation_cues.rs
  - .github/ci-rust.toml
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->