# Plan C — M2 retime amendment

**Status:** Independent planning candidate; not implementation approval or verified conformance. No files changed or tests executed.

## Why / What / Ownership

**Why:** Historical M2 assumes root-relative phase, frame-aligned duration, unit-speed video and matching CFR. Those assumptions cannot deliver synchronized module retiming or nonlinear linked-lane following.

**What changes:**
- Introduce versioned module clocks, constant/smooth speed maps and native-PTS video sampling.
- Separate authored content span from playback duration.
- Preserve editable pinned graphs; represent nested and linked retiming compositionally.
- Extend existing resource admission, cache identity and cancellation contracts.

**Owns:** `composition-evaluation`; `module-authoring` preview/diagnostics additions.

**References:** `creation-modules`, `document-authority`, `clip-timing`, `time-mapping`, `keyframes`, preview/export, mask/effect and MCP contracts; family contract-v2 and A-20261121.

**Non-goals:** Audio/pitch, reverse, freeze, optical flow, shutter blur, arbitrary time programs, global legacy time-grid changes. M3 owns persisted instances and editing integration.

**Impact:** Supersede historical M2 timing restrictions explicitly, not its isolation, geometry, alpha, strict-resource or atomic-artifact guarantees.

## Design amendment

### 1. Versioned semantics, not implicit reinterpretation

Introduce `sdr-rgba-module-time-v2`, retaining v1 as a historical, unimplemented semantic contract.

Separate three identities:

1. **Canonical descriptor version:** determines serialized meaning.
2. **Execution profile version:** fixes clock, sampling and numerical behavior.
3. **Implementation fingerprint:** invalidates prepared plans/caches without changing canonical meaning.

Preserve all seven M1 node-v1 schemas. Add trusted descriptors:

- `module.clock@1`: static content span and bounded time-map specification; evaluates a pinned body within an explicit clock scope.
- `phase.module@1`: current modulePhase.
- `source.video@2`: pinned resource, rational source-in and an explicit module-clock engine adapter; no root-grid `sourceInFrame`.
- New versions of Curve/Visibility descriptors where their **default** clock changes. Existing explicitly wired scalar operations retain their mathematics.

`compound.call@1` gains no fields. Within a new clock scope it inherits that scope; independently timed child calls use `module.clock@1`.

`phase.root@1`, old defaults and `source.video@1` retain historical meaning. A v2 retimed invocation must not silently rebind them. Migration creates a new graph digest with explicit clock connections and a semantic diff; existing pins remain untouched. Spatial M1 nodes remain reusable.

Unknown temporal descriptors/profile versions never execute. Known canonical data with unavailable runtime remains losslessly preservable; unknown canonical schemas cannot be partially parsed and overwritten.

### 2. Concrete time algebra

Let:

- caller interval be `[s,s+D)`;
- authored `moduleContentSpan=[a,b)`, with `L=b−a>0`;
- `u=(t−s)/D`, the **output** fraction;
- `v(u)` be content seconds per caller second;
- `A(u)=∫₀ᵘv(x)dx`, `μ=A(1)`.

Then:

\[
D=L/\mu,\qquad F(t)=a+D\,A(u),\qquad modulePhase=(F(t)-a)/L
\]

Constant speed `r` gives `D=L/r` and `F(t)=a+r(t−s)`.

Inverse:

\[
F^{-1}(c)=s+D\,A^{-1}((c-a)/D)
\]

Playback domains are half-open. Endpoint mappings `F(s+D)=b` exist **only for editing/interval transport**, never as an extra rendered sample.

**Normalization policy:** speed keys describe absolute speeds over output fraction, not relative weights silently normalized to mean one. Setting speed preserves `[a,b)` and derives `D`. Setting playback duration explicitly rescales speed by `Dold/Dnew`, preserving content. Editing content span is a separate intent requiring leaf-coverage revalidation.

Use existing engine Hermite basis, integration and monotonicity machinery. New canonical input is strict: finite values, increasing knots, explicit endpoints, complete slopes and bounded positive speeds. Do not inherit `SpeedCurve::with_slopes`’s silent sorting/clamping/filtering. Authoring normalization, if offered, returns an explicit changed draft before publication.

Direct speed bounds remain `[1/16,16]`. Validate derivative extrema and finite integrals. Nested effective speeds may exceed individual-map bounds; apply separately declared composition-depth and numerical/resource limits rather than silently clamping their product.

### 3. Nested clocks and precision

For parent map `P` and a child whose caller interval lies in parent content coordinates:

\[
c_{child}=C(P(t)),\qquad t=P^{-1}(C^{-1}(c_{child}))
\]

A child identity map preserves parent content time; it does not restart root phase. Child phase uses its own declared span. Visibility is tested in the appropriate local half-open domain.

Evaluate composition without intermediate frame-grid or microsecond rounding. Persist symbolic bounded composition, not sampled lookup tables or fitted replacement curves.

The existing engine rounds curved **source** mappings to microseconds. Consequently:

