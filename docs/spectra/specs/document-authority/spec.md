# document-authority Specification

## Purpose

Provide authenticated access and atomic, scoped, retry-safe operations on the actual live document Session while preserving legacy ownership and editing behavior. Keep outcomes and GUI lifecycle explicit without claiming cross-crash transactions.

## Requirements

### Requirement: Authenticated dispatch-wide authority
The system SHALL derive trusted-owner or delegated principal identity from transport authentication, not request labels, for JSON TCP, JSON Unix sockets where supported, and enabled gRPC. Delegated RPC, asynchronous branches, event delivery and artifact access SHALL be denied unless explicitly granted. Authorization SHALL precede search_later and dispatch and SHALL be rechecked before deferred data delivery. Anonymous automation SHALL NOT expose shared authority or delegation. Legacy trusted-owner/headless behavior SHALL remain unchanged.

#### Scenario: Direct legacy or asynchronous bypass
- **WHEN** a delegated connection supplies an owner actorId and requests unauthorized legacy edit, read, export or asynchronous search
- **THEN** access SHALL fail before data access or work admission

##### Example: Search bypass
- **GIVEN** delegate D has only read access to document A
- **WHEN** D requests catalogue search or export without the corresponding grant
- **THEN** no job SHALL be admitted and no result data SHALL be delivered

#### Scenario: Revoked queued content
- **WHEN** read permission is revoked after work is queued but before its event, reply or artifact is delivered
- **THEN** unauthorized content SHALL NOT be sent; only authorized minimal operation outcomes may remain accessible


<!-- @trace
source: shared-document-authority
updated: 2026-12-22
code:
  - src/crates/concat-mcp/src/summary.rs
  - src/crates/concat/src/host.rs
  - src/crates/concat-host/src/identity.rs
  - src/crates/concat-project/src/lib.rs
  - src/rust-toolchain.toml
  - src/crates/concat-server/src/grpc.rs
  - .github/workflows/build-app.yml
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/release_identity.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-server/src/identity.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-host/src/bridge.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/experiment_plans/tests.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/commands/tracks.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat/src/studio/edit.rs
  - src/crates/concat/src/studio/authority_bridge.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat/src/panes/settings.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-server/src/lib.rs
  - src/crates/concat-host/src/lib.rs
  - src/crates/concat-project/src/fine_cut.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat/src/lib.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-api/src/contract.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/metric_history/tests.rs
  - src/crates/concat-project/src/commands/audio.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-server/src/json.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-host/src/session.rs
  - src/crates/concat-project/src/outcome_reviews/tests.rs
  - src/crates/concat-server/src/hub.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-project/src/release_metrics/tests.rs
  - src/crates/concat-project/src/release_metrics.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat/src/studio.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/creative_discovery.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/data_governance.rs
  - src/crates/concat/build.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-mcp/src/schema.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-api/build.rs
  - README.md
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/import_records.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/experiment_plans.rs
  - src/crates/concat-core/src/frame.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/creative_discovery/tests.rs
  - src/crates/concat-project/src/model.rs
  - handoff.md
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src-mcp-trim/
  - .github/dependabot.yml
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/variant_sets.rs
  - src/crates/concat-mcp/src/tools.rs
  - src/crates/concat-api/src/message.rs
  - src/crates/concat-project/src/commands/timelines.rs
  - src/crates/concat-project/src/evidence_splits.rs
  - src/crates/concat-project/src/metric_history.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/outcome_reviews.rs
  - src/crates/concat-project/src/request_identity.rs
  - src/crates/concat-project/src/authority.rs
  - src/crates/concat-project/src/import_records/tests.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-api/src/lib.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: Live authoritative identity and public revision
A documentHandle SHALL bind the authenticated caller and actual live Session epoch while preserving ProjectLock and legacy project.open behavior. Persistent apply, actual undo/redo, active timeline and rename changes SHALL participate in public documentRevision independently of private dirty tracking. Wrappers SHALL not double-count. Scoped reads SHALL NOT disclose a full EditorView or dependencies beyond authorization. Transient playhead, selection, scroll and gesture termination SHALL not advance documentRevision.

#### Scenario: Actual window document
- **WHEN** an authorized caller attaches to the GUI-held document
- **THEN** read and commit SHALL use that Session without a second API Session or releasing its claim

