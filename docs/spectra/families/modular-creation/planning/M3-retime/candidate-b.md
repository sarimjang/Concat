## Plan B — complete M3 amendment

Planning only; no edits, builds, Git, network, or runtime validation performed. This replaces the unfinished M3 design, not M0/M1 or the fixed M2 temporal wire.

### 1. Ownership and predecessor impact

M3 SHALL supply four coordinated deltas:

- **creation-modules:** canonical Project instances, persistence, lifecycle and compatibility.
- **module-authoring:** authorized instance operations, GUI and diagnostics.
- **composition-evaluation:** actual timeline working-Picture integration only.
- **templates:** module-aware bundles, discovery and new-project creation.

The governing boundary is `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/docs/spectra/BOUNDARIES.md`, a7/b1/family/e9. Baseline clip-timing, time-mapping, ownership and preview remain references, not opportunities to change ordinary behavior.

**Exact predecessor impact:**

- M0 remains unchanged: M3 adds typed instance intents using its authority protocol, not additions to M0’s opacity/remove/Batch whitelist.
- M1 retains immutable definitions, canonical hashing, package security and workspace semantics. M3 consumes these for instance closure and templates; no node-v1 reinterpretation.
- M2-retime remains normative, including `temporal-wire-v1.md`. M3 implements its persistence, endpoint and timeline handoffs; it neither approximates `linkedTransport` nor changes numeric versions.
- Historical M2 timing assumptions are superseded. Old pins require explicit migration producing new digests.
- M4 consumes qualified module-phase/source anchors; M5 consumes document/workspace outcomes and retime dependencies. Neither gains implementation authorization.
- Apply remains blocked on predecessor archive and owner handoff. Reviewed documentation is not implemented infrastructure.

### 2. Canonical instances and strict persistence

**Requirement:** A module instance SHALL retain `instanceId`, pinned definition/output, slot and parameter bindings, explicit overrides, seed, spatial placement, rational caller placement and the complete M2 clock closure. Playback duration SHALL equal the root record’s validated duration assertion; it is not independently writable.

Defaults → instance bindings → explicit overrides remains the resolution order. Duplicate creates a fresh instance identity while retaining immutable dependencies. Upgrade performs a three-way comparison of old definition, new definition and instance edits; conflicts reject the whole operation. Detach creates an editable local definition, not flattened clips.

**Persistence amendment:** Module-bearing documents use v3 plus required-feature/schema versions. Module-free legacy documents retain the v2 path.

`/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/doc.rs:1–45,170–235` currently parses tolerantly, drops invalid entries and repairs active selection. Therefore validation must begin at raw bytes, before `serde_json::Value` erases duplicate keys.

The strict gate SHALL:

1. Reject duplicate keys, duplicate IDs, unsupported canonical versions, incomplete closures and invalid clock assertions.
2. Treat `timelines` as authoritative; require the active ID to exist.
3. Validate top-level active-timeline mirrors against the selected timeline, treating them as mirrors rather than extra instances.
4. Validate canonical rational fields and exact prescribed legacy projections.
5. Reject module payload disguised as legacy v2.
6. Preserve known canonical-but-runtime-unready documents without dropping resources or changing pins.

Unknown canonical schemas refuse opening for mutation and never enter autosave. Known unsupported runtime profiles remain inspectable and saveable without semantic migration.

**Scenario:** Start `1/10`, duration `1/5` SHALL reopen with canonical end `3/10`, even though the projected binary64 end is `0.30000000000000004`.

### 3. Linked carry and module-as-main

The integration point is concrete:

- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/commands/properties.rs:503–550`: `make_room`, push/ripple triggers and shrink/grow ordering.
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/commands/linked_retime.rs:15–143`: endpoint mapping, floor, rate fallback and key warping.
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/source_map.rs:25–43`: legacy microsecond engine adapter.

**Requirement:** Preserve legacy f64 eligibility, TOUCH, linkage, crossing/after behavior and carry/ripple ordering. Add Module to the main-picture eligibility classification without changing ordinary Video/Image selection rules.

Introduce a versioned endpoint-provider abstraction:

- Legacy main uses the existing `Retime::at` envelope behavior.
- Module main uses `module-endpoint-v1` with its actual immutable clock, including prior transports.
- Ordinary carried kinds retain existing rate/fade/key/fallback calculations, consuming the selected endpoint provider.
- Carried modules bypass ordinary primitive-rate fallback and key warping. They receive exactly one M2 `linkedTransport` record.

The builder SHALL derive domain identity and before/after operands from authorized staged states, reconstruct the prescribed raw envelope/floor, and persist all extension provenance and adjustment flags. Its clock is `prior ∘ H_inverse` with the wire’s local/absolute translations. It SHALL NOT use rounded `Retime::at` as an invertible clock or fit nonlinear transport to average speed.

Carry membership must remain based on original snapshots; successfully carried modules cannot receive a second ripple or second warp. Same-duration curve reshaping without push creates no new carry trigger.

**Scenarios:** Verify legacy main and previously transported nonlinear module main; linkage off; hidden lanes; crossing clips; both TOUCH edges; push without ripple; main coverage floor; carried terminal floor; repeated transport. Internal events between authored keys must follow the continuous clock, not endpoint ratios.

Trim/split/freeze/reverse/merge remain explicitly unsupported for module targets in this amendment; mixed batches reject atomically. Speed approval does not define those operations.

### 4. Authorized operations, repair and GUI

Add strict typed intents for instantiate, duplicate, move, binding/override batch, speed, curve, playback-duration, content-span, upgrade, detach/local-graph edit and delete. All carry canonical intent/dependencies for lookup-first retries.

`setPlaybackSpeed` replaces the primitive while preserving content span; `setPlaybackDuration` creates `durationScale`; `setContentSpan` is distinct and revalidates coverage. No generic duration patch writes a second authority.

**Requirement:** Preparation SHALL stage the complete persistent result, including indirect ripple, markers, postprocessing and closure changes. Commit revalidates authorization, revision, dependencies, cancellation and capacity before atomically installing state/history/revision/receipt.

Qualified source anchors SHALL include instance, definition/local revision, call/repeat occurrence and node/port identity. Anchor-directed graph edits use M0 complete-diff authorization and ordinary history/receipt installation, not direct mutation through render source maps.

**Unready-state policy:** Allow inspect, selection, rename, save, delete, duplicate, pure placement/lane movement, detach preserving semantics, explicit migration/upgrade, and atomic binding/resource/override repair. These require structural validity and authorization but not rendering success. Timing edits still require the supported clock validator; render/export requires full runtime readiness.

Repair validates the complete final binding set, not intermediate mutations.

**Scenario:** Two missing resources can be supplied in one repair transaction. If the final state is valid, both bindings install together; failure leaves both unchanged.

GUI controls SHALL distinguish content span, playback duration and speed; expose digest/profile/readiness and adjustment diagnostics; disable unsupported operations with reasons.

`/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat/src/studio/edit.rs:442–455,537–545` flushes pending commits, while `studio/text.rs:326–350` holds inspector echoes. External read/prepare/commit/receipt undo therefore needs M0’s busy gate, not those flushing entry points.

### 5. Postprocessing guards

`/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/editor.rs:276–395` runs `tidy_touched` and HDR-following after commands. `model.rs:2843` clamps ordinary duration to `1/60`.

**Requirement:** Module postprocessing SHALL validate canonical data and regenerate projections, never ordinary-clamp module timing. Direct duration `1/120` remains exact; only intentional linked carry applies the inherited floor through M2 normalization.

HDR-following remains unchanged for ordinary clips. Its complete resulting timeline context must be included in staged validation and authorization: an HLG transition can make SDR-only modules runtime-unready, but cannot rewrite their colors, pins or clocks or claim exact readiness.

Undo/Redo SHALL restore canonical closure, bindings, placement and timeline context together. Save/reopen must preserve the same hashes and duration assertions.

### 6. Native working-Picture timeline bridge

`/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-export/src/resolve.rs:338–369` independently quantizes ordinary clip fields. `concat-export/src/lib.rs:2894` chooses the effective preview instant before planning. Modules must branch before ordinary clip quantization, then consume that same effective rational instant.

**Requirement:** Timeline resolution SHALL retain a module occurrence and prepared M2 evaluator, producing a native linear-premultiplied working Picture with intrinsic extent, explicit placement and provenance. No PNG round trip, synthetic file path, contain-fit or per-child approximation is permitted.

Preview and export use the same module clock, effective membership, engine trace and native PTS selector. Preserve source/clock boundary details and accommodation records, indexed by output sample and qualified occurrence, under the same authorization and quota rules. Exact failure cannot inherit the current preview loop’s “omit failed source and continue” behavior.

`/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat/src/studio/monitor.rs:180–260` caches flattened clips and handles echoes; extend cache identity with module closure/context rather than baking module output into title stills.

Auto/Half remain available: evaluate the module at its native exact surface, then explicitly scale/place its Picture into the reduced outer composition. Label the result **reduced outer-composition preview**. Do not claim it equals Full rendered then downsampled. Proxy/nearest ordinary layers also prevent whole-frame exact claims. Full parity applies only with matching sample, extent, backend, color, resources and other evaluation context.

FPS mismatch and off-grid placement are supported timing cases; unsupported color, unavailable resources and numeric precision failures remain separate readiness reasons.

### 7. Module templates before Session

`/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/templates.rs:91–142,183–267,274–300` currently writes bundles directly, infers slots through tolerant parsing and creates a project before completing instantiation. Reusing this path would violate module guarantees.

Define a versioned ModuleTemplate manifest containing the strict Project snapshot, complete transitive/default definition/resource closure, typed slots and normalized qualified targets.

- Required slots demand explicit fills; optional slots require valid defaults.
- Explicit value/resource fills override declared template defaults; omitted optional fills use defaults.
- Reject unknown/duplicate fills and overlapping normalized targets, including slot-versus-override collisions.
- Fan-out is permitted only when one value satisfies every target constraint.
- Resource fills ingest immutable identities. Ordinary `FillSlot` never changes pinned module resources.
- Legacy save/instantiate reject module bundles or explicitly route to the module-aware path. Listing must not report parse failure as “zero slots, ready”; module-aware listing reports type, slots, readiness or sanitized invalid-manifest status.

**Workspace authority:** Save/create use M1 workspace authority ID/epoch and M0 namespace tuple, not a nonexistent Session. Source-document capture is separately authorized and revision-bound.

Order: authenticated canonical-intent lookup → reserve terminal/store/staging capacity → private preparation → revalidate audience rights, fingerprints, name/destination conditions and revoke/cancel → atomic committed visibility plus durable minimal outcome.

Package checks cover all transitive and default dependencies, target-audience redistribution, regular files, traversal/symlink rejection, hashes and bounded expansion. Failed cleanup remains quota-charged; snapshots may expire, but retry/cancel identities remain bounded and retained through epoch end.

Creation returns durable project identity with `opened=false`. Opening is a separate explicit ownership-checked operation. Lost creation replies or failed opening never create another project or silently reopen one on retry.

### 8. Bounded implementation sequence and causal checks

1. **Persistence:** strict raw decoder, v3/mirrors, instance model and clock reconstruction goldens.
2. **Editing:** typed intents, final-state repair, source anchors and postprocessing guards.
3. **Carry:** endpoint providers, module-main classification, exact transport and legacy regression matrix.
4. **Rendering:** native Picture seam, effective sample/provenance, Auto/Half labels and Full parity fixtures.
5. **Templates:** strict manifest/slots, workspace adapter, atomic records and separate opening.
6. **GUI/API:** pending-state gate, controls, readiness, compact discovery and failure-injection coverage.

Causal acceptance chains:

- Tolerant parse → lost canonical data → raw strict gate; malformed mirrors/duplicates must refuse without overwrite.
- Generic tidy → doubled one-frame duration → module-specific validation; `1/120` survives edit/Undo/reopen.
- Mean-rate carry → nonlinear event drift → immutable transport; midpoint event oracle detects approximation.
- Session-only receipt → duplicate pre-Session creation → workspace ledger; lost-reply retry returns the same unopened project.
- Flatten/PNG bridge → altered extent/color/sample → working Picture; matching-context pixels and provenance expose divergence.

### Critical Files for Implementation

- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/doc.rs — strict v3 admission and authoritative mirrors.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/commands/linked_retime.rs — endpoint providers and full module transport.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/editor.rs — canonical postprocessing and history integrity.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-export/src/resolve.rs — native timeline module Picture integration.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/templates.rs — workspace-backed module bundles and durable creation.
