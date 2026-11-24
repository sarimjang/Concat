# agent-execution — Candidate Specification

Unregistered draft; no capability ownership or implementation authorization.

## Purpose
Permit optional real parallel agent work while retaining equal single-agent creation capability and one document authority.

## ADDED Requirements

### Requirement: Optional authorized executor
Disabled multi-agent mode SHALL prevent additional worker dispatch while preserving all supported single-agent authoring operations. Enabled mode SHALL require a configured authorized executor adapter that actually launches independent worker contexts. It SHALL NOT itself authorize external spending, uploads or arbitrary programs.

#### Scenario: No executor
- **WHEN** multi-agent mode is enabled without an authorized executor
- **THEN** dispatch SHALL report unavailable and SHALL NOT launch a paid/network worker

#### Scenario: Real overlap
- **WHEN** two independent tasks have authorized worker capacity
- **THEN** distinct executor-backed worker contexts SHALL be able to reach a barrier before either finishes, with separately identified artifacts

### Requirement: Enforced worker tool and credential boundary
The proposed v1 executor SHALL use a trusted coordinator/broker and restricted delegated worker tool contexts. Workers SHALL not inherit owner credentials, unrestricted filesystem/shell/network/subprocess tools, server discovery secrets or other tasks' private artifacts. Allowed data access SHALL occur through a scope-enforcing broker. Adapters unable to enforce this boundary SHALL report scoped execution unavailable rather than rely on prompt instructions. This guarantee SHALL not claim protection from a compromised host, same-user arbitrary malicious process or untrusted broker. The executor trust model remains an explicit user-approval gate before enabling this capability.

#### Scenario: Inherited owner access detected
- **WHEN** adapter preflight detects that a worker could read an owner credential or use unrestricted local/network tools
- **THEN** scoped multi-agent dispatch SHALL remain unavailable and SHALL not silently launch an unconfined worker

#### Scenario: Restricted worker asks for a private file
- **WHEN** a worker requests data outside its granted roots/resources through the available tool interface
- **THEN** the broker SHALL refuse and SHALL not expose a direct filesystem bypass

### Requirement: Scoped dependent task admission
The host task registry SHALL be separate from the editable Project and undo history. Task grants SHALL be bound to authenticated callers, document epoch, task scope and revocation. Dependencies SHALL specify required artifact/receipt identities. Local resource limits SHALL be enforced by Concat; external limits and reported costs SHALL be attributed to the executor instead of claimed as provider guarantees.

#### Scenario: Missing predecessor artifact
- **WHEN** a predecessor exits without the required artifact digest
- **THEN** the dependent task SHALL remain blocked rather than be reported as running

#### Scenario: Spoofed task scope
- **WHEN** a worker supplies another task's label or an unauthorized grant
- **THEN** submission SHALL be rejected regardless of the visible actor name

### Requirement: Cancellation expiry and mode changes
Cancellation/lease expiry SHALL prevent late results from committing through the authority. Disabling multi-agent mode SHALL stop new dispatch and revoke uncommitted worker grants, without silently undoing committed work. Runtime task state SHALL not be inferred from cursor animation or heartbeat alone. A local resource permit SHALL remain occupied until the underlying work actually ends or its cleanup is confirmed, even when its task is logically cancelled, lost or expired. Logical task termination SHALL not be treated as resource-release completion.

#### Scenario: Mode disabled during work
- **WHEN** the user disables multi-agent mode while workers are running
- **THEN** no new workers SHALL start and uncommitted late results SHALL be denied; already committed edits SHALL remain

#### Scenario: Cancelled task still occupies the GPU
- **WHEN** a cancelled or lost task still has an executing GPU job and the configured GPU capacity is exhausted
- **THEN** another GPU job SHALL remain unadmitted until the existing job actually ends or cleanup is confirmed; marking the task cancelled SHALL not release the permit early

#### Scenario: Worker lost
- **WHEN** a worker lease expires without completion
- **THEN** its status SHALL become lost/expired rather than completed

### Requirement: Semantic non-authoritative presence
Presence SHALL identify document epoch, task, event source and semantic object/time anchors. It SHALL expire and remain distinct from canonical document state and the user's playhead/selection. Proposed, running and committed states SHALL be visually distinguishable without relying only on color. Presence publishers SHALL be authenticated and limited to their own granted task/document anchors; subscriptions SHALL filter events by the recipient's visibility grants.

#### Scenario: User does not follow a worker
- **WHEN** a worker changes its activity anchor
- **THEN** the user's playhead and selection SHALL remain unchanged unless the user explicitly enabled following

#### Scenario: Forged presence or unauthorized subscription
- **WHEN** a worker publishes an activity event for another task or subscribes to an unauthorized document's events
- **THEN** the publisher/subscriber operation SHALL be refused without exposing that task's or document's state

### Requirement: Honest acceleration evidence
Parallel acceleration claims SHALL compare equal-quality completed workloads against a serial baseline under stated total resource and data permissions. Measurements SHALL include end-to-end authoring/inference, waiting, integration, conflicts, rendering and review, with cold/warm cache conditions and external costs identified. Worker counts or microbenchmarked commit latency alone SHALL not establish speedup.

#### Scenario: Overlap without elapsed improvement
- **WHEN** workers overlap but the accepted result takes no less total time than the serial baseline
- **THEN** the report SHALL distinguish demonstrated parallel execution from unproven acceleration