#### Scenario: Pending user interaction
- **WHEN** a user gesture or uncommitted inspector/text preview is pending during external read, prepare, commit or receipt undo
- **THEN** the operation SHALL return busy without forcing the user's draft to commit

##### Example: User commit after preparation
- **GIVEN** an agent prepared at revision 7 and the user then commits a pending opacity edit as revision 8
- **WHEN** the agent submits its revision-7 preparation
- **THEN** revisionConflict SHALL preserve the user's edit without an agent history entry

#### Scenario: Revision matrix
- **WHEN** set_video delegates to apply, prepare_save changes the name, or the user only moves the playhead
- **THEN** the first two persistent operations SHALL each advance public revision once, while the playhead movement SHALL not


<!-- @trace
source: shared-document-authority
updated: 2026-12-22
code:
  - src/crates/concat-mcp/src/summary.rs
  - src/crates/concat/src/host.rs
  - src/crates/concat-host/src/identity.rs
  - src/crates/concat-project/src/lib.rs
  - src/rust-toolchain.toml
  - src/crates/concat-server/src/grpc.rs
  - .github/workflows/build-app.yml
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/release_identity.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-server/src/identity.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-host/src/bridge.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/experiment_plans/tests.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/commands/tracks.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat/src/studio/edit.rs
  - src/crates/concat/src/studio/authority_bridge.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat/src/panes/settings.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-server/src/lib.rs
  - src/crates/concat-host/src/lib.rs
  - src/crates/concat-project/src/fine_cut.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat/src/lib.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-api/src/contract.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/metric_history/tests.rs
  - src/crates/concat-project/src/commands/audio.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-server/src/json.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-host/src/session.rs
  - src/crates/concat-project/src/outcome_reviews/tests.rs
  - src/crates/concat-server/src/hub.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-project/src/release_metrics/tests.rs
  - src/crates/concat-project/src/release_metrics.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat/src/studio.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/creative_discovery.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/data_governance.rs
  - src/crates/concat/build.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-mcp/src/schema.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-api/build.rs
  - README.md
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/import_records.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/experiment_plans.rs
  - src/crates/concat-core/src/frame.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/creative_discovery/tests.rs
  - src/crates/concat-project/src/model.rs
  - handoff.md
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src-mcp-trim/
  - .github/dependabot.yml
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/variant_sets.rs
  - src/crates/concat-mcp/src/tools.rs
  - src/crates/concat-api/src/message.rs
  - src/crates/concat-project/src/commands/timelines.rs
  - src/crates/concat-project/src/evidence_splits.rs
  - src/crates/concat-project/src/metric_history.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/outcome_reviews.rs
  - src/crates/concat-project/src/request_identity.rs
  - src/crates/concat-project/src/authority.rs
  - src/crates/concat-project/src/import_records/tests.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-api/src/lib.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: Strict bounded server-prepared submission
M0 shared submission SHALL accept only UpdateClip with solely opacity, explicitly authorized RemoveClips including ripple effects, and recursively bounded Batch containing that subset. Unknown fields and other operations SHALL be rejected independently of the legacy parser. Server preparation SHALL use an immutable snapshot and return a caller/epoch/base/digest/dependency-bound preparedHandle under finite advertised quotas. It SHALL preserve existing command postprocessing. Commit SHALL atomically revalidate all preconditions and the complete persistent diff before installing document, history, revision and a preallocated receipt. Recovery SHALL not rely on undoing a partially applied live edit.

#### Scenario: Complete diff exceeds scope
- **WHEN** an authorized clip deletion would move or delete an unauthorized linked object
- **THEN** the whole staged operation SHALL fail with scopeViolation without an agent document, revision or history change

#### Scenario: Two prepared operations compete
- **WHEN** two distinct preparations target the same baseRevision and one commits first
- **THEN** the other SHALL fail with revisionConflict and SHALL not partially apply

##### Example: Command subset is recursive
- **GIVEN** a Batch contains an opacity update and a nested unsupported import operation
- **WHEN** it is prepared
- **THEN** the whole batch SHALL be refused without import I/O or a partial opacity update

