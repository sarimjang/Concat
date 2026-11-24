# Independent M3 Plan C — module-instance-lifecycle

**Status:** planning-only; park until M1/M2 archive and M0’s transitive prerequisite is satisfied. No files changed, commands executed, network used, or other candidates read. Validation below is proposed, not performed.

## Proposal

### Why
Published modules need editable, portable Project instances—not flattened clips—and must survive GUI edits, Undo, save/reopen and resource relocation without losing identity or widening redistribution rights.

### What
Add canonical module instances, strict versioned persistence, explicit upgrades and editable detach, timeline rendering integration, source-mapped GUI editing, and a specialized module-bearing template workflow.

### Owns
- **creation-modules:** Project instance lifecycle.
- **composition-evaluation:** timeline-instance bridge only.
- **module-authoring:** instance operations and GUI.
- **templates:** module-bearing bundle specialization only.

### References
document-authority, project-ownership, preview-rendering, export-pipeline, clip-timing, time-mapping, keyframes, clip-mask, effect-layers, mcp-tool-surface.

### Non-goals
Executor/M5; advanced typography/M4; changing M1 canonical identities, M2 sampling/color profiles, legacy clip timing, legacy FillSlot behavior, automatic downloads, baked detach, or cross-store transactions.

### Capabilities and impact
New instance APIs and GUI controls; additive strict Project records and module clip kind; conditional document-version writer; render-plan adapters; secure module-bundle staging and recovery. All predecessor interfaces remain **planned**, not implemented assumptions.

## Design: five decisions

### 1. One canonical instance, strict whole-document persistence

A Project owns its pinned definition closure, editable local definitions and module-instance records. Preserve canonical names: `instanceId`, `definitionDigest`, `slotBindings`, `parameterBindings`, `overrides`, `placement`, `duration`, `seed`.

A module timeline clip references exactly one instance. Its existing timeline `start` remains authoritative; instance `duration` is canonical, with any required clip-duration projection validated for equality and updated atomically. Duplicating creates fresh clip/instance identities while sharing immutable closure bytes; mutable bindings remain independent.

Strict validation covers the complete module-bearing document, not only a graph extension: IDs, clip-instance references, local/published definitions, resources, timeline settings, bindings and unsupported fields. Never run tolerant-drop/tidy first and then validate the surviving subset. Raw JSON decoding must catch duplicate keys before conversion to `Value`.

Current `DOCUMENT_VERSION` is **2**. Add the next feature-required version, currently 3:
- Module-free writes retain the existing version and legacy behavior.
- Any retained module data requires the new version.
- Module data disguised under an older version is rejected.
- Retained version-2 readers must refuse the entire new document before autosave.
- Failed open/save must not replace the previous document or salvage away module data.

### 2. Instance operations use M0 authority; legacy commands have an explicit boundary

Effective values resolve **default → instance binding → explicit override**. Instance edits never mutate a published definition or another instance.

| Operation on module kind | v1 treatment |
|---|---|
| Move/lane move | Existing placement/collision behavior; validate resulting frame alignment and complete indirect diff |
| Duplicate | Fresh identities; same pins, independent bindings/overrides |
| Duration change | Dedicated instance operation; deliberate phase renormalization, complete media-span revalidation |
| Trim, split | Reject explicitly; no invented phase-window semantics |
| Constant/curve speed, reverse, hold | Reject |
| Remove/ripple remove | Existing engine behavior; validate every resulting module and authorize the complete diff |
| Generic transform/keyframe/mask/effect patch | Reject unsupported module targets; expose typed module controls instead |
| FillSlot | Operates on placeholder media, never changes a module clip’s kind |

Any indirect linkage/ripple operation that would trim, split, retime or invalidate a module causes the entire staged edit to fail. Ordinary clip behavior stays unchanged.

GUI gestures, instance operations, imports and Undo use the existing Session/history machinery and M0 public-revision rules. New delegated instance intents are an additive M3 command vocabulary, not an expansion of M0’s original generic-command allowlist. Pending user interactions, revision conflicts, full-diff scope, cancellation and same-epoch receipts remain unchanged.

### 3. Explicit three-way upgrade and editable detach

