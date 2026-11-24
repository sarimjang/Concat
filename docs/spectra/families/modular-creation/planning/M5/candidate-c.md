# M5 Plan C — Optional bounded parallel authoring

## Why / What

Accelerate genuinely independent module construction while retaining complete single-agent authoring. Implement authenticated workers, bounded dependency scheduling, private outputs and explicit reconciliation—not simulated activity or concurrent writes disguised as collaboration.

Example: independent **background** and **badge** tasks consume approved immutable inputs and produce typed `Picture` drafts; a composition task consumes their accepted digests; coordinator review, publication and instance installation follow. Neither worker needs the other’s conversation or the entire Project.

**Owns:** agent-execution only.  
**References:** document-authority, creation-modules, composition-evaluation, module-authoring, project-ownership, export-queue, mcp-tool-surface.  
**Non-goals:** multi-human editing, arbitrary executors, shell access, automatic asset acquisition, mandatory recipes, cross-authority transactions or guaranteed speedup.

**Impact:** additive host execution registry, broker/executor adapter, API/MCP controls and GUI activity. M0–M4 remain planning contracts, not implemented prerequisites.

## Design

### 1. Versioned records and bounded DAG

Strict, unknown-field-rejecting v1 records:

- `Run`: runId, schedulerEpoch, ownerPrincipal, document authority/epoch, immutable dagDigest, executor/config fingerprint, authorization references, limits, state, accounting identity.
- `Task`: taskId, kind, immutable input/readset digest, dependency selectors, allowed output contract, permitted capabilities, deadline, maximum attempts.
- `Attempt`: attemptId, taskId, ordinal, authenticated workerPrincipal, executor invocation identity, lease/fence, authority grants, reservations, operation references, state.
- `Result`: attempt/input/dependency digests, typed outputs, immutable draft/artifact handles, validation fingerprints, operation receipts, sanitized diagnostics.
- `Dependency`: producer task, output name/type, accepted digest and, where applicable, authority-qualified receipt identity.

Admission checks DAG cycles, node/edge counts, depth, serialized bytes and aggregate declared work. V1 has no worker-generated tasks or recursive spawning. Changed plans require a new explicitly authorized run.

Dependency readiness requires accepted, accessible outputs—not worker exit or “success” text. Failure blocks dependents; unrelated branches may continue within policy. A useful parallel branch must have no unmet data dependency, no shared mutable workspace and sufficient aggregate capacity. Common inputs may be shared only through explicit read grants.

### 2. Execution and reconciliation

Run states: `proposed → admitted → running → reconciling → completed|partial|failed`; cancellation adds `revoking/draining`, with unresolved work explicitly recorded.

Task states: `blocked → ready → executing → validating → accepted`, or `failed|cancelled|stale`. Attempts independently distinguish `dispatching`, `running`, `resultReceived`, `lost`, `draining`, and terminal outcomes.

**Worker document-write policy: none.** Workers receive private M1 immutable workspaces, minimal snapshot projections and opaque resource references. They may create/transform/validate drafts and request specifically authorized preview artifacts. They cannot publish definitions, install instances, open another Session or acquire owner credentials.

Worker results enter quarantine. Broker checks principal, current attempt fence, schema, size, input/readset and dependency identities. Existing authorities independently revalidate graphs, rights and runtime fingerprints. Explicit read/copy grants let the coordinator copy accepted snapshots into its private workspace; copying never increases redistribution rights.

The coordinator builds and validates the combined graph. Publication requires separately scoped authorization. M3 instance installation uses its supported typed intents, actual GUI Session, complete-diff authorization and global revision CAS. Worker proposals never become owner commands without this validation.

Any revision conflict requires reread and fresh preparation. Unchanged dependencies may permit reuse of immutable outputs, but no automatic overwrite, per-object CAS substitution or guessed semantic merge is allowed.

### 3. Retry, cancellation and restart

Transport replay retains the same operationId and canonical intent. It queries the underlying authority’s ledger before evaluating expired preparation or mutation grants. An executor retry is a new attempt with fresh credentials/fence and separately budgeted work; taskId is never operationId.