#### Scenario: Recoverable installation failure
- **WHEN** capacity reservation or staged validation fails before installation
- **THEN** live document, history and revision SHALL remain unchanged; a dropped reply after successful installation SHALL not undo the commit


<!-- @trace
source: shared-document-authority
updated: 2026-12-22
code:
  - src/crates/concat-mcp/src/summary.rs
  - src/crates/concat/src/host.rs
  - src/crates/concat-host/src/identity.rs
  - src/crates/concat-project/src/lib.rs
  - src/rust-toolchain.toml
  - src/crates/concat-server/src/grpc.rs
  - .github/workflows/build-app.yml
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/release_identity.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-server/src/identity.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-host/src/bridge.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/experiment_plans/tests.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/commands/tracks.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat/src/studio/edit.rs
  - src/crates/concat/src/studio/authority_bridge.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat/src/panes/settings.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-server/src/lib.rs
  - src/crates/concat-host/src/lib.rs
  - src/crates/concat-project/src/fine_cut.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat/src/lib.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-api/src/contract.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/metric_history/tests.rs
  - src/crates/concat-project/src/commands/audio.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-server/src/json.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-host/src/session.rs
  - src/crates/concat-project/src/outcome_reviews/tests.rs
  - src/crates/concat-server/src/hub.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-project/src/release_metrics/tests.rs
  - src/crates/concat-project/src/release_metrics.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat/src/studio.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/creative_discovery.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/data_governance.rs
  - src/crates/concat/build.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-mcp/src/schema.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-api/build.rs
  - README.md
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/import_records.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/experiment_plans.rs
  - src/crates/concat-core/src/frame.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/creative_discovery/tests.rs
  - src/crates/concat-project/src/model.rs
  - handoff.md
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src-mcp-trim/
  - .github/dependabot.yml
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/variant_sets.rs
  - src/crates/concat-mcp/src/tools.rs
  - src/crates/concat-api/src/message.rs
  - src/crates/concat-project/src/commands/timelines.rs
  - src/crates/concat-project/src/evidence_splits.rs
  - src/crates/concat-project/src/metric_history.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/outcome_reviews.rs
  - src/crates/concat-project/src/request_identity.rs
  - src/crates/concat-project/src/authority.rs
  - src/crates/concat-project/src/import_records/tests.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-api/src/lib.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: Namespaced same-epoch operation outcomes
The ledger key SHALL be (authorityKind, authorityId, epoch, authenticatedPrincipalId, operationId), with stable authority identity independent of attach handles. M0 implements document authority only. The server SHALL bind payloadDigest to kind, semantic target/task, base and canonical intent/dependencies, not rotating credentials or transient prepared handles. Submit/retry SHALL carry the bounded canonical intent (kind, semantic target/task, base, commands and dependencies) in addition to operationId, payloadDigest and optional preparedHandle. The server SHALL recompute intent digest and compare a ledger hit before checking new-mutation grant, current base or prepared expiry. The ledger SHALL retain the original digest/target metadata independently of prepared artifacts. Matching retries SHALL return the minimal original receipt without another edit; mismatched intent SHALL fail. Capacity exhaustion SHALL reject new operations without evicting retryable identities. Restart SHALL change epoch and SHALL NOT claim cross-crash exactly-once execution.

#### Scenario: Same ID from different callers
- **WHEN** principals A and B both use operationId 1
- **THEN** neither SHALL collide with or read the other's outcome without separate authorization

#### Scenario: Expired preparation and rotated credentials
- **WHEN** a committed reply is lost, prepared data is deleted, mutation permission expires and credentials rotate to the same verified principal
- **THEN** the same canonical-intent retry SHALL return the original minimal receipt, while a different intent with that operationId SHALL fail without requiring the expired preparation

#### Scenario: Lost reply and expired mutation grant
- **WHEN** commit succeeded, its reply was lost and mutation permission then expired
- **THEN** the still-authenticated original principal or authorized lead SHALL be able to retrieve the minimal outcome within that epoch without regaining snapshot or artifact access

##### Example: Reauthentication
- **GIVEN** A committed operation 1 at revision 8
- **WHEN** new credentials are verified as the same A in the same epoch and the same intent is retried
- **THEN** revision 8's original receipt SHALL be returned without another history entry; a matching display name alone SHALL not grant this access


