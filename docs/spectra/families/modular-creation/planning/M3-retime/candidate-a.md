## Plan A — complete M3 amendment

Planning only; no implementation or conformance claim. Replace the unfinished M3 design, four spec deltas and tasks against contract-v2 and reviewed/M2-retime. Consume `temporal-wire-v1` unchanged.

### 1. `creation-modules`: canonical instances and strict persistence

**Proposed model**

Project `moduleState` contains versioned definitions, immutable resource descriptors, instances and closed clock envelopes. Each instance has:

- Stable `instanceId`, pinned `definitionDigest`, typed bindings, explicit overrides and seed.
- Rational caller `placement`, clock-root reference and explicit spatial placement.
- Duration obtained from the root record’s persisted, recomputable assertion—not an independently writable instance field.
- Exactly one owning module clip across authoritative timelines.

Clip `start` and `duration` are read-only binary64 projections. Canonical end is checked rational `placement + duration`; projected end is binary64 addition of projected fields. Preserve M2’s `0.1 + 0.2` distinction.

Use precisely M2’s four clock records, bounded closure, numeric versions, operand domains, reconstruction assertions and error gates. Published definitions and internal keys never change merely because playback speed changes.

**Source anchors**

- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/doc.rs:188–233`: tolerant parsing drops entries and repairs active selection.
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/doc.rs:347–387`: writer emits authoritative timelines plus active-timeline mirrors.
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/session.rs:91–149`: open performs parsing, effect upgrades and retired-field removal.

**Requirements**

The reader SHALL dispatch from raw bytes before conversion to `Value`, detecting duplicate keys and module markers. Module-bearing documents require v3; module-free documents retain v2 behavior.

The v3 reader SHALL reject unknown canonical versions, duplicate authoritative IDs, dangling references, malformed clock closure, conflicting projections and invalid active selection before tolerant settlement. Top-level `clips`/`tracks` SHALL equal the selected timeline’s serialized mirrors; `video` SHALL equal its specified legacy projection. Mirror IDs are not additional owners.

Known canonical data with unavailable runtime/resources SHALL remain editable, saveable and reopenable without dropping pins. Unknown canonical schemas SHALL refuse normal installation and overwrite. Automatic legacy effect migration SHALL never traverse or reinterpret module pins.

**Scenarios**

- **WHEN** an active mirror disagrees with its authoritative timeline, **THEN** opening fails without selecting a fallback timeline or rewriting the file.
- **WHEN** a supported-schema instance lacks a font, **THEN** reopening preserves its complete canonical state and reports resource-unready.
- **WHEN** historical node pins require migration, **THEN** explicit migration creates a new digest; opening alone changes nothing.

Retained-reader refusal tests gate the first v3 writer release.

### 2. `creation-modules` and `module-authoring`: lifecycle and authority

Expose bounded typed intents: create, bind-batch, override/reset, move/lane-move, setPlaybackSpeed, setPlaybackDuration, setContentSpan, upgrade, fork/detach, duplicate and remove. Discovery distinguishes canonical validity, runtime compatibility, resource readiness and exact-context readiness.

All mutations use M0’s actual Session, pending-interaction gate, immutable preparation, complete-diff authorization and atomic document/history/revision/receipt installation. These are dedicated M3 intents, **not additions to M0’s generic command whitelist**.

Binding batches permit incomplete intermediate staging; validate the complete final graph and all affected instances once. Two missing resources can therefore be repaired together.

Explicitly allow while runtime-unready: scoped inspection, save/reopen, rename, selection, move/lane-move, remove, duplicate, detach without graph changes, and Undo/Redo. Structurally valid repair batches, overrides, graph edits and upgrades may retain diagnosed runtime-unreadiness; exact rendering and ready-project instantiation remain gated. Timing edits require reconstructible supported clocks, not successful media decoding.

Upgrade compares old pin, local customization and explicit incoming pin. Removed or incompatible targets and divergent same-field changes conflict atomically; explicit resolutions are bound to base revision and incoming fingerprint. Compatible clock state survives unchanged; content-span changes require a separate intent.

Detach creates editable project-local graph ownership, retaining bindings, clock, placement, seed and rights. Nested edits path-copy and rehash ancestors, repinning only selected instances. Duplicate mints fresh clip/instance identities, deep-copies customization and preserves seed by default; immutable closure may be shared.

History, redo, prepared work and exports retain closure/resource pins until their actual owners release them. Remove never deletes bytes still referenced by another owner. Reopening does not promise persistent Undo history.

Source anchors include:

- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/editor.rs:264–423`: postprocessing and snapshot history.
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat/src/studio/text.rs:326–404`: pending preview echoes currently flush into commands.

Source-map edit anchors SHALL include instance, definition digest, qualified call/node/port and base revision. Stale anchors fail; Repeat occurrence edits require explicit supported scope or path-copy, never inferred render-object mutation.

**Scenarios**

- **WHEN** a batch repairs two missing resources, **THEN** neither individual repair must first make the entire instance ready.
- **WHEN** an upgrade conflicts at one target, **THEN** no other target, pin or history entry changes.
- **WHEN** receipt Undo encounters a pending echo or later revision, **THEN** it refuses without flushing or undoing unrelated work.

### 3. Complete linked retime and editor safety

Replace the old refusal/off-grid matrix entirely.

**Source anchors**

- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/commands/properties.rs:516–554`: trigger, push and shrink/grow ordering.
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/commands/linked_retime.rs:24–146`: endpoint mapping, floors, rate fallback and key warping.
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/source_map.rs:31–40`: legacy microsecond conversion.
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/model.rs:2843,3806`: duration clamp and main-lane selection.

Retain existing binary64 trigger, membership, TOUCH, hidden-lane, crossing/after and ripple semantics. Add module main-lane eligibility explicitly without routing module Pictures through ordinary background/contain behavior.

Construct immutable before/after operands from authorized staged states. Legacy mains use `legacy-endpoint-v1`; module mains—including previously transported mains—use `module-endpoint-v1`. Verify logical domain identity server-side. Both feed the existing floor/start arithmetic.

Carried modules receive `linkedTransport(prior, beforeMain, afterMain, …)` with reconstructed legacy windows, extension provenance and flags. Never average their rate, warp internal keys, invoke ordinary media-rate fallback or ripple them twice. Ordinary clips carried by module mains use the new endpoint provider but retain their existing rate/fade/key/fallback calculations.

Direct speed replaces the root primitive; playback duration creates `durationScale`; content-span editing remains separate. Trim, split, reverse and freeze remain unsupported module intents, rejected atomically where encountered—not inferred from speed approval.

Module postprocessing SHALL validate projections rather than call destructive legacy `Clip::tidy`. A direct duration `1/120` remains exact. An inherited carried floor remains intentional and follows M2 normalization. Run ordinary tidy/HDR-following unchanged, then validate and authorize the **final** staged diff, including timeline-color consequences. Unsupported color is distinct from missing resources; FPS mismatch/off-grid placement is not automatically unready.

**Scenarios**

- **WHEN** a nonlinear, already-transported module leads another retime, **THEN** its true clock supplies the operand.
- **WHEN** same-duration reshaping causes no push, **THEN** no new carry trigger appears.
- **WHEN** save/reopen or Undo/Redo follows repeated carry, **THEN** clock hashes, rational windows, pins and flags remain identical.

### 4. `composition-evaluation`: actual timeline Picture bridge

**Source anchors**

- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-export/src/flatten.rs:29–138`: existing clip-kind lowering.
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-export/src/resolve.rs:340–369`: independent ordinary timing quantization.
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/preview.rs:256–328`: cached plans and preview-source delivery.