- Shared core continuous integration/inversion must be exposed for module-clock composition and editing interval transport.
- Leaf video finally constructs the declared engine Clip adapter and calls `Clip::source_time_at`.
- That existing leaf conversion/rounding is explicit in the profile; it must not occur once per ancestor.
- Round-trip guarantees apply to the continuous clock map within declared numerical tolerance, not to a falsely bijective microsecond-rounded source map.

Use bounded, deterministic inverse solving with pinned iteration/tie rules. Checked rational arithmetic and finite f64 calculations must fail explicitly on overflow; no silent identity fallback.

### 4. Output and source sampling

Output samples are rational instants `tₙ=n·rateDen/rateNum`. Select precisely those in the requested half-open interval. Arbitrary canonical starts, spans and keys remain unchanged; neither endpoints nor source-in are independently snapped to output frames.

For M3, the outer preview chooses its existing effective output instant. Both preview and export pass that same instant to the module evaluator, bypassing legacy clip-boundary rounding **only for module timing**.

After the leaf engine map yields source time `q`, use normalized native presentation timestamps:

\[
select(q)=i\quad\text{iff}\quad P_i\le q<P_{i+1}
\]

- An exact PTS belongs to the arriving frame.
- Irregular positive PTS spacing is legal VFR sample-and-hold.
- The final frame requires a validated terminal presentation endpoint.
- Times before the first sample or at/after the terminal endpoint fail coverage.
- Missing timestamps, duplicate presentation timestamps, contradictory durations or unsupported discontinuities fail explicitly.
- Origin, timebase, presentation-order index and terminal endpoint enter the resource fingerprint.

This is deterministic frame repetition/drop selection, **not interpolation**.

Existing decoder pacing and “first frame at/after seek target” are not sufficient. Add a strict native-PTS selection adapter that seeks to a suitable preceding decode anchor, decodes/reorders enough frames and proves the selected presentation interval. Disable output-rate pacing, keyframe-only approximation and silent EOF substitution for this path.

### 5. Bounds, cache and cancellation

Extend admission to include:

- PTS-index bytes, packet/frame scan work and preprocessing lifetime;
- decoded **and discarded** frames/bytes, GOP distance, seek count;
- reorder buffers, native decoder instances and thread limits;
- requested output count, nested-map depth, inverse iterations;
- pinned decoded frames, working surfaces, encoded staging and cleanup backlog.

Use bounded windows and index paging; do not require all frames resident. Cold seek, sequential export and shuffled preview requests must share the selection oracle. Budget exhaustion is an explicit operation failure, not a nearest-frame fallback.

Pixel keys include closure/profile, qualified occurrence, bindings/seed, complete clock composition, output instant, adapter, selected resource/PTS identity, extent, color and backend fingerprints. Decoded-frame caches can key by immutable resource plus decode configuration and presentation sample; composition pixels cannot key merely by selected video frame because text/masks may differ.

Cancellation immediately blocks new work and installation/delivery. Decoder/GPU permits and pinned bytes remain charged until actual completion. A noninterruptible decoder remains draining and blocks replacement capacity; hard execution deadlines require an explicitly supervised worker boundary, not pretend thread cancellation.

Retain atomic artifact commit records, reserved receipts, cleanup accounting and revoke ordering unchanged.

### 6. M3 editing and Undo handoff

Let `B` and `A` be the before/after main-clip content maps. Existing footage-following intent is:

\[
H=A^{-1}\circ B
\]

For a fully contained linked module with old map `F`:

