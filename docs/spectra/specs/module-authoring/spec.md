# module-authoring Specification

## Purpose

Provide generic, authorized creation of immutable module drafts and exact standalone publication through a bounded agent interface. Keep lifecycle and retry guarantees separate from future rendering and Project instance commits.

## Requirements

### Requirement: Generic private immutable authoring
The system SHALL support blank graph creation, node editing, typed connection, explicit parameter exposure/binding, output ordering and CompoundCall construction through generic operations. Draft handles SHALL bind caller, workspaceEpoch and graphDigest; transforms SHALL create new snapshots without changing the input. M1 SHALL not provide mutable working aliases. Empty drafts SHALL be permitted but not publishable. A bounded generic edit batch MAY contain transient incomplete staging states, but SHALL atomically validate its final graph before exposing a new snapshot; a nonempty final graph missing required bindings/outputs SHALL be rejected. Read/copy sharing SHALL require authorization and SHALL not expand resource or publication permissions.

#### Scenario: Incremental creation through an atomic batch
- **WHEN** a batch adds a rectangle, its required surface and bindings, and its ordered output
- **THEN** final validation SHALL expose one new valid snapshot; a batch leaving the rectangle unbound SHALL expose none and preserve the input draft

#### Scenario: Independent branches
- **WHEN** two authorized transforms start from the same immutable snapshot
- **THEN** both results SHALL remain independent and the original SHALL remain unchanged

#### Scenario: Unauthorized copied content
- **WHEN** a recipient may read/copy a draft but lacks permission to package a resource
- **THEN** copying SHALL not grant that publication permission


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
### Requirement: Exact atomic publication
Validation SHALL bind the exact graph, registry, closure and resource fingerprints. Publication SHALL recheck authorization, task/cancel state and these fingerprints, reserve capacities and expose definition/closure/resources/ACL/scoped label/minimal outcome at one store commit boundary. Readers SHALL follow only committed metadata. Matching label and digest SHALL not broaden ACL; a different digest SHALL return labelConflict. Published data SHALL not be automatically evicted or deleted by a later Project failure. Every transitive dependency definition SHALL have explicit packaging/redistribution authorization for the publication's target audience in addition to read/use permission, checked again at commit; the parent ACL SHALL not expand dependency permissions.

#### Scenario: Private dependency cannot be redistributed by a reader
- **WHEN** a caller can read/copy private Tile but lacks permission to distribute its definition to Pair's target audience
- **THEN** publishing Pair with Tile's closure SHALL fail without exposing or partially publishing that closure

#### Scenario: Changed validated graph
- **WHEN** draft A is validated but transformed draft B is supplied for publish with A's validation identity
- **THEN** publication SHALL fail without exposing B

#### Scenario: Recoverable store failure
- **WHEN** a failure is injected before the visible commit record is installed
- **THEN** no partial publication SHALL become readable and unreachable staging SHALL remain bounded

##### Example: Label race
- **GIVEN** two operations target the same scoped label with different definition digests
- **WHEN** they race to publish
- **THEN** at most one SHALL commit and the loser SHALL return labelConflict without changing the winner's ACL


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
### Requirement: Workspace retry cancellation and terminal identity
Workspace operations SHALL use M0's canonical authority/principal/operation namespace with draft-workspace identity and distinct taskId. Bounded canonical intent SHALL allow ledger-hit comparison before expired draft/prepared checks or new-mutation permission checks. Outcomes/tombstones SHALL remain to epoch end under finite capacity; full capacity SHALL refuse new identities rather than evict retryable ones. Cancellation/task revocation and publication SHALL be serialized by the workspace authority. Disconnect/timeout SHALL not imply rollback, and a new epoch SHALL return sessionChanged rather than blindly retry.

#### Scenario: Expired artifacts and mutation grant
- **WHEN** a published reply is lost, draft/prepared data expires and mutation grant is revoked
- **THEN** the still-authenticated same principal with outcome permission SHALL obtain its original minimal receipt on matching intent; different intent SHALL fail

#### Scenario: Earlier publication does not defeat task revoke
- **WHEN** A has published and a task is revoked while B is preparing
- **THEN** A SHALL remain while B and later task publications SHALL be refused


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
### Requirement: Thin authorized schemas and delivery
M1 routes SHALL use M0's transport principal, default-deny policy, delivery-time checks and reserved control intake. Discovery SHALL expose a compact operation/node index, finite configured limits and on-demand schemas. Tool budgets SHALL remain total below 150000 bytes and per entry below 36000 bytes; schema conformance SHALL not replace server validation.

#### Scenario: Revoked delivery and saturated data capacity
- **WHEN** data capacity is full and a read grant is revoked before package delivery
- **THEN** control cancellation/minimal outcome access SHALL remain serviceable and unauthorized package content SHALL be withheld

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