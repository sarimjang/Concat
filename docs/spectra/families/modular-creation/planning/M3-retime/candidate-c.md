# Plan C — M3 complete amendment

Planning only. No files changed, builds run, or implementation verified. Preserve the reviewed M2-retime wire contract; replace the unfinished M3 draft rather than treating it as authority.

## 1. Source-grounded causal chains

- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/doc.rs` currently parses through tolerant model derives, settles invalid entries, repairs active selection, and writes active-timeline mirrors. **Therefore:** adding module fields alone risks destructive normalization; module documents need strict validation before that pipeline.
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/editor.rs` calls `tidy_touched` and `follow_first_hdr` after commands. `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/model.rs` clamps duration to `1/60`. **Therefore:** valid `1/120` module duration needs a canonical-specific postprocessing path, and readiness must use the final timeline color context.
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/commands/properties.rs` invokes carry only through `make_room`’s ripple/push trigger; `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/commands/linked_retime.rs` currently scales media rates and warps individual keys. **Therefore:** modules need a distinct complete-clock transport branch, not ordinary key/rate mutation.
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/templates.rs` creates a project before copying/filling/saving; listing can turn failed document parsing into empty slots. **Therefore:** module creation needs hidden staging plus authoritative outcomes, and module-aware classification must precede legacy listing/instantiation.
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-export/src/resolve.rs` independently quantizes ordinary timing; `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-render/src/plan.rs` uses ordinary contain geometry. **Therefore:** module Pictures require an explicit bridge bypassing both assumptions.

## 2. Canonical Project and strict persistence

**Requirement:** Module-bearing Projects SHALL use feature-required document v3. Module-free legacy Projects SHALL retain their v2 path.

Proposed canonical instance record: stable `instanceId`, pinned definition/output, typed slot/parameter bindings, overrides, seed, rational placement, and M2 temporal envelope. Duration is the root record’s persisted, recomputed assertion—not an independently writable instance scalar. Project-owned closure contains all referenced immutable definitions, local detached definitions, resources and clock records.

`timelines` is authoritative. Top-level `tracks/clips/video` must exactly match the active timeline’s defined serialization projection; mirrors do not create second instances. Reject inconsistent active selection, duplicate keys, duplicate IDs within their declared namespaces, missing references, conflicting closure entries and malformed module payloads.

Validate raw bytes with duplicate-preserving parsing **before** conversion to `serde_json::Value`; updating only `from_document(Value)` cannot detect overwritten duplicate keys. Cover disk, template, import and RPC ingress.

Known canonical schema with unavailable runtime/color/resources remains loadable, editable within the policy below, and losslessly saveable. Unknown canonical/numeric versions reject the whole document and disable overwrite/autosave; no partial fallback or implicit pin migration.

**Scenarios**
- A mirror differs from its authoritative module placement: reject without saving.
- Two resource files are unavailable: retain both bindings and report located readiness failures.
- Save/reopen preserves canonical `1/10 + 1/5 = 3/10`, while the legacy projected end remains `0.30000000000000004`.

## 3. Instance lifecycle, authority and repair

Add specialized M3 prepare/commit operations for insert, duplicate, move, binding/override batch, playback speed/curve, playback duration, content span, upgrade, detach and remove. Do **not** expand M0’s generic command whitelist.

Every operation stages against an immutable Session snapshot; authorizes the complete diff, including linkage, lane creation and color changes; and installs Project/history/revision/preallocated receipt atomically. Preserve pending-interaction `busy`: GUI `apply` and undo currently flush text/inspector echoes and must not become the external authority path.

Upgrade performs a three-way comparison of old definition defaults/interface, instance customizations, and candidate definition. Any unresolved conflict rejects the entire upgrade. Detach creates an editable local definition identity while retaining pinned dependencies; it never bakes. Duplicate mints an instance identity while preserving pins/maps. Removal preserves closure needed by surviving instances and history; collection respects live/history pins.

**Unready operation policy:** allow inspect/save, selection, rename, duplicate, remove, rational move, structurally valid binding/override repair, detach, and explicit compatible upgrade. These may remain runtime-unready, but must preserve canonical validity and report post-operation readiness. Allow playback changes only when the pinned numeric/map implementation can validate them without unavailable execution dependencies. Content-span changes requiring unverifiable coverage fail. Exact preview/export and ready-template creation require full readiness.

`repairBindings` accepts multiple value/resource replacements and validates the **complete final staged state**, not each intermediate mutation. Resource replacement means verified immutable ingestion; relocation of identical bytes preserves identity. No download/substitution.

Qualified graph/source-map anchors include instance identity, pinned definition/local revision, call/repeat path, node and port. Stale anchors conflict. Graph edits use M1 final-graph validation inside the specialized M3 transaction.

**Scenario:** Two missing fonts are repaired in one batch; either both resolve under final bindings or no Project/history/revision change occurs.

## 4. Full canonical retime and editor integration

Use `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/docs/spectra/families/modular-creation/reviewed/M2-retime/temporal-wire-v1.md` unchanged.

Direct speed/curve replaces the root primitive while preserving content span; playback-duration creates `durationScale`; content-span editing is separate. Movement changes rational placement only.

Retain existing main-lane, linkage, hidden-lane, crossing/after, TOUCH and `make_room` predicates. Same-duration curve reshaping without push does not newly trigger carry.

For eligible carried modules:

1. Capture immutable before/after main operands and verify main identity/domain from authorized Session states.
2. Legacy main uses `legacy-endpoint-v1`; module main—including previously transported nonlinear main—uses its real map and `module-endpoint-v1`.
3. Reconstruct the endpoint window using pinned binary64 floor/start arithmetic.
4. Import canonical placement/duration from raw start/duration, not raw end.
5. Build coverage-normalized continuous transport, bounded side-specific extension, and final envelope normalization exactly as M2 specifies.
6. Compose `prior ∘ H_inverse` once. Do not warp internal keys, apply average-rate fallback, or subsequently ripple the carried module again.

Preserve ordinary clip rate/fade/key/fallback behavior; module-main endpoint provision serves ordinary carried objects without changing their formulas. Record all coverage/boundary/TOUCH/endpoint adjustments.

Module-aware editor postprocessing validates canonical fields and regenerates projections rather than invoking legacy duration clamping. Existing HDR-follow behavior for ordinary clips remains; its final context may make modules color-unready, never silently recolor them. Undo/Redo restores complete closure/maps/pins.

Trim/split remain explicitly unsupported module intents in this amendment; encountering them must not silently mutate a module through generic commands.

**Scenarios:** direct one-frame-at-120fps survives editing; inherited carried floor follows M2 normalization; nonlinear midpoint follows transport; repeated carry and transported-module-as-main survive save/reopen; linkage-off and same-duration-no-push fixtures remain unchanged.

## 5. Actual timeline Picture bridge and GUI

Extend the resolved timeline with a module entry carrying canonical interval, prepared IR/context, pinned resource references, placement and provenance sink. At the existing effective rational output instant, evaluate M2’s native working Picture directly and composite it at its explicit spatial placement.

No PNG round trip, ordinary clip-time snapping, contain-fit, proxy substitution or nearest-frame selector for module leaves. Reuse M2’s source-time trace, native PTS selection, half-open membership and accommodation provenance. Preserve isolated opacity/mask/effect semantics.

Full preview/export agree only with matching sample, extent, color, bindings, backend and quality context. Preserve Auto/Half controls by evaluating modules at their native exact surface and applying reduced **outer composition**; label that result approximate, not equivalent to Full-downsampled pixels. Carry cancellation, cache partitioning and work budgets through the bridge.

GUI provides module timeline items, typed inspectors, separate speed/duration/content-span controls, qualified diagnostic navigation, atomic repair review, upgrade conflict review and detach confirmation. Unready indicators distinguish missing resources, unsupported nodes/color and numeric limitations; differing FPS/off-grid timing alone is not unready.

## 6. Pre-Session workspace authority and portable templates

Introduce module-template save and create-project operations on the authenticated draft-workspace authority:

`(draftWorkspace, workspaceId, workspaceEpoch, principalId, operationId)`.

Canonical intent includes operation kind, task/semantic target, exact input snapshot/bundle digest, destination identity/name, fills/default policy, audience, and dependency fingerprints—not credentials or prepared handles.

**Ordered protocol**

1. Authenticate; recompute bounded canonical intent; lookup ledger first.
2. Matching committed identity returns its original minimal outcome before checking mutation grants, expired preparations or current inputs. Changed intent conflicts.
3. For new work, authorize and reserve operation/outcome/tombstone, destination and staging quotas.
4. Stage verified bytes privately; validate complete document/closure/fills/readiness.
5. At the workspace ordering point, recheck fingerprints, destination reservation, audience rights, cancellation and task revocation; install one committed metadata record exposing durable object identity and terminal outcome.
6. All discovery and module open/import paths follow committed records only. Private staging must never be mistaken for an ordinary project/template.

Reserve publication atomically against destination collisions; never overwrite. Charge failed/expired staging until actual deletion succeeds. Bound cleanup backlog. Keep operation/tombstone identities through epoch end; quota exhaustion rejects new identities rather than evicting retry protection. Restart changes epoch; do not promise cross-crash exactly-once.

Creation receipts always contain `opened=false`. Opening is a separate explicit operation through existing ownership/ProjectLock rules, with its own outcome. Lost creation reply or open failure cannot recreate, delete, or implicitly reopen the project.

**Slots and closure**

Each slot declares stable ID, type/domain, normalized explicit target set, required flag and optional default. Required means the resolved value must exist: explicit fill wins, then template default, then explicitly permitted target fallback. Reject ambiguous fallback across fan-out targets. Explicit instance overrides retain the family’s final override precedence and must not be silently overwritten.

Reject unknown/duplicate fills, overlapping normalized targets—including parent/descendant binding overlap—and incompatible fan-out constraints. A fan-out writes one value to every declared target; no partial success. Ordinary `FillSlot` continues affecting legacy placeholders only, never pinned module resources.

Closure includes all transitive definitions, clock operands, resources/fonts and selectable defaults, not merely currently effective leaves. Revalidate read/use **and redistribution rights for the target audience**, including defaults. Reject unsafe paths, links/devices/executables, private locators and digest mismatches; provenance URLs are never fetched.

Module-aware listing reports kind, slot policy, readiness and invalid-manifest diagnostics. Legacy routes detect module markers and route explicitly or refuse; never present module bundles as ordinary zero-slot-ready templates.

## 7. Bounded tasks and predecessor impact

1. Specify strict v3 schema/byte ingress and retained-reader negative fixtures.
2. Implement canonical model/postprocessing and history round-trip fixtures.
3. Add specialized lifecycle authority operations and atomic multi-binding repair.
4. Integrate both endpoint strategies and complete-clock carry; run M2 reconstruction vectors plus unchanged ordinary linkage fixtures.
5. Add native working-Picture timeline bridge, provenance and Full/reduced-context tests.
6. Add workspace creation commit protocol, slot resolver, secure closure and listing classification.
7. Add GUI/API schemas; test lost replies, revoke/cancel races, destination conflicts, cleanup failure, open failure and pending echoes.

M0 authority semantics/whitelist remain unchanged. M1 immutable publication and target-audience permissions remain unchanged. M2 owns numeric reconstruction, engine trace and selector; M3 consumes them without a second algorithm. M4 inherits modulePhase and qualified anchors; M5 inherits creation receipts and dependency/readiness outcomes. Apply remains gated by predecessor archive/ownership handoff. All validation above is proposed, not executed.

### Critical Files for Implementation
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/doc.rs — strict v3 persistence and mirror validation.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/editor.rs — canonical postprocessing and atomic history.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/commands/linked_retime.rs — complete module-clock transport.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/templates.rs — workspace creation, slots and portable closure.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-export/src/resolve.rs — native module timeline bridge.
