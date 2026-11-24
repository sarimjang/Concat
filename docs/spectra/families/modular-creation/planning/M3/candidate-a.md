# Independent M3 Plan A — module-instance-lifecycle

## Proposal

### Why
M1 plans immutable typed definitions; M2 plans standalone evaluation. Neither makes editable module instances canonical Project content. Reusing today’s tolerant reader, media replacement, or flattened rendering would risk losing graphs, changing shared definitions, or reopening a different composition.

### What
Add canonical Project instances, strict version-gated persistence, instance bindings/overrides, explicit three-way upgrades, editable local detach, source-mapped GUI editing, timeline evaluation, and portable module-bearing templates.

### Owns
- **creation-modules:** instance lifecycle.
- **composition-evaluation:** timeline-instance bridge only.
- **module-authoring:** instance operations and GUI.
- **templates:** module-bearing closure preservation and instantiation only.

### References
document-authority, project-ownership, preview-rendering, export-pipeline, clip-timing, time-mapping, keyframes, clip-mask, effect-layers, mcp-tool-surface.

### Non-goals
Executor/M5, advanced glyph animation/M4, baked detach, floating upgrades, new M2 sampling/color profiles, changed legacy clip timing, automatic downloads, or cross-store transactions.

### Capabilities
New **ADDED** requirements within the four owned capabilities; no new capability name. Preserve predecessor requirements as stage-specific contracts, not claims of implemented functionality.

### Impact
Project model/reader/writer, staged commands/history, Session integration, preview/export bridges, module inspector, template packaging, and additive API/MCP discovery.

**Status:** planning only. Apply requires M1/M2 archive, transitive M0 completion, interface drift review, and compatibility gate approval.

## Design — five decisions

### 1. One canonical instance, feature-selected document version

Add a module clip kind referencing `instanceId`; Project holds instances and their complete pinned definition/resource closure.

- Clip owns existing timeline `start`, track, and clip identity.
- Instance owns `definitionDigest`, `slotBindings`, `parameterBindings`, `overrides`, `placement`, `duration`, and `seed`.
- Existing clip duration becomes a validated projection for module clips, never a second independently editable source. Reader rejects disagreement; commands update through one adapter.
- `placement` explicitly maps intrinsic composition-surface into the timeline output frame. Generic clip transform fields cannot silently supply another transform.
- Definitions/local forks are content-addressed. Derived IR, pixels and source maps are disposable, not persisted substitutes.
- Undo/redo snapshots retain reachable definitions/resources; cleanup cannot remove history or in-flight pins.

Current `DOCUMENT_VERSION` is **2**. Separate maximum readable version from selected writer version: module-free documents retain the current version-2 writer; any retained module data requires **3**, subject to drift checking.

Dispatch from raw JSON **before** tolerant decoding: reject duplicate keys, malformed version/features, module data mislabeled as legacy, unsupported fields/versions, duplicate identities, dangling pins, invalid references and inconsistent projections. Validate the complete module-bearing document without tolerant dropping or settlement repairs. Keep the legacy reader unchanged for genuinely module-free documents. Preserve documented legacy extension maps rather than interpreting them as module fields.

All file, template and RPC entry points must preserve raw duplicate-key detection; a pre-parsed `Value` alone cannot provide that guarantee. Failed open/save leaves the existing document and on-disk manifest intact.

### 2. Instance edits, upgrades and detach never mutate publication

Resolution order remains **default → instance binding → explicit override**. Every layer satisfies M1 type/unit/range/surface constraints and M2 static/runtime restrictions.

Override addresses use stable definition-local node/port identities plus qualified call paths—not labels or lowered clip IDs. Repeat indices are valid occurrence addresses only while they resolve uniquely. Structural edits require a local fork.

Three-way upgrade inputs:

1. **Base:** currently pinned definition/closure.
2. **Local:** current bindings and explicit overrides, including their target identities.
3. **Incoming:** explicitly selected new definition/closure.

Compare semantic fields and ordered structures, not display names. Unchanged local fields adopt incoming changes; independent local edits survive; equal edits coalesce. Divergent edits to the same field, deleted/retyped bound targets, changed occurrence identity or failed constraints produce conflicts. Unresolved conflicts reject the entire operation. Resolutions are explicit canonical intent, revalidated against the same base revision and incoming digest. Placement, duration and seed remain local unless explicitly changed.

