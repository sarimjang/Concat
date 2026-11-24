# Candidate C — versioned short-main transport and sample-extent amendment

**Status:** Independent planning candidate, not policy acceptance or implementation verification. No files changed or tests executed in this review.

## 1. Decision and bounded ownership

Adopt a **versioned module-main carry envelope**, plus persistent timing support for ordinary clips affected by that transport. Do not lower the global ordinary minimum.

Alternatives rejected:

- **Carry-only repair:** subsequent tidy, duplicate and reopen can restore 1/60.
- **Global minimum reduction:** changes unrelated ordinary editing.
- **Force one frame per short module:** invents visibility when no output sample intersects its interval.
- **Keep current envelope:** permits carried clips to exceed a short main.

Before resuming M3, amend family contract-v2 and BOUNDARIES:

- **M2/composition-evaluation:** owns new transport record, endpoint/envelope policy and reconstruction vectors.
- **M3/creation-modules:** owns canonical affected-ordinary timing, required-feature retention and ingress validation.
- **M3/module-authoring:** owns routing, mutation adapters and complete staged-diff validation.
- Register a narrow **clip-timing ownership exception** covering affected ordinary carry, preservation and editing; explicitly name the existing carry/minimum requirements being modified.
- Register a narrow **export-pipeline exception** for mixed-timeline sample extent and shared audio endpoint. Composition-evaluation alone must not silently redefine the exporter.
- Extend templates’ bounded exception to **feature-bearing, module-free** documents.

Keep M0 authority, M1 identities/rights/closed graphs, isolated Pictures, typography and executor scope unchanged. Planning exceptions do not authorize concurrent implementation before owner handoff.

## 2. M2 version and envelope

Introduce a new closed transport record version, provisionally `linkedTransportV2`, with mandatory `carryEnvelopeVersion:"module-main-bounded-v1"` and compatible module endpoint strategy. Publish it in a new temporal-wire supplement; retain historical records and their reconstruction algorithms unchanged.

For module-main transport, use checked rational arithmetic:

- New main window is `[S,S+D]`, with `D>0`.
- `m=min(1/60,D)`.
- From the endpoint adapter obtain proposed endpoints `a,b`.
- `d=min(D,max(m,b-a))`.
- `s=clamp(a,S,S+D-d)`.

The authoritative carried window is placement `s`, duration `d`; end is their checked sum. Retain raw projections separately. Validate representability and projection consistency; do not import the prototype’s `f64::MIN_POSITIVE` as an acceptance policy.

This rational envelope is a **proposed departure from scratch arithmetic**, requiring new goldens. Retain existing f64 membership, TOUCH, main-lane eligibility, same-duration/no-push behavior and ripple ordering. Containment applies to successfully carried objects, not fallback objects.

Carried Modules retain full content span through the existing final-transport construction, `prior ∘ H⁻¹`; preserve internal keys and perform no second retime. Recompute all adjustment flags, extension provenance and duration assertions. Numeric failure rejects the transaction rather than skipping a Module.

Historical `linkedTransport` hashes MUST NOT acquire the new floor implicitly. Explicit migration creates new records/root references and reports changed envelopes; otherwise retain old semantics or report unsupported historical capability. Include policy versions in prepared/cache identities.

## 3. M3 persistent affected-ordinary timing

Add a strict typed field, provisionally:

`timingFeature:{version:1,policy:"module-main-bounded-v1",placement:Time,duration:Time}`

It is authoritative for affected ordinary clip placement/duration; existing fields become checked projections. It is not an arbitrary `extra` tag or permission to bypass validation. Initially materialize it through authorized new-policy carry, then preserve it through supported edits and copies. Do not require the originating Module to remain alive.

Project version 3 gains a retained `requiredFeatures` set. Writers MUST preserve the requirement after removing the last Module, including when only affected ordinary clips remain. Ordinary-only documents that never acquired the feature retain v2 behavior. No automatic downgrade on save, deletion, tidy or template export; any future downgrade requires an explicit separately specified conversion.

Validate raw bytes before tolerant parsing across disk, templates, imports, clipboard and RPC. Reject duplicate keys, unknown feature versions, missing requirements, invalid projections and inconsistent active mirrors without overwrite/autosave. Feature-aware template routes must recognize these documents even without `moduleState`.

Undo/Redo retains complete feature state and required-version metadata. Duplicate/paste mints fresh identities and preserves authoritative payload before placement; never route through AddTextClip+MatchClip. Cross-document paste upgrades the destination atomically or refuses.

## 4. Mutation and fallback contract

Require a source-backed routing inventory with an adapter or explicit rejection for every entry:

| Entry group | Required handling |
|---|---|
| Carry, speed/curve, duration, move/lane move, placement/collision | Feature-aware timing; preserve existing membership and transaction ordering |
| Duplicate, copy/paste, timeline clone, template fill/import | Clone canonical state before placement; retain features and validate destination |
| Trim/head-tail edits, split, merge, freeze, reverse, source replacement | Explicit feature-aware semantics or atomic unsupported-operation; never silently inflate |
| Generic patch/MatchClip, gestures, inspector, shortcuts, RPC/MCP, Batch | Central guard; no alternate mutation bypass |
| Ripple/non-ripple removal, track/media/timeline removal, linkage, markers, chapter overlays | Validate complete indirect diff; retained clips remain well-defined |
| Tidy, HDR-follow, migrations, history, serialization/mirrors, reopen | Preserve canonical timing; recompute projections rather than normalize authority |

