# M5 Plan B — Broker-owned execution, private worker outputs

## Why / What

Optional parallel agents can accelerate independent module authoring without turning the document into a shared mutable workspace. Implement real dispatch, independent execution contexts, authenticated tool calls, dependency scheduling and reconciled outputs—not simulated activity.

**Owns:** agent-execution only.  
**References:** document-authority, creation-modules, composition-evaluation, module-authoring, project-ownership, export-queue, mcp-tool-surface; contract-v3 and reviewed M0/M1/M2-wide/M3.  
**Non-goals:** multi-human collaboration, arbitrary executable agents, OS sandboxing, mandatory recipes, automatic publishing, cross-authority transactions, changed rendering semantics.  
**Impact:** additive API/MCP/UI, host execution registry, trusted executor adapter and resource accounting. Single-agent authoring remains complete.

Predecessors are parked plans, not implemented interfaces. Apply requires M0/M3 archive and transitive handoffs; M4 is optional. Shared hotspots serialize.

## Architecture and security decision

Choose a **broker-owned model/tool loop**. Each attempt receives an independent conversation and actual delegated transport credential mapped to an authenticated principal. Actor names are display data only. The credential stays in trusted execution plumbing, never model messages.

Trust boundary:

- Trusted: transport authentication, broker, approved adapter, authority implementations and configured provider transport.
- Untrusted: Project text/metadata, model responses, tool arguments, claimed progress and worker outputs.
- Excluded: malicious same-UID processes, compromised broker, arbitrary third-party executors. Supporting these requires a separate deployment/security decision.

The adapter sends only explicitly scoped input snapshots to an approved endpoint/model. Provider credentials remain in the broker’s secret store; no inherited owner token, environment, conversation, home directory, shell, filesystem tools, browsing, plugins or additional MCP connections. Provider-native execution tools must be disabled. Adapters unable to enforce this are unavailable—not “restricted by prompt.”

Tool calls pass through broker allowlisting and underlying M0/M1/M3 authorization. Authentication precedes deferred routing, including `search_later`; legacy RPCs, queued replies, events and artifact reads remain default-deny. Redirects and endpoint changes require configuration validation, not model approval.

**Worker policy:** no document mutations, publication, export submission or delegation. Workers may read scoped snapshots, create/transform private immutable M1 drafts and request separately granted M2 preview/artifacts. Export, publication and document integration belong to a separately constrained integrator.

## Versioned bounded data

Strict v1 schemas reject unknown fields, duplicate keys, unsupported versions and excessive sizes.

- `Run`: runId, runEpoch, ownerPrincipal, document authority/epoch, DAG digest, policy/config fingerprints, task IDs, admission limits, state, sequence.
- `Task`: taskId, semantic target, dependency edges, input snapshot digests, readset, allowed-output union, acceptance gates, retry/deadline limits.
- `Attempt`: attemptId, ordinal, authenticatedPrincipalId, executor identity, dispatch nonce, authority-specific task/grant references, input digest, operation references, resource reservations, execution state.
- `Dependency`: predecessor task, accepted output digest and required artifact/receipt identities—not merely predecessor termination.
- `Output`: attempt/input identity, draft snapshot or typed proposed M3 intent, dependency/readset digests, bounded diagnostics and explicitly shared artifact references.
- `Readset`: authority/epoch/revision where applicable, semantic anchors, definition/resource digests and runtime/profile fingerprints.

Finite discoverable limits cover runs, tasks, edges, graph depth, attempts, messages, output bytes and retained terminal identities. Validate DAG acyclicity separately from depth/expansion limits. No model-generated DAG expansion during execution; amendments require a newly validated run.

## Lifecycle and reconciliation

Run: `proposed → admitted → running → reconciling → succeeded | partial | failed | cancelled`; unresolved work remains `reconciling`.

Task: `blocked → ready → executing → validating → accepted → integrating → committed`; alternatives include `rejected`, `needsReplan`, `failed`, `cancelled`.

