## Finding

The proposed direction is feasible **as a new bounded contract, not as a wire-only fix**. The supplied evidence establishes 2,332 successful envelope calculations and 139,920 membership comparisons, including eight cases with i64-fit inputs but non-i64 final placement/duration. It does not establish execution closure through `Clip`, curves, decoding, or export.

I read the requested artifacts and relevant source. No files changed; no tests, network, or Git operations performed. Names below are proposed contract identifiers, not policy acceptance.

## 1. Minimal closed schema and reference scheme

### Time128

Use `{num:string, den:string}` only in explicitly new schemas:

- Numerator: `−(2^127−1)..2^127−1`; denominator: `1..2^127−1`. Excluding `i128::MIN` simplifies safe magnitude handling.
- ASCII canonical decimal integers: no `+`, whitespace, exponent, leading zeros, or `-0`.
- Reduced fraction; zero exactly `{"num":"0","den":"1"}`.
- Reject noncanonical input rather than repairing hashed records.
- Preserve known rational values directly. Decimal imports mean exact parsing of the pinned shortest decimal—not frame-rate reconstruction.

Range acceptance does **not** promise every operation succeeds. Define checked, cross-cancelled arithmetic; checked sums/products; overflow-safe comparison, such as Euclidean quotient/remainder comparison. Unchecked cross-products are unsafe for Time128. Fix operation order and rejection behavior across implementations. Decimal parsing and correctly rounded rational-to-binary64 conversion also need bounded, checked algorithms.

### Envelope and records

A compact mixed closure can be:

```text
{
  formatVersion: 2,
  rootRef: Ref,
  legacyRecords: {digest: unchanged-v1-record},
  records128: {digest: new-record}
}
Ref = {recordVersion: 1|2, digest}
```

The referenced record’s `tag` determines its kind; validate the expected kind at every reference site. No independently mutable `recordKind` is necessary.

| Object | Required semantics |
|---|---|
| Legacy record | Original bytes/canonical hash procedure, numeric version, embedded digest references and i64 interpretation unchanged |
| New common fields | `recordVersion:2`, `tag`, `numericVersion`, `contentSpan:Time128 interval`, `duration:Time128` assertion |
| Explicit rational constant | `tag:rateRational`, `rate:Time128`; positive rate within `[1/16,16]`; exact `duration=(end-start)/rate` |
| New duration scale | `priorRef`, `targetDuration:Time128`; unchanged content span; duration equals target |
| New transport | `priorRef`, `oldPlacement`, `newPlacement`, before/after operands, endpoint-policy version, envelope-policy version, reconstruction receipt |
| New curve, if permitted | Explicit curve numeric discriminator; existing F64 knots/interpolation; duration derivation pinned separately from rational constants |

Require a finite registry of valid `(recordVersion,tag,numericVersion)` combinations. Reject contradictions, unknown fields/tags/versions, duplicate keys, cycles, missing dependencies, wrong domains, excessive depth/work, and mismatched duration assertions.

**Reference matrix:**

- Old → old: unchanged implicit v1 digest resolution.
- Old → new: prohibited.
- New → old: permitted through explicit v1 reference; evaluate under old semantics, then losslessly lift exact rational results.
- New → new: explicit v2 reference.

Hash each new complete record, including semantic discriminators and typed references, with the existing canonical hash machinery. Never insert version fields into old hash preimages. Require complete transitive closure, including old dependencies. An outer envelope must not override a referenced record’s numeric semantics.

New root placements, timed-call starts, leaf timing/span fields, retained-instance timing, snapshots and prepared identities also need **explicitly versioned owners**. Widening only map records leaves these i64 bottlenecks intact. Do not broaden existing node descriptors silently.

## 2. Envelope policy: exact floor, explicit provenance

For parent window `[S,S+D]`, `D>0`, mapped endpoints `x≤y`, a closed containment rule is:

```text
d = min(D, max(y-x, 1/60))
s = max(S, min(x, S+D-d))
```

All operations are checked rational operations; zero/reversed intervals and overflow fail explicitly. This gives `d≤D` even when the parent is shorter than the floor.

Assign this a new envelope-policy version. Mathematical `1/60` is not the old decimal floor; the 630 differing paired outputs are substantive evidence against aliasing them.

New transport cannot retain v1’s assertion that duration **equals** `Dec(legacyResult.duration)`. Instead:

- Canonical `newPlacement` and asserted `duration` are reconstruction results.
- Persist/reconstruct endpoint requests `x/y` under a named endpoint policy.
- Preserve raw legacy windows and projection differences as provenance, not competing authorities.
- Keep legacy eligibility/TOUCH predicates separate from canonical playback membership.
- Derive adjustment flags; do not trust caller assertions.

