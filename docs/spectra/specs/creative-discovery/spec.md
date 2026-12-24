# creative-discovery Specification

## Purpose

Let an agent find out what it can do here, with these permissions and this build, without loading the project or being told about capabilities that are not there. What it costs is measured, not promised.

## Requirements

### Requirement: One contract, only what is allowed

The system SHALL serve one read-only query contract to both the API and MCP, SHALL return only capabilities the current build and permissions allow, each with its support level and the roles it still needs, and SHALL NOT return the whole project.

#### Scenario: An unsupported term is named, not invented

- **GIVEN** a term no reviewed owner defines
- **THEN** the answer is Unsupported with a reason and no made-up capability

#### Scenario: An unauthorised target is unavailable

- **GIVEN** a target the caller is not allowed to see
- **THEN** the answer is Unavailable, the same as for one that does not exist


<!-- @trace
source: agent-creative-discovery
updated: 2026-12-20
code:
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/variant_sets.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/creative_discovery/tests.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/experiment_plans.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-project/src/design_constraints.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - README.md
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-project/src/release_metrics.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - src/rust-toolchain.toml
  - docs/research/2026-12-16-editing-contracts/README.md
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/evidence_splits.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/creative_discovery.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/experiment_plans/tests.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/data_governance.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/metric_history/tests.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/fine_cut.rs
  - .github/workflows/ci.yml
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/import_records.rs
  - src/crates/concat-project/src/doc.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - handoff.md
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/import_records/tests.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/release_metrics/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/metric_history.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/editing_recipes.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->

---
### Requirement: No second catalogue or apply path

The system SHALL consult the existing owners for meaning and recipes, SHALL NOT keep a duplicate capability catalogue, and SHALL NOT apply anything.

#### Scenario: Only a description comes back

- **GIVEN** a valid request
- **THEN** the answer holds descriptions and no edit is applied


<!-- @trace
source: agent-creative-discovery
updated: 2026-12-20
code:
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/variant_sets.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/creative_discovery/tests.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/experiment_plans.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-project/src/design_constraints.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - README.md
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-project/src/release_metrics.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - src/rust-toolchain.toml
  - docs/research/2026-12-16-editing-contracts/README.md
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/evidence_splits.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/creative_discovery.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/experiment_plans/tests.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/data_governance.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/metric_history/tests.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/fine_cut.rs
  - .github/workflows/ci.yml
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/import_records.rs
  - src/crates/concat-project/src/doc.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - handoff.md
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/import_records/tests.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/release_metrics/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/metric_history.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/editing_recipes.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->

---
### Requirement: Compact by default, complete when paged

The system SHALL answer briefly by default and in more detail on request, SHALL page with a continuation, and SHALL NOT truncate a blocking reason. An oversized query SHALL be refused or paged, never silently cut.

#### Scenario: A block survives paging

- **GIVEN** a query whose answer is paged and one item is blocked
- **THEN** the block and its reason appear in the page that holds it


<!-- @trace
source: agent-creative-discovery
updated: 2026-12-20
code:
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/variant_sets.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/creative_discovery/tests.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/experiment_plans.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-project/src/design_constraints.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - README.md
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-project/src/release_metrics.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - src/rust-toolchain.toml
  - docs/research/2026-12-16-editing-contracts/README.md
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/evidence_splits.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/creative_discovery.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/experiment_plans/tests.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/data_governance.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/metric_history/tests.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/fine_cut.rs
  - .github/workflows/ci.yml
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/import_records.rs
  - src/crates/concat-project/src/doc.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - handoff.md
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/import_records/tests.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/release_metrics/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/metric_history.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/editing_recipes.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->

---
### Requirement: Versions and identities are checked

The system SHALL refuse a stale tool version or an identifier from an older version rather than answer from it.

#### Scenario: An old version is refused

- **GIVEN** an old tool version
- **THEN** the query is refused with that reason


<!-- @trace
source: agent-creative-discovery
updated: 2026-12-20
code:
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/variant_sets.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/creative_discovery/tests.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/experiment_plans.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-project/src/design_constraints.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - README.md
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-project/src/release_metrics.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - src/rust-toolchain.toml
  - docs/research/2026-12-16-editing-contracts/README.md
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/evidence_splits.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/creative_discovery.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/experiment_plans/tests.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/data_governance.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/metric_history/tests.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/fine_cut.rs
  - .github/workflows/ci.yml
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/import_records.rs
  - src/crates/concat-project/src/doc.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - handoff.md
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/import_records/tests.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/release_metrics/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/metric_history.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/editing_recipes.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->

---
### Requirement: Cost is recorded, not claimed

The system SHALL record the cold-start cost as numbers for tokens, round trips and first acceptable result, without requiring another model, and SHALL NOT claim a saving without a paired measurement.

#### Scenario: A cost record has numbers

- **GIVEN** a finished query
- **THEN** the record holds its token and round-trip counts and no percentage saving

#### Scenario: A locked composition still binds an intent

- **GIVEN** visible group 7, centre 8 and title 9
- **WHEN** group 7 orbits 8 on the composition surface with the camera locked and 9 preserved
- **THEN** the answer is the Orbit intent with those roles or a reason, never the project

<!-- @trace
source: agent-creative-discovery
updated: 2026-12-20
code:
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/variant_sets.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/creative_discovery/tests.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - .github/dependabot.yml
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-project/src/experiment_plans.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-project/src/design_constraints.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - README.md
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-project/src/release_metrics.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - src/rust-toolchain.toml
  - docs/research/2026-12-16-editing-contracts/README.md
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/evidence_splits.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/creative_discovery.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/experiment_plans/tests.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/data_governance.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/metric_history/tests.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/fine_cut.rs
  - .github/workflows/ci.yml
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/import_records.rs
  - src/crates/concat-project/src/doc.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - handoff.md
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/import_records/tests.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/release_metrics/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/metric_history.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/editing_recipes.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->