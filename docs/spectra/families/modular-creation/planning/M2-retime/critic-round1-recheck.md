## Verdict: C — targeted corrections still needed

Re-read all current M2 artifacts, including the complete `temporal-wire-v1.md`. No prohibited files or execution. **This remains artifact review, not runtime verification.**

The repair substantially addresses the original findings:

- **C1:** serialized operands, local translation and persisted duration are substantially resolved.
- **C2/C3:** separate endpoint strategies and placement-plus-duration authority resolve the original ambiguities.
- **C5:** checked arithmetic, conditioning and interval propagation now have a meaningful acceptance contract.
- **W1–W3:** terminal evidence, backend identity, generic M1 integration and adversarial resource tasks are now explicit.
- H0’s coverage-before-inverse algebra and restricted normalization remain sound.

The remaining issues concern boundary execution and validating the newly closed records.

### C1 — Canonical leaf membership can still disappear before the engine trace exists

**Location:** `temporal-wire-v1.md §5`; `runtime-profile-v2.md`, leaf adapter.

The repair prevents *microsecond* pre-rounding, but converting the resolved binary64 module time through `Dec` can still cross a canonical leaf boundary.

Example:

- `moduleStart = 1/3`;
- canonical sample is exactly `1/3`, therefore active;
- nominal binary64 module time is approximately `0.3333333333333333`;
- `Dec(nominal) < 1/3`.

The engine Clip retains exact `start=1/3`, so `source_time_at(Dec(nominal))` returns `None` at its membership check. The new accommodation only handles a **converted source q crossing sourceSpan**; it cannot handle this case because no q or source trace was produced.

The equivalent problem occurs near the leaf’s exclusive end. Root canonical membership alone does not establish membership in every nested leaf.

**Minimal fix:** Specify a module-only **input-domain boundary step** before engine membership:

1. establish leaf membership using the declared nested-clock policy;
2. distinguish genuine inactivity from bounded conversion displacement;
3. preserve exact boundary witnesses where available, or make a certified, recorded input accommodation;
4. then invoke the unchanged engine source calculation.

Include exact-start `1/3`, just-before-start, and just-before/exact-end vectors through a nested timedCall. Do not globally loosen `Clip::contains` or silently turn inactive samples into active ones.

### C2 — TOUCH extension does not unambiguously include legacy engine-window conversion gaps

**Location:** `temporal-wire-v1.md §3`; `runtime-profile-v2.md`, linked-carry extension paragraph.

The wire supplement allows TOUCH plus a recorded projection gap, but describes that gap through a canonical window and `rawProjection`. Only `moduleClock` has `rawProjection`; `legacyEngine` instead has `rawWindow` and a separately microsecond-rounded effective window.

These gaps are not interchangeable.

For example, a legacy main beginning at `0.00000049` with duration `1` has effective engine start `0` and effective end `1`. A carried endpoint admitted at the raw end plus TOUCH can lie about **1.49 microseconds beyond the effective endpoint**, exceeding TOUCH alone.

An implementation following the profile’s “at most TOUCH” statement can reject an eligible module. An implementation inventing an unrestricted extra gap can extend too far.

**Minimal fix:** Define side-specific extension allowances for **both operand variants**, derived from their exact raw-versus-continuous endpoint discrepancies, plus the carried window’s projection discrepancy where applicable. Freeze the arithmetic and record the relevant gaps. State that original f64 eligibility remains the sole membership gate.

Replace the profile’s unconditional TOUCH ceiling with the precise supplement rule. Add positive cases at both raw eligibility edges with main start/duration rounding in opposing directions.

### C3 — `linkedTransport` still needs explicit reconstruction invariants, not merely flag validation

**Location:** `temporal-wire-v1.md §2–3`.

The table explicitly requires `durationScale.contentSpan == prior.contentSpan`, but omits the equivalent invariant for `linkedTransport`. Its evaluation returns the prior map’s content, while its declared contentSpan can otherwise disagree.

Also, the wire table validates new placement/duration **against the supplied `legacyResult`**. Although §3 describes how to calculate that result, the reader-validation requirement does not explicitly require recomputing and comparing the entire supplied window. Recomputing adjustment flags alone is insufficient: an arbitrary enlarged window could be accompanied by truthfully recomputed “adjusted” flags.

**Minimal fix:** Add mandatory reconstruction checks:

- `linkedTransport.contentSpan == prior.contentSpan`;
- recompute the old projected carried window from `oldPlacement` and `prior.duration`;
- recompute `legacyResult` through the specified endpoint strategy and pinned floor/start arithmetic;
- require exact equality of all three raw fields;
- validate endpoint strategy against operand variants;
- only then derive duration, placement and flags.

Add malformed-record tests for altered span, forged-but-self-consistent window, and mismatched strategy. These are wire-validation requirements, not new product decisions.

### W1 — “Pinned operation order” still has two written H0 orders

**Location:** `runtime-profile-v2.md`, H0 equation; `temporal-wire-v1.md §3–4`.

The profile writes:

`((B(t)−B0)/(B1−B0))*(A1−A0)`

The supplement writes:

`(B(t)−B0)*(A1−A0)/(B1−B0)`.

They are algebraically equivalent but not generally binary64-equivalent. The supplement has normative precedence, so this is no longer an unresolved authority question; nevertheless, the duplicate formula invites precisely the implementation drift the numeric version prohibits.

**Minimal fix:** Use one parenthesized operation sequence everywhere, including derivative and inverse reconstruction. Add at least one non-power-of-two coverage vector whose serialized nominal result detects reassociation. Identify whether canonical translations/subtractions happen in checked rational arithmetic before RN or in binary64; do not leave that choice to implementations.

### W2 — Exact-profile provenance needs a compact, explicit delivery contract

**Location:** `temporal-wire-v1.md §4–5`; artifact requirements and task 3.1.

The repair deliberately defines exact selection by effective q even when the reference enclosure crosses a PTS boundary. That is coherent, but it makes `boundarySensitive` and source-boundary accommodation important observable properties—not merely debug information.

The supplement permits a bounded manifest summary and charges detailed provenance to quota, but does not specify how a caller locates the affected sample/leaf or retrieves the corresponding details.

**Minimal fix:** Require:

- summary counts and presence flags in the artifact manifest;
- detailed records indexed by output sample and qualified leaf occurrence;
- authorized retrieval under artifact lifetime/quota rules;
- raw/effective q, enclosure, adapter/numeric versions and accommodation kind.

Task 3.1 should verify that preview and sequence expose equivalent provenance for the same context. No need to promise mathematically ideal footage correspondence.

## Handoff assessment

The original terminal-evidence, decoder-fallback, cache/draining and generic-authoring warnings are adequately addressed **as planned obligations**; I would not reopen them absent implementation evidence.

Resolve the three boundary/reconstruction blockers above, consolidate the numeric formula, and retain the newly explicit tests. None requires average-rate approximation, module-specific carry rejection, or changes to ordinary legacy timing.