Specify endpoint provenance through closed variants: exact rational endpoints versus pinned F64 endpoints imported with `Dec`. Never select the variant by recognizing an apparent frame fraction.

## 3. The actual CORE boundary

`concat-core::Rational` stores **i64**, despite i128 intermediate arithmetic. Existing APIs are not a checked execution path:

- `Clip::contains` computes `start+duration` through `TimeRange::end`.
- `source_time_at` subtracts `time-start` before entering `affine_forward`.
- The affine helper narrows `offset*speed` to i64 **before** adding source origin; failure triggers microsecond approximation.
- Curves compute rational `(time-start)/duration`, convert using `as_f64`, integrate, round the **consumed offset** to microseconds, then add `source_start`.
- Inverse mapping computes source endpoints and offsets through rational operators; `offset_within` rounds/clamps.
- `source_duration` contains approximation and fallback paths.
- `Rational::as_f64` casts numerator/denominator separately; it is not the wire contract’s correctly rounded `RN`.
- `checked_new` itself uses unchecked sign/magnitude operations on arbitrary i128 arguments.

`concat-project::source_map::engine_clip` additionally microsecond-rounds project fields, uses zero/one fallbacks, and normalizes curves. It remains a pinned **legacy operand adapter**, not the new module engine entry.

### Parent must choose an execution capability

**A. Exact-narrow checked bridge:** Preserve wide canonical storage/membership, but accept engine execution only where all required fields, actual samples, endpoints, offsets, normalized fractions and results satisfy the declared checked trace policy. Never merely narrow fields and call existing methods. Unsupported values fail a named capability gate.

This is smallest, but does **not** provide rendering support for every valid Time128 record or measured envelope.

**B. Scoped wide core trace:** Keep ordinary `Rational`/`Clip` APIs unchanged; introduce a core-owned module timing entry accepting Time128 and sharing source-map formulas/integration code. Canonical membership remains wide; narrowing occurs only at explicitly required downstream boundaries.

This supports a broader domain but needs new engine-adapter semantics. Removing the old affine intermediate narrowing changes when approximation occurs; that cannot masquerade as the old conversion policy.

Either route requires a checked trace exposing input, active decision, unrounded source calculation/enclosure, conversion stage/result and accommodation reason. Curve traces must expose rounding of the consumed offset before source-origin addition—not substitute rounding of the total source time. No host-side duplicate mapping formula.

Reject unsupported preparation atomically; runtime numeric failures must prevent successful artifact publication. Never approximate a wide sample merely to enter the engine.

## 4. Curve-duration compatibility

Frozen v1 specifies:

```text
rate:  D = Dec(binary64_div(RN(length), rate))
curve: D = Dec(binary64_div(RN(length), pinnedMean))
```

The new explicit-rational constant changes only the first rule under its new discriminator.

Minimal compatibility choice: **retain old curves by reference**, including their saved duration assertion and original numeric restrictions. New transport or duration-scale records may wrap them using the specified composition; do not rewrite their primitive duration or knots.

If new wide-span curves are required, define a separate curve version retaining the pinned binary64 duration derivation, with Time128 storage. This is not exact rational integration. A flat curve need not have the same duration or sampling behavior as a rational constant.

Changing curve duration directly changes both normalized position and consumed-source scaling. Replacing its duration with a rationally derived value therefore requires an explicit semantic decision, not “lossless widening.” Source-leaf timing must use the same discriminator rules.

## 5. Decisions blocking a closed amendment

1. **Execution promise:** stored-but-not-renderable wide records, or scoped wide core support?
2. **Version ownership:** new profile/node/instance versions covering every Time-bearing field.
3. **Curve scope:** old references only, or a separately specified wide curve version?
4. **Engine conversion:** preserve legacy narrowing/rounding stages, or introduce a new module-only policy?
5. **Endpoint authority:** exact rational versus pinned-decimal endpoint production for each supported route.

Logical membership, engine source-time selection, native PTS selection and encoded/audio/mux coverage remain separate obligations. Neither bounded i128 success nor a temporal-error bound authorizes silently changed membership.

### Critical Files for Implementation

- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/docs/spectra/families/modular-creation/reviewed/M2-retime/temporal-wire-v1.md — Frozen compatibility baseline; new contract must explicitly supersede selected semantics.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/docs/spectra/families/modular-creation/reviewed/M2-retime/runtime-profile-v2.md — Profile/node compatibility and curve-duration authority.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-core/src/time.rs — i64 representation, arithmetic and conversion boundary.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-core/src/timeline.rs — Core-owned checked source-map trace and conversion stages.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/source_map.rs — Legacy timing adapter that must remain distinct from wide module entry.
