## Verdict: C — revise before approval

Read the requested current artifacts, both specs, reviewed M0/M1, family contract/amendment/BOUNDARIES, and relevant engine/project/decoder/export sources. No prohibited review material, edits, execution, or external calls. **Tests below are proposed, not run.**

### Algebra that is sound

The revised order is correct:

```text
old main content → normalize into new coverage → A⁻¹
                → endpoint extension → restricted-envelope normalization
```

For positive invertible operands, the stated H0 inverse is correct. Endpoint extension should use

`H0′(t) = B′(t) × (A1−A0)/(B1−B0) / A′(H0(t))`.

The final normalization maps **the carried module’s own** endpoints to `[s′,e′]`, preserving its complete authored content through `F_old ∘ H⁻¹`. It does not generally preserve unadjusted main-footage correspondence. The existing disclosure correctly recognizes that distinction. Constant, curve-midpoint and nested-order examples are mathematically consistent.

## C1 — The supposedly closed clock descriptor still leaves interoperable reconstruction undefined

**Location:** `runtime-profile-v2.md:29,43,49–57`; task 1.5.

Four tags and prose references are not yet a closed serialization contract. In particular:

- Legacy-main versus module-main operands have no explicit tagged fields or coordinate-domain schema.
- `F_old` in the carry equation uses absolute caller time, whereas primitive/prior maps consume caller-local time. The required translations are implicit.
- Derived duration is saved to a **prepared descriptor**, but persistence of its authoritative value and numeric version through M3 save/reopen is not specified.
- It is unclear whether coverage endpoints and adjustment flags are stored assertions, recomputed values, or both with equality validation.

A literal reconstruction needs, for example:

`M_new(u′) = M_old(H⁻¹(s′+u′)−s)`.

Without this, implementations can apply the right algebra in different domains.

**Minimal fix:** Add a normative field table for all four records and both operand variants: scalar encodings, local/absolute domains, placements, durations, endpoint derivation, numeric/adapter versions, reference/hash rules and validation of redundant fields. Include the explicit local-map equation above. Task 1.5 should require serialized golden vectors, including repeated carries whose main operand is itself a transported module.

## C2 — “Use original carried()” does not define the module-main envelope

**Location:** `runtime-profile-v2.md:47–59`; `commands/linked_retime.rs`, `Retime::new/at/carried`.

The current `carried()` derives bounds from `Retime::at()`. That object contains **engine Clips constructed from legacy timing**, and its curved path uses rounded forward/inverse engine calls with `None → new_end`.

The proposal correctly prohibits pretending a module main’s placeholder speed is its map, but then directs M3 to use the original `carried()` for the authoritative envelope. These instructions cannot both be implemented literally for a nonlinear module main.

This is not a reason to reject module-main carry.

**Minimal fix:** Separate:

1. unchanged eligibility, trigger and ripple predicates;
2. an endpoint-mapping strategy;
3. unchanged minimum-duration/start-adjustment arithmetic.

Preserve legacy-main endpoint mapping exactly. Specify module-main endpoint mapping explicitly from its immutable clock, including its projection/rounding policy. Then use that envelope in H’s restricted normalization. Add a module-main test with a previously transported nonlinear clock, not merely a primitive 2x map.

Also preserve the existing no-trigger case: `make_room()` does not carry for a same-duration curve reshaping without a push.

## C3 — Canonical bounds and legacy start/duration projections lack a single authority rule

**Location:** `runtime-profile-v2.md:25–29,57,63`.

The shortest-decimal adapter is explicit, but conversion does not commute with addition:

`decimal(f64(start+duration)) ≠ decimal(start)+decimal(duration)` in general.

For legacy `start=0.1`, `duration=0.2`, the computed end is typically `0.30000000000000004`, while separately converted values sum exactly to `0.3`.

Consequently, independently importing `[s′,e′]` can produce a duration whose binary64 projection differs from legacy `carried.duration`. Importing start/duration instead can produce a canonical endpoint different from the imported legacy end. Both interpretations currently fit parts of the text, and they can alter exact sample membership.

**Minimal fix:** Choose and specify authoritative fields. A workable contract is:

- canonical placement plus canonical duration determine the canonical endpoint;
- preserve the original legacy start/duration/end snapshots separately for membership and envelope provenance;
- define precisely which projection equalities must hold;
- disclose any canonical-versus-legacy endpoint accommodation.

Alternatively, make canonical endpoints authoritative and explicitly define the legacy duration projection discrepancy. Do not demand mutually inconsistent equalities. Add the `0.1/0.2` vector and repeated save/reopen/carry vectors.

## C4 — Media rounding can reject a legitimately interior, fully covered sample

**Location:** `runtime-profile-v2.md:19,43,65–67`; `concat-core/src/timeline.rs:313–345`; `time.rs:179–187`.

The one-ULP correction addresses continuous map evaluation, **not** the engine’s microsecond conversion.

