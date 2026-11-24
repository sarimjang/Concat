# Plan B — M2 visual-module retime amendment candidate

**Status:** Independent, read-only planning candidate. No implementation, commands, network, or other candidates consulted. Validation below describes future tests, not tests run.

## Why

Whole-module retiming requires a shared content clock, not merely changing the enclosing clip’s duration.

Actual code establishes three important constraints:

- `linked_retime::Retime` maps old timeline positions through the main clip’s before/after engine maps. However, carried media receive an **average duration ratio**, not a complete nonlinear clock composition. Copying that implementation for modules would desynchronize internal video and animation.
- `source_map::engine_clip` preserves microsecond timing, while export independently quantizes start, duration and source-in. Reusing the engine function alone does **not** establish preview/export parity.
- `ReaderPool::frame_at` selects a nominal-rate index; decoder pacing additionally permits timestamp slack. Neither is an adequate implicit contract for exact module VFR sampling.

The time-mapping specification also retains an obsolete caption-speed example contradicting current linked-retime code and the newer clip-timing requirement. Treat it as a documented reference inconsistency, not authorization to restore deletion behavior.

## What Changes

1. Introduce versioned module-clock descriptors and a retime-capable runtime profile.
2. Separate authored content span from output duration.
3. Compose parent, child and linkage maps without flattening the editable graph.
4. Resolve media through the existing engine source map, then an explicit presentation-timestamp selector.
5. Hand M3 a complete linkage adapter contract, including existing minimum-duration behavior.

## Owns / References / Non-goals

**Owns:** M2 composition evaluation and module-authoring preview/diagnostics.

**References:** M0 authority; M1 graph/registry; clip-timing, time-mapping, keyframes, preview/export, masks/effects. M3 owns persistent instances and command integration.

**Non-goals:** Audio, pitch preservation, reverse, freeze, optical flow, shutter blur, arbitrary time programs, or changing ordinary clips’ timing/grid/decoder policy.

Existing isolated compositing, strict resources, color/alpha, atomic artifacts, authorization, cancellation draining and cleanup accounting remain mandatory.

## Concrete Design

### 1. Versioning without changing M1 node-v1

Add a new profile, provisionally `sdr-rgba-retime-v2`, with:

- Versioned `ModuleClockDescriptor`: caller start, authored content interval `[a,b)`, positive speed description and derived duration.
- `phase.module@1`: `(moduleTime-a)/(b-a)`.
- `compound.timedCall@1`: pinned child definition, ordinary typed bindings and explicit child clock.
- `source.video@2`: source-time interval and module-clock adapter; no root-output-frame-based source-in.
- New versions of descriptors whose **default phase input** changes from root phase to module phase.

Keep M1’s seven node-v1 schemas intact. Ordinary `compound.call@1` inherits its caller’s resolved clock; timed calls explicitly establish another clock. Existing M2 `phase.root@1`, video-v1 and implicit-root-phase descriptors retain their historical meanings and are not silently upgraded.

The new profile must not advertise old root-clock nodes as automatically whole-module-retime-compatible. Migration explicitly replaces those nodes and produces a new digest.

### 2. Exact mathematical contract

Let content length be `L=b-a`, caller-relative time be `u`, and speed be measured in content seconds per caller second.

**Constant speed `v`:**

\[
D=L/v,\quad M(u)=a+vu,\quad M^{-1}(m)=(m-a)/v.
\]

**Smooth curve:** knots use caller-duration fraction `x∈[0,1]`, not content phase. Let `v(x)` be the engine’s monotone Hermite speed curve:

\[
A(x)=\int_0^x v(z)\,dz,\quad \mu=A(1),\quad D=L/\mu
\]

\[
M(u)=a+D\,A(u/D),\qquad
M^{-1}(m)=D\,A^{-1}((m-a)/D).
\]

Use `SpeedCurve::consumed` and `fraction_at_consumed`; do not introduce another spline/inversion implementation.

**Normalization policy:**