Attempt execution: `reserved → dispatched → running → completed`, or `stopRequested → draining → stopped`; lost execution becomes `unknown`. Acceptance and resource-drain states are independent.

Dispatch uses an authenticated acknowledgement and nonce. Repeated dispatch/result delivery with the same identity and digest is idempotent; differing content is a collision. Transport retries do not create attempts. A semantic retry creates a fresh attempt/principal/grants only after previous rights are fenced and outstanding reservations remain accounted for.

Underlying mutations retain M0/M1 canonical-intent, ledger-first retry. `operationId` is never `taskId`. Lost replies trigger authorized receipt lookup, not blind mutation replay.

On restart, runEpoch changes and all old result submissions are rejected. A bounded durable execution journal preserves outstanding reservations and authority references, but is not a replacement operation ledger. Reconcile surviving authorities; changed epochs return `sessionChanged`. Unknown external execution/cost remains quarantined until evidence resolves it or an explicitly authorized policy accepts additional exposure. Never infer “not committed” from missing receipts after restart.

## Sharing and integration

Workers cannot inspect sibling workspaces. Output submission requires explicit read/copy grants to the integrator; digest knowledge is not permission. Copies retain resource restrictions and never acquire redistribution rights automatically.

The integrator validates output shape, graph/runtime readiness, dependency identities and task acceptance criteria. It then constructs typed M3 intents from accepted data; arbitrary returned Project objects or command strings are rejected.

Document integration is serialized through the real GUI Session, using current global revision CAS, pending-interaction busy handling, server preparation and complete indirect-diff authorization. A changed readset requires revalidation/replanning; unrelated changes still require fresh preparation against the current global revision.

Publication, instance commit and export are distinct explicitly authorized operations. Publication success followed by document conflict leaves the artifact under its original ACL. No automatic deletion, ACL expansion or rollback. Compensation uses a new authorized operation; receipt undo is limited to M0’s eligible top-history case.

## Cancellation and costs

Register every participating authority/task mapping before issuing usable grants. Cancellation first closes broker dispatch/result acceptance, then requests revocation independently from each authority.

Status returns:

- Per-authority `pending | acknowledged | unavailable | epochChanged`.
- Known committed operation receipts and unresolved outcomes.
- Executor stop/drain state.
- Provider usage and unresolved exposure.

A workspace revoke cannot imply document revoke. A committed operation remains committed; task cancellation prevents later work without secretly undoing history. Late results are rejected, while legitimate receipt lookup remains available.

Admission bounds workers, concurrent model requests, requested tokens, tool jobs, CPU/decode/GPU/export slots, queued data, reserved control capacity, draft/resource/artifact bytes and cleanup backlog. Use stage-specific acquisition without unbounded hold-and-wait.

Cancellation does not release permits until threads/decoders/GPU fences actually finish. TTL does not reclaim bytes until deletion succeeds. Unknown provider requests retain request/cost reservations; exceeding the uncertainty allowance blocks new dispatch. Report requested limits, estimates, reported usage and unknown charges separately—no fabricated hard spend cap.

Existing `Book` evicts finished jobs after 32 entries: it is not a ledger. `SingleFlight` supplies useful job ownership, not provider termination evidence. ReaderPool’s per-key limits are not global decode admission.

## UI and MCP

Thin operations: capabilities/schema, start, inspect, cancel, retry, output-read and explicit integrate. Mode defaults off; disabling rejects new dispatch and stops admission without erasing ongoing work. Offer cancellation separately.

Show DAG dependencies, actual execution stage, blocked reasons, review-needed outputs, committed revisions, partial cancellation and unresolved costs. Presence is sanitized, transient, TTL-bound and scoped to document/epoch/task/semantic anchors; never private reasoning, canonical Project data or playhead control.

Reconnect uses authoritative inspect plus bounded sequence events; event loss never decides outcomes. Preserve MCP budgets: total tools/list below 150,000 bytes, each entry below 36,000.

