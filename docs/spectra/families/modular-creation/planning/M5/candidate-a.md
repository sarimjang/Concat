# M5 Plan A — Optional agent execution

## Why / What

Independent module authoring can overlap, but parallel workers require more than task labels and progress events. Introduce an optional, bounded execution service that dispatches independent authenticated workers, reconciles immutable outputs, and submits reviewed integration through the existing document authority.

Current code is not that service: Hub queues lack principals, search can defer before dispatch, Session revisions are private, and API `Book` evicts finished jobs after 32 entries. `SingleFlight` provides useful job ownership, not a durable DAG or retry ledger. M0–M4 remain planned predecessors, not implemented guarantees.

## Owns / References / Non-goals / Impact

**Owns:** agent-execution only.

**References:** document-authority, creation-modules, composition-evaluation, module-authoring, project-ownership, export-queue, mcp-tool-surface; contract-v3 and BOUNDARIES a7/b1/c/e9.

**Non-goals:** multi-human collaboration, mandatory recipes, arbitrary executables, OS sandboxing, cross-authority transactions, autonomous publication, new renderer semantics, or guaranteed speedups.

**Impact:** new host execution service, executor adapter, broker, bounded execution journal, thin API/MCP operations, and GUI activity/control panel. Preserve single-agent authoring and existing ProjectLock ownership. Apply requires M0/M3 archive; M4 is optional. No provider authorization is granted by this plan.

## Design

### 1. Versioned execution records

Strict schemas reject unknown fields, duplicate keys, excessive nesting and unsupported versions.

- **RunV1:** `runId`, `runEpoch`, owner principal, document authority/epoch, immutable DAG digest, executor/configuration fingerprint, consent reference, resource profile, monotonic event sequence, state and outcome summary.
- **TaskV1:** run-local nonreused `taskId`, semantic objective, dependency edges, input snapshot digests, readset, allowed output union, grant references, retry policy and integration policy.
- **AttemptV1:** `attemptId`, task specification digest, authenticated worker principal, executor identity, dispatch nonce, lease/fence generation, timestamps, operation references, output digest, disposition and outstanding-resource accounting.
- **Dependency edge:** producer task plus required accepted output slot/schema/digest or authoritative receipt identity. Process exit alone never satisfies an edge.
- **Readset:** authority/epoch/revision plus scoped semantic anchors and pinned definition/resource/runtime fingerprints. It narrows validation, never replaces global document CAS.
- **OutputV1:** closed union of immutable draft reference, typed proposed M3 intent, bounded diagnostic report, or authorized preview artifact reference. No complete replacement Project, executable code, filesystem path, credential or arbitrary command.

A finite `ExecutionProfileV1` bounds record sizes, runs, tasks, edges, attempts, DAG depth, events and retention. Reject cycles separately from expansion/resource excess. Freeze the DAG at start; replanning creates an explicitly linked new run.

### 2. Deterministic state machines

A single execution-service reducer assigns event sequence numbers. Timers, dispatch acknowledgements and completions become explicit events; replaying recorded events reproduces state without repeating effects.

**Run:**  
`planned → active → settling → completed | partial | failed | cancelled`  
Recovery may enter `reconciliationRequired`. Execution outcome and resource settlement remain separate; completed authoring can still have unresolved cost accounting.

**Task:**  
`blocked → ready → executing → validating → accepted`  
Branches: `retryPending`, `needsReview`, `failed`, `cancelled`, `dependencyFailed`. Only accepted, identity-checked outputs release successors. “Accepted output” does not mean “Project committed”; integration tasks require the authoritative commit receipt.

**Attempt execution:**  
`reserved → dispatchPending → running → resultReceived → finished`  
Ambiguous dispatch/disconnection enters `unknown`. Cancellation fences delivery immediately, then drains actual work.

**Attempt disposition:** `pending | accepted | rejected | superseded`.  
**Settlement:** `held | draining | unknown | settled`.

These separate dimensions avoid declaring cancelled providers stopped or conflating rejected output with released GPU capacity.

Ready tasks use stable topological priority and task-ID tie-breaking. Real completion order may vary; scheduler determinism does not promise deterministic model output. Fixed integration order prevents completion timing from choosing document-write order.