For **ordinary Video/Audio**, retain existing rate rescaling and rate-range fallback: an invalid carried rate returns to the legacy ripple path, with its actual outcome disclosed. Do not claim that such a clip was contained or followed module content. Existing marked clips retain their feature during fallback.

Successful ordinary carry retains existing fade scaling/clamping and nonlinear ClipKey/effect-key warping, applied once against the new envelope. `clipFraction` remains unchanged in meaning. Invalid slopes, overflow or unrepresentable results must not be silently normalized.

For **carried Modules**, average-rate fallback is prohibited: reconstruct the full map or reject atomically.

Distinguish:

1. **Logical coverage:** authored content/source intent.
2. **Engine coverage:** actual adapter-converted rational timings.
3. **Decoded presentation:** selected native sample IDs and pixels.

`duration × speed` proves neither engine invariance nor decoded equivalence. Do not convert the fixture’s microsecond differences into an approved tolerance. M2’s numerical budget is not a blanket ordinary-media fidelity allowance.

## 5. Effective output samples, origin and audio

The existing exporter independently quantizes ordinary start/duration; its `timeline_extent` supplies both frame count and audio mix length. Preserve that ordinary contribution.

Define the actual output lattice from the production caller, not the harness:

- Output-local frame `n` occurs at `n/F`.
- For a rebased selection, global effective sample is `Q_F(origin)+n/F`, consistent with existing global-grid/effect-clock behavior.
- If module placements remain selection-local after subtracting raw origin, the corresponding local evaluator time is `Q_F(origin)+n/F-origin`.

Choose one canonical coordinate representation and convert exactly once. Never confuse raw selection origin, rounded grid origin and native-media PTS origin.

For each Module interval `[s,e)`, determine nonnegative indices whose **actual effective sample** satisfies `s≤tₙ<e`. Its extent contribution is `1+max(index)` when nonempty, otherwise zero. Compute bounds with checked rational arithmetic rather than enumerating an unbounded duration.

Set:

`N=max(existing ordinary frame count, module extent contributions)`

The shared output-local endpoint is **`N/F`**, not absolute timeline end. Feed it to video scheduling and audio mixing. An interval wholly between samples contributes no invented frame. Existing empty-output rejection remains when the combined count is zero.

This does not introduce module audio. Existing ordinary audio must be trimmed/padded to the same target. Codec delay, packet granularity and mux timestamps require explicit integration checks; equal requested durations alone do not prove equal decoded endpoints.

## 6. Minimal normative scenarios and tasks

1. **Versioning:** reconstruct old records unchanged; reject policy/operand mismatches and forged envelopes; explicit migration yields new identity.
2. **Containment:** 1/60→1/120→1/240, nonlinear transported main, TOUCH boundaries, large origins and collapsed projections; unsupported numerics leave no partial edit.
3. **Persistence:** duplicate/paste all supported affected kinds, exact short-gap placement, delete last Module with ripple both ways, save/reopen and history; retained readers refuse without altering bytes.
4. **Fallback:** out-of-range ordinary rate follows documented legacy outcome; Module transport cannot take that fallback; fades/keys are neither lost nor doubled.
5. **Extent:** sole short Module, between-sample interval, exact exclusive end, trailing Module, mixed ordinary content, nonzero selection origin and fractional FPS.
6. **Integration:** real Session/Studio routing through export resolve, evaluator, decoder, encoder, audio mixer and mux; compare expected frame count, selected PTS IDs, pre-encoding preview parity and decoded track endpoints.
7. Sequence implementation: owner amendments → M2 version/goldens → strict feature persistence → mutation routing → export/audio integration → adversarial ingress and resource-limit tests.

Bound sample counts, map depth, arithmetic, provenance and decode work before admission. Existing rights, pins, atomic history/revision/receipt installation and cancellation remain mandatory.

## 7. Evidence and remaining decisions

| Evidence | Supports | Does not establish |
|---|---|---|
| Untouched spike: carry/tidy restores 1/60 | Multiple preservation seams require repair | Reachable current Module bug |
| Round2 Editor/history/disk tests; nine dedicated copies | Scoped preservation and cloning seam are feasible | Studio/paste/complete mutation integration |
| Engine coverage 16667→16666→16668 µs | Exact logical-product claims are insufficient | General error bound or accepted tolerance |
| 3370 lattice cases | Candidate index-membership rule | Actual exporter origin, decoder/audio/mux correctness |
| Reported project382/core76/+2 doctests | Tested scratch suite passed | Product implementation or full M3 acceptance |

Open before implementation: approve rational-envelope arithmetic versus pinned binary64 alternative; finalize feature kind coverage and mutation adapters; freeze caller-origin representation; specify observable ordinary fallback diagnostics; define codec-specific endpoint acceptance. No decoded-fidelity claim is currently justified.

### Critical Files for Implementation
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/docs/spectra/BOUNDARIES.md — Register bounded ownership exceptions.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/docs/spectra/families/modular-creation/reviewed/M2-retime/temporal-wire-v1.md — Preserve historical semantics; base the new versioned supplement here.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/docs/spectra/changes/module-instance-lifecycle/design.md — Revise persistence, routing and feature-bearing templates.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/commands/linked_retime.rs — Carry envelope, rate fallback and key/fade integration.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-export/src/lib.rs — Actual extent, origin-aware scheduling and shared audio endpoint.
