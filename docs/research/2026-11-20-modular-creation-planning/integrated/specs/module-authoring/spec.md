# module-authoring — Candidate Specification

Unregistered draft; no capability ownership or implementation authorization.

## Purpose
Expose module creation and continued editing through bounded MCP interfaces and source-aware GUI controls.

## ADDED Requirements

### Requirement: Discovery and complete supported lifecycle
Agents SHALL be able to discover supported primitives, obtain per-operation schemas, create/connect graphs, expose parameters, validate/preview, publish, instantiate, override, explicitly upgrade and detach. These operations SHALL not require a shipped recipe identifier or enabled multi-agent mode. A milestone SHALL advertise only operations it actually implements. This full-lifecycle requirement is a family target first delivered by M3; M1 publishes only the immutable-draft/schema subset and M2 adds preview, as allocated in requirements-milestones.md.

#### Scenario: Creation without recipe selection
- **WHEN** an agent discovers compatible primitives and authors a new nested composition
- **THEN** the supported lifecycle SHALL work without adding product-specific composition code

#### Scenario: Unsupported milestone operation
- **WHEN** a caller requests a capability not implemented by the running milestone
- **THEN** discovery/schema and the response SHALL clearly identify unavailability instead of claiming success

### Requirement: Private immutable draft authoring
Draft handles SHALL bind an authenticated owner/workspace epoch, canonical digest and resource scope. Transforming a draft SHALL create a new immutable snapshot without changing the source handle. Sharing SHALL require explicit read/copy grants; independently transformed branches SHALL not overwrite each other. Publish SHALL name the exact validated draft digest and current dependency/profile fingerprint and SHALL obey per-operation receipts and task revocation. Publication and Project instantiation SHALL be separate operations, not a cross-store atomicity claim.

#### Scenario: Concurrent branches
- **WHEN** two authorized callers transform copies of the same immutable draft
- **THEN** both results SHALL have independently addressable snapshots and neither SHALL replace the input or the other's result

#### Scenario: Edit after validation
- **WHEN** draft A is validated and a transform creates different draft B
- **THEN** publishing B with A's validation identity SHALL fail without publishing B

#### Scenario: Retried publish
- **WHEN** the same caller retries a publish operation with the same operationId and digest
- **THEN** it SHALL receive the original receipt without creating another published version

#### Scenario: Publication succeeds but instance commit conflicts
- **WHEN** a definition is published but the subsequent Project submission has a revision conflict
- **THEN** the definition SHALL retain its original ACL and receipt without being silently attached to or removed from the Project

#### Scenario: Private draft read
- **WHEN** another caller guesses a draft handle without an appropriate grant
- **THEN** its graph, assets and preview SHALL not be disclosed

### Requirement: Bounded schema discovery
Discovery SHALL be paginated and concise; complete primitive/operation schemas SHALL be fetched on demand. Existing MCP tools/list total and per-entry budgets SHALL remain enforced. Caller-provided schema conformance SHALL not replace server validation or authorization.

#### Scenario: Tool catalogue size
- **WHEN** compact tools/list reaches 150000 bytes total or an entry reaches 36000 bytes
- **THEN** the existing budget gate SHALL fail without silently raising either limit

### Requirement: One editable source
GUI parameter editing SHALL update canonical bindings/overrides through the document authority and source map, not only generated render objects. Invalid drafts and incomplete previews SHALL not enter final export. Drafts/prepared artifacts SHALL have capacity and lifecycle limits.

#### Scenario: GUI changes an exposed value
- **WHEN** the user changes an exposed heading color
- **THEN** save/reopen and recompile SHALL retain that canonical override

#### Scenario: Generated object has no supported inverse mapping
- **WHEN** an edit cannot be mapped back to canonical structure
- **THEN** the interface SHALL offer an explicit supported fork/derivative action or refuse, not silently corrupt source relationships
