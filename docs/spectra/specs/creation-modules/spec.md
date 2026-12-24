# creation-modules Specification

## Purpose

Define strict, typed, version-pinned module structures and safe standalone packages that agents can create and compose without flattening them into clips. M1 provides authoring validity, not rendering or Project instance support.

## Requirements

### Requirement: Strict canonical module definitions
Definitions SHALL retain stable unique node/port identities, explicit typed parameter bindings/defaults, ordered outputs and pinned compound references under supported schema/node versions. The server SHALL reject duplicate JSON keys, unknown fields, invalid values and dangling or incompatible bindings without dropping or tidying data. Parameter constraints SHALL include required numeric domain/ranges and target compatibility, with defaults and all bindings validated; a parameter reference's declared domain SHALL be a subset of its target constraints after compound substitution. Positive integral surface dimensions SHALL not be inferred from Scalar(px) alone. Canonical digest SHALL preserve semantic array order while normalizing unordered map order and excluding private locators, ACLs and transient handles.

#### Scenario: Parameter constraints survive composition
- **WHEN** a Tile surface width parameter is given 0, 1.5, or a broader nonintegral declared domain
- **THEN** validation SHALL refuse it even if its default is valid; valid integral values SHALL still obey the configured dimension bounds

#### Scenario: Canonical identity
- **WHEN** object-key order alone changes
- **THEN** definitionDigest SHALL remain equal, while changing ordered outputs SHALL change the digest

##### Example: Whole-graph refusal
- **GIVEN** a rectangle graph whose width expects positive px
- **WHEN** width is a negative value or a binding supplies fraction without conversion
- **THEN** the entire transformation/publication SHALL be refused and the original snapshot SHALL remain unchanged


<!-- @trace
source: creation-module-kernel
updated: 2026-12-22
code:
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/import_records.rs
  - src/crates/concat-project/src/modules/tests.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat/src/lib.rs
  - src/crates/concat-server/src/hub.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-server/src/json.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-project/src/experiment_plans.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - src/crates/concat-host/src/module_store/tests.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-api/build.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/creative_discovery/tests.rs
  - src/crates/concat-project/src/outcome_reviews/tests.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/modules.rs
  - src/crates/concat/src/studio.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-api/src/contract.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat/src/panes/settings.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-server/src/identity.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/variant_sets.rs
  - src/crates/concat-project/src/creative_discovery.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-api/src/message.rs
  - src/crates/concat-mcp/src/summary.rs
  - src/crates/concat-project/src/authority.rs
  - src/crates/concat-project/src/data_governance.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-host/src/module_store.rs
  - handoff.md
  - src/crates/concat-host/src/lib.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-host/src/session.rs
  - src/crates/concat-project/src/evidence_splits.rs
  - src/crates/concat-project/src/ui_targets.rs
  - .github/dependabot.yml
  - src/crates/concat-api/src/lib.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-api/src/mask_track.rs
  - README.md
  - src/crates/concat-host/src/module_workspace.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/experiment_plans/tests.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat/src/host.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat/src/studio/authority_bridge.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-host/src/bridge.rs
  - src/crates/concat-project/src/commands/audio.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-mcp/src/tools.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/release_metrics.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/source_map.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/commands/tracks.rs
  - src/crates/concat-project/src/import_records/tests.rs
  - src/crates/concat-project/src/outcome_reviews.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-server/src/grpc.rs
  - src/crates/concat-api/src/jev.rs
  - src/crates/concat-host/src/identity.rs
  - src/crates/concat/src/studio/edit.rs
  - .github/ci-rust.toml
  - src/crates/concat-host/src/module_workspace/tests.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/metric_history/tests.rs
  - src/crates/concat-project/src/release_metrics/tests.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src-mcp-trim/
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-api/src/search.rs
  - src/crates/concat-project/src/commands/clips.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/metric_history.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/commands/timelines.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat/build.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-mcp/src/schema.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/request_identity.rs
  - src/crates/concat-server/src/lib.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/editing_recipes.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: Registered compound authoring and bounded closure
A trusted finite registry SHALL describe the M1 literal/parameter/surface/rectangle/ordered-composite/CompoundCall signatures and distinguish authorable from executable. Validation SHALL check all nodes and pinned transitive closure, with actual cycle detection distinct from depth and expanded-occurrence limits. Shared dependency DAGs SHALL not be classified as cycles. Surface identities SHALL be qualified by root graph/definition identity, stable call-node path and local surfaceId, with parameters substituted per call. Matching local IDs in repeated calls SHALL not make distinct child surfaces interchangeable.