- Authored speed is absolute; do not silently normalize its mean to one.
- Strict descriptors require finite values, endpoint knots at 0 and 1, strictly increasing knot positions, and complete finite slopes.
- Primitive speeds use the existing `[0.0625,16]` range.
- Explicit authoring normalization may return engine-limited slopes for confirmation; canonical validation must not silently sort, drop, clamp or repair input.
- Composed speed is **not** clamped back to the primitive range. Compute finite derivative bounds through composition.

`setPlaybackSpeed` preserves `[a,b)`. `setContentSpan` is a different intent and must revalidate descendants and media coverage.

### 3. Nested clocks and boundaries

For a child placed at parent-content time `c`:

\[
m_p=M_p(t-s),\qquad m_c=M_c(m_p-c).
\]

Inverse order is reversed:

\[
t=s+M_p^{-1}(c+M_c^{-1}(m_c)).
\]

A speed-one child with the corresponding content offset preserves the parent-time relationship. It does not restart from global output frame index.

Sampling domains are half-open. Separate closed-endpoint mapping is permitted for editing boundaries and duration calculations; it never creates a sample at the exclusive end.

All text, shapes, masks, effects and motion receive the same occurrence-qualified module clock. Stagger remains a motion-phase offset; it cannot independently alter video time.

For leaf media:

1. Resolve module time.
2. Apply an explicit adapter into the leaf engine clip’s timeline domain.
3. Call `Clip::source_time_at`.
4. Select a source presentation frame.

Never substitute handwritten `sourceStart + speed * time`.

### 4. Numerical policy

Separate continuous map construction from engine media-time conversion.

- Reuse core curve integration/inversion in a shared map primitive.
- Do not round every nested clock to microseconds: that introduces plateaus and cumulative drift.
- Preserve existing `Clip::source_time_at` conversion semantics at the media boundary.
- Pin numerical implementation/version and bounded inversion behavior in the profile.
- Validate finite arithmetic and representability before evaluation; no `unwrap_or` success fallback.
- Specify round-trip error from solver precision, composition derivative bounds and the existing media-map conversion—not an arbitrary frame tolerance.

A mathematical positive map remains invertible even though its final sampled rational source times can repeat.

### 5. M3 linked-retime handoff

Preserve existing trigger and membership rules:

- Main lane determined before editing.
- Linkage enabled.
- `make_room` actually moves the lane, including growth that pushes with `ripple=false`.
- Entire module lies inside the old main span, with existing `TOUCH`.
- Hidden lanes participate.
- Crossing and later modules follow existing insertion/removal placement behavior.
- Carried modules are excluded from the subsequent ripple pass.

For an unfloored carry, let `T` be the shared before→source→after map and let `Q` be the module’s previous absolute-timeline→content map:

\[
Q_{\text{new}}(t')=Q(T^{-1}(t')).
\]

Thus internal events and media follow the same transformation. Do not merely divide module speed by a duration ratio, and do not also warp internal keys: that would apply retiming twice.

Persist a bounded, versioned **declarative composition** referencing immutable timing operands, not live clip IDs or executable closures. Simplify identities and affine compositions without fitting nonlinear maps to approximate knots.

**Existing minimum-duration accommodation:** retain the legacy carried start/duration calculation. When flooring changes the mapped envelope, map its normalized mapped interval onto that envelope before applying the inverse clock. This preserves the full content span and makes the floor-induced timing adjustment explicit. It cannot promise exact original event alignment inside an interval the legacy floor has enlarged.

**Endpoint edge case requiring explicit review:** a main-clip duration floor can change its source coverage; legacy `T` also overrides endpoints and uses rounded inverses. Those functions are not necessarily a continuous bijection. M3 must use a shared continuous engine-map adapter with explicit endpoint-span normalization for this case, rather than invert rounded `Retime::at` samples or silently return `new_end`. This is a module-adapter rule, not a global change to ordinary clips. It needs a dedicated floor-case acceptance scenario before parking.

No refusal or skip merely because the carried object is a module. Generic finite resource/authority failures remain atomic failures, not a module-specific unsupported-retime exception.

### 6. Output samples and source PTS

Use rational output samples:

\[
t_n=n\,rateDen/rateNum.
\]

Evaluate only samples inside the module’s canonical output interval. Off-grid module starts and durations remain unchanged; no requirement that duration contain an integer number of output frames.

Standalone sequence metadata distinguishes authored duration from the final sampled instant. M3 uses the existing effective output-frame request but must bypass ordinary-clip boundary quantization for the module adapter. Ordinary clips retain their present policy.

**Versioned source selector:**

- Normalize presentation timestamps using a pinned media origin.
- Select frame `i` when `PTS_i ≤ sourceTime < PTS_{i+1}`.
- Equality selects the new frame.
- Last-frame coverage requires a validated terminal presentation end.
- Unequal intervals are valid VFR; repeated selection during slowdown is expected.
- Missing timestamps, ambiguous duplicate timestamps, invalid presentation order or unknown required terminal coverage fail strict preparation/evaluation.
- No nominal-FPS indexing, early-frame slack, nearest-keyframe substitution, proxy fallback or indefinite last-frame hold in this exact profile.

Use native presentation-frame decoding with predecessor/lookahead support. Do not route exact module requests through the existing nominal-index pool without a distinct selector/key path.

This is deterministic frame repetition/drop, **not interpolation**.

### 7. Parity, cache and bounds

Preview and sequence/export consume one prepared plan and selector implementation.

Cache identity additionally includes:

- Full composed clock digest and occurrence path.
- Content span, placement and rational output sample.
- Media bytes, stream, origin, PTS index/terminal-boundary identity.
- Source-map and selector versions.
- Existing bindings, seed, color, surface, backend and authorization partition.

Bound map nodes/depth/knots, PTS metadata, decoded pixels, seek/decode work, frame count, duration and composed derivative arithmetic. Sequential rendering streams frames; it does not materialize all slow-motion outputs. Keep existing permit-draining and artifact-byte accounting.

## Alternatives

- **Duration-only / mean-rate carry:** simpler, but wrong under nonlinear linkage.
- **Warp every internal key:** incomplete for video and nested graphs; risks double application.
- **Bake modules:** loses required editability.
- **Reuse legacy decoder policy unchanged:** cannot substantiate VFR exactness.
- **Change global quantization:** outside approval.

Choose composed clocks plus a module-scoped exact PTS adapter.

## Three Causal Chains and Falsifiers

1. **Average-rate linkage loses internal timing → compose the inverse old-to-new map → every internal event follows the same footage.**  
   Falsifier: a module event formerly at `t` does not occur at `T(t)` in an unfloored curved carry, or its video frame differs from its synchronized mask/text event.

2. **Nominal FPS and decoder slack select different pictures → explicit PTS intervals shared by preview/export → identical frame identity.**  
   Falsifier: shuffled preview requests and sequential rendering select different frame IDs at the same mapped source time.

3. **Duration, phase and cache identity are conflated → separate content span and composed clock fingerprint → retiming preserves content and invalidates only affected results.**  
   Falsifier: 2× playback truncates authored content, changes legacy `ClipKey.at`, or reuses pixels from a different clock.

## English Requirements and Scenarios

### Requirement: Whole visual module playback preserves authored content

The system SHALL preserve the authored module content span when changing playback speed and SHALL evaluate all visual descendants through the resolved module clock.

- **GIVEN** an eight-second content span at speed one
- **WHEN** playback speed becomes two
- **THEN** output duration is four seconds, the content span remains eight seconds, and an event at content time two occurs at output time one.

### Requirement: Smooth speed curves use integrated engine semantics

The system SHALL derive duration from the curve mean and content time from its integrated speed.

- **GIVEN** content `[0,8)` and Hermite endpoint speeds 1 and 3 with zero endpoint slopes
- **THEN** `v(x)=1+6x²−4x³`, mean speed is 2, duration is 4, and output time 2 maps to content time 2.75.
- **AND** inverse mapping of 2.75 returns output time 2 within the declared numerical bound.

### Requirement: Nested maps compose in caller-to-child order

