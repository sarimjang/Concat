# M3 candidate B — module-instance-lifecycle

**Status:** Planning only. Apply requires M1/M2 archive, transitively M0, and interface-drift review. No files changed, commands executed, network accessed, or tests run.

## Proposal

**Why:** Published modules need editable, persistent instances in the actual GUI Project—not flattened clips, detached API sessions, or render-only artifacts.

**What:** Add pinned Project instances; typed bindings and overrides; explicit upgrade/local fork/detach; source-mapped GUI editing; timeline rendering; strict versioned persistence; portable module-bearing templates.

**Owns:** creation-modules instance lifecycle; composition-evaluation timeline-instance bridge; module-authoring instance/GUI; templates module-bearing closure specialization.

**References:** document-authority, project-ownership, preview-rendering, export-pipeline, clip-timing, time-mapping, keyframes, clip-mask, effect-layers, mcp-tool-surface.

**Non-goals:** M1 schema changes, M2 profile changes, implicit contain, nested retime, general legacy timing fixes, typography animation, executor, fetching/generating resources, cross-store atomic publication.

**Capabilities:** Add lifecycle requirements within the four owned capabilities; preserve predecessor requirements and legacy template behavior.

**Impact:** Project model/codec/history, command dispatch, Session/Studio presentation, inspector/timeline, render/export preparation, template packing, additive authorized APIs.

## Design: five decisions

### 1. Canonical Project representation and compatibility gate

A module-kind timeline clip references exactly one canonical `instanceId`. The instance retains `definitionDigest`, `slotBindings`, `parameterBindings`, `overrides`, `placement`, `duration`, and `seed`; Project carries its complete pinned definition/resource closure.

Use **one writable timing authority**: canonical instance `duration` and existing clip duration must not become independently editable copies. Implement the module clip as a Project representation/accessor of that canonical instance timing; strict loading rejects inconsistent wire representations if compatibility requires a mirror. Clip start supplies root placement in time. Derived render clips are never persistence authority.

Current document version is 2. Introduce the next supported version for **any retained module data**, including local definitions or otherwise unreferenced canonical records. Module-free writers remain version 2. Detect module payload under older versions before tolerant parsing; reject rather than downgrade or drop it.

New module-bearing payloads require whole-payload validation before settle/tidy. Preserve referenced closures through live state, preparation, Undo and Redo; resource reclamation must respect all those pins. Save/reopen preserves canonical state, not necessarily history.

**Release gate:** demonstrate the retained version-2 reader refuses the new document whole before enabling module writers.

### 2. Actual GUI authority and explicit command contracts

Use M0’s planned live Session installation/history/revision seam. Add module-specific intents without widening M0’s restricted legacy submission whitelist. Generic dirty/history/public-revision behavior remains owned by M0.

| Operation affecting a module | Contract |
|---|---|
| Move / lane change | Allow if resulting start is aligned and placement valid; do not silently snap stored values. |
| Duplicate | Fresh clip identity and `instanceId`; copy customization/seed, share immutable closure. |
| Explicit duration change | Allow after full runtime validation; intentionally recomputes root phase and every required video span. |
| Legacy trim, split, speed, reverse, hold, speed curve | Reject for module targets; no invented source-in or phase-remapping semantics. |
| Remove | Allow; history retains sufficient canonical state and resource pins for Undo. |
| Ripple / linked operations | Validate the complete resulting diff, including indirectly touched modules. Allow valid moves/removals; reject unsupported trims/splits/retimes or invalid boundaries atomically. |
| Legacy transform, effects, masks, keyframes | No automatic module applicability. Only explicitly implemented module adapters are enabled; otherwise reject before mutation. |
| Timeline FPS/color changes | Revalidate every affected module; reject incompatible M2 contexts. |

Mixed batches fail whole when any module operation is unsupported. Ordinary clips retain existing behavior.

GUI edits follow normal presentation invalidation after successful installation. External operations respect pending gestures and M0 busy/conflict semantics; they must not call the flushing GUI path to commit someone else’s preview echo.

### 3. Effective-frame and working-Picture bridge

Current GUI `FrameSpec.time` is not the final sample authority: `preview_sources_of` calls `quantise` before `plan_frame`. Derive module sampling from **that effective rational frame**, while export supplies its existing authoritative frame index:

`effective frame → root-local k → M2 SampleContext → engine media source_time_at → resolved Picture`

Validate stored module start/duration/source-in alignment without rounding them. Evaluate `k` only within the half-open root interval. Nested calls inherit the root phase unchanged.