Propose a typed module render-plan entry holding immutable prepared IR and resource pins, plus a shared evaluator accepting the existing effective rational output instant and resolved context. It returns an owned/leased working Picture with intrinsic extent, linear-premultiplied color/alpha, explicit placement and sample provenance. This API is new work, not an existing seam claimed complete.

Branch module resolution before ordinary start/duration/source-in quantization. Reuse M2 clocks, exact witnesses, engine trace, native PTS selector and bounded diagnostics; no PNG round trip or contain-fit. Cache identity includes clock closure, effective sample, bindings, resources, profile/backend, quality and authorization partition.

Full preview/export SHALL agree only at matching effective instant, dimensions, color/backend and exact source context. Auto/Half retain current selection/throttling, evaluate native module Pictures and label reduced **outer composition** honestly; they are not equivalent to Full followed by downsampling. Failure yields explicit diagnostic/stale-display status, never successful omission.

GUI controls expose separate playback/content intents, typed bindings, upgrade conflicts, multi-resource repair and accommodation indicators. External operations return busy during echoes; normal Studio refresh follows committed changes.

### 5. `templates`: module-aware bundles and pre-Session creation

**Source anchor**

`/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/templates.rs:91–365` currently writes assets incrementally, converts parsing failure into empty slots and creates the destination before final validation.

