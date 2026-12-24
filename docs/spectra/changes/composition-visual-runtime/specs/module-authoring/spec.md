## Purpose

Expose generic authorized module authoring and supported lifecycle feedback through bounded interfaces while preserving canonical structure. This delta adds standalone visual artifacts and runtime diagnostics; it does not change the predecessor's draft/publication requirements or deliver Project instances.

## ADDED Requirements

### Requirement: Authorized standalone visual artifacts
Authorized callers SHALL prepare a precise immutable snapshot/output/binding/sample context, request one PNG preview or a bounded exact PNG frame sequence with manifest, and retrieve artifacts through scoped access without Project instance creation. Server prepared handles SHALL bind caller/workspace epoch, intent and dependency/context fingerprints. Preview/sequence artifacts SHALL become successful only through an artifact commit-record that atomically exposes identity, complete manifest references, ACL and preallocated terminal outcome after all required frames succeed. The commit SHALL be ordered with cancellation/revocation by the workspace authority; partial staging or diagnostic placeholders SHALL not qualify as exact success. Commit-before-cancel SHALL report alreadyCommitted, while later read revocation may still deny artifact access. Each artifact manifest SHALL expose bounded provenance counts/presence flags and an authorized detail-index identity. Details SHALL be indexed by output sample and qualified occurrence, including raw/effective input/source times, enclosure, numeric/adapter/membership versions, activity and accommodation kind; clock gates SHALL identify their own occurrence without fabricating unexecuted leaf values. artifact-read SHALL support authorized paged detail retrieval under the same ACL/TTL/revoke/quota rules. Missing required provenance due to capacity failure SHALL prevent successful publication, not silently omit details.

#### Scenario: Real pixels without a Project
- **WHEN** an authorized caller previews a supported compound
- **THEN** it SHALL receive a retrievable image and explicit context metadata, not only a validation or plan result, and no Project SHALL be created

#### Scenario: Sequence failure
- **WHEN** a required frame fails or the job is cancelled before completion
- **THEN** no complete successful sequence manifest SHALL be published

#### Scenario: Manifest outcome and cancellation race
- **WHEN** failure is injected before artifact commit or cancellation wins its ordering point
- **THEN** no readable successful artifact SHALL appear; if commit wins and its reply is lost, matching same-epoch retry SHALL recover the original minimal outcome without duplicate publication

#### Scenario: Locate a boundary-sensitive sample
- **WHEN** a rendered sample uses an exact input witness, source-boundary accommodation or a reference enclosure crossing a PTS boundary
- **THEN** its manifest SHALL identify the presence/count and detail index, authorized callers SHALL locate the affected occurrence/sample, and preview/sequence details for the same context SHALL agree
- **AND** expired or revoked artifact access SHALL also deny detail retrieval without expanding the minimal operation outcome

### Requirement: Bounded visual work and draining cancellation
Finite advertised limits SHALL bound graph expansion, surface pixels/live bytes, decoders, map records/depth/knots/inverse work, PTS index/scan work, decoded and discarded frames/bytes, GOP/seek/reorder work, slow-motion output samples, CPU/GPU slots, caches, prepared jobs and artifact size/count/lifetime. Authorization SHALL precede accessor/decode/admission and be rechecked on cache access and delivery. Cancellation SHALL suppress late delivery while permits/pins remain held until actual worker/decoder/GPU completion. M0/M1 namespaced retries, tombstones, reserved same-channel control and minimal outcome-read SHALL remain in force. Staging, committed and expired-but-not-deleted file bytes/counts SHALL remain charged until actual cleanup succeeds. Cleanup backlog SHALL be bounded and quota exhaustion SHALL refuse new work, even when logical jobs are cancelled or artifacts expire.

#### Scenario: Cancelled GPU work still runs
- **WHEN** a cancelled job still occupies all GPU capacity
- **THEN** another job SHALL not be admitted until actual completion, while same-channel revoke and minimal lookup SHALL remain serviceable

#### Scenario: Artifact expires or permission changes
- **WHEN** artifact TTL or read permission expires after a successful operation
- **THEN** matching same-epoch retry SHALL return only the authorized original minimal outcome without rerendering or restoring pixel access

#### Scenario: Cleanup failure does not free disk quota
- **WHEN** cancellation/expiry is followed by failed staging or artifact deletion
- **THEN** those files SHALL remain charged and repeated cancellations SHALL not admit work beyond configured disk capacity

#### Scenario: Native decode work is bounded
- **WHEN** cold long-GOP seeks or PTS indexing exhaust admitted work, or a decoder remains noninterruptible after cancellation
- **THEN** exact work SHALL fail without nearest-frame fallback, and capacity SHALL remain charged until the real worker drains

### Requirement: Thin runtime discovery and sanitized diagnostics
Discovery SHALL separately report structural validity, executable runtime profiles and request readiness with on-demand schemas, finite limits and explicit historical/v2/v3 profile availability using the compatibility table in short-main-wide-time-v1.md. V3 renderer and pure-time-v1 evaluator capabilities SHALL be distinguished; historical schema metadata SHALL not imply either executable capability, and migrated graphs SHALL receive new digests. Diagnostics SHALL identify qualified source locations without private paths/credentials. Tool budgets SHALL remain total below 150000 bytes and each entry below 36000 bytes. Timeline module instances, advanced typography and executor capabilities SHALL not be advertised as delivered by M2.

#### Scenario: Tool budget and unavailable downstream capability
- **WHEN** M2 tools are listed or a downstream capability is requested
- **THEN** existing schema budgets SHALL hold and unavailable Project-instance/executor operations SHALL not return success

## MODIFIED Requirements

### Requirement: Exact atomic publication
Validation SHALL bind the exact graph, registry, closure and resource fingerprints. Publication SHALL recheck authorization, task/cancel state and these fingerprints, reserve capacities and expose definition/closure/resources/ACL/scoped label/minimal outcome at one store commit boundary. Readers SHALL follow only committed metadata. Matching label and digest SHALL not broaden ACL; a different digest SHALL return labelConflict. Published data SHALL not be automatically evicted or deleted by a later Project failure. Every transitive dependency definition SHALL have explicit packaging/redistribution authorization for the publication's target audience in addition to read/use permission, checked again at commit; the parent ACL SHALL not expand dependency permissions. First publication of an exact digest by the caller SHALL itself constitute that authorization only while the caller can read that record and the target audience is a subset of its ACL; an explicit right recorded for the caller and digest SHALL take precedence, including to refuse. Every other dependency, including one supplied but never published, SHALL be refused. Referencing an unreadable published definition SHALL answer exactly as referencing an unknown one.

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

#### Scenario: Own published module is reused
- **WHEN** a caller publishes Tile and then publishes Pair, which calls Tile, for an audience no wider than Tile's
- **THEN** validation and publication SHALL succeed without any separate grant

#### Scenario: Wider audience than a dependency allows
- **WHEN** any direct or transitive dependency's ACL lacks a principal in the target audience
- **THEN** publication SHALL fail naming that dependency and principal, and SHALL leave no record, label or staging

#### Scenario: Republishing does not make someone the publisher
- **WHEN** another principal publishes the same digest again, even under the same operation identity
- **THEN** the original publisher and ACL SHALL stay unchanged and that principal SHALL not gain the right to call it