Evaluate the intrinsic module surface at native extent using M2’s declared working representation. Apply instance `placement` explicitly into the timeline output surface, then timeline clipping/composition. Do not pass through legacy `Geometry::of` contain-fit or encode/decode PNG intermediates.

For module-bearing preview, render the supported exact full-resolution timeline result; monitor resizing is presentation-only after composition. Auto/reduced/proxy/nearest requests cannot silently become new M2 evaluation profiles. Unsupported or over-budget exact work returns a diagnostic, never a falsely exact omitted module. Preserve existing non-module behavior.

Preview/export share the same resolved module plan, context and working-Picture adapter; strict module failures bypass legacy missing-source tolerance.

### 4. Source-mapped instance edits, upgrades and editable detach

GUI provenance uses M2 definition/node/port/call-path/repeat-index source maps, **not** the Project source-time mapping API.

A selection/edit anchor binds `instanceId`, pinned digest, qualified occurrence, semantic target and `baseRevision`. Reject stale anchors.

- Exposed controls edit instance bindings or permitted overrides: default → instance binding → explicit override.
- Internal structural edits require an explicit local fork.
- Fork/detach path-copies affected definition dependencies, recalculates digests and rewires only the selected instance.
- A Repeat occurrence is not an independently writable graph node. Unsupported occurrence-only edits are rejected; the UI offers an explicit body-level fork with affected occurrences disclosed.
- Detach produces editable local definitions and preserves effective bindings, placement, timing and seed—not baked media.

Upgrade compares **old pinned base**, **current instance customization**, and **requested new definition** using stable semantic identities. Removed targets, incompatible types/constraints, changed resource interfaces and competing changes are conflicts. Return a bounded conflict report; install nothing until explicitly resolved and revalidated. No automatic “latest” upgrade.

Publication and Project insertion remain separate operations: insertion failure leaves the publication and its ACL intact.

### 5. Additive module-aware template specialization

Preserve existing template layout, ordinary media/font packing, placeholder blanking, `{mediaId,file}` fills, ordinary FillSlot timing, and best-effort poster behavior.

Add module closure and resource-manifest handling without redefining legacy slots:

- Module resource bindings resolve to immutable resource identities, never floating `mediaId` lookups.
- Filling ordinary placeholder media does not mutate an existing module pin, even if its bytes originally came from that media item.
- Replacing a module resource requires an explicit typed module rebind. It ingests immutable bytes, updates binding identity/hash references, and revalidates runtime readiness.
- Legacy FillSlot must never find a module clip through an overloaded `media_id` and overwrite its kind.
- Unbound required module slots prevent instance-ready packaging; optional module rebind operations remain separate from legacy fill pairs.

Packing validates every transitive definition/resource’s redistribution permission for the target audience, provenance and hashes. Relative package paths locate blobs; they do not enter definition identity.

Module-bearing save/instantiate uses private bounded staging, complete probing, strict validation and an atomic visibility boundary. Missing resources, unsafe paths, authorization failure or invalid rebinding leave no successful partial document and do not overwrite an existing project. No fetch or font substitution.

## Three causal chains and falsifiers

1. **Legacy commands mutate timing and linked objects → full-diff module validation plus M0 installation → coherent canonical state/history/revision.**  
   **Falsifier:** trimming an ordinary linked clip indirectly splits a module, or a rejected batch changes Project, history or revision.

2. **GUI requests are quantised downstream and legacy geometry contains media → effective-frame bridge plus explicit working-Picture placement → preview/export agree without hidden fitting.**  
   **Falsifier:** an off-grid scrub selects a different module source frame from export at the effective frame, or a 100×100 module silently fills a larger timeline.

3. **Tolerant parsing and mutable file substitution can destroy pinned meaning → feature-version refusal plus strict staged closure packaging → portable editable instances.**  
   **Falsifier:** an old reader accepts the module document, a FillSlot changes pinned module bytes without a rebind, or failed packaging leaves a readable partial template.

## English delta-shaped requirements

### creation-modules — ADDED

**Requirement: Persistent canonical module instances**  
The system SHALL preserve canonical instance fields and complete pinned closure through save/reopen and SHALL retain resources required by live Undo/Redo state. Module-bearing documents SHALL use the required next version and strict whole-payload validation.

**Scenario:** When a document contains malformed module data or module data under a legacy version, loading SHALL fail without dropping records or rewriting the file.

**Requirement: Explicit instance reconciliation and local detachment**  
Upgrade SHALL compare the old pinned base, current customization and requested target definition. Conflicts SHALL reject the whole upgrade. Fork/detach SHALL produce editable local definitions without changing published definitions or other instances.

