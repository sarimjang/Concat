## Purpose

Expose generic authorized module authoring and supported lifecycle feedback through bounded interfaces while preserving canonical structure. This delta adds standalone visual artifacts and runtime diagnostics; it does not change the predecessor's draft/publication requirements or deliver Project instances.

## ADDED Requirements

### Requirement: Authorized standalone visual artifacts
Authorized callers SHALL prepare a precise immutable snapshot/output/binding/sample context, request one PNG preview or a bounded exact PNG frame sequence with manifest, and retrieve artifacts through scoped access without Project instance creation. Server prepared handles SHALL bind caller/workspace epoch, intent and dependency/context fingerprints. Preview/sequence artifacts SHALL become successful only through an artifact commit-record that atomically exposes identity, complete manifest references, ACL and preallocated terminal outcome after all required frames succeed. The commit SHALL be ordered with cancellation/revocation by the workspace authority; partial staging or diagnostic placeholders SHALL not qualify as exact success. Commit-before-cancel SHALL report alreadyCommitted, while later read revocation may still deny artifact access.

#### Scenario: Real pixels without a Project
- **WHEN** an authorized caller previews a supported compound
- **THEN** it SHALL receive a retrievable image and explicit context metadata, not only a validation or plan result, and no Project SHALL be created

#### Scenario: Sequence failure
- **WHEN** a required frame fails or the job is cancelled before completion
- **THEN** no complete successful sequence manifest SHALL be published

#### Scenario: Manifest outcome and cancellation race
- **WHEN** failure is injected before artifact commit or cancellation wins its ordering point
- **THEN** no readable successful artifact SHALL appear; if commit wins and its reply is lost, matching same-epoch retry SHALL recover the original minimal outcome without duplicate publication

### Requirement: Bounded visual work and draining cancellation
Finite advertised limits SHALL bound graph expansion, surface pixels/live bytes, decoders, CPU/GPU slots, caches, prepared jobs and artifact size/count/lifetime. Authorization SHALL precede accessor/decode/admission and be rechecked on cache access and delivery. Cancellation SHALL suppress late delivery while permits/pins remain held until actual worker/decoder/GPU completion. M0/M1 namespaced retries, tombstones, reserved same-channel control and minimal outcome-read SHALL remain in force. Staging, committed and expired-but-not-deleted file bytes/counts SHALL remain charged until actual cleanup succeeds. Cleanup backlog SHALL be bounded and quota exhaustion SHALL refuse new work, even when logical jobs are cancelled or artifacts expire.

#### Scenario: Cancelled GPU work still runs
- **WHEN** a cancelled job still occupies all GPU capacity
- **THEN** another job SHALL not be admitted until actual completion, while same-channel revoke and minimal lookup SHALL remain serviceable

#### Scenario: Artifact expires or permission changes
- **WHEN** artifact TTL or read permission expires after a successful operation
- **THEN** matching same-epoch retry SHALL return only the authorized original minimal outcome without rerendering or restoring pixel access

#### Scenario: Cleanup failure does not free disk quota
- **WHEN** cancellation/expiry is followed by failed staging or artifact deletion
- **THEN** those files SHALL remain charged and repeated cancellations SHALL not admit work beyond configured disk capacity

### Requirement: Thin runtime discovery and sanitized diagnostics
Discovery SHALL separately report structural validity, executable runtime profiles and request readiness with on-demand schemas and finite limits. Diagnostics SHALL identify qualified source locations without private paths/credentials. Tool budgets SHALL remain total below 150000 bytes and each entry below 36000 bytes. Timeline module instances, advanced typography and executor capabilities SHALL not be advertised as delivered by M2.

#### Scenario: Tool budget and unavailable downstream capability
- **WHEN** M2 tools are listed or a downstream capability is requested
- **THEN** existing schema budgets SHALL hold and unavailable Project-instance/executor operations SHALL not return success