Upgrade compares:
1. The pinned old definition.
2. The exact proposed new `definitionDigest`.
3. Current instance bindings and overrides.

Compare stable node/port/parameter identities and constraints—not names or array positions. Preserve nonconflicting local edits; flag deletion, incompatible type/unit/surface changes and conflicting edits. Preview a complete change/conflict report. No install until all conflicts have explicit resolutions and the whole candidate passes validation. Never select “latest” automatically.

Detach copies the required graph into a Project-local editable definition closure, preserving provenance, resource identities and restrictions. Edits create replacement local snapshots and repin only the selected instance. No publication, ACL expansion, global mutation or baking. Undo restores original pins and bindings; history retains needed resources.

### 4. Timeline integration consumes working Pictures, not PNGs

Evaluate the intrinsic root surface at M2’s exact native extent; then apply the instance’s explicit affine `placement` into the timeline output frame. Use the shared linear-premultiplied working-picture path, with explicit supported color adapters. No implicit contain-fit, image round-trip or altered M2 standalone extent rule.

For an authoritative timeline frame index `n`, aligned instance start `s`, and duration `N`:
- `k = n − s`, valid only for `0 ≤ k < N`.
- Root phase is `k/N`.
- Media source time remains engine-mapped through `Clip::source_time_at`.

Playback uses the existing authoritative displayed-frame selection; export uses its frame index. Requests without an authoritative frame must supply an aligned time or fail as unsupported—do not add a new floor/round policy. Return effective sample metadata; never rewrite stored times to match a preview.

Duration, source binding and timeline-FPS changes revalidate same-FPS, gap-free CFR, unit speed, aligned boundaries/source-in and sufficient media span. Unsupported HDR, source failure or missing font fails exact rendering. Reduced/proxy module evaluation remains unavailable; presentation scaling must not masquerade as reduced-resolution evaluation.

GUI selection maps through `instanceId`, definition/node/port and qualified call/repeat path. Editing an exposed control changes that instance; structural edits require explicit local-fork/detach. Unsupported occurrence-specific edits are disabled, not silently applied to every repeat.

### 5. Specialized secure bundles preserve legacy FillSlot

Provide separately discoverable module-aware bundle operations. Keep legacy template requirements and entry-point behavior unchanged for ordinary templates; module-bearing input must never fall through the tolerant legacy loader.

Retain `template.json`, `assets/`, optional best-effort poster and ordinary placeholder-media slot descriptions. New records carry pinned closure/resource manifests and fixed font blob/face/variation identities.

**Fill strategy:**
- Keep fills as `{mediaId, file}`.
- Module slot bindings reference placeholder media IDs outside immutable definitions; module clips do not masquerade as media clips.
- Probe all fills, ingest authorized immutable bytes, then apply the existing `Command::Batch` of `FillSlot` to a private staged Project.
- Preserve legacy changes: same media ID, replacement metadata, cleared placeholder, ordinary clips’ source-start reset and unchanged start/duration/speed across timelines.
- Resolve every module binding affected by the filled media ID to its new verified resource identity; rebuild derived plans/fingerprints, not definition digests.
- Revalidate the complete result. A short clip may retain legacy last-frame hold for ordinary clips, but a module reference requiring more source frames fails the whole specialized instantiation. Never silently change legacy behavior to satisfy M2.

For portability, stage every required transitive definition, bound resource and font. Path relocation changes locator tables, not content digests. Resource changes update bindings/fingerprints; editable definition changes produce new digests and rewrite affected references consistently.

Check read/use **and target-audience redistribution/package permission** for every transitive definition and resource, including fills. Project embedding is not permission-free copying. Recheck authorization at the visibility boundary; copied drafts and matching hashes confer no rights. Provenance/license declarations are not legal certification.

Only supported regular blobs are accepted. Reject traversal, absolute package paths, symlinks/devices, duplicate or colliding normalized paths, unsupported features, digest mismatch and quota overflow. Never fetch provenance URLs or reopen mutable source paths after ingest.