- **GIVEN** a root playing at 2× and a child beginning at parent content time 2, with child speed 0.5×
- **WHEN** root output time is 3
- **THEN** parent content time is 6 and child content time is 2.
- **AND** the child event maps back to root output time 3.

### Requirement: Linked modules follow existing linkage scope

- **GIVEN** a wholly contained module and a main-lane curved speed edit that moves its lane
- **THEN** the module’s unfloored internal event times follow the shared `T`, its content span is unchanged, and it moves only once.
- **AND** linkage-off, non-main-lane and plain shrinking-without-ripple controls retain current behavior.
- **AND** one Undo restores main timing, module clock and placement together.

### Requirement: Minimum-duration accommodation is explicit

- **GIVEN** a contained module whose mapped interval is shorter than `1/60` second
- **THEN** it receives the existing floored envelope without deletion or overflow past the new main end, and its complete content maps across that envelope.
- **AND** the result reports the floor accommodation rather than claiming exact unfloored event alignment.

### Requirement: Exact selection supports unequal source/output rates and VFR

- **GIVEN** normalized frame PTS `[0,.04,.10,.15]` with terminal end `.20`
- **THEN** source times `.039`, `.04`, `.099` and `.10` select frame IDs `0,1,1,2`.
- **AND** `.20` is outside coverage.
- **AND** slow-motion repeats are accepted without synthesized frames.

### Requirement: Preview and export share sampling semantics

- **GIVEN** the same prepared context and rational output sample
- **THEN** cold, warm, sequential and shuffled evaluation select identical source IDs and matching pre-encoding pixels under the existing backend tolerance.
- **AND** an off-grid module start remains off-grid in canonical data.
- **AND** ordinary-clip time-grid regression fixtures remain unchanged.

## M2 Task Revisions — 13 Tasks

1. Replace obsolete profile assumptions and record compatibility boundaries.
2. Register strict clock, timed-call, phase and video-v2 descriptors.
3. Implement shared bounded curve-map/inverse primitives.
4. Define precision, endpoint and composed-range validation.
5. Carry occurrence clocks through resolved IR.
6. Adapt media leaves through engine source mapping.
7. Implement strict native-PTS indexing and selection.
8. Unify preview/sequence rational sampling.
9. Extend cache identities and invalidation.
10. Extend admission for maps, indexing and decode work.
11. Preserve isolation, alpha, artifact and cancellation regression suites.
12. Add constant, curve, nested, off-grid and VFR oracles.
13. Publish M3 linkage/floor integration contract and rerun independent review and artifact gates.

## Stage Impact and Approval

| Stage | Exact impact |
|---|---|
| M0 | No semantic change. Existing full-diff authorization and atomic install cover indirectly changed module clocks. |
| M1 | Preserve node-v1 and canonical envelope. Add trusted registry descriptors through the existing extension mechanism. Any required envelope/type-system alteration triggers an explicit M1 amendment and re-review. |
| M2 | Unpark; replace timing/profile sections and tests. Preserve historical reviewed snapshot. New revision requires fresh integrated review and validation. |
| M3 | Remove retime refusal; add persistent clocks, linkage composition, floor handling, save/reopen/Undo and timeline exact sampling. Re-review affected operation matrix and readiness rules. |
| M4 | Consume module phase after shaping/layout; no timeline-fraction reinterpretation. |
| M5 | Include clock/profile dependencies and retime resource costs in prepared fingerprints and conflict tests; authority/executor scope unchanged. |

User scope approval already covers whole visual retiming. Descriptor details, floor accommodation and numerical/PTS contracts still require integrated planning review. No implementation or global timing-policy authorization is implied.

### Critical Files for Implementation

- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-core/src/retime.rs — Shared curve integration and bounded inverse primitives.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/commands/linked_retime.rs — Existing linkage scope, endpoint and minimum-duration behavior.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/source_map.rs — Project-to-engine timing adapter and existing precision distinction.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-media/src/decode.rs — Native presentation timestamps, seek behavior and pacing separation.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-export/src/resolve.rs — Module sampling integration without altering ordinary-clip quantization.