Detach creates an editable Project-local definition retaining graph structure, parameter exposure and nested pins. Copy-on-write clones the edited dependency path and rehashes affected ancestors; other instances and published definitions remain unchanged. Initial detach preserves effective appearance and existing bindings/overrides, not merely their flattened result.

### 3. Explicit command support; reuse M0, do not expand its whitelist

| Operation on module clips | M3 behavior |
|---|---|
| Move | Supported through existing placement/ripple rules; validate resulting aligned start. |
| Duplicate | Fresh clip/instance identities; same immutable closure, copied bindings/seed; subsequent edits independent. |
| Duration | Explicit instance-duration edit; revalidate root frame count and every bound video span. |
| Trim | Reject source-trim semantics; offer explicit duration editing instead. |
| Split | Reject initially: preserving phase/media continuity needs an additional contract. |
| Retime | Reject speed/reverse/hold/speedCurve changes. |
| Remove | Supported with complete linkage/ripple diff and history closure retention. |
| Indirect ripple | Existing policy computes movement; atomically reject if any resulting module boundary/profile is invalid. |

Guard batch and indirect command paths, not only GUI buttons. Unsupported generic opacity/mask/effect/keyframe edits cannot silently modify ignored fields; expose supported graph bindings or require a local graph edit.

Module commands use M0’s planned interaction gate, complete-diff authorization, revision/history installation, ledger and presentation refresh. Introduce **M3-specific strict intents**; do not claim that M0’s opacity/remove/Batch subset already accepts them.

Changing generic legacy command semantics, M0 authorization semantics, or split/trim timing would require an explicit boundary/contract amendment before implementation.

### 4. Timeline evaluation consumes M2 working Pictures directly

Resolve the intrinsic root at its own extent, then apply explicit instance placement into the timeline working picture. Preserve child/root clipping, affine transforms and isolated semantics. No implicit contain-fit and no PNG encode/decode bridge.

For GUI preview, use the existing authoritative path:

`FrameSpec.time → existing quantise → plan_frame → effective timeline sample`

Derive module-relative sample index from that effective sample and validated aligned start; use M2 `p = k/rootFrameCount`, with half-open end exclusion. Export supplies its authoritative frame sample through the same adapter. Media source time remains engine `Clip::source_time_at`; motion phase never retimes media. Do not round stored start/duration/source-in.

Duration, media, timeline FPS and output-profile changes revalidate all affected instances: same-FPS, gap-free CFR, sufficient span, unit speed and aligned restricted boundaries. Unsupported HDR or reduced/proxy module evaluation fails explicitly. Full-resolution module evaluation may feed presentation-only display scaling; this is not a new reduced M2 evaluation profile.

Exact preview/export cannot omit failed modules. Source-map/cache identity includes instance identity, closure, effective bindings, revision/context and qualified occurrence.

### 5. Add module-template specialization without replacing FillSlot

Keep existing template layout, duplicate-name refusal, placeholder blank paths, media/font copying, best-effort poster, listing order, `{mediaId,file}` fills and ordinary `FillSlot` semantics.

Module resource slots reference Project placeholder media **through instance bindings**; module clips do not use their own `media_id` as that resource reference. Consequently ordinary FillSlot cannot accidentally turn a module clip into Video/Image.

For module-bearing templates:

- Package complete definitions/local forks and fixed resources, checking redistribution rights for **every dependency and resource** against the destination audience.
- Keep unresolved placeholders structurally valid but not render-ready.
- Probe all fills before creating the destination; stage copies and one FillSlot batch.
- Preserve ordinary clip start/duration/speed and reset ordinary source-in as specified.
- In the same staged Project transaction, replace affected module slot resource identities, paths and content hashes; revalidate every dependent instance.
- A too-short module source fails rather than borrowing legacy freeze-last-frame behavior. Failure rejects the whole module-bearing instantiation without exposing a partially saved Project.
- Path relocation alone does not change definition digests. Changes to hashed resource descriptors require consistent recomputed local graph/ancestor digests, never rewriting published content.