#### Scenario: Previously unshipped composition
- **WHEN** an author creates Tile from generic rectangle and parameter operations, composes two pinned Tiles in Pair, then references Pair in a third compound
- **THEN** all graphs, explicit placements, typed interfaces and exact dependencies SHALL survive package round-trip without generating clips or requiring a recipe ID

##### Example: Explicit child placement
- **GIVEN** Tile has a 100 by 100 composition-surface and Pair has a 240 by 100 surface
- **WHEN** Pair connects two Tile Pictures at x=0 and x=120 through ordered-composite placement
- **THEN** the authoring graph SHALL preserve both distinct child surfaces and ordered placements without implicit fit

#### Scenario: Repeated definition has distinct surfaces
- **WHEN** two calls to the same Tile digest have different call paths and dimensions
- **THEN** their surface identities SHALL remain distinct; a cross-child connection without an explicit compatible placement/conversion SHALL fail

#### Scenario: Expansion is not uniqueness
- **WHEN** a small set of shared definitions expands beyond a configured occurrence limit
- **THEN** validation SHALL return resourceLimit; an actual dependency back-edge SHALL instead return cycle


<!-- @trace
source: creation-module-kernel
updated: 2026-12-22
code:
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/import_records.rs
  - src/crates/concat-project/src/modules/tests.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat/src/lib.rs
  - src/crates/concat-server/src/hub.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-server/src/json.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-project/src/experiment_plans.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - src/crates/concat-host/src/module_store/tests.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-api/build.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/creative_discovery/tests.rs
  - src/crates/concat-project/src/outcome_reviews/tests.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/modules.rs
  - src/crates/concat/src/studio.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-api/src/contract.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat/src/panes/settings.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-server/src/identity.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/variant_sets.rs
  - src/crates/concat-project/src/creative_discovery.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-api/src/message.rs
  - src/crates/concat-mcp/src/summary.rs
  - src/crates/concat-project/src/authority.rs
  - src/crates/concat-project/src/data_governance.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-host/src/module_store.rs
  - handoff.md
  - src/crates/concat-host/src/lib.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-host/src/session.rs
  - src/crates/concat-project/src/evidence_splits.rs
  - src/crates/concat-project/src/ui_targets.rs
  - .github/dependabot.yml
  - src/crates/concat-api/src/lib.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-api/src/mask_track.rs
  - README.md
  - src/crates/concat-host/src/module_workspace.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/experiment_plans/tests.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat/src/host.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat/src/studio/authority_bridge.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-host/src/bridge.rs
  - src/crates/concat-project/src/commands/audio.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-mcp/src/tools.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/release_metrics.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/source_map.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/commands/tracks.rs
  - src/crates/concat-project/src/import_records/tests.rs
  - src/crates/concat-project/src/outcome_reviews.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-server/src/grpc.rs
  - src/crates/concat-api/src/jev.rs
  - src/crates/concat-host/src/identity.rs
  - src/crates/concat/src/studio/edit.rs
  - .github/ci-rust.toml
  - src/crates/concat-host/src/module_workspace/tests.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/metric_history/tests.rs
  - src/crates/concat-project/src/release_metrics/tests.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src-mcp-trim/
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-api/src/search.rs
  - src/crates/concat-project/src/commands/clips.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/metric_history.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/commands/timelines.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat/build.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-mcp/src/schema.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/request_identity.rs
  - src/crates/concat-server/src/lib.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/editing_recipes.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: Fixed resource identities and non-executable packages
Resources SHALL have blob identity, provenance and explicit packing permission; fonts SHALL additionally identify face selection and variations. Authorized local ingestion SHALL produce verified immutable bytes used by publication. Private locators SHALL not enter portable definitions. Packages SHALL admit only supported declarative records and regular supported resource blobs under finite parsing/expansion limits, refusing path traversal, links, devices or executable entries. Provenance URLs SHALL never be automatically dereferenced.

#### Scenario: Validation-to-publication replacement
- **WHEN** a resource path is replaced or its packing authorization changes after validation
- **THEN** publication SHALL use only the authorized verified snapshot or refuse; it SHALL not publish changed live-path bytes, fetch, generate or silently substitute

#### Scenario: Private digest probing
- **WHEN** a caller guesses a digest without read permission
- **THEN** content, private paths and cross-ACL existence information SHALL not be returned