<!-- @trace
source: shared-document-authority
updated: 2026-12-22
code:
  - src/crates/concat-mcp/src/summary.rs
  - src/crates/concat/src/host.rs
  - src/crates/concat-host/src/identity.rs
  - src/crates/concat-project/src/lib.rs
  - src/rust-toolchain.toml
  - src/crates/concat-server/src/grpc.rs
  - .github/workflows/build-app.yml
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/release_identity.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-server/src/identity.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-host/src/bridge.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/experiment_plans/tests.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/commands/tracks.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat/src/studio/edit.rs
  - src/crates/concat/src/studio/authority_bridge.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat/src/panes/settings.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-server/src/lib.rs
  - src/crates/concat-host/src/lib.rs
  - src/crates/concat-project/src/fine_cut.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat/src/lib.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-api/src/contract.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/metric_history/tests.rs
  - src/crates/concat-project/src/commands/audio.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-server/src/json.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-host/src/session.rs
  - src/crates/concat-project/src/outcome_reviews/tests.rs
  - src/crates/concat-server/src/hub.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-project/src/release_metrics/tests.rs
  - src/crates/concat-project/src/release_metrics.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat/src/studio.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/creative_discovery.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/data_governance.rs
  - src/crates/concat/build.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-mcp/src/schema.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-api/build.rs
  - README.md
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/import_records.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/experiment_plans.rs
  - src/crates/concat-core/src/frame.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/creative_discovery/tests.rs
  - src/crates/concat-project/src/model.rs
  - handoff.md
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src-mcp-trim/
  - .github/dependabot.yml
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/variant_sets.rs
  - src/crates/concat-mcp/src/tools.rs
  - src/crates/concat-api/src/message.rs
  - src/crates/concat-project/src/commands/timelines.rs
  - src/crates/concat-project/src/evidence_splits.rs
  - src/crates/concat-project/src/metric_history.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/outcome_reviews.rs
  - src/crates/concat-project/src/request_identity.rs
  - src/crates/concat-project/src/authority.rs
  - src/crates/concat-project/src/import_records/tests.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-api/src/lib.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: Ordered cancellation and conditional receipt undo
Operation cancellation, task revocation and commit SHALL be ordered by the authority. Cancellation before commit SHALL prevent installation; cancellation after commit SHALL report alreadyCommitted. Task revocation SHALL prohibit all later uncommitted operations even when earlier ones committed. Receipt undo SHALL require current authorization, the target's actual top history identity and no intervening public revision; a no-effect/no-history receipt SHALL not undo a previous operation. Undo SHALL have its own operation identity and receipt. It SHALL use the common pending-interaction gate, current inverse-diff authorization and capacity-preallocated atomic history/revision/receipt installation rather than the GUI's flushing undo path. Cancelled operation identities and revoked task-authorization records SHALL remain until epoch end under finite quotas, independent of prepared lifetime. Unknown operation cancellation SHALL reserve an authorized cancelled-before-admission identity before acknowledging success; capacity failure SHALL not acknowledge cancellation. Unknown task revocation SHALL return notFound; grant issuance SHALL register non-reused task identities under a finite quota.

#### Scenario: Partially committed task revoked
- **WHEN** T has committed A, pending B and T is revoked
- **THEN** A SHALL remain committed while B and later T operations SHALL be refused; authorized minimal outcome summaries SHALL remain readable

#### Scenario: No-op cannot undo another edit
- **WHEN** an operation produced no new history entry and its receipt is selected for undo
- **THEN** undoConflict SHALL preserve the previous history entry

#### Scenario: Cancel precedes operation admission
- **WHEN** an authorized cancel reserves operation 9 before preparation/admission and its prepared lifetime later ends
- **THEN** a late submission with that namespace and ID SHALL remain cancelled; a full terminal-state quota SHALL reject a new reservation without claiming success

#### Scenario: Undo is pending or cannot reserve capacity
- **WHEN** a user preview echo is pending or undo outcome/history capacity cannot be reserved
- **THEN** receipt undo SHALL fail without flushing the echo or changing document/history/revision

#### Scenario: Undo reply is lost
- **WHEN** a successful receipt undo is retried with its same operation identity and intent
- **THEN** its original receipt SHALL be returned without undoing another history entry