**Scenario:** When an overridden parameter is removed by an upgrade, the pin and all customization SHALL remain unchanged pending explicit resolution.

### composition-evaluation — ADDED

**Requirement: Timeline module effective-frame bridge**  
Timeline instances SHALL use the existing authoritative effective frame and M2 sampling/profile rules. Intrinsic Pictures SHALL enter timeline composition through explicit placement in the shared working representation.

**Scenario:** When preview quantises an off-grid request, the module SHALL use that effective frame; stored boundaries SHALL remain unchanged, and export at that frame SHALL agree.

**Requirement: Strict module command compatibility**  
Direct and indirect command effects SHALL obey the documented module allow/reject matrix and runtime constraints.

**Scenario:** When a mixed ripple batch produces an unsupported module trim or off-grid start, the entire batch SHALL fail without persistent effects.

### module-authoring — ADDED

**Requirement: Source-located live instance editing**  
GUI and authorized instance operations SHALL target the actual live Session and resolve revision-bound source-map anchors. Shared definitions SHALL not be mutated by instance editing.

**Scenario:** When an inspector anchor references an earlier pin or revision, editing SHALL fail rather than redirect to a different node.

**Requirement: Instance operations preserve authority guarantees**  
New instance intents SHALL reuse M0 authentication, preparation, complete-diff authorization, history installation, revision, retry and cancellation contracts without expanding its legacy command subset.

**Scenario:** When insertion fails after publication succeeds, the Project SHALL remain unchanged and the published artifact SHALL remain under its original ACL.

### templates — ADDED

**Requirement: Portable module-bearing template closure**  
Module-bearing templates SHALL preserve existing ordinary template requirements and additionally package strictly validated pinned definitions/resources with audience-specific redistribution authorization.

**Scenario:** When one transitive definition cannot be redistributed, saving SHALL fail before bundle visibility without exposing partial closure.

**Requirement: Immutable module bindings across template fills**  
Ordinary FillSlot SHALL retain its existing semantics and SHALL not mutate module resource identities. Explicit module rebinding SHALL atomically update and validate all affected bindings, resource manifests and hashes.

**Scenario:** When ordinary media and a module originally used identical source bytes, filling that media SHALL leave the module pin unchanged; an explicit insufficient-span video rebind SHALL fail whole.

## Bounded tasks and dependencies

1. Confirm predecessor archives/interfaces and owner boundaries; freeze acceptance fixtures.
2. Implement strict feature-version dispatch and retained-reader refusal tests. **Depends 1.**
3. Add canonical instance/clip representation, closure validation and resource pin accounting. **Depends 2.**
4. Add instance commands and complete-diff legacy compatibility matrix. **Depends 3.**
5. Integrate M0 Session/history/revision installation and additive authorized intents. **Depends 4.**
6. Implement three-way upgrade and explicit fork/detach. **Depends 3,5.**
7. Implement shared effective-frame sampling and native working-Picture timeline bridge. **Depends 3,4.**
8. Integrate strict module preview/export, exact-preview policy and cache invalidation. **Depends 7.**
9. Add timeline/inspector controls, source-map anchors and disabled-operation diagnostics. **Depends 5,6,8.**
10. Implement staged module template packing/instantiation and explicit rebinding. **Depends 2,3,4,6.**
11. Verify save/reopen/Undo/Redo, mixed-command rejection, frame/color/placement parity, package failure injection and audience checks. **Depends 5–10.**
12. Verify API/tool budgets, authority races, no-module regression fixtures and documentation before archive. **Depends 11.**

## Evidence and risks

Inspected sources confirm: document version 2 and tolerant settling; ordinary FillSlot’s all-timeline kind/source reset; direct template copying before final save; Studio’s flushing apply/Undo and `after_change`; Session history revisions; command ripple/linkage paths; preview quantisation before planning.

Highest risks are strict module validation surviving existing tidy/postprocessing, preserving history-owned resources, and integrating working Pictures without legacy fitting or tolerant omission.

**Amendment gate:** any required change to M1 schemas, M2 profiles, generic M0 authority semantics, legacy timing/FillSlot behavior, or global preview-quality policy must be separately approved under its owner before implementation.

### Critical Files for Implementation
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/doc.rs — Strict feature-version reader/writer boundary.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/commands/clips.rs — Direct and indirect module command contracts.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat/src/studio/edit.rs — Actual GUI history, gestures and presentation integration.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-export/src/lib.rs — Effective-frame preview/export and Picture bridge.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/templates.rs — Module closure packaging and safe instantiation.