Add module-aware save/list/instantiate APIs with strict manifests and a stable workspace authority before any destination Session exists. Save captures an authorized immutable document snapshot; workspace publication owns the subsequent bundle transaction.

Ledger namespace is `(workspace, authorityId, epoch, principal, operationId)`. Canonical intent binds source/template digest, target, fills, audience and dependencies—not temporary handles. Authenticate and compare outcome first, before current mutation grant, base or preparation expiry. Reserve ledger/store/cleanup capacity; ingest and stage privately; at one ordering point revalidate grants, fingerprints, target absence, cancellation and task revocation, then atomically expose a complete commit record with minimal outcome.

Tombstones and retry identities remain through the epoch; bounded capacity rejects new work rather than evicting them. Staging and failed cleanup remain charged. Restart changes epoch; no cross-crash exactly-once promise.

Creation returns durable identity and `opened=false`. Opening is a separate authorized operation preserving ProjectLock/handoff rules. Creation retries neither recreate nor reopen. Open failure leaves the committed project intact.

Slots declare stable keys, normalized targets, type/constraints, required status and explicit defaults. Required slots demand explicit fills; optional slots require a valid default. Explicit fill wins over slot default, which wins over captured target fallback; conflicting explicit overrides on a slot target are rejected at template definition.

Reject duplicate/unknown fills and overlapping normalized targets, including ancestor/descendant paths. Fan-out must be declared, bounded and compatible with every target; one invalid target rejects the batch.

Package complete transitive/default/reset-reachable closure, including overridden resources, with target-audience redistribution rights. Secure staging rejects traversal, links, devices, normalized collisions and digest mismatch. Ordinary FillSlot never changes module pins.

Legacy save/instantiate refuse module bundles before writes. Legacy listing must not label them ordinary zero-slot-ready; module-aware listing reports typed slots, readiness and sanitized invalid-manifest diagnostics.

### 6. Bounded tasks, causal chains and handoff

Sequence implementation tasks after predecessor archive gates:

1. Strict raw reader/writer, mirrors, retained-reader and malformed-input fixtures.
2. Canonical clock ownership, projection adapters, history/pin lifetime tests.
3. Atomic lifecycle/repair/upgrade and source-anchor authorization tests.
4. Linked transport integration: both main variants, floors, TOUCH, repeated carry and unchanged ordinary fixtures.
5. Working-Picture bridge, matching-context parity, provenance and reduced-preview tests.
6. Workspace bundle transaction, slot validation, rights and failure-injection tests.
7. GUI/API schemas, pending-interaction tests, discovery/tool-budget checks.

Causal chains: tolerant settlement loses authority → strict preflight; independent duration drifts → root assertion; key warp plus transport doubles retime → one clock composition; sequential readiness blocks repair → final-state batch; destination-first writes expose partial projects → commit record; retry-open duplicates side effects → separate open identity.

M0 identity/security semantics and M1 definition/package semantics remain unchanged. M2 wire is consumed unchanged; no incompatibility identified requiring revision. M3 replaces obsolete refusal and grid assumptions across all four owners. M4 consumes modulePhase and qualified anchors; M5 receives workspace/document receipt distinctions, retime dependency fingerprints and resource limits. No baseline timing or ownership rewrite is proposed.

### Critical Files for Implementation

- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/doc.rs` — strict v3 authority and mirrors.
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/editor.rs` — atomic postprocessing, history and pins.
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/commands/linked_retime.rs` — complete clock transport.
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/templates.rs` — workspace-backed bundle transactions.
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-export/src/resolve.rs` — working-Picture timeline integration.
