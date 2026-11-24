## Candidate A — M2 visual-retime amendment

Planning only. No files changed, commands executed, or network used. Historical reviewed artifacts remain immutable.

### Why / What

Replace M2’s unit-speed, shared-root-phase and same-FPS restrictions with a versioned temporal model supporting complete visual-module retiming. Video, text, shape masks, motion and nested compounds must advance together without flattening the editable graph.

**Owns:** `composition-evaluation`; `module-authoring` preview/diagnostics subset.  
**References:** M0 authority, M1 graph/registry, existing clip-timing/time-mapping, preview/export and M3 lifecycle contracts.  
**Non-goals:** audio, pitch preservation, reverse, freeze, optical flow, shutter blur, arbitrary time programs, global non-module timing-policy changes.

### Grounding and implementation seams

Actual engine behavior constrains the design:

- `SpeedCurve::consumed`, `mean`, `fraction_at_consumed` implement integrated linear/Hermite speed and bounded inversion. `with_slopes` **tidies** inputs; module validation must precede it.
- `Clip::source_time_at`, `timeline_time_of`, `source_duration` own media mapping. Curve results use microsecond approximation; half-open endpoints require explicit boundary handling.
- `speed::curve_of` selects smooth interpolation only when every point has a slope.
- `source_map::engine_clip` preserves project timing approximately to microseconds, whereas export `build_timeline` independently frame-quantizes placement/duration/in-point. The time-grid report demonstrates observable differences.
- `linked_retime::Retime::{at,carried}` and `carry` establish linkage scope and endpoint treatment. Existing curved carry remaps keys but scales media rate proportionally; that is insufficient for exact whole-module nonlinear clock preservation.
- `Track::value_at` supplies incoming-key easing and endpoint hold, not a new meaning for `ClipKey.at`.
- `ReaderPool::frame_at` uses `MediaFacts::index_at`, nominal frame-rate indexing and last-frame clamping. It is **not evidence of exact VFR PTS selection**.

## Design delta

### 1. Authored content and playback are separate

Each timed invocation has:

- `moduleContentSpan=[a,b)`, finite, positive length `L=b−a`;
- caller placement `s`;
- immutable, versioned `moduleTimeMap`;
- derived playback duration `D`;
- `moduleTime=m(t)`;
- `modulePhase=(moduleTime−a)/L`.

A speed edit preserves `[a,b)`, graph keys, visibility windows and leaf source coverage. A content-span edit is a separate explicit intent, revalidating all affected leaf coverage; it does not silently stretch keys or become a speed edit.

Existing `timelineTime`, `sourceTime`, `clipFraction` and `ClipKey.at` remain unchanged.

### 2. Constant and smooth-curve equations

For positive constant speed `r`:

\[
D=L/r,\qquad m(t)=a+r(t-s).
\]

For speed curve `v(x)`, where `x=(t−s)/D` is **caller playback fraction**:

\[
C(x)=\int_0^x v(u)\,du,\quad \mu=C(1),\quad
D=L/\mu,\quad m(t)=a+D\,C(x).
\]

Inverse:

\[
t(m)=s+D\,C^{-1}((m-a)/D).
\]

Use the engine’s Hermite integration/inversion implementation, not independently fitted sample tables. Do not normalize curve speeds to mean one: requested speeds retain their meaning; duration absorbs the mean.

**Strict canonical policy:** endpoints at 0 and 1, strictly increasing knot positions, finite positive speeds within engine bounds `[0.0625,16]`, complete finite slope arrays for smooth curves. Reject duplicate knots, mixed slopes, malformed endpoints and values that require silent sorting/clamping. An explicit authoring normalization operation may return the engine’s slope-limited curve as a **new** snapshot; publish/evaluate never silently rewrites it.

Keep analytic map composition distinct from engine leaf rounding. Specify deterministic arithmetic/version and conversion boundaries; do not round canonical times or every nested clock to output frames. Engine leaf approximation remains observable and versioned, not advertised as mathematically exact inversion.

### 3. Nested clocks and boundaries

For child placement `s_c` in parent content time:

\[
m_c(t)=M_c(M_p(t)-s_c).
\]

Here each `M` is explicitly typed by input/output clock and contains its content-origin translation. Inversion reverses order. Resolve clocks before evaluating child video, text, masks and motion.

- Untimed M1 `compound.call@1` transparently inherits its caller’s clock/span.
- A new timed-call descriptor declares child span, placement and map.
- Identity child mapping preserves incoming content time and phase when spans/origins agree.
- Evaluate activity on half-open intervals before mapping; an exclusive end is not a sample.
- Closed endpoint mapping exists separately for editing/span calculations.
- Stagger remains motion-only phase arithmetic; it never retimes media.
- Visibility remains half-open; scalar curves hold outside their key domain.

Leaf video receives the resolved module clock through an explicit adapter into an engine clip, then calls `source_time_at`. Its declared source-covered interval is checked with `source_duration` and endpoint semantics. No handwritten `sourceStart+speed` substitute.