\[
s'=H(s),\quad e'=H(e),\quad F'(t')=F(H^{-1}(t'))
\]

This preserves **every internal event**, not only endpoints. Store bounded map composition/restriction; do not approximate it by scaling duration or multiplying existing curve points.

Use the shared continuous engine map underneath project linkage; handle endpoints explicitly. Quantized inverse plateaus must not become new refusal exceptions for modules.

M3 operation matrix:
- Direct constant/curve speed: preserve content span, replace playback map.
- Linked retime: compose transport map; preserve graph, content span and leaf source coverage.
- Move/ripple: translate caller placement without changing content.
- Playback-duration edit: explicit speed rescaling intent.
- Content-span edit: explicit separate intent.
- Trim/split: remain separately scoped decisions; no claim that retiming defines their semantics.
- Reverse/hold: remain unsupported.

One canonical timing record owns span/map/placement; duration is derived, with any legacy clip duration a checked projection. Commit all linked/ripple changes, history, pins, revision and receipt atomically under full-diff authorization. Undo/Redo restores canonical maps and resource pins, invalidates derived plans and never edits a shared published definition.

## English requirements and scenarios

### MODIFIED — Unified module-clock evaluation
The runtime **SHALL** evaluate all visual descendants through the resolved module clock while preserving existing `clipFraction` semantics.

- **WHEN** an eight-second module is played at 2×, **THEN** its duration is four seconds, an internal event at content second two occurs at output second one, and output second four is excluded.
- **WHEN** output time is 1.5 seconds, **THEN** module content time is three seconds and modulePhase is `3/8`.

### ADDED — Smooth normalization and composition
The runtime **SHALL** preserve content coverage when speed changes.

- **WHEN** `v(u)=1+6u²−4u³` over an eight-second span, **THEN** `μ=2`, duration is four seconds, and output second two maps to content second `2.75`.
- **WHEN** parent speed is 2× and a child starts at parent content second two with speed 0.5×, **THEN** global second two maps to child local content second one; reversing composition order fails the oracle.

### MODIFIED — Deterministic source selection
Preview and export **SHALL** select identical native presentation samples for identical resolved contexts.

- **WHEN** 24fps footage is played at 0.5× into 30fps output, **THEN** output sample `n` selects `floor(0.4n)` for a zero-origin CFR fixture, subject to valid coverage.
- **WHEN** VFR PTS are `0,.04,.10`, **THEN** `.039` selects sample zero, `.04` selects sample one and `.10` selects sample two.
- **WHEN** requests are shuffled or caches are warm, **THEN** selected sample IDs and exact-profile pixels remain unchanged.

### ADDED — Linked editing preservation
M3 **SHALL** transport fully contained module clocks through the main-lane retime map without a module-specific skip/refusal.

- **WHEN** a nonlinear main-lane change transports an event at `t` to `H(t)`, **THEN** the module shows the same authored event there, including between authored keys.
- **WHEN** retime is undone and redone, **THEN** canonical timing, pins and pixels return to the corresponding states while unrelated instances remain unchanged.

### MODIFIED — Bounded execution
- **WHEN** long-GOP seeking exhausts its decode budget, **THEN** the operation fails without approximate output.
- **WHEN** cancellation occurs behind a decode/GPU barrier, **THEN** no artifact becomes visible and permits remain charged until draining completes.

## Three causal chains and falsifiers

1. **Implicit profile upgrade → changed pinned meaning → versioned descriptors and explicit migration.**  
   Falsifier: installing v2 changes an old pinned graph’s phase/default sampling or digest without migration.

2. **Endpoint-only linkage → internal event drift → composed inverse transport.**  
   Falsifier: endpoints match after nonlinear retime but a midpoint mask/text/video landmark differs.

3. **Output-count-only budgeting → unbounded seek/decode work → native-index/work limits and draining accounting.**  
   Falsifier: repeated cold seeks/cancellations exceed decoder or byte limits, or request order changes source IDs.

## Alternatives

- **Bake or flatten:** rejected; destroys editable graph authority.
- **Rename old profile defaults:** rejected; reinterprets pins.
- **Resample composed maps into speed knots:** rejected for exact semantics; introduces fitting error and growth.
- **Require matching CFR:** rejected; excludes approved slow-motion and ordinary mixed-FPS use.
- **Retain symbolic composition:** selected; costs bounded evaluator complexity but preserves exact authored relationships.

## Bounded M2 task revisions

1. Record superseded assumptions and version compatibility matrix.
2. Register new clock/phase/video descriptors without changing M1 schemas.
3. Implement strict map validation and explicit normalization diagnostics.
4. Expose shared continuous engine integration/inversion.
5. Implement nested maps, endpoints and numerical conformance.
6. Replace module output sampling with rational-instant membership.
7. Implement native PTS indexing and strict selection adapter.
8. Add seek/decode/index/composition admission limits.
9. Extend prepared fingerprints and layered cache identities.
10. Verify cancellation/draining and atomic artifact behavior.
11. Add algebra, VFR, mixed-FPS and cold/warm sampling fixtures.
12. Publish M3 transport/editing/Undo handoff and rerun independent review gates.

## Stage impact and approval

| Stage | Exact disposition |
|---|---|
| M0 | No semantic change; retain authority, receipts and Undo restrictions. |
| M1 | Preserve node-v1 and immutable closure contracts. New registry descriptors use its extension mechanism. Any need to alter core canonical envelope/types requires explicit M1 amendment and re-review. |
| M2 | Replace timing/profile sections; reopen approval and create a new reviewed revision, preserving historical snapshot. |
| M3 | Remove retime refusal; revise timing record, linkage, projections, strict reader gates and Undo tests. Fresh review required. |
| M4 | Consume modulePhase after shaping/layout; no reinterpretation of legacy clipFraction. |
| M5 | Include map/profile/resource fingerprints in work dependencies and conflicts; retain authority/executor boundaries and draining permits. |

User-approved scope is already recorded. These concrete descriptor, sampling and numeric decisions still require parent integration and fresh critic approval. No implementation, external-service or global legacy-grid authorization is implied.

### Critical Files for Implementation
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-core/src/retime.rs` — Shared curve integration, inverse and strict validation.
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-core/src/timeline.rs` — Leaf engine mapping and explicit precision boundary.
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-media/src/decode.rs` — Native-PTS selection, seek work and cancellation accounting.
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/commands/linked_retime.rs` — Exact linked module clock transport.
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-export/src/resolve.rs` — Module-specific sampling integration without changing legacy quantization.
