## Purpose

Provide optional authenticated parallel authoring with bounded execution, explicit reconciliation and honest evidence, while preserving complete single-agent workflows and predecessor authority contracts.

## ADDED Requirements

### Requirement: Optional bounded execution records
The system SHALL implement the strict Run/Task/Attempt/enrollment/output schemas, immutable DAG and reducer in execution-contract-v1.md. Logical tasks, attempts, authority task IDs and operation IDs SHALL remain distinct. Accepted output identities SHALL be bound once; worker exit or success prose SHALL not satisfy dependencies. Default-off/unconfigured execution SHALL not remove normal single-agent authoring. Mode-off SHALL use the contract's ordering table: new admissions/retries are denied, reserved attempts without journaled executor dispatch remain mode-blocked, and already-dispatched attempts may finish bounded provider/tool work. Executor dispatch SHALL not be confused with each provider request.

#### Scenario: Dependency acceptance
- **WHEN** independent background and badge tasks execute
- **THEN** their composition successor SHALL wait for accepted, accessible typed outputs and any required host-publication receipt, not merely process exit

### Requirement: Restricted authenticated worker boundary
Each attempt SHALL have an independent context and real authenticated principal through trusted broker plumbing. Workers SHALL have no document mutation, publication, export, delegation, arbitrary file/network/native-tool or owner-secret access. All tool calls and deliveries SHALL pass broker and underlying authority checks before deferred/search/event/artifact access. Worker document inputs SHALL be captured once through an existing authorized M0 read into a bounded M5 input store; later reads SHALL be local subsets, not access to an assumed historical Session snapshot. Uncaptured fields SHALL require a new capture/run. Untrusted content SHALL not grant authority. Approved adapters SHALL enforce restrictions rather than rely on prompts; OS sandboxing SHALL not be implied.

#### Scenario: Forged authority or native tool request
- **WHEN** a model requests a legacy export, sibling workspace, arbitrary path or owner actor label
- **THEN** no unauthorized IO, dispatch or disclosure SHALL occur

#### Scenario: Output does not remove input restrictions
- **WHEN** private input text is transformed into a new graph literal
- **THEN** its output SHALL retain broker-tracked data/audience restrictions for sharing, publishing and further provider transmission

### Requirement: Explicit enrollment and dispatch reconciliation
Usable grants and external dispatch SHALL follow journaled identity/reservation/enrollment. Local executor nonce dedup SHALL not imply provider-request exactly-once. Ambiguous dispatches SHALL remain unknown; retries SHALL distinguish same-operation transport replay from new execution attempts. Same identity with different digest SHALL conflict, and late/fenced/superseded/old-epoch results SHALL not release dependencies.

#### Scenario: Lost dispatch acknowledgement
- **WHEN** executor acceptance occurs but its acknowledgement is lost
- **THEN** lookup/resend of the same nonce SHALL not create another loop; unknown provider acceptance SHALL not cause blind HTTP resubmission

#### Scenario: Cancellation during grant issuance
- **WHEN** revoke reports notFound while grant issuance is still unresolved
- **THEN** cancellation status SHALL remain pending enrollment reconciliation rather than claim all rights revoked

### Requirement: Private outputs and authority-backed integration
Workers SHALL return only their allowed typed outputs. Named sharing/read-copy grants SHALL be explicit and preserve dependency/resource restrictions. Output access SHALL follow the variant-specific table: M1 draft sharing SHALL not grant M2 artifact pixels/details. Cross-principal preview-output sharing SHALL remain unavailable until an explicit M2-owned authorization interface is reviewed and handed off; independent integrator rendering is a separately budgeted operation. Private drafts SHALL not be treated as globally resolvable published definitions. Host-publish and host-integrate SHALL be separately authorized gates using M1/M3 receipts, actual Session, current preparation, full-diff scope and global CAS. Readset changes or commit conflicts SHALL require explicit revalidation/replanning, not silent semantic merge or changed-intent replay.

#### Scenario: Publication succeeds and installation conflicts
- **WHEN** publication commits but the Project changes before installation
- **THEN** publication SHALL retain its original ACL/receipt, installation SHALL not overwrite user edits, and the run SHALL disclose the partial outcome

#### Scenario: Host-only commit outcomes
- **WHEN** host-integrate completes or a worker claims that a proposed intent committed
- **THEN** only a trusted host's verified documentCommitOutcome SHALL establish the authority-qualified operation/intent/receipt fact; worker submissions of that variant SHALL reject
- **AND** noEffect SHALL not fabricate history or satisfy a committed-only dependency; unresolved operations SHALL remain observations, not accepted outputs

