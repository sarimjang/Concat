# Shared planning brief — user-confirmed requirements

Status: candidate planning only. Issue: concat-y84. No implementation permission.
Primary source: `/Users/slc_javi/Documents/claude-html/2026-11/concat-reference-assessment-2026-11-20.html` (revised after user correction; NOT the -v1 file).

## User intent (normative for these drafts)

- Build an agent-operable modular CREATION system, not a fixed list of presets, styles or effect recipes.
- Agents discover primitive capabilities, author compositions, expose parameters, create reusable compound modules, and use compound modules as inputs to further compositions.
- Motion recipes, typography/card styles and creative templates are outputs of this system. Preserve canonical editable module structure, not only flattened clips/baked movies.
- Both reference motion effects and 66-type-like creative typography/style workflows use a shared compositional foundation. Style is not merely a font; separate content/layout/style/motion/assets. Reference advertisements do not prove actual implementation or all 66 styles.
- Module definitions, immutable/pinned versions, editable instances, media/font slots, overrides, updates, detach and round-trip semantics need contracts.
- MCP is a first-class authoring surface, not only template application. A full visual node editor is not a prerequisite.
- Multi-AGENT collaboration, NOT multi-human collaboration. It is an optional mode: disabled => one agent retains full creation capability; enabled => lead agent may dispatch independent tasks concurrently through MCP workflows.
- Real parallel execution and reduced elapsed completion time are the purpose; colored cursors reflect genuine activity and do not substitute for parallel execution.
- Agent orchestrator/provider ownership is not decided. Do not silently assume Concat must embed one particular LLM runner or launch paid/network workers without permission.
- Within granted scope, validated edits may be applied automatically; do not require a human approval for every trivial action. Conflicts, out-of-scope work, destructive/irreversible actions and external costs need explicit handling.
- Parallel analysis/authoring can coexist with one authoritative document commit path. Address atomic version-check+commit, operation identity/dedup, task scopes, dependencies, cancellation, resource limits, stale results, and conditional undo.

## Evidence and constraints

Six local references were sampled (110 frames, total119.864988s); not continuous playback or audio/beat validation. Assessment includes source paths and frame indices; do not upload originals or claim reproduced effects.

Confirmed starting points (verify relevant source before asserting design dependencies):
- `src/crates/concat-project/src/speed.rs`: SpeedCurve slope support and smooth presets; existing GUI speed-ramp editor.
- `src/crates/concat-project/src/model.rs`: existing transforms, mask shapes, rich-text styles, ClipKind; no generic nested composition established by prior inspection.
- `src/crates/concat-project/src/editor.rs`: atomic Batch/history; drop_retired_fields removes animationIn/Out/Combo/Loop. Do not recycle retired fields.
- `src/crates/concat-text/src/lib.rs`: shaping/layout/rich runs/word rectangles; per-run font family absent from inspected TitleRun. WordRect/reveal map is not independent glyph animation.
- `src/crates/concat-effects/packages/concat.motion-blur/effect.toml`: spatial directional blur, not shutter-time accumulation. Speed ramp is not optical-flow interpolation.
- `src/crates/concat-export/src/flatten.rs`, `resolve.rs`, render plan: current shared preview/export path to reuse or extend deliberately.
- `src/crates/concat-mcp/src/backend.rs::Window::call`: forwards to server.
- `src/crates/concat-api/src/lib.rs::apply/session_mut`: API's own session map; `docs/spectra/specs/project-ownership/spec.md` refuses project.open against GUI-held folder. Confirm any other reusable window dispatcher before proposing new gateway; never simply remove ProjectLock.
- `src/crates/concat-host/src/session.rs`: revision currently private dirty-state tracking; inspect before treating as public CAS revision.
- `docs/research/2026-11-18-time-grid/REPORT.md`: known project microsecond vs export frame-grid discrepancy; no policy chosen. Do not silently redefine sourceTime/timelineTime/clipFraction.

## Governance and safety gates

Read `docs/spectra/BOUNDARIES.md` especially a/b/c/e/g. These new capabilities have NO registered owner/change yet. Propose owner/ref/glossary amendments as REQUESTS, not approved rules. Keep Jev/settings/bands untouched; Jev paused10/12. Existing sync waiver covers only prior nine tasks, not this program. No fetch/rebase/merge/commit/push. No edits to BOUNDARIES, authoritative specs, active changes, app source or existing dirty work.

Candidate packets live outside active changes. Full Spectra registration/readiness is blocked until required boundary ownership and upstream synchronization/waiver decisions are authorized. Drafting/review may proceed. Never claim CLI validation of an unregistered candidate.

No Cargo/application startup/models/external services/downloads or real project/credential access. Read-only source investigation only. Avoid whole-dirty-tree attribution.

## Required output for each independent Plan agent

Produce a coherent alternative covering the whole goal, not a disjoint subsystem. Do not read other candidates. Return the complete text; the parent persists it.

1. Proposal using `spectra-format-reference.md` Feature structure; include proposed Owns/References/Non-goals as unapproved.
2. Design: canonical definition/instance graph, typed ports and parameter semantics, module version/assets/fonts/overrides, compile/evaluate/render/cache boundary, MCP capability discovery/schema budget, authority/agent execution/presence, migration/compatibility, failure/security/resource limits.
3. Causal chains: observed need or failure → present limitation → selected mechanism → observable consequence → test/probe that could refute the claim. Label FACT vs ASSUMPTION vs PROPOSED. No vague 'modularity => creativity' links.
4. English delta-spec-shaped candidate requirements/scenarios/examples (proposed capability IDs), concrete success AND failure cases.
5. Bounded change-family roadmap (do not make one giant unimplementable change). Specify archive/ownership ordering and an initial vertical slice with <=15 executable, testable tasks and [after: ...] dependencies. Avoid markdown checkboxes for actual tracking; these are proposed task descriptions, final authorized tasks only belong in a real change.
6. Coverage of user requirements, alternatives/rejected tradeoffs, risks and approval gates. No invented performance numbers, probabilities or calendar promises; propose measurement protocol for parallel speedup vs same-quality serial baseline.
7. Source-backed claims cite exact paths and stable symbols. Distinguish what's absent/not located from what's been proven impossible.

Language: Traditional Chinese proposal/design/commentary; English requirement/scenario blocks. Aim roughly2000–3500words, concise but sufficient. Prefer strongest coherent design over exhaustive generic features. Reference effects are conformance exercises: the system must allow at least one previously unshipped composition without product-specific code.
