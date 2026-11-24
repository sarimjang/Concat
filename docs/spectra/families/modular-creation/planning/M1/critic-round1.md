## Critical
None established. M0’s planned status and approved planning exceptions are not blockers.

## Warnings
Paths below are under `docs/spectra/changes/creation-module-kernel/`.

1. **Parameter constraints are underspecified** — `design.md:25–29`  
   `Scalar(px)` does not establish positive integral surface dimensions. A Tile width override of `0` or `1.5` exposes the gap.  
   **Minimal fix:** define parameter constraints, default/binding validation and compound signature substitution. Impact: tasks **1.2–1.3**, M2 schema handoff.

2. **Repeated calls lack explicit surface-identity qualification** — `design.md:26–29`  
   Two calls to the same Tile digest, with different dimensions, could retain the same definition-local `surfaceId` despite representing distinct child surfaces.  
   **Minimal fix:** specify call-site-qualified surface identities through nested calls and test incompatible cross-child connections. Impact: task **1.3**, M2 handoff.

3. **Strict transforms leave incremental construction ambiguous** — `design.md:17,45`; `specs/creation-modules/spec.md`, “Whole-graph refusal”  
   Adding a rectangle before connecting its required inputs could be rejected, making the promised blank-graph journey impossible through individual edits.  
   **Minimal fix:** explicitly support bounded atomic generic edit batches, validating their final graph. Impact: tasks **1.3/2.2**; no recipe exception needed.

4. **Dependency-definition redistribution needs an explicit authorization case** — `design.md:45,51–55`  
   Resource packing checks do not clearly explain whether reading private Tile permits publishing its definition inside another audience’s portable Pair closure.  
   **Minimal fix:** bind closure disclosure to existing publication/read permissions; test refusal when the target audience lacks authorization. Impact: tasks **2.4–2.5/3.1**.

Otherwise coherent: immutable snapshots, frozen resource bytes, bounded closure expansion, atomic visibility/receipts, recovery/cleanup, inherited M0 retry/control semantics, and future-capability exclusions. No family amendment proposed.

Read all requested artifacts; excluded reviews untouched. No files changed or runtime tests run. CLI analysis found only generic suggestions.
