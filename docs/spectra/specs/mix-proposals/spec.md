# mix-proposals Specification

## Purpose

Plan how speech stays clear over music, how cues land on what is seen, and how loud the result is allowed to be - as reviewable candidates that cite measurements and refuse when the material cannot support them.

## Requirements

### Requirement: Speech is protected and never ducked

The system SHALL identify speech from the evidence index's per-channel speech flags and SHALL treat an unknown channel as incomplete coverage, never as silence. It SHALL NOT apply ducking, compression or gain to a speech part, and SHALL refuse a proposal that would. It SHALL NOT infer speech from weak transients.

#### Scenario: Pure narration has no music to duck

- **GIVEN** speech and no independent music
- **THEN** no music-gain candidate is produced

#### Scenario: Ducking leaves the speech samples unchanged

- **GIVEN** speech at [2, 4) and an independent music part
- **WHEN** ducking is proposed
- **THEN** every speech sample is unchanged, the gain falls before 2, returns after 4 and never goes below the declared floor


<!-- @trace
source: audio-direction-planning
updated: 2026-12-19
code:
  - handoff.md
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - README.md
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - .github/ci-rust.toml
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/design_constraints/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/lib.rs
  - .github/dependabot.yml
  - .github/workflows/mobile.yml
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/model.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/rust-toolchain.toml
  - .github/workflows/build-app.yml
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: Only an independent music part is ducked, and only with rights

The system SHALL propose music gain, attack, release, a minimum gain and fades only for an independent music part. It SHALL return a limitation, not a duck, when only one mixed track exists, and SHALL refuse music with no source or rights.

#### Scenario: A mixed track is a limitation

- **GIVEN** one mixed stereo track
- **THEN** the result is a limitation and no duck is proposed

#### Scenario: Music with no rights is refused

- **GIVEN** a music part with no source or rights
- **THEN** it is refused with that reason


<!-- @trace
source: audio-direction-planning
updated: 2026-12-19
code:
  - handoff.md
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - README.md
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - .github/ci-rust.toml
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/design_constraints/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/lib.rs
  - .github/dependabot.yml
  - .github/workflows/mobile.yml
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/model.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/rust-toolchain.toml
  - .github/workflows/build-app.yml
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: Cues land on what is seen

The system SHALL place each cue at the visible operation or event it belongs to, with a fade in and out and a tail, and SHALL classify every candidate as score, operation sound, ambience or effect, keeping its time domain (timeline seconds) and confidence; the source is the caller's cue list.

#### Scenario: A cue one frame off names the place

- **GIVEN** an operation at one timeline position
- **WHEN** the cue is one frame away
- **THEN** the result points at the cue and the operation and says they differ


<!-- @trace
source: audio-direction-planning
updated: 2026-12-19
code:
  - handoff.md
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - README.md
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - .github/ci-rust.toml
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/design_constraints/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/lib.rs
  - .github/dependabot.yml
  - .github/workflows/mobile.yml
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/model.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/rust-toolchain.toml
  - .github/workflows/build-app.yml
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: Loudness and peak are checked against the actual measurement

The system SHALL check a proposal against the plan's LUFS range and true-peak ceiling using the render report's measured values. A missing measurement SHALL be reported as unmeasured, never matched or zero. A proposal outside the range or above the ceiling SHALL be refused.

#### Scenario: No measurement is unmeasured

- **GIVEN** no render report
- **THEN** loudness and peak are Unmeasured, not Matched

#### Scenario: Above the ceiling is refused

- **GIVEN** a measured true peak above the plan's ceiling
- **THEN** the proposal is refused

#### Scenario: A foreign meter is not adopted

- **GIVEN** a meter identity that is not the report's
- **THEN** it is Unmeasured and the foreign value is not used


<!-- @trace
source: audio-direction-planning
updated: 2026-12-19
code:
  - handoff.md
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - README.md
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - .github/ci-rust.toml
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/design_constraints/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/lib.rs
  - .github/dependabot.yml
  - .github/workflows/mobile.yml
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/model.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/rust-toolchain.toml
  - .github/workflows/build-app.yml
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: Only candidates are returned, deterministically

The system SHALL return candidates, reasons and limitations only, never an applied edit or a written timeline. The same inputs SHALL give the same result; changed measurements or evidence SHALL recompute or refuse.

#### Scenario: A replay is the same

- **GIVEN** a request
- **WHEN** it is made twice
- **THEN** both results are equal

<!-- @trace
source: audio-direction-planning
updated: 2026-12-19
code:
  - handoff.md
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - README.md
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - .github/ci-rust.toml
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/design_constraints/tests.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/lib.rs
  - .github/dependabot.yml
  - .github/workflows/mobile.yml
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/model.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/rust-toolchain.toml
  - .github/workflows/build-app.yml
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->