Concrete case: a unit-speed *curve* leaf covering `[0,1)`, sampled at module time `0.9999996`. It is interior. The current engine rounds consumed source time to `1.0`, which is outside the declared half-open source span. If the input sample is first microsecond-rounded, the engine can instead reject membership before mapping.

Thus valid off-grid sampling can fail despite complete resource coverage. Constant and constant-shaped-curve leaves can also differ because the constant branch can retain exact rational arithmetic.

**Minimal fix:** Specify the entire module-to-engine conversion sequence, including start, duration, source-in, speed and sample conversion. Define a module-only boundary accommodation for rounding across either source endpoint, with a bounded error and explicit provenance, while keeping actual source-time computation in the engine. Do not silently clamp decoder q or modify ordinary clips.

If strict refusal is intentional, the profile must explicitly disclose that supported off-grid inputs can fail solely from conversion—not present this as missing resource coverage. The owner must settle this policy before calling the media contract complete. Add near-start, near-end and constant-versus-flat-curve fixtures.

## C5 — Numeric conformance is not yet an executable bound

**Location:** `runtime-profile-v2.md:25,39–43`; tasks 1.3–1.5.

“Finite derivative/arithmetic” does not establish usable invertibility. Distinct rational endpoints can collapse to the same binary64 value; composed derivative products can underflow to zero while remaining finite. Conversely, finite positive derivatives can amplify error enough to cross a native PTS boundary.

The required error propagation is stated, but no acceptance procedure specifies how accumulated integral error, inverse conditioning, subtraction cancellation and domain conversion are bounded. The inverse’s final bracket alone bounds its search interval—not the error in the evaluated integral against which it searched.

Actual `Rational` operators also panic on unrepresentable results; `as_f64()` separately converts numerator and denominator, rather than implementing the profile’s promised correctly rounded rational conversion.

**Minimal fix:** Define a checked numeric adapter and conformance algorithm before freezing `module-map-f64-v1`:

- positive, distinguishable projected spans;
- positive finite derivative lower bounds and finite upper bounds;
- forward-error propagation and inverse amplification by the derivative lower bound;
- explicit handling when an uncertainty interval straddles a PTS boundary;
- correctly rounded rational conversion and nonpanicking arithmetic.

Limits can remain configurable, but their validation algorithm cannot. Add large-origin/tiny-span, closely spaced knots, deep durationScale/transport and boundary-adjacent sample vectors.

## W1 — Native PTS selection is good; terminal-coverage evidence remains unspecified

**Location:** `runtime-profile-v2.md:67`; tasks 1.3 and 2.4.

The interval selector, duplicate-PTS refusal and no-pacing-slack rule are sound. However, “validated terminal presentation end” does not identify acceptable evidence or precedence among frame duration, stream/container duration and edit-list information. Different adapters could therefore accept different final frames.

Actual decoder behavior reinforces the need for a new seam: `decode.rs` uses timestamp slack and hardware-to-software recovery; `pool.rs` keys nominal frame indices and implicitly selects the best video stream.

**Minimal fix:** Define admissible terminal-end/origin evidence and reject conflicting evidence. Add explicit `streamId`, nonzero-origin, B-frame reorder and contradictory-final-duration fixtures. State whether hardware fallback is forbidden or becomes a newly fingerprinted preparation; do not inherit it silently.

## W2 — M1 generic reuse needs explicit end-to-end acceptance, not only IR tests

**Location:** reviewed M1 design and module-authoring spec; current tasks 1.2, 3.2, 3.4.

The architecture appropriately reuses generic typed operations, atomic batches, qualified surfaces and immutable closure. It does not need a new recipe API or a change to the seven M1 schemas.

But the planned tests do not explicitly require new timedCall/video descriptors and closed records to survive **generic authoring → publication → package reopen → rendering**. IR construction alone could bypass missing registry/package integration.

**Minimal fix:** Extend tasks 1.2/3.4 with that journey, including nested timedCall, repeat placement, rejection of historical implicit defaults, explicit migration/new digest, and transitive dependency/resource permissions. Preserve M1’s full-graph structural checks even for disconnected nodes.

## W3 — Strong resource policy; add adversarial work-accounting fixtures

**Location:** `runtime-profile-v2.md:73–77`; tasks 2.4–2.5, 3.2.

Cache separation, authorization rechecks, staging accounting and draining permits are well specified. Remaining test gaps:

- a small unique map DAG whose repeated references induce large evaluation/inverse work;
- reordered/cancelled requests exhausting decode-discard and seek budgets;
- cache eviction while a job still pins the decoded frame;
- explicit decoder-thread caps rather than inherited `threads=0`;
- decoder fallback/reopen work charged to the same budget.

**Minimal fix:** Name these fixtures in existing tasks. No extra architectural decision or subprocess requirement is needed unless a hard termination deadline is promised.

### Handoff conclusion

The correction to H0 and restricted normalization is substantively right; **do not replace it with average-rate carry or module-specific refusal**. Freeze the descriptor, envelope projection and media-boundary policies first. M3 should receive serialized reconstruction vectors and accommodation receipts, not merely equations plus planned test names.