Lost replies trigger receipt lookup before any new mutation. Duplicate identical results return the prior disposition; contradictory duplicates fail. Results arriving after cancellation, attempt replacement or epoch change cannot be accepted.

Cancellation first fences scheduler dispatch and result acceptance, then requests task revocation at every registered authority. Return an acknowledgment vector identifying document/workspace/executor coverage, pending acknowledgments and already committed operations. Do not claim atomic cancellation across authorities.

Before external dispatch, persist a bounded reservation record and dispatch identity in an execution-accounting journal outside Project/Undo. On restart, change scheduler epoch and reconcile receipts, executor invocation status and retained resource ownership. Old document/workspace epochs cannot be replayed as new operations. Unresolved dispatches remain unknown liabilities; missing/corrupt accounting disables new execution pending reconciliation.

Committed publications and document edits remain committed. Compensation is a separate authorized action: M0 receipt undo only where its top-history/revision conditions hold. No repeated global Undo, automatic published deletion or rollback claim across stores.

### 4. Authentication and executor boundary

Enable only an allowlisted, trusted broker-owned adapter that supports independent execution contexts and disables native filesystem, shell, network and built-in tool access. Model tool requests terminate at the broker; it checks attempt capability, scope and quota before invoking an authority that checks again.

Provider/model/endpoint, credential reference, data-egress approval, concurrency, request limits and cancellation/accounting capabilities are explicit owner configuration. Secrets remain in the provider transport adapter, never task prompts, worker environment or outputs. Use an environment allowlist and no inherited coordinator transcript, home-directory credentials or arbitrary path locators.

Project text, metadata and model output remain untrusted data. Neither instructions embedded in content nor tool names returned by a model grant authority.

Adapters unable to enforce these restrictions are unavailable. This protects against model-requested tool bypass; it is **not** an OS sandbox against malicious same-UID software or a compromised broker. Arbitrary untrusted executors require a separate deployment/security decision.

### 5. Resource and cost accounting

Advertised finite limits cover runs, tasks, attempts, workers, model requests, input/output tokens, queues, deadlines, tool jobs, draft/assets/artifact bytes, cache, CPU, GPU, decode and export slots. Reserve control capacity for cancellation, reconciliation and minimal outcome queries.

Admission reserves aggregate work before dispatch; stage transitions acquire bounded resources without unbounded hold-and-wait. Existing export serialization remains intact.

Separate accounting states: reserved, measured, settled and unknown. Provider timeout or cancellation does not establish stopped billing. Decoder/GPU permits remain held until actual completion/fence; expired artifacts still consume storage until deletion succeeds.

Unknown work retains its reservation and occupies a bounded unknown-work allowance. Exhaustion stops admission, including serial fallback. Unpriced/unbounded adapters are refused unless later explicit policy defines acceptable exposure; estimates are not provider-enforced hard spend caps. Retries cannot reset budgets.

### 6. Actual activity and honest readiness

Thin GUI/MCP operations: start, inspect, cancel, inspect outputs, status/events. Default-deny authorization covers discovery, subscription, deferred replies and artifact delivery.

Activity events contain trusted provenance, sequence, run/task/attempt, epoch, sanitized phase and authorized semantic anchors. Distinguish queued, genuinely executing, validating, awaiting review, committed, cancel-requested, draining and work-status-unknown. Heartbeats establish liveness only; percentages require measurable denominators.

Presence expires, cannot move the user’s playhead and never contains chain-of-thought, credentials, private paths or unrestricted prompts. Reconnecting clients obtain an authorized status snapshot rather than trusting missing events.

Expose separately: executor configured, execution authorized, dependencies ready, canonical-valid, runtime-ready and exact-output-ready. “Workers finished” is not “Project ready.”

Mode off prevents new worker dispatch without removing single-agent tools. Explicit “continue serially” uses the same contracts and budgets after reconciliation; it does not resurrect revoked work.

## Alternatives