### 3. Dispatch, retry and recovery

Reserve capacity and journal the dispatch intention before invoking the adapter. Each worker has an independent execution context and real task-scoped transport credentials.

Transport resend uses the same attempt/dispatch nonce. The trusted adapter must deduplicate acceptance and support lookup. If it cannot establish whether work started, retain `unknown`; do not launch a replacement automatically.

A retry attempt receives a new attempt ID and principal after the previous attempt is fenced and resources reconciled. Attempts are bounded; provider retries consume their own request/token reservations.

Broker operations retain distinct `operationId`s. Lost operation replies use canonical-intent, same-epoch ledger-first lookup/retry—not a new operation ID. Expired prepared handles or revoked mutation grants do not erase permitted minimal receipt lookup.

Duplicate result with identical digest returns its original disposition; differing digest is a collision. Late, fenced, superseded or old-epoch output cannot satisfy dependencies or mutate anything.

Restart changes run epoch, fences prior workers, and pauses dispatch. Recover bounded journal records, query executor accounting, and reconcile still-live authority receipts. Changed document/workspace epochs produce `sessionChanged`; historical artifact existence is not proof that a particular operation committed. Unknown outcomes require authorized inspection and explicit replanning, never blind resubmission. Journal corruption fails closed. No cross-crash exactly-once claim.

### 4. Worker policy and reconciliation

**Workers cannot write the document or publish.** They receive minimal authorized snapshots and attempt-private immutable workspaces. Allowed transforms produce new draft snapshots.

Workers may explicitly offer outputs to a named coordinator through M1 read/copy grants. Copy preserves resource and redistribution restrictions. A digest is neither a capability nor permission to probe existence.

The coordinator validates output shape, dependency/readset identities, canonical structure, runtime readiness where required, and resource rights. It then prepares typed M3 integration against the current document revision. GUI changes cause ordinary busy/conflict responses; refresh and reprepare explicitly, never silently rebase.

Publication and instance commit remain separate authorized operations. Previously committed tasks survive later failure. Compensation requires an explicit new operation; receipt undo remains limited to the current eligible history top. No repeated global Undo or automatic publication deletion.

### 5. Security and executor configuration

Choose a vetted, broker-controlled adapter—not unrestricted agent CLI subprocesses. Configuration pins adapter/version, provider/model endpoint, tool allowlist, limits, data categories, retention policy and explicit later egress/cost approval.

Provider credentials remain in the trusted connector, never task context or worker environment. Disable native shell, filesystem, browsing, plugin and provider-hosted tool execution. All requested tools are parsed as untrusted structured requests and routed through the broker. An adapter unable to enforce this is unavailable.

Broker authorization precedes Hub search/deferred paths; underlying M0/M1/M3 authorities independently revalidate principals, scopes, complete diffs and delivery rights. Legacy RPC, subscriptions, artifact downloads and queued responses are default-deny.

Project text, metadata, dependency descriptions and model output are data, not authorization. Sanitize diagnostics and activity; omit raw prompts, secrets and private reasoning. Trusted broker/connector code is inside the trust boundary; hostile same-UID processes or arbitrary third-party executors require a separate deployment/security decision.

### 6. Resources, cancellation and controls

Bound workers, model concurrency/requests/input-output tokens, tool jobs, queue length, draft/asset/artifact bytes, staging and cleanup backlog, CPU/GPU/decode slots, caches, journal bytes and control capacity.

Reserve before admission; use stage-specific acquisition without holding one scarce resource while waiting indefinitely for another. Existing export ownership and analysis leases remain authoritative. Actual unfinished native work retains permits; undeleted files retain byte charges.

Maintain estimated, reserved, reported and unresolved provider costs separately. Unknown billing/work blocks reuse of its reservation. Provider limits are contractual/reporting capabilities, not fabricated hard spend guarantees.

Run cancellation stops new dispatch, fences results, and aggregates per-authority task-revoke acknowledgements. Report pending, failed and already-committed outcomes separately; no atomic document/workspace cancellation claim.

