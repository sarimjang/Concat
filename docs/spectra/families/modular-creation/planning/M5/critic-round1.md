## Critical

### C1. The “closed” output contract cannot represent host integration
**Location:** `execution-contract-v1.md` §§1–2, 5.

`TaskSpecV1.kind` includes `host-integrate`, and §2 says integration is committed only through an actual receipt. However, the closed `Output` union contains drafts, published definitions, previews, proposed M3 intents and diagnostics—**no document-commit receipt variant**. A proposed intent is not evidence of commitment, and the published-definition variant cannot represent a document transaction.

This leaves host-integrate completion, downstream dependency binding and Run success without a specified authoritative representation.

**Minimal fix:** Add a host-only `documentCommitOutcome` variant containing the authority-qualified operation identity, canonical-intent digest and minimal M3/M0 receipt reference. Define a kind/output matrix: workers may propose intents but cannot emit authoritative commit outcomes; host-publish and host-integrate require their respective verified receipts. Explicitly distinguish no-effect, committed and unresolved outcomes.

### C2. Same-snapshot incremental reads assume an unspecified predecessor interface
**Location:** `execution-contract-v1.md` §3; reviewed `M0/design.md` and `M0/specs/document-authority/spec.md`.

M5 permits workers to request additional projections of the **same immutable document snapshot**. M0 specifies scoped reads of the live Session and internal immutable snapshots for preparation. It does not establish a retained, externally addressable document snapshot from which later projections can be fetched.

A document handle plus revision is not a historical snapshot accessor. Fetching another projection from the current Session after an edit would violate M5’s immutable-input guarantee, even if the broker remembers the earlier revision.

**Minimal fix:** Select one explicit contract:

- Capture a bounded, fully authorized input projection once; all later reads are local subsets of that captured projection. Anything not captured requires a new run.
- Or request an **M0-owned extension** defining retained snapshot identity, projection authorization, lifetime/quota, revocation and epoch behavior.

Make that choice a concrete prerequisite in task 1.1 rather than leaving it to implementation drift resolution. Do not weaken M0 or introduce a shadow Session.

## Warnings

### W1. Mode-off has conflicting treatment of admitted-but-undispatched attempts
**Location:** contract §6, design “資源與未知成本,” and spec “Optional bounded execution records.”

The contract says mode-off stops dispatch but preserves the bounded scope of admitted attempts, which may finish. The design summarizes this as stopping new runs/attempts. These differ for an attempt already reserved/enrolled but still `dispatchPending`.

Likewise, “dispatch” could mean starting an executor loop or sending each subsequent provider request. The latter interpretation would prevent an already-running bounded attempt from completing, contrary to the stated policy.

**Minimal fix:** Define the mode-off ordering point and a small transition table:

- New run/attempt admission: denied.
- Admitted but not yet executor-dispatched: paused, cancelled, or allowed—choose explicitly.
- Already-dispatched attempt: existing bounded tool/provider work allowed, subject to consent and resource checks.
- Semantic retry/new attempt: denied.

Use “executor dispatch” and “provider request dispatch” consistently.

### W2. Preview-output sharing is not covered by M1 draft read/copy grants
**Location:** contract §§1, 5; reviewed `M1/design.md`; reviewed `M2-wide/design.md` §§“真正的standalone artifact介面” and corresponding module-authoring spec.

The output union allows preview artifacts, but §5 broadly requires outputs to pass through **M1 read/copy grants** for the integrator. M1 defines immutable draft sharing; M2 separately owns preview artifact ACLs, delivery and TTL. A draft-copy grant does not automatically authorize reading pixels or provenance details.

M2 supports scoped artifact access, but the reviewed text does not establish that M1’s sharing operation also grants access to those artifacts.

**Minimal fix:** Define an output-variant access table. Drafts use M1 read/copy; definitions use their publication/read/redistribution rights; preview artifacts use M2 artifact-read authorization, including detail pages and expiry. State whether the named integrator is authorized at artifact creation or through an existing M2 grant mechanism. If neither interface exists, record an **M2-owned extension prerequisite**, not an M5 ACL bypass.

### W3. Terminal run success and expired dependency availability need an explicit reducer rule
**Location:** contract §§2, 4, 7.

The contract correctly separates acceptance from current availability and forbids replacing accepted outputs. It does not finish the transition rules when an accepted draft/artifact expires before a successor consumes it, or when its permissions disappear. “Failed/expired/revoked dependency” is recorded as availability, while task states include several possible terminal/review states without specifying which applies.

This can leave a run indefinitely blocked or encourage an implementation to rerender/recreate under an already-accepted identity.

**Minimal fix:** Specify that lost availability never changes the original acceptance/receipt fact. Define the successor’s transition and the resulting Run outcome; distinguish recoverable authorization review from irrecoverable expiry requiring a new run. Same-operation lookup must remain minimal-outcome-only and must not recreate data. Add one planned expiry-between-acceptance-and-consumption scenario.

## Assessment

The core direction is sound: distinct identities, broker-enforced native-tool exclusion, journaled enrollment, executor/provider retry separation, explicit host publication, global Session CAS, persistent unknown liabilities, and honest performance gates are all present.

The actual seams support the proposal’s caution: `Hub::Task` currently lacks principal context, `search_later` precedes ordinary dispatch, subscriptions fan out without per-subscriber authorization, API requests are folder-based, `Book` evicts finished jobs, and `SingleFlight` releases local ownership rather than proving remote termination. These are **predecessor/integration gates**, not grounds to pretend the planned capability already exists.

No runtime, provider, security or performance execution is required for this planning review. Those gates remain explicitly unexecuted and separately authorized.
