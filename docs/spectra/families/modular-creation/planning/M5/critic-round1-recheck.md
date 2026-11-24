## Critical

None remaining from the original two findings. The host-only outcome matrix and bounded single-capture approach resolve them without assuming historical M0 access.

## Warnings

### W1. Host-publication `noEffect` policy still contradicts the receipt matrix
**Location:** `execution-contract-v1.md` §1 “Kind/output matrix” versus §5 host-publish paragraph.

§1 permits `publishedDefinitionOutcome(status=noEffect)` and explicitly allows dependencies to select `successIncludingNoEffect`. §5 still says host-publish **must have a committed receipt before releasing a definition dependency**.

This matters when M1 returns an existing same-label/same-digest publication without changing its ACL.

**Minimal fix:** Make §5 defer to the dependency’s declared receipt policy: verified `committed`, or verified `noEffect` only when `successIncludingNoEffect` was admitted. Both require the referenced definition to remain accessible with the required rights. A committed-only dependency must reject noEffect.

### W2. “This run terminal” leaves unrelated active branches unspecified
**Location:** contract §1 “Dependency availability and reducer outcomes.”

For an irrecoverably unavailable input, the table says successor → `needsReplan` **“本run terminal”**, with descendants → `dependencyFailed`. Later, the reducer determines Run outcome only after **all required tasks have results**.

An independent branch may still be executing or committing. The text does not choose whether it finishes, is fenced, or becomes prohibited from dispatching. Declaring the whole run terminal immediately would leave those attempts and later receipts without a clear execution-state policy.

**Minimal fix:** Choose one:
- Only the affected branch becomes terminal; independent admitted branches finish, and the Run finishes after all required tasks resolve; or
- Fail-fast fences all remaining branches, reconciles their operations, and then finalizes execution while settlement may continue.

Do not silently cancel independent work merely because one dependency expired.

### W3. Timeout must preserve unknown **operation effects**, not only unknown resource settlement
**Location:** contract §1 availability timeout/outcome paragraph and §4 reconciliation.

The new timeout rule converts reconciliation waits to `failed(reviewTimeout)` and derives outcomes from accepted results/known commits. It explicitly preserves unknown **resource settlement**, but does not explicitly carry unresolved publication/document-operation observations into the terminal Run summary.

A failed wait is not proof that no publication or document commit occurred. Existing §§4–6 preserve that principle; the new reducer should state how it survives terminalization and later receipt discovery.

**Minimal fix:** Require terminal summaries to retain `unknownOperationEffects` separately from billing/resource settlement. Timeout stops waiting/scheduling, not outcome reconciliation. A late verified receipt must update the known-effects record without accepting a fenced result, releasing dependencies, or redispatching. Specify whether the original execution outcome remains immutable.

## Recheck summary

The repairs otherwise address the requested points:

- Host-only authoritative outcomes distinguish committed, noEffect and unresolved observations.
- Document inputs use one bounded M0 read and local subsets.
- Mode-off distinguishes executor dispatch from subsequent provider requests.
- Cross-principal preview sharing is explicitly unavailable pending an M2-owned interface; independent rendering is separately authorized and budgeted.
- Availability no longer rewrites acceptance or resurrects expired artifacts.

No additional predecessor-authority assumption identified in these revisions. All execution, security and performance tests remain planned; no runtime or provider evidence is required for this planning recheck.