Stage the complete bundle/new Project privately on the destination filesystem; expose it only after strict verification and a recoverable commit boundary. Existing saves preserve the prior committed document until replacement succeeds. Recovery follows committed manifests, never “repairs” hashes from current bytes. Cleanup failures remain charged; Undo/in-flight pins prevent premature deletion.

Publication and Project installation remain separate operations. If installation fails after publication, retain the artifact and original ACL/receipt; do not delete it or automatically attach it.

## Three causal chains and falsifiers

1. **Tolerant decoding → missing canonical nodes → destructive autosave.**  
   Strict whole-payload decoding plus conditional versioning prevents partial acceptance.  
   **Falsifier:** an unknown node, duplicate key or missing closure member opens successfully, or a retained old reader rewrites a module document.

2. **FillSlot changes media identity → stale resource bindings/cache → wrong pixels or leaked assets.**  
   Immutable ingestion, staged FillSlot and complete rebinding/permission validation keep topology, digests and audience consistent.  
   **Falsifier:** replacing the original file changes prepared pixels; a fill leaves the old blob fingerprint; a readable private dependency enters an unauthorized bundle.

3. **Shared definitions plus lossy lowering → instance edits affect siblings or drift after reopen.**  
   Canonical instance state, qualified source maps and editable local snapshots preserve independence.  
   **Falsifier:** editing one repeated/called occurrence alters another unintentionally, detach produces only rendered media, or Undo/reopen changes effective output.

## English delta requirements

All blocks are **ADDED**, scoped to the new specialization; no existing requirement is silently replaced.

### creation-modules — ADDED Requirements

#### Requirement: Strict persistent module instances
Module-bearing Projects SHALL preserve canonical instances, complete pinned/local definition closure and resource identities under a feature-required document version. The complete payload SHALL be validated without tolerant dropping or repair.

**Scenario: Compatibility and failed recovery**
- **WHEN** a module-bearing document is opened by a retained old reader, or its closure is incomplete
- **THEN** opening SHALL fail whole, the original files SHALL remain intact, and no successful partial save SHALL occur.

#### Requirement: Isolated instance lifecycle
Instance edits SHALL follow default/binding/override precedence, preserve published definitions and use atomic history/revision installation. Duplicate SHALL create independent instance identities. Unsupported direct or indirect module timing operations SHALL fail atomically.

**Scenario: Ripple affects a restricted instance**
- **WHEN** an ordinary edit would indirectly retime or invalidate a module
- **THEN** the whole staged operation SHALL fail without changing document, history or revision.

#### Requirement: Explicit upgrade and editable detach
Upgrade SHALL compare the old pin, new pin and local edits, requiring explicit conflict resolution before atomic installation. Detach SHALL create editable Project-local definitions without relaxing resource permissions.

**Scenario: Conflicting upgrade**
- **WHEN** the new definition removes an overridden parameter
- **THEN** the system SHALL report a conflict and preserve the original instance until an explicitly resolved candidate validates.

### composition-evaluation — ADDED Requirements

#### Requirement: Exact timeline instance bridge
Timeline instances SHALL reuse M2 working Pictures, resource identities and sampling constraints, with explicit intrinsic-to-output placement and authoritative effective frame context.

**Scenario: Duration exceeds bound media**
- **WHEN** a duration change exceeds a bound source’s validated span
- **THEN** the edit SHALL fail without hold/retime/rounding, and preview/export SHALL not claim exact success.

**Scenario: Different intrinsic and output sizes**
- **WHEN** a 100×100 instance is explicitly placed into a 1920×1080 timeline
- **THEN** it SHALL retain its intrinsic extent before placement, without implicit contain-fit or PNG conversion.

### module-authoring — ADDED Requirements

#### Requirement: Source-mapped instance GUI and authorized operations
The GUI and additive agent operations SHALL expose instance creation, typed bindings, overrides/reset, upgrade review and editable detach through canonical source targets and M0 authority semantics. Diagnostics SHALL be located and sanitized.

**Scenario: Edit, Undo and reopen**
- **WHEN** one of two instances is edited, undone/redone, saved and reopened
- **THEN** its canonical state and effective result SHALL round-trip without altering the other instance or published definition.