#### Scenario: Later rename protects history
- **WHEN** a user rename advances revision after the agent's batch
- **THEN** receipt undo SHALL refuse without removing that user change


<!-- @trace
source: shared-document-authority
updated: 2026-12-22
code:
  - src/crates/concat-mcp/src/summary.rs
  - src/crates/concat/src/host.rs
  - src/crates/concat-host/src/identity.rs
  - src/crates/concat-project/src/lib.rs
  - src/rust-toolchain.toml
  - src/crates/concat-server/src/grpc.rs
  - .github/workflows/build-app.yml
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/release_identity.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-server/src/identity.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-host/src/bridge.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/experiment_plans/tests.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/commands/tracks.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat/src/studio/edit.rs
  - src/crates/concat/src/studio/authority_bridge.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat/src/panes/settings.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-server/src/lib.rs
  - src/crates/concat-host/src/lib.rs
  - src/crates/concat-project/src/fine_cut.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat/src/lib.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-api/src/contract.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/metric_history/tests.rs
  - src/crates/concat-project/src/commands/audio.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-server/src/json.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-host/src/session.rs
  - src/crates/concat-project/src/outcome_reviews/tests.rs
  - src/crates/concat-server/src/hub.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-project/src/release_metrics/tests.rs
  - src/crates/concat-project/src/release_metrics.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat/src/studio.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/creative_discovery.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/data_governance.rs
  - src/crates/concat/build.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-mcp/src/schema.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-api/build.rs
  - README.md
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/import_records.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/experiment_plans.rs
  - src/crates/concat-core/src/frame.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/creative_discovery/tests.rs
  - src/crates/concat-project/src/model.rs
  - handoff.md
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src-mcp-trim/
  - .github/dependabot.yml
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/variant_sets.rs
  - src/crates/concat-mcp/src/tools.rs
  - src/crates/concat-api/src/message.rs
  - src/crates/concat-project/src/commands/timelines.rs
  - src/crates/concat-project/src/evidence_splits.rs
  - src/crates/concat-project/src/metric_history.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/outcome_reviews.rs
  - src/crates/concat-project/src/request_identity.rs
  - src/crates/concat-project/src/authority.rs
  - src/crates/concat-project/src/import_records/tests.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-api/src/lib.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: Reply lifecycle and append-only tool surface
The authority bridge SHALL not block the API actor while waiting for GUI or expensive preparation. A dedicated authority channel SHALL support bounded request-ID-multiplexed intake/responses on the same JSON TCP/Unix connection and equivalent enabled gRPC control behavior. It SHALL reserve control admission capacity for existing operations and reject mixed legacy requests on that channel; legacy tools retain their existing separate connection behavior. Scheduling failure, session close/replacement and response deadlines SHALL have defined outcomes. A timeout SHALL not imply noncommit; authorized same-epoch lookup SHALL remain available. Successful installation SHALL refresh the normal Studio presentation path. New RPC/schema/tool items SHALL be additive, with compact operation indexing and on-demand schemas under the existing tools/list budgets.

#### Scenario: Close or timeout while outstanding
- **WHEN** a session closes or a response deadline expires
- **THEN** waiting SHALL terminate with a defined result or sessionChanged, without claiming that an unobserved commit did not occur

#### Scenario: Cancel is not starved by preparation
- **WHEN** preparation waits at a barrier and the caller sends revoke over the same authenticated JSON authority connection, including when data-request capacity is full
- **THEN** revocation SHALL be processed through reserved control capacity before the barrier is released and subsequent commit SHALL fail

#### Scenario: Tool budget
- **WHEN** compact tools/list is verified
- **THEN** total length SHALL remain below 150000 bytes and each tool below 36000 bytes without weakening the existing gate