Publication and Project installation remain separate operations. If Project installation fails after publication, keep the artifact and original ACL/receipt. Private filesystem staging is bounded; no cross-store atomicity claim.

## Three causal chains and falsifiers

1. **Tolerant lists/settlement can erase unfamiliar graph data → raw strict dispatch plus required version → lossless reopen or whole refusal.**  
   Falsifier: an unknown node, duplicate key, dangling instance or legacy-labeled module file opens after losing data; retained version-2 reader accepts version 3.

2. **Shared digests plus mutable-looking inspector controls risk global edits → instance precedence, stable addresses and copy-on-write fork → isolated editable changes.**  
   Falsifier: editing/detaching one of two identical instances changes the other, or upgrade silently drops a conflicting override.

3. **Separate timeline sampling and mutable media paths can change output → authoritative sample adapter plus staged identity rebinding → deterministic preview/export and portable templates.**  
   Falsifier: same-context preview/export selects different source frames, moved bundle changes pixels, or failed FillSlot leaves new paths with old hashes.

## English delta specifications

### creation-modules — ADDED Requirements

#### Requirement: Canonical version-gated Project instances
The system SHALL persist canonical instances and their complete pinned closure, select the existing writer version for module-free Projects, and require the next version for module-bearing Projects. It SHALL validate module-bearing payloads wholly before tolerant decoding or installation.

##### Scenario: Strict refusal and retained-reader protection
- **WHEN** a module-bearing document contains duplicate keys, an invalid reference, an unsupported field, or a falsely old version
- **THEN** loading SHALL fail without dropping data or replacing the live Project; a retained version-2 reader SHALL refuse a valid version-3 document.

##### Scenario: Save and reopen
- **WHEN** an instance with bindings, overrides and a local fork is saved and reopened
- **THEN** identities, closure, ordering, effective values and editability SHALL be preserved without requiring the publication store.

#### Requirement: Explicit instance precedence and three-way upgrade
Bindings SHALL resolve default, instance binding, then explicit override. Upgrade SHALL compare the pinned base, local edits and explicitly selected incoming definition. Unresolved conflicts SHALL reject the whole operation.

##### Scenario: Removed overridden target
- **WHEN** the incoming definition deletes or retypes a locally overridden target
- **THEN** upgrade SHALL return a located conflict and preserve the previous instance, history and revision.

#### Requirement: Editable copy-on-write detach
Detach SHALL produce a Project-local editable graph with retained dependency pins and equivalent effective output, without changing published definitions or other instances.

##### Scenario: Nested local edit
- **WHEN** a detached instance edits a nested compound
- **THEN** only its affected local dependency path SHALL change, and Undo SHALL restore the prior graph and pins.

### composition-evaluation — ADDED Requirements

#### Requirement: Strict timeline-instance evaluation bridge
Timeline instances SHALL consume M2 working Pictures with explicit placement and the existing authoritative effective frame sample. They SHALL preserve M2 time, color, isolation and resource constraints without quantizing stored canonical values.

##### Scenario: Preview and export parity
- **WHEN** preview and export evaluate the same effective timeline frame
- **THEN** module source indices and pre-encoding pixels SHALL agree under M2’s declared tolerances, including the final included frame and excluded root end.

##### Scenario: Invalid duration or media replacement
- **WHEN** an edit produces insufficient media span, differing FPS, irregular PTS or off-grid restricted boundaries
- **THEN** the staged edit SHALL fail without silently holding, rounding or retiming media.

### module-authoring — ADDED Requirements

#### Requirement: Source-mapped transactional instance editing
GUI and authorized API instance edits SHALL target canonical identities through source maps and use M0’s document authority installation semantics. Stale source maps SHALL not redirect edits.

##### Scenario: Repeated child selection
- **WHEN** a user selects one repeated child and changes an exposed value
- **THEN** the inspector SHALL identify its instance/call path and commit only the intended canonical binding or override; an ambiguous structural edit SHALL require a local fork.

##### Scenario: Concurrent user edit
- **WHEN** a GUI edit commits after external preparation
- **THEN** the external operation SHALL conflict rather than overwrite it; successful Undo/redo SHALL restore canonical instance data through normal history and revision handling.

