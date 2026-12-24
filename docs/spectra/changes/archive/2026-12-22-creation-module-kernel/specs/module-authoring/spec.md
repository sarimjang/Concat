## Purpose

Provide generic, authorized creation of immutable module drafts and exact standalone publication through a bounded agent interface. Keep lifecycle and retry guarantees separate from future rendering and Project instance commits.

## ADDED Requirements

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

### Requirement: Workspace retry cancellation and terminal identity
Workspace operations SHALL use M0's canonical authority/principal/operation namespace with draft-workspace identity and distinct taskId. Bounded canonical intent SHALL allow ledger-hit comparison before expired draft/prepared checks or new-mutation permission checks. Outcomes/tombstones SHALL remain to epoch end under finite capacity; full capacity SHALL refuse new identities rather than evict retryable ones. Cancellation/task revocation and publication SHALL be serialized by the workspace authority. Disconnect/timeout SHALL not imply rollback, and a new epoch SHALL return sessionChanged rather than blindly retry.

#### Scenario: Expired artifacts and mutation grant
- **WHEN** a published reply is lost, draft/prepared data expires and mutation grant is revoked
- **THEN** the still-authenticated same principal with outcome permission SHALL obtain its original minimal receipt on matching intent; different intent SHALL fail

#### Scenario: Earlier publication does not defeat task revoke
- **WHEN** A has published and a task is revoked while B is preparing
- **THEN** A SHALL remain while B and later task publications SHALL be refused

### Requirement: Thin authorized schemas and delivery
M1 routes SHALL use M0's transport principal, default-deny policy, delivery-time checks and reserved control intake. Discovery SHALL expose a compact operation/node index, finite configured limits and on-demand schemas. Tool budgets SHALL remain total below 150000 bytes and per entry below 36000 bytes; schema conformance SHALL not replace server validation.

#### Scenario: Revoked delivery and saturated data capacity
- **WHEN** data capacity is full and a read grant is revoked before package delivery
- **THEN** control cancellation/minimal outcome access SHALL remain serviceable and unauthorized package content SHALL be withheld