#### Scenario: Missing private dependency permission
- **WHEN** a successor cannot read/copy its predecessor's private output or lacks required publication permission
- **THEN** it SHALL remain blocked without widening ACLs or pretending a digest is a capability

#### Scenario: Expiry after acceptance before consumption
- **WHEN** an accepted bound draft/artifact expires before a successor consumes it
- **THEN** original acceptance SHALL remain recorded, the successor SHALL require a new run/input rather than replace the producer result, and minimal-outcome lookup SHALL not recreate data
- **AND** recoverable access denial SHALL instead enter bounded authorization review with revalidation of the same binding; review timeout SHALL terminate the wait explicitly

#### Scenario: Existing publication and receipt policy
- **WHEN** M1 returns a verified same-label/same-digest noEffect publication outcome
- **THEN** only an admitted successIncludingNoEffect dependency MAY proceed, after current definition access/rights checks; committed-only SHALL not treat it as a new commit

#### Scenario: Independent branch continues
- **WHEN** one dependency expires irrecoverably while an independent branch is active
- **THEN** only the affected task/descendants SHALL terminate for replanning; independent work MAY continue within its existing authorization, and Run finalization SHALL wait for all required tasks

### Requirement: Scoped cancellation and restart recovery
Cancellation SHALL fence broker effects/results and aggregate per-authority/executor acknowledgements for the selected run or task-descendant scope. It SHALL not claim cross-store atomic rollback or undo committed operations. Restart SHALL change execution epoch and reconcile journaled operations/liabilities; absent receipts after epoch loss SHALL not prove noncommit. Missing/corrupt accounting SHALL fail closed. Terminal summaries SHALL retain unknownOperationEffects separately from billing/resource settlement. A reconciliation timeout SHALL not imply no commit; later verified receipts SHALL update effect observations without changing the original execution outcome, accepting fenced outputs, releasing dependencies or redispatching.

#### Scenario: Partial cancellation acknowledgement
- **WHEN** workspace revocation is acknowledged but another enrolled authority or executor is unavailable
- **THEN** status SHALL report the unresolved component and known commits, not complete cancellation

#### Scenario: Epoch changed after lost commit response
- **WHEN** the underlying authority restarts before receipt reconciliation
- **THEN** the run SHALL require reconciliation/replanning without blindly resubmitting the mutation into the new epoch

### Requirement: Retained resource and cost liabilities
Finite declared quotas SHALL bound dispatch, contexts, requests/tokens, tool/native work, bytes, journal identities and control capacity. Unknown provider execution/cost and unfinished native work SHALL retain their corresponding reservations. Retries, new runs and restarts SHALL not reset unresolved liabilities. Estimates SHALL not be advertised as provider-enforced hard spend caps. Expired but undeleted files SHALL remain charged.

#### Scenario: Cancelled work still occupies capacity
- **WHEN** native work ignores cancellation or a provider request has unknown completion/billing
- **THEN** its held reservations SHALL prevent admission beyond the configured limits, including through serial fallback

### Requirement: Sanitized observable activity
GUI/MCP SHALL expose authorized actual execution/validation/commit/draining states and bounded event sequences, distinguishing provider claims from broker observations. Presence SHALL be transient and noncanonical, without playhead control, prompts, secrets, private reasoning or unscoped paths. Reconnection SHALL reconcile through authorized status. Thin tool-schema budgets SHALL remain unchanged.

#### Scenario: Worker output is not document completion
- **WHEN** all authoring tasks finish but integration was not authorized
- **THEN** the UI SHALL report accepted outputs without claiming Project commitment or exact-output readiness

### Requirement: Measured parallel usefulness
Deterministic local tests SHALL demonstrate real independent work and authenticated dependency/control behavior, not synthetic activity. Live AI/performance validation SHALL require separate provider/data/egress/cost approval and the paired protocol in execution-contract-v1.md. Serial-DAG and parallel runs SHALL use equal quality and resource conditions with end-to-end accounting; failures, retries and negative results SHALL remain reported. No acceleration claim SHALL precede workload-scoped evidence.

#### Scenario: No measured improvement
- **WHEN** parallel workers overlap but merge/review/contention removes the end-to-end benefit
- **THEN** the report SHALL disclose no supported speedup rather than advertise worker overlap as acceleration
