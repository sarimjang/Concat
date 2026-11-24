## Result: 0 unresolved Critical; 2 Warnings

The substantive repairs resolve the previous three Critical findings at the planning-contract level. New fixtures remain **planned**, not measured.

### Warning 1 — Historical prose and task vectors still need local labels

**Files:** `design.md`, `tasks.md §1.4`, supplement §4.

The normative spec now correctly dispatches source entries and transport reconstruction by profile/policy. However, several implementation-facing passages still read as current instructions:

- Design’s “完整視覺模組改速與選幀” constructs an engine `Clip`, calls `source_time_at`, and describes the original floor/import procedure.
- Design’s risk section still says “No-module legacy路徑不改,” rather than excluding retained-feature documents.
- Task 1.4 lists historical wire-v1 operation-order/error vectors without explicitly separating historical-evaluator conformance from v3 vectors.
- Following the two-policy table, §4’s “固定wide運算” paragraph assigns `record.duration=d` and `newPlacement=s` without locally saying **module-contained only**. The table already establishes the intended distinction, so this is no longer a substantive contradiction, but readers should not have to infer its scope.

**Minimal fix:** Label those design paragraphs “historical v2 only”; add a direct v3 supplement reference. Change the invariance phrase to “neither module nor retained timing feature.” Partition task 1.4’s vectors by evaluator version. Prefix the wide-envelope formula paragraph with `module-main-contained-v1 only`.

### Warning 2 — V3 source-detail fields need an affine/curve discriminator

**Location:** `short-main-wide-time-v1.md §6`, “V3 detail schema.”

The evaluation algorithm now correctly distinguishes:

- Affine: exact checked offset, no curve rescue.
- Curve: binary64 unrounded offset `c`, enclosure `I`, µs conversion, and the single permitted decimal-offset candidate.

But the subsequent common detail schema lists `unroundedOffset:c` and `referenceOffsetEnclosure:I` for v3 source traces generally. Those variables were defined only for the curve path. An exact rational affine offset need not equal a decimalized F64 value; filling the common fields by coercion would undermine the exact-affine provenance.

**Minimal fix:** Make the detail payload a closed affine/curve union, or explicitly declare curve-only fields nullable:

- Affine: exact `Time128` offset and exact reference value/enclosure.
- Curve: finite F64 `c`, outward offset enclosure, converted offset and candidate provenance.

Specify that affine traces never manufacture a rounded `c` merely to satisfy the schema. Add one planned affine trace fixture with a non-decimal rational offset.

## Previous findings rechecked

| Finding | Result |
|---|---|
| Profile-specific requirements/source entry dispatch | **Resolved substantively.** Specs distinguish historical `source_time_at` from v3 `module-wide-source-v1`; old `legacyResult` requirements no longer bind module-contained records. |
| Two-policy reconstruction | **Resolved.** Operand/strategy pairing, boundary equality and TOUCH branches, producer enum, ordered logical trace, policy-specific flags, projection mismatch, and H/H⁻¹ order are specified. |
| Wide source-boundary accommodation | **Resolved.** Certified offset enclosure, unique `Dec128(c)` candidate, checked wide-origin addition, and explicit refusal replace absolute-F64/nextDown rescue. |
| M3 acceptance mapping | **Resolved.** H1–H6 cover lifetime, writers, actual feature evaluation, origins/counters, audio/mux boundaries, and legacy/fallback behavior; task 3.4 requires named downstream mappings. |
| Compatibility/discovery table | **Resolved.** Renderer, schema/node support, historical pure-time evaluator, and request readiness are distinguished. |

## Regression check

No new substantive regression identified in the repaired contracts:

- Old hashes and numeric semantics remain pinned; old→new references remain prohibited.
- Rational constants and wide-F64 curves remain distinct policies.
- Zero endpoint requests remain separate from nonpositive parent duration and failed continuous invertibility.
- Legacy-compatible reconstruction retains its historical F64 floor and no parent cap.
- The stricter offset-enclosure proof may reject boundary-near inputs, but that limitation is explicit—not silent approximation.
- H1–H6 do not imply M3 acceptance or implementation authorization.
- Spike evidence is not presented as validation of the new codec, evaluator, trace, renderer, or mux.

**Disposition:** previous Critical blockers are closed; address the two small specification-clarity warnings. This review does not certify runtime behavior or unblock M3 implementation.