<!-- @trace
source: creation-module-kernel
updated: 2026-12-22
code:
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/import_records.rs
  - src/crates/concat-project/src/modules/tests.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat/src/lib.rs
  - src/crates/concat-server/src/hub.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-server/src/json.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-project/src/experiment_plans.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - src/crates/concat-host/src/module_store/tests.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-api/build.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/creative_discovery/tests.rs
  - src/crates/concat-project/src/outcome_reviews/tests.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/modules.rs
  - src/crates/concat/src/studio.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-api/src/contract.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat/src/panes/settings.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-server/src/identity.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/variant_sets.rs
  - src/crates/concat-project/src/creative_discovery.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-api/src/message.rs
  - src/crates/concat-mcp/src/summary.rs
  - src/crates/concat-project/src/authority.rs
  - src/crates/concat-project/src/data_governance.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-host/src/module_store.rs
  - handoff.md
  - src/crates/concat-host/src/lib.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-host/src/session.rs
  - src/crates/concat-project/src/evidence_splits.rs
  - src/crates/concat-project/src/ui_targets.rs
  - .github/dependabot.yml
  - src/crates/concat-api/src/lib.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-api/src/mask_track.rs
  - README.md
  - src/crates/concat-host/src/module_workspace.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/experiment_plans/tests.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat/src/host.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat/src/studio/authority_bridge.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-host/src/bridge.rs
  - src/crates/concat-project/src/commands/audio.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-mcp/src/tools.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/release_metrics.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/source_map.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/commands/tracks.rs
  - src/crates/concat-project/src/import_records/tests.rs
  - src/crates/concat-project/src/outcome_reviews.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-server/src/grpc.rs
  - src/crates/concat-api/src/jev.rs
  - src/crates/concat-host/src/identity.rs
  - src/crates/concat/src/studio/edit.rs
  - .github/ci-rust.toml
  - src/crates/concat-host/src/module_workspace/tests.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/metric_history/tests.rs
  - src/crates/concat-project/src/release_metrics/tests.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src-mcp-trim/
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-api/src/search.rs
  - src/crates/concat-project/src/commands/clips.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/metric_history.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/commands/timelines.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat/build.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-mcp/src/schema.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/request_identity.rs
  - src/crates/concat-server/src/lib.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/editing_recipes.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: Standalone compatibility boundary
M1 SHALL version and validate standalone module packages independently of existing Project documents and SHALL not write module-bearing Projects or change legacy template/FillSlot behavior. Unsupported package versions or required features SHALL be refused whole. Discovery SHALL distinguish structural validation/publication from unavailable evaluation, preview and instance capabilities.

#### Scenario: Future capability is not claimed
- **WHEN** a caller discovers M1 capabilities or requests an unimplemented execution operation
- **THEN** no successful rendering or instance result SHALL be returned and the capability SHALL be identified as unsupported

<!-- @trace
source: creation-module-kernel
updated: 2026-12-22
code:
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/import_records.rs
  - src/crates/concat-project/src/modules/tests.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat/src/lib.rs
  - src/crates/concat-server/src/hub.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
  - src/crates/concat-server/src/json.rs
  - src/crates/concat-project/src/alternate_edits.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-project/src/experiment_plans.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - src/crates/concat-host/src/module_store/tests.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-api/build.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/creative_discovery/tests.rs
  - src/crates/concat-project/src/outcome_reviews/tests.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/modules.rs
  - src/crates/concat/src/studio.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-api/src/contract.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat/src/panes/settings.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-server/src/identity.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/variant_sets.rs
  - src/crates/concat-project/src/creative_discovery.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-api/src/message.rs
  - src/crates/concat-mcp/src/summary.rs
  - src/crates/concat-project/src/authority.rs
  - src/crates/concat-project/src/data_governance.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat-host/src/module_store.rs
  - handoff.md
  - src/crates/concat-host/src/lib.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-host/src/session.rs
  - src/crates/concat-project/src/evidence_splits.rs
  - src/crates/concat-project/src/ui_targets.rs
  - .github/dependabot.yml
  - src/crates/concat-api/src/lib.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-api/src/mask_track.rs
  - README.md
  - src/crates/concat-host/src/module_workspace.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/experiment_plans/tests.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat/src/host.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat/src/studio/authority_bridge.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-host/src/bridge.rs
  - src/crates/concat-project/src/commands/audio.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-mcp/src/tools.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/release_metrics.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/source_map.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/commands/tracks.rs
  - src/crates/concat-project/src/import_records/tests.rs
  - src/crates/concat-project/src/outcome_reviews.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-server/src/grpc.rs
  - src/crates/concat-api/src/jev.rs
  - src/crates/concat-host/src/identity.rs
  - src/crates/concat/src/studio/edit.rs
  - .github/ci-rust.toml
  - src/crates/concat-host/src/module_workspace/tests.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-project/src/metric_history/tests.rs
  - src/crates/concat-project/src/release_metrics/tests.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src-mcp-trim/
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-api/src/search.rs
  - src/crates/concat-project/src/commands/clips.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/metric_history.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/commands/timelines.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat/build.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-mcp/src/schema.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/request_identity.rs
  - src/crates/concat-server/src/lib.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/editing_recipes.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->