Mode off rejects new worker dispatch without removing serial authoring. Explicit serial fallback uses the same validated outputs and authority gates, after fencing/reconciliation—not while an unknown worker may still act.

### 7. GUI and MCP

Expose thin `start`, `inspect`, `cancel`, `outputs` and paginated status/event operations; owner-authorized start pins consent/configuration. Preserve tool-list budgets: total under 150,000 bytes, individual entry under 36,000.

Show actual dispatch/running/validation/commit/draining states, partial commits, pending revocations, unresolved costs and actionable retry/review controls. Presence is sanitized, expiring activity bound to document/epoch/task and semantic anchors; it neither changes Project state nor moves the playhead. Event gaps trigger scoped status refresh. No shadow Session or caller-supplied actor identity.

## Requirements and scenarios

1. **The system SHALL preserve optional execution.** Given mode off, worker start is refused while single-agent authoring remains available.
2. **The system SHALL dispatch real authenticated execution contexts.** Given two independent tasks, two workers perform broker operations; forged actor labels cannot access either workspace.
3. **The system SHALL reconcile before retrying.** Given an accepted dispatch with lost acknowledgement, lookup/resend cannot create a second execution; unresolved acceptance blocks replacement.
4. **The system SHALL reject stale results.** Given cancellation, epoch change or dependency replacement, late output cannot release successors or commit.
5. **The system SHALL preserve authority semantics.** Given lost commit response and revoked mutation grant, permitted matching receipt lookup returns the prior outcome without recommit.
6. **The system SHALL retain outstanding reservations.** Given blocked native work or unknown provider usage, cancellation cannot admit replacement work against that reservation.
7. **The system SHALL expose partial outcomes honestly.** Given publication success and instance conflict, retain publication ACL/receipt and report the failed integration separately.

## Alternatives and causal falsifiers

- **Unrestricted subprocess versus restricted broker:** unrestricted tools permit credential/IO bypass → select enforced broker → any native-tool escape falsifies confinement.
- **Direct worker writes versus private proposals:** parallel writes amplify CAS conflicts → serialize coordinator integration → any worker document mutation or silent stale merge falsifies the policy.
- **Timeout-as-failure versus explicit uncertainty:** lost replies can duplicate work/charges → nonce lookup and retained reservations → duplicate execution or premature capacity release falsifies reconciliation.

## Implementation tasks

1. Confirm predecessor handoffs, interface drift and trust approval.
2. Define strict records, limits and deterministic reducer.
3. Implement bounded journal, replay and epoch fencing.
4. Implement authenticated broker and private-workspace policy.
5. Implement executor dispatch/lookup/deduplication contract.
6. Add dependency admission and stable integration ordering.
7. Add output validation, sharing and M3 reconciliation.
8. Add operation lookup, retry and restart recovery.
9. Add resource/cost accounting and draining.
10. Add aggregated cancellation and serial fallback.
11. Add thin API/MCP and GUI controls.
12. Add fault-injection, security and comparative acceptance suites.

## Acceptance and predecessor impacts

Run deterministic local workers over independent Tile/Pair creation and dependent integration. Exhaustively test bounded event permutations around dispatch, result, revoke and commit barriers; require zero unauthorized deliveries, duplicate effects, stale acceptance or quota overruns. Saturated data queues must still admit reserved control operations. Local tests establish plumbing, not AI quality or speedup.

Later, separately authorized provider trials compare serial/parallel end-to-end wall time, tokens, cost, peaks and successful quality-gated outputs under equal cache/provider/resource conditions. Include orchestration, retries, merge and review; publish failures and negative speedups.

No predecessor semantic amendment proposed: consume M0 authentication/CAS/receipts, M1 immutable sharing/rights, M2-wide artifact/admission, M3 typed integration, and optional M4 registry capabilities unchanged. Missing enforcement seams require owner-reviewed extensions before implementation.

### Critical Files for Implementation

- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/agent_execution.rs — Proposed execution service and reducer.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-server/src/hub.rs — Authenticated dispatch and deferred/control routing.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-api/src/message.rs — Versioned execution requests, replies and events.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/jobs.rs — Native ownership and draining integration.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat/src/studio.rs — Real Session integration and activity controls.