#### Requirement: Explicit module command compatibility
The system SHALL enforce the stated command matrix across direct, batch and indirect operations, without changing ordinary clip timing behavior.

##### Scenario: Unsupported split and indirect ripple
- **WHEN** a split targets a module, or ripple would leave a module off-grid
- **THEN** the entire operation SHALL fail without partial changes; an ordinary non-module operation SHALL retain existing behavior.

### templates — ADDED Requirements

#### Requirement: Portable module-bearing template closure
In addition to existing template requirements, module-bearing bundles SHALL preserve complete canonical closure, local forks, fixed resource identities and destination-audience redistribution permissions. Missing or unauthorized required resources SHALL prevent successful packaging.

##### Scenario: Offline relocation
- **WHEN** a permitted bundle is instantiated elsewhere without access to its original store or source paths
- **THEN** its filled instances SHALL remain editable and render from packaged or newly ingested verified bytes without fetching resources.

#### Requirement: Consistent module slot rebinding during instantiation
Module-bearing instantiation SHALL preserve ordinary FillSlot semantics while atomically updating affected instance resource bindings and validating their complete closure in the staged Project.

##### Scenario: One invalid fill
- **WHEN** all files probe successfully but one module binding violates M2’s source-span or FPS restrictions
- **THEN** no successful destination Project SHALL become visible and no existing Project or publication SHALL be modified.

## Tasks and dependencies

1. **Gate:** confirm M1/M2 archives, M0 handoff, ownership and contract drift; freeze version/reader fixtures.
2. **Model:** define canonical instance, clip reference/projection and closure invariants. Depends on 1.
3. **Reader/writer:** raw strict dispatch, conditional version, retained-reader refusal and failed-open/save tests. Depends on 2.
4. **Lifecycle commands:** create/bind/override/move/duplicate/remove/duration and complete command guards. Depends on 2–3.
5. **Upgrade:** stable-address three-way diff, conflict resolutions and atomic rejection tests. Depends on 4.
6. **Detach:** copy-on-write local graph edits and history/in-flight pin retention. Depends on 4.
7. **Authority/API:** M3 strict intents through M0 seams; retry, revoke, scope, pending-interaction and schema-budget tests. Depends on 4–6.
8. **Timeline bridge:** shared sample adapter, working-picture integration and strict preflight. Depends on 2, 4.
9. **Rendering verification:** affine/isolation/color/frame-boundary parity and no-partial-success failures. Depends on 8.
10. **GUI:** instance inspector, source-map selection, upgrade conflict display, detach and Undo/reopen flows. Depends on 5–9.
11. **Templates:** staged closure packaging, permissions, FillSlot rebinding and relocation tests; retain legacy fixtures. Depends on 3–8.
12. **Acceptance:** end-to-end nested composition → instances → edits → upgrade/detach → save/reopen → template → exact output; inject missing-resource/install failures. Depends on 9–11.

## Source evidence and risks

- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/doc.rs`: version 2 future-version gate; tolerant parsing followed by destructive settlement/tidy.
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/commands/media.rs`: FillSlot preserves timing/speed but replaces media identity and updates all matching ordinary clips.
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-export/src/lib.rs`: `preview_sources_of` uses `quantise` before `plan_frame`; this plan does not invent its rounding rule.
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/docs/spectra/specs/templates/spec.md`: existing bundle, listing, fill and instantiation obligations remain normative.
- Reviewed M0/M1/M2 contracts and runtime profile were read as **planned**, not implemented.

Highest risks: raw-reader coverage, duplicate duration projections, history resource retention, stable upgrade addresses, and strict module behavior entering tolerant rendering/template paths. No files changed; no builds, tests, application or real-data operations run.

### Critical Files for Implementation
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/doc.rs` — Strict dispatch and conditional document version.
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/model.rs` — Canonical instance storage and clip references.
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/commands/media.rs` — FillSlot consistency and module binding revalidation.
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/templates.rs` — Portable closure packaging and staged instantiation.
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-export/src/lib.rs` — Shared timeline sampling and working-picture integration.