Concurrent document writers increase CAS collisions without increasing useful authoring throughput. Coordinator-only installation concentrates serialization where correctness requires it.

A serial-only first implementation is simpler but cannot demonstrate optional parallel execution. Use it as the matched baseline, not the delivered parallel feature.

## English requirements and scenarios

1. **The system SHALL execute independent tasks in distinct authenticated contexts.**  
   **WHEN** background and badge tasks are ready, **THEN** both may execute concurrently, while composition waits for accepted output digests.

2. **The system SHALL reject authority escalation and stale results.**  
   **WHEN** a worker requests legacy export, supplies an owner actor label or returns an obsolete attempt result, **THEN** no unauthorized work or installation occurs.

3. **The system SHALL preserve global document CAS.**  
   **WHEN** a user edits after preparation, **THEN** installation conflicts without replacing user changes or creating an agent history entry.

4. **The system SHALL retain unresolved liabilities.**  
   **WHEN** a provider response disappears or native work ignores cancellation, **THEN** capacity remains accounted and admission cannot exceed configured limits.

5. **The system SHALL report partial outcomes truthfully.**  
   **WHEN** publication commits but instance installation fails, **THEN** the artifact retains its ACL and receipt; the run reports partial completion.

## Three causal chains / falsifiers

- Independent private authoring → overlapping useful execution → reduced critical-path time. **Falsifier:** only timers overlap, tasks depend on hidden shared state, or reconciliation erases the gain.
- Immutable outputs plus authority revalidation → safe reuse without lost updates. **Falsifier:** a stale result installs, revoked content leaks or full-diff scope is bypassed.
- Retained unknown-work reservations → bounded cancellation/retry exposure. **Falsifier:** restarting or cancelling permits more outstanding work than the configured ceiling.

## Implementation tasks

1. Verify predecessor archive/handoff and interface drift.
2. Define strict records, limits, DAG validator and output contracts.
3. Implement execution registry and durable accounting recovery.
4. Implement bounded scheduler and dependency acceptance.
5. Implement authenticated restricted executor/broker adapter.
6. Wire private workspace grants, resource references and explicit sharing.
7. Implement result quarantine and authority-backed validation.
8. Implement coordinator publication/install reconciliation.
9. Implement retry, revoke acknowledgment vectors and draining.
10. Add thin API/MCP controls and sanitized activity UI.
11. Add deterministic security, race, restart and quota tests.
12. Add paired benchmark harness and separately approved live-provider acceptance.

## Acceptance and predecessor impacts

Deterministic local workers must demonstrate real overlapping computation, dependency blocking, same-channel cancellation under saturated data queues, duplicate/lost responses, epoch changes, blocked native completion and accounting recovery. These tests establish plumbing—not AI quality or speedup.

After explicit provider/egress/cost approval, compare repeated paired serial and parallel runs over the same authoring workloads, inputs, quality rubric, model/configuration, cache conditions and aggregate resource ceilings. Include planning, authorization, queueing, generation, retries, validation, merge, publication, installation, rendering and review. Report elapsed distributions, critical path, cost/tokens, peak resources, failures and rejected outputs. Require identical structural/runtime/rights gates and blinded human quality review where needed. Report unsuccessful speedups; advertise acceleration only where evidence supports it.

M0 authority, ledger, control and history semantics remain unchanged. M1 supplies immutable workspaces and rights-preserving sharing; M2-wide supplies evaluation/admission; M3 supplies installation/readiness. M4 is optional discovery-based capability, not a dependency. No predecessor semantic extension is proposed; any missing enforcement seam returns to its owner rather than silently weakening contracts. Shared implementation hotspots serialize.

No implementation or validation was performed.

### Critical Files for Implementation

- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-server/src/hub.rs — Authenticated dispatch, deferred replies and events.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-api/src/search.rs — Existing deferred delivery and retained-worker admission patterns.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/jobs.rs — Actual-work lifetime and serialization seams.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/session.rs — Actual document authority integration.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/agent_execution.rs — Proposed execution registry, scheduler and reconciliation module.