## Alternatives

Direct worker document writes increase CAS contention and authority exposure; defer. Generic CLI agents cannot reliably prevent native-tool bypass without a separate isolation design; reject for v1. Serial execution remains available using the same tasks and quality gates, or users may continue normal single-agent authoring.

## Three causal chains / falsifiers

1. Untrusted content requests broader tools → broker allowlist plus transport authority → no elevation. **Falsifier:** forged actor, search route or artifact request reveals unauthorized data or initiates egress.
2. Independent private drafts → explicit sharing and serialized CAS integration → parallel authoring without lost updates. **Falsifier:** stale output overwrites a GUI edit or exposes sibling content.
3. Stop acknowledgement differs from completion → retained reservations and per-authority reconciliation → no cancellation-driven oversubscription. **Falsifier:** blocked native work or unknown provider requests free capacity prematurely.

## Requirements and scenarios

- **The system SHALL authenticate every worker independently.** Given a forged actor label, another attempt’s credentials SHALL NOT acquire its grants.
- **Workers SHALL have no document or publication authority.** Given a malicious output requesting export or arbitrary commands, integration SHALL reject it.
- **Dependencies SHALL require accepted immutable identities.** Given a successful process exit without valid output, descendants SHALL remain blocked.
- **Cancellation SHALL report partial outcomes honestly.** Given workspace acknowledgement and unavailable document authority, status SHALL remain partially reconciled.
- **Retries SHALL preserve operation semantics.** Given a lost committed reply and expired draft, matching same-epoch retry SHALL return the minimal receipt without repeating work.
- **Optional mode SHALL preserve ordinary authoring.** Given mode off or no approved executor, single-agent module creation SHALL remain usable.

## Implementation tasks

1. Confirm predecessor archive/handoffs and interface drift.
2. Define strict schemas, limits and capability discovery.
3. Implement bounded registry/journal and DAG validation.
4. Implement delegated attempt authentication and grant enrollment.
5. Implement restricted broker loop and configuration/secret isolation.
6. Add deterministic local executor and production adapter boundary.
7. Add multidimensional admission and uncertainty accounting.
8. Implement dispatch acknowledgements, retries and result validation.
9. Implement explicit workspace sharing and dependency acceptance.
10. Implement constrained M3 integration and separate publish/export controls.
11. Implement cancellation, draining and restart reconciliation.
12. Add thin MCP/UI and sanitized presence.
13. Run security, lifecycle, saturation and compatibility acceptance.
14. Conduct separately approved provider/performance evaluation.

## Acceptance and predecessor impacts

Local acceptance must demonstrate two concurrently active independent contexts using real authenticated transport, including denied sibling access and native-tool requests. Exercise lost/duplicate results, credential rotation, stale epochs, revoke/commit races, saturated same-channel control, GUI busy/CAS conflicts, cleanup failures and restart unknowns. Require zero unauthorized disclosures, duplicate commits or quota overruns.

Performance protocol: ten paired serial/parallel trials per representative independent and contention-heavy workload; identical input, quality gates, provider/model, cache policy and total resource envelope. Measure end-to-end latency, failures, review/retry/merge time, tokens, costs and peak resources. Publish distributions and regressions; no mandatory speedup percentage. Deterministic workers prove plumbing only. Live AI trials require later explicit provider/egress/spend approval.

No predecessor semantic changes are proposed: consume M0 authentication/receipts, M1 immutable workspaces/rights, M2-wide runtime/draining and M3 typed lifecycle/CAS. Missing authenticated adapter or grant-control interfaces are explicit owner handoff blockers, not permission to weaken those contracts.

### Critical Files for Implementation
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-server/src/hub.rs — Authentication, deferred routing and control admission.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-api/src/lib.rs — Execution API integration without shadow Sessions.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/jobs.rs — Job ownership and draining integration.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/session.rs — Consume predecessor commit/CAS seams.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat/src/studio.rs — Real Session integration and execution visibility.
