## Verdict: Critical — revise before M2 passes

The selected bounded wide-execution direction is coherent. The remaining blockers are specification closure and profile scoping—not a reason to retreat to storage-only timing.

### Critical 1 — Historical requirements still constrain the new profile

**Locations:** `composition-visual-runtime/specs/composition-evaluation/spec.md:56,109–130`; `tasks.md:4,23`.

The new version-dispatch introductions are followed by unqualified old requirements:

- **Complete linked transport handoff** still requires final canonical timing imported through “legacy floor arithmetic.”
- Its accommodation scenario still requires preservation within “the legacy carried envelope.”
- **Reconstructible temporal records** still requires reconstructing the entire `legacyResult`, although `linkedTransportV2` instead has `reconstruction`, and module-contained records explicitly require `legacyEnvelope=null`.
- **Shared explicit sample context** still names `source_time_at` as the mandatory leaf entry, whereas v3 deliberately introduces `module-wide-source-v1` and cannot necessarily construct an ordinary i64 `Clip`.
- Task 1.2 specifically tests the old video-v2 authoring journey; task 3.3 says “無module路徑保持,” which incorrectly includes retained-feature documents after their last module disappears.

These are actionable normative conflicts despite the design’s historical-content disclaimer. A conforming v3 implementation should not have to satisfy both legacy imported envelopes and the new exact contained envelope.

**Smallest fix:** Explicitly scope each old clause/scenario to historical records or `legacy-compatible-envelope-v1`; give module-contained records their own reconstruction requirement. Dispatch leaf entries by profile. Require the new `timedCall@2`/`source.video@3` publication journey, and change the invariance condition to **documents without module or retained timing features**. Leave reviewed snapshots unchanged.

### Critical 2 — `linkedTransportV2` reconstruction is not yet completely deterministic

**Location:** `short-main-wide-time-v1.md:34–46`.

The schema requires hashed, recomputed `endpointResults`, `numericPath`, `producerVersion`, and eight flags, but some reconstruction rules remain descriptive:

- `endpointImported` has no precise predicate.
- Allowed `numericPath`/`producerVersion` values and their derivation are not enumerated.
- `canonicalEndpointAdjusted` is not explicitly redefined for a canonical-wide result versus its F64 projection.
- `floorApplied`, `parentCapApplied`, and `startShifted` are stated using the contained-policy variables `f`, `D`, `s`, `x`, `y`, but the same closed record also supports **legacy-compatible** envelopes. That policy has a historical F64 floor and no new parent cap.
- `module-endpoint-v2` names a “fixed raw→canonical relative adapter” without giving its full operation sequence or explicitly retaining/replacing v1’s outside-window endpoint branches. TOUCH-eligible requests can lie outside the raw main window; clamping before H0 versus mapping into its extension yields different endpoint results and adjustment flags.

“Recompute rather than trust” cannot guarantee identical hashes unless the computation is closed.

**Smallest fix:** Add a two-policy reconstruction table: accepted strategy/version values, operand compatibility, endpoint branch/formula order, output types, and exact predicates for every flag. Define the existing fields rather than adding more provenance. Include fixtures for both TOUCH sides, exact boundary equality, zero request, and legacy-main/new-carried-map reconstruction.

### Critical 3 — Wide source-boundary accommodation is promised but not specified

**Location:** `short-main-wide-time-v1.md:66–74`, especially line 72; inherited `temporal-wire-v1.md §5`.

The supplement precisely distinguishes wide affine arithmetic from curve consumed-offset µs rounding. However, its endpoint accommodation rule only preserves the old **intent** and says the new adapter must be fully defined.

The historical algorithm operates on an absolute binary64 unrounded source value, then chooses `Dec(unrounded)` or a nearest strictly interior binary64 value. The new algorithm deliberately retains a wide source origin and adds a converted **offset**. Those are different representations; importing the old absolute-value rule can reintroduce cancellation or require an absolute binary64 interior point that the wide local representation does not need.

This affects the required terminal-sample scenario and effective q/trace/cache determinism—not merely implementation organization.

**Smallest fix:** Define the v3 accommodation sequence: whether candidates are formed in offset or absolute source space, exact candidate construction, eligibility proof, error accounting, and refusal conditions. Explicitly identify which historical §5 clauses remain applicable. Add nonzero-origin and wide-origin terminal/start fixtures. Rejection remains legitimate when the specified operation is unsupported; this does not require arbitrary-range execution.

## Warnings

### Warning 1 — M3 handoff needs an explicit acceptance checklist, not only narrative references

**Locations:** supplement §§7–8; current M2 tasks 1.5–1.6 and 3.3–3.4.

The ownership amendment correctly permits only narrow planning changes. M3 is correctly still blocked; its old implementation artifacts are **not** evidence of an accepted new contract.

Before handing off, explicitly require M3’s revised artifacts to cover:

- Retained-feature lifetime across all timelines, history, duplicate/paste, templates, and deletion of the last main/module.
- Every timing writer’s preserve/update/derive/remove behavior or atomic refusal.
- Feature-bearing ordinary clips’ evaluation timing, not just their extent contribution.
- The shared selection-origin adapter, checked frame/sample counters, audio endpoint conversion, and encoder/mux timestamp boundaries.
- Legacy-only invariance and explicit ordinary rate-invalid fallback.

The actual `concat-export/src/lib.rs:1232` still derives extent from independently quantized placement/duration; `resolve.rs:648–655` uses F64 rounding and an i64 cast. The mixer receives `timeline_end.as_f64()`. The supplement appropriately requires checked replacements at feature boundaries, but the M3 acceptance mapping should make these concrete obligations impossible to overlook.

### Warning 2 — Complete the profile/version dispatch presentation

**Locations:** `design.md:15,37`; module-authoring discovery requirement; supplement §3.

The design first selects v3, then says “本輪profile為…v2.” Discovery still explicitly discusses historical/v2 availability without naming v3. These are smaller than Critical 1 because a precedence statement exists, but they obscure what must actually ship.

Add one compact compatibility table covering profile, root context, wire envelope, node versions, record references, and executable versus historical-only status. New→old evaluation may require an available historical evaluator without implying that an entire old renderer is delivered.

## Checks that are sound

- **Time128/ref direction:** canonical string bounds, exclusion of `i128::MIN`, checked arithmetic, safe comparison, final-field checks, unchanged old hash preimages, and prohibition of old→new references are coherent.
- **Numeric policy:** explicit rational constants versus separately versioned wide-F64 curves is correctly distinguished. No requirement should force them to have identical derived durations or sampling.
- **Envelope:** exact `1/60`, parent cap, `x=y` expansion, rejection of reversed requests/nonpositive parent, and independent `q1>q0` invertibility are correctly separated.
- **Native boundaries:** exact PTS lifting and seeking through validated native anchors avoids pretending that rounding wide q into an i64 seek value preserves selection.
- **Evidence limits:** the probe’s 2,332 envelopes/139,920 comparisons and 630 floor differences support the bounded arithmetic observations. Its comparison implementation is checked cross-multiplication, not the proposed Euclidean comparator. The 3,370 lattice cases and test-only duplication route do not validate the new codec, core adapter, Studio routing, renderer, audio, or mux. The draft correctly acknowledges those limits.

**Disposition:** resolve the three Critical items, retain M3’s block, then repeat independent review. No implementation or acceptance authorization is implied.