**Scenario: Stale or unsupported interaction**
- **WHEN** a source-map target is stale or an unsupported repeat-occurrence edit is requested
- **THEN** the edit SHALL fail or remain disabled, never target a guessed node or all occurrences.

### templates — ADDED Requirements

#### Requirement: Portable module-bearing bundle specialization
Specialized module bundles SHALL preserve legacy layout and placeholder-fill semantics while carrying complete verified module closure, immutable resources and fixed font identities. Packing SHALL require target-audience authorization for every transitive definition/resource.

**Scenario: Private font or dependency**
- **WHEN** a required dependency is readable but not redistributable to the chosen audience
- **THEN** bundle publication SHALL fail without exposing partial content or broadening ACLs.

#### Requirement: Consistent module-aware FillSlot installation
Specialized instantiation SHALL probe fills before destination visibility, stage existing FillSlot semantics, update affected module resource bindings and validate all timelines before installation.

**Scenario: One fill violates the runtime profile**
- **WHEN** a fill is valid ordinary media but mismatches a consuming module’s FPS or span
- **THEN** specialized instantiation SHALL fail atomically; ordinary template FillSlot behavior SHALL remain unchanged.

#### Requirement: Safe bundle recovery
Specialized bundle import/save SHALL reject unsafe paths, unsupported records, missing resources and digest mismatches under finite quotas. Failed installation SHALL preserve prior committed data and SHALL NOT roll back a separate publication.

**Scenario: Failure after resource staging**
- **WHEN** manifest installation fails or the process restarts before commitment
- **THEN** no partial successful bundle SHALL be exposed, uncommitted storage SHALL remain accounted for, and recovery SHALL not invent missing content.

## Bounded tasks and dependencies

| # | Task | Depends |
|---|---|---|
| 1 | Archive/drift gate; confirm M0–M2 interfaces and owner scope | M1/M2 archive |
| 2 | Version-3/retained-reader fixtures; module-free writer baseline | 1 |
| 3 | Strict Project/instance DTOs, complete closure validation and conditional writer | 2 |
| 4 | Immutable resource manifests, font identities, audience checks and history pins | 3 |
| 5 | Instance create/bind/override/duplicate/remove commands and legacy-command guards | 3–4 |
| 6 | Three-way upgrade reports/resolutions and editable detach | 5 |
| 7 | Working-picture timeline/sample adapter and exact parity fixtures | 4–5 |
| 8 | Source-mapped GUI controls, lifecycle dialogs, disabled states and normal refresh | 5–7 |
| 9 | Additive M0-authorized API/MCP intents, retries and discovery budgets | 5–6 |
| 10 | Specialized bundle pack/import and staged FillSlot rebinding | 4–7 |
| 11 | Save/install commit boundaries, recovery and failure-injection suite | 3–4, 10 |
| 12 | End-to-end lifecycle/security/legacy-regression verification; handoff documentation | 8–11 |

## Evidence, risks and amendment gate

Actual source confirms:
- Legacy template save copies media/fonts by path; instantiate creates the destination before asset copying and engine application.
- `FillSlot` mutates every ordinary clip referencing the media ID and explicitly retains downstream short-source hold behavior.
- `CustomFont` is only family/path; Project collections use tolerant `wire::list`.
- The current document writer emits version 2; its reader already rejects future versions.
- GUI playback selects frames using its existing floor-with-epsilon rule; this is not permission to normalize stored times.

Highest risks are strict decoding before tolerant adapters, resource retention across Undo, authority/packaging revocation races, crash-safe destination visibility, and working-color integration.

**Amendment gate:** changing ordinary FillSlot short-source behavior, legacy trim/split/linkage semantics, M2 sampling/color profiles, or granting occurrence-specific animation semantics requires an explicit owner/contract amendment and affected-predecessor review. This candidate proposes none.

### Critical Files for Implementation
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/doc.rs — Conditional versioning and strict whole-document acceptance.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/model.rs — Canonical instances, closure records and module clip representation.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/commands/media.rs — Preserve FillSlot semantics while validating module rebinding.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/templates.rs — Specialized secure bundles, staging and recovery.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/session.rs — Atomic lifecycle/history integration and persistence boundaries.