<!-- @trace
source: shared-document-authority
updated: 2026-12-22
code:
  - src/crates/concat-mcp/src/summary.rs
  - src/crates/concat/src/host.rs
  - src/crates/concat-host/src/identity.rs
  - src/crates/concat-project/src/lib.rs
  - src/rust-toolchain.toml
  - src/crates/concat-server/src/grpc.rs
  - .github/workflows/build-app.yml
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/release_identity.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/continuity_candidates.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-host/src/projects.rs
  - src/crates/concat-server/src/identity.rs
  - src/crates/concat-project/src/design_constraints/tests.rs
  - src/crates/concat-host/src/bridge.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/experiment_plans/tests.rs
  - src/crates/concat-project/src/beat_cuts.rs
  - src/crates/concat-project/src/commands/tracks.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat/src/studio/edit.rs
  - src/crates/concat/src/studio/authority_bridge.rs
  - src/crates/concat-project/src/edit_plans/tests.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat/src/panes/settings.rs
  - .github/workflows/ci.yml
  - src/crates/concat-project/src/editor.rs
  - src/crates/concat-server/src/lib.rs
  - src/crates/concat-host/src/lib.rs
  - src/crates/concat-project/src/fine_cut.rs
  - .github/workflows/mobile.yml
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat/src/lib.rs
  - src/crates/concat-project/src/soundtrack_assets/tests.rs
  - src/crates/concat-project/src/alternate_edits/tests.rs
  - src/crates/concat-api/src/contract.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - src/crates/concat-project/src/metric_history/tests.rs
  - src/crates/concat-project/src/commands/audio.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - src/crates/concat-server/src/json.rs
  - src/crates/concat-project/src/variant_sets/tests.rs
  - src/crates/concat-host/src/session.rs
  - src/crates/concat-project/src/outcome_reviews/tests.rs
  - src/crates/concat-server/src/hub.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat-project/src/editorial_reviews.rs
  - src/crates/concat-project/src/stage_comparisons.rs
  - src/crates/concat-project/src/release_metrics/tests.rs
  - src/crates/concat-project/src/release_metrics.rs
  - src/crates/concat-project/src/ui_targets.rs
  - src/crates/concat-project/src/soundtrack_assets.rs
  - src/crates/concat/src/studio.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/data_governance/tests.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-core/src/shader.rs
  - src/crates/concat-project/src/revision_intents/tests.rs
  - src/crates/concat-project/src/creative_discovery.rs
  - src/crates/concat-project/src/ui_targets/tests.rs
  - docs/research/2026-12-18-threads-metrics/README.md
  - src/crates/concat-project/src/data_governance.rs
  - src/crates/concat/build.rs
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/camera_candidates.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - src/crates/concat-project/src/operation_cues/tests.rs
  - src/crates/concat-project/src/reference_style.rs
  - src/crates/concat-mcp/src/schema.rs
  - src/crates/concat-project/src/reference_style/tests.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-api/build.rs
  - README.md
  - src/crates/concat-project/src/alternate_edits.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/bounded_repairs/tests.rs
  - src/crates/concat-project/src/operation_cues.rs
  - src/crates/concat-project/src/editorial_reviews/tests.rs
  - src/crates/concat-project/src/continuity_candidates/tests.rs
  - src/crates/concat-project/src/beat_cuts/tests.rs
  - src/crates/concat-project/src/import_records.rs
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/experiment_plans.rs
  - src/crates/concat-core/src/frame.rs
  - .github/ci-rust.toml
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/creative_discovery/tests.rs
  - src/crates/concat-project/src/model.rs
  - handoff.md
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/design_constraints.rs
  - src/crates/concat-project/src/bounded_repairs.rs
  - src-mcp-trim/
  - .github/dependabot.yml
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - src/crates/concat-project/src/variant_sets.rs
  - src/crates/concat-mcp/src/tools.rs
  - src/crates/concat-api/src/message.rs
  - src/crates/concat-project/src/commands/timelines.rs
  - src/crates/concat-project/src/evidence_splits.rs
  - src/crates/concat-project/src/metric_history.rs
  - src/crates/concat-project/src/revision_intents.rs
  - src/crates/concat-project/src/stage_comparisons/tests.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/edit_plans.rs
  - src/crates/concat-project/src/mix_proposals.rs
  - src/crates/concat-project/src/outcome_reviews.rs
  - src/crates/concat-project/src/request_identity.rs
  - src/crates/concat-project/src/authority.rs
  - src/crates/concat-project/src/import_records/tests.rs
  - src/crates/concat-project/src/mix_proposals/tests.rs
  - src/crates/concat-api/src/lib.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - src/crates/concat-project/src/evidence_splits/tests.rs
  - src/crates/concat-project/src/camera_candidates/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->