### 4. Profile and schema compatibility

Introduce a new temporal runtime profile and separately versioned descriptors:

- `phase.module@1`;
- timed compound invocation;
- `source.video@2` with explicit module-clock placement and source timing;
- phase-default revisions of nodes whose old defaults implicitly meant root phase.

Preserve all seven M1 node-v1 schemas. Preserve historical M2 `phase.root@1`, `source.video@1`, and root-phase defaults under their original profile; never reinterpret pinned graphs.

Superseded **as family restrictions**, not retrospectively rewritten:

- all nested calls share `k/rootFrameCount`;
- no independent timed-child invocation;
- video unit speed only;
- source-in expressed only on root output grid;
- same-FPS, gap-free CFR only;
- off-grid module boundaries categorically unavailable.

Migration is explicit graph/profile conversion producing a new digest. Unsupported old/new combinations are discoverable and refused.

### 5. Output sampling and PTS selection

Output instants remain rational frame samples supplied by the caller’s authoritative frame context. For a module interval `[s,s+D)`, evaluate precisely those samples inside it; do not quantize stored module start/span or redefine `D` as an integer frame count. Manifests record exact interval, sample indices and rate, including a possible trailing fractional-frame interval.

For immutable video bytes:

1. Resolve normalized presentation origin, stream identity and presentation-order timestamps.
2. Select the frame whose presentation interval contains mapped source time: `PTS_i ≤ q < PTS_{i+1}`.
3. Require an evidenced terminal display boundary for the last frame.
4. Reject missing/ambiguous timestamps, duplicate presentation timestamps, unsupported discontinuities, uncovered requested intervals and decode failure. Unequal adjacent PTS spacing alone is valid VFR, not automatically a gap.
5. Repeat/drop existing frames as required; never claim interpolation or hold beyond authorized coverage.

A bounded PTS-aware decoder adapter is required; nominal-FPS `ReaderPool` selection cannot simply be reused as proof. Preview and export share this adapter and resolved context. Leave ordinary clip quantization unchanged.

### 6. M3 handoff: preserve the complete trajectory

Export a typed, immutable map-composition interface, forward/inverse endpoint operations, coverage diagnostics and fingerprint.

For existing main-lane old-to-new map `T`, a carried module must satisfy:

\[
m_{\text{new}}(T(t))=m_{\text{old}}(t).
\]

Thus `m_new = m_old ∘ T⁻¹`, restricted to the module’s carried interval. Persist bounded declarative composition operands, not a sampled approximation or flattened graph.

Reuse existing linkage eligibility, main-lane selection, `TOUCH`, ripple/push conditions and exclusion from subsequent ripple. Do not carry when ordinary semantics would not carry. Crossing-span modules retain the existing insertion/removal placement behavior.

**Minimum-duration edge:** `carried()` can enlarge/shift the interval beyond raw `T` endpoints. Define the actual carry map by affinely normalizing the restricted `T` interval onto those existing carried bounds, then compose its inverse. This preserves coverage while honoring the existing duration floor; document that sub-minimum timing cannot retain raw `T` timing exactly.

Inherited composition may exceed a primitive’s speed range; do not clamp it or trigger the legacy video/audio fallback merely because the item is a module. Bound composition depth, arithmetic and work independently. Any proposed semantic ceiling that rejects otherwise legal linkage needs explicit owner/user resolution, not an unnoticed M2 gate.

M3 must retain maps through duplicate, detach/path-copy, upgrade comparison, save/reopen, templates, undo/redo and resource pinning. Map changes participate in full-diff grants, revision conflicts and atomic installation. Trim/split remain explicitly separate unresolved operations; retime approval does not define them.

### 7. Unchanged safeguards, extended identities

Retain isolation, premultiplied alpha/color, fixed surfaces, strict resources/fonts, exact-output failure, private staging, atomic artifact records, receipt/revoke ordering and cleanup accounting.

Extend cache/prepared identities with temporal profile, content spans, complete composed-map digest, qualified clock path, rational output sample, source PTS/index/origin and decoder policy/version.

Bound knots, composition depth, inverse evaluations, PTS-index bytes, decode work, buffers, samples and artifact bytes. Slow motion increases output work; cancellation keeps decoder/GPU permits until actual completion. No cache hit bypasses authorization.

## Three causal chains and falsifiers

1. **Duration conflated with content → lost coverage and desynchronized overlays → separate span plus shared mapped clock.**  
   Falsifier: 8 seconds at 2× consumes only four content seconds, or an internal two-second event remains at output two seconds.

2. **Nested maps flattened or applied backward → wrong intermediate timing despite correct endpoints → typed composition and reverse-order inverse.**  
   Falsifier: unequal nonlinear parent/child maps commute, or round-trip/event-position tests exceed the declared numerical budget.

3. **Nominal-FPS decoding or incomplete cache identity → wrong slow-motion frames/stale pixels → PTS intervals plus complete temporal identity.**  
   Falsifier: shuffled preview/export requests return different source IDs, or changing only a parent map reuses stale child pixels.

## English requirement/scenario deltas

### Requirement: Coverage-preserving visual retiming
The runtime SHALL preserve authored module content and leaf source-covered spans during playback-rate edits.

- **WHEN** an eight-second module changes from 1× to 2×  
  **THEN** playback SHALL last four seconds, and its internal two-second event SHALL occur at output one second; video, text, mask and motion SHALL agree.

### Requirement: Integrated smooth speed
The runtime SHALL derive duration and content time from the accepted speed curve’s integral.

- **GIVEN** span `[0,8)` and a zero-slope Hermite curve from speed 1 to 3  
  **THEN** mean speed SHALL be 2 and duration four seconds; at output two seconds, content time SHALL be 2.75 seconds, not four seconds.

### Requirement: Ordered nested clocks
The runtime SHALL compose parent-to-child maps and invert them in reverse order.

- **GIVEN** parent speed 2 and a child starting at parent content time 2 with child speed 0.5  
  **WHEN** output time is 1.5 seconds  
  **THEN** child elapsed content time SHALL be 0.5 seconds.
- **WHEN** the exclusive child end is reached  
  **THEN** the child SHALL not contribute a sample.

### Requirement: Deterministic presentation sampling
The runtime SHALL select declared presentation intervals without interpolation.

- **GIVEN** 24 fps content played at 0.5× into 30 fps output  
  **THEN** repeated source frames SHALL be valid and preview/export source IDs SHALL match.
- **GIVEN** valid nonuniform PTS  
  **THEN** selection SHALL follow PTS intervals rather than nominal-FPS multiplication.

### Requirement: Module-aware linked carry
Eligible modules SHALL follow existing main-lane carry scope without module-specific omission/refusal.

- **WHEN** an eligible main-lane curve edit carries a module  
  **THEN** its internal event trajectory SHALL follow the composed carry map, coverage SHALL remain unchanged, and undo SHALL restore the complete prior state.
- **WHEN** linkage is off or a plain shrink does not move the lane  
  **THEN** the module SHALL remain unchanged.

### Requirement: Versioned exact execution
Unsupported profiles, ambiguous source timing and resource failure SHALL fail exact execution atomically, without rewriting canonical content or publishing partial artifacts.

## Bounded M2 task revisions

1. Reconcile ownership/contracts and freeze historical profile compatibility.
2. Register strict versioned temporal descriptors without changing M1 nodes.
3. Implement integral/inverse primitives and documented numerical boundaries.
4. Implement typed nested clocks, identity and half-open endpoint handling.
5. Implement module-clock-to-engine leaf adapters and coverage validation.
6. Implement rational output sampling independent of canonical frame alignment.
7. Implement bounded presentation-index construction and PTS selection.
8. Extend IR provenance, prepared fingerprints and cache identities.
9. Extend admission/cancellation accounting for curves, PTS and slow motion.
10. Preserve isolation/color/text/resource conformance under mapped clocks.
11. Extend atomic artifact manifests and failure/revocation tests.
12. Publish M3 carry-composition API, floor-edge policy and lifecycle fixtures.
13. Run synthetic math/source-ID/pixel/legacy regressions; then independent review and Spectra gates under separate authorization.

## Stage impact / approvals

| Stage | Disposition |
|---|---|
| M0 | Authority/principal/atomicity unchanged; reviewed approval remains valid. |
| M1 | Seven node schemas unchanged; additive registry entries only. Any required core DTO/type-system change must trigger explicit M1 amendment and re-review. |
| M2 | Previous planning approval withdrawn; new revision requires integration, fresh critic and gates. Preserve historical snapshot/hash. |
| M3 | Remove retime refusal; revise timing projection, linkage, persistence, upgrade/detach/template and readiness tests; fresh review after M2 handoff. |
| M4 | Motion consumes resolved modulePhase after shaping/layout; no codepoint-motion shortcut. |
| M5 | Authority/scheduler ownership unchanged; add retime/profile dependency conflicts and expanded resource accounting to acceptance. M5 still need not await M4. |

Planning approval does not authorize implementation. Remaining explicit decisions: minimum-duration carry normalization acceptance and any limits that could weaken guaranteed linkage. Avoid resolving the existing contradictory older caption example in `time-mapping` by silently changing ordinary behavior.

### Critical Files for Implementation

- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-core/src/retime.rs — Shared integration/inversion kernel.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-core/src/timeline.rs — Leaf mapping, numerical and half-open semantics.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/commands/linked_retime.rs — M3 carry scope and clock composition.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-media/src/pool.rs — Existing nominal-rate selection requiring a strict PTS-aware seam.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/docs/spectra/changes/composition-visual-runtime/design.md — Versioned amendment and M3 handoff contract.
