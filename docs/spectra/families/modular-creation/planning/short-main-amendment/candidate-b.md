## Candidate B — retained short-timing capability

**Planning proposal only.** No product changes or tests executed. The central decision is to make short timing a retained property of affected ordinary clips—not a temporary exception dependent on a surviving module.

### 1. Bounded ownership amendment

Amend the family contract and BOUNDARIES before resuming M3:

- **M2 owns** a new transport-record/envelope-policy version and its reconstruction, numeric and provenance rules.
- **M3 owns** canonical retained timing, Project compatibility, mutation routing, lifecycle and timeline sampling integration.
- Give **M3 a narrowly enumerated clip-timing owner exception** after existing owners: “Clip timing fields,” constant/curve speed changes, trim, split, movement, linked carry and Batch **only where necessary for retained-timing clips or module-main transport**. Add explicit retained-timing requirements for derived clips, duplication and persistence.
- Register the export extent/shared-audio-endpoint exception explicitly; M3’s current reference-only relationship to export-pipeline is insufficient if its normative endpoint requirement changes.

Ordinary clips without this feature keep existing timing policies. Preserve linkage eligibility, hidden-lane treatment, crossing/after behavior, push ordering, rights, identities and closed graph validation. M0’s generic whitelist remains unchanged.

### 2. Retained schema, independent of module existence

**Proposed schema:** document version 3 gains a closed required feature, `retained-clip-timing-v1`. Each affected ordinary clip has a typed, versioned timing record containing canonical rational placement and duration; legacy `start`/`duration` are checked projections. This is not `Clip.extra`, a boolean exemption, or a reference to the live main module.

Attach the record whenever the new module-main policy transports an ordinary clip, including results currently longer than 1/60. Retain it through later edits and descendants; otherwise growing and shrinking could silently switch semantics.

The record needs no live module dependency. Retain bounded transport provenance separately where necessary; ordinary clips do not acquire module content clocks or module ownership.

Project feature requirements inspect **all authoritative timelines**, not just active clips or moduleState. After the last module is removed, any retained-timing clip still requires v3. Save, reopen, autosave, clipboard and template operations must preserve that requirement. Undo/Redo snapshots retain their own feature requirements and dependencies.

No automatic downgrade or feature stripping, even after all affected clips disappear. An untouched ordinary-only Project still writes v2; explicit future downgrade is outside this amendment.

Strict ingress validates duplicate keys, feature/version agreement, unknown record versions, rational bounds, positive duration, projected timing and active mirrors **before** tolerant parsing or tidy. Unsupported canonical state refuses installation and overwrite. Known missing media may remain diagnostically unready without deleting timing.

**Alternative rejected:** deriving the feature from “contains module.” The measured surviving children disprove that lifecycle boundary.

### 3. M2 transport version and envelope

Do not reinterpret existing hashed `linkedTransport` records.

Introduce a new closed record version—provisionally `linkedTransportV2`—with required `envelopePolicyVersion:"module-main-bounded-v1"`. Preserve old records and their reconstruction algorithms verbatim. New records may reference old immutable priors. Explicit migration creates new records/digests; unsupported historical reconstruction refuses rather than silently recomputing.

For module-main transport only, let canonical new main interval be `[S,S+D]`, with `D>0`, and mapped carried endpoints be `a,b`:

- `floor = min(MIN_CLIP_DURATION,D)`
- `duration′ = min(D,max(b−a,floor))`
- `start′ = clamp(a,S,S+D−duration′)`

Endpoint computation remains the versioned module endpoint strategy. Convert its results through a specified adapter, then perform envelope arithmetic with checked rationals. Define `a,b` as those converted results, not unspecified mixtures of raw and canonical endpoints.

Persist and reconstruct policy, operand versions, canonical result, projections and adjustment provenance. If binary64 projection cannot preserve positive duration and bounded containment, refuse atomically with numeric representability diagnostics; do not use epsilon, `MIN_POSITIVE`, or hidden rounding repair. Add explicit projection-adjustment provenance if a reviewed deterministic inward projection is later chosen instead.

Legacy-main transport retains its existing policy. Carried modules still receive full `prior∘H_inverse`, preserve content span and internal keys, and never use ordinary media-rate fallback.

### 4. Ordinary formulas and mutation routing

For successful ordinary carry, use the final accepted duration ratio for existing fades, Video/Audio rates and curve slopes. Preserve constant-map key behavior and existing nonlinear key warping, including effect parameter keys.

A rate-invalid ordinary Video/Audio retains the existing insertion/removal fallback and is **not** described as successfully contained. A failed carry must not partially change its rate, keys, fades or feature state. This exception does not permit skipping a carried Module.

Introduce one feature-aware timing adapter used by every existing route; do not globally relax Add* or MatchClip.

| Mutation family | Required behavior for retained clips |
|---|---|
| Move, lane move, ripple insert/delete, linked shifts | Preserve duration/feature; update canonical placement and projections together. |
| Constant speed and speed curve | Preserve logical source quantity under existing rate semantics, without restoring the 1/60 floor; reject nonrepresentable positive results. |
| Head/tail trim | Retain existing source/key rewindowing and ripple rules, replacing only the minimum rule with checked positive representability. |
| Split | Each positive representable piece inherits the feature; preserve source continuity, keys and fresh tail identity. |
| Freeze, merge, consolidate | Feature-aware derived timing; preserve existing source/hold semantics. Mixed merges retain the feature. Never route through an unmarked intermediate. |
| ReplaceClipMedia, FillSlot, detach/reattach audio | Preserve feature on retained/derived clips; apply existing replacement semantics explicitly and validate source/hold/rate results. |
| Duplicate, paste, timeline copy | Clone validated authoritative payload before placement; use actual duration, fresh identities and feature requirements. |
| Remove clips/media/tracks/timelines | Preserve requirements on survivors; ordinary ripple deletion rules still apply, including contained Text deletion. |
| UpdateClip, MatchClip, styling, transforms, effects, masks, keys, enhancement | Non-timing changes must not normalize timing; timing changes require the adapter. No arbitrary metadata patch can mint the feature. |
| Add*, sequence insertion, transcription, redaction, chapter overlays | Independent new ordinary clips remain legacy. Any operation deriving/replacing a retained clip must explicitly propagate or reject unsupported derivation before mutation. |
| FPS/background/linkage changes, tidy, HDR follow, migration | Never erase canonical timing or infer a new timing policy from context. |

Inventory every command variant and its indirect callees, including internal nonserialized commands and GUI gestures. Require a recorded preserve/update/derive/remove classification; an unclassified path blocks delivery.

Route Studio Text/Layer/Video duplication and keyboard/menu/paste paths to the validated clone operation. Keep ordinary Add* floors unchanged. Cross-document paste validates destination support, resource permissions and requirements before committing.

All operations stage the complete diff, postprocessing and feature updates. Failure leaves document/history/revision unchanged; success is one appropriate history step. M0 authorization must include indirectly affected ordinary clips.

### 5. Export extent and origins

Preserve legacy extent for unfeatured ordinary entries. For modules and retained-timing entries, calculate actual membership on the **existing effective output lattice**, not rounded duration alone.

For local output sample index `n`, use the production caller’s global effective instant:

`Q(origin) + n / outputRate`

where `Q(origin)` is the existing quantized output origin. Compare against canonical global intervals, or translate both sides into the same local coordinates. Do not substitute raw origin or subtract it twice.

For each eligible interval, find the greatest nonnegative index actually inside its half-open interval. Its contribution is `index+1`; an interval between samples contributes zero. Combined frame count is the maximum of legacy and feature-aware contributions.

Video scheduling and audio mixing share the resulting **local** endpoint `frameCount/outputRate`. This does not add module audio. Feature-aware ordinary entries must also reach resolution without the old independent duration quantization recreating the zero-frame defect.

Use checked counts and output-work limits. Actual exporter, audio and mux validation remain required.

### 6. Minimal requirements and acceptance work

1. Approve bounded ownership and version decisions; revise affected M2/M3 normative artifacts without altering historical records.
2. Specify schema and numeric goldens, including nonzero origins, large-origin/tiny-span refusal and old/new record reconstruction.
3. Complete command and caller classification; implement feature-aware codec/tidy/history before enabling creation.
4. Require scenarios covering:
   - main deletion, save/reopen, then duplicate and edit surviving clips;
   - inactive timelines, mirror disagreement, unknown features and old-reader refusal with unchanged files;
   - all mutation families, ripple on/off, locked tracks, failed mixed batches and Undo/Redo;
   - repeated carry, fades, nonlinear keys, valid rates and ordinary invalid-rate fallback;
   - paste/template preservation without modules;
   - sole short interval, between-sample interval, terminal sample, rational FPS and nonzero origin;
   - actual decode/render/audio/mux endpoint verification.
5. Keep implementation blocked until unresolved projection policy and complete routing coverage are settled.

### Evidence and limits

| Evidence | Supports / does not establish |
|---|---|
| Original spike: carry/tidy restore 1/60; short extent can schedule zero frames | Requires transport, persistence and extent changes together. |
| Candidate Editor/tidy/codec/history tests; non-ripple main deletion | Retention is feasible; not a complete mutation matrix. |
| Nine specialized duplicates; old AddText+Match still inflates | Clone-before-placement works in the tested seam; Studio remains unwired. |
| 3,370 membership cases | Lattice arithmetic evidence, not exporter/audio/mux evidence. |
| Engine source durations 16667→16666→16668 µs | Logical `duration×speed` is not exact engine coverage; no universal tolerance follows. |
| Project 382; core 76 + two doctests | Recorded isolated suite results, not product implementation acceptance. |

### Critical Files for Implementation

- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/docs/spectra/BOUNDARIES.md — bounded ownership exceptions.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/docs/spectra/families/modular-creation/reviewed/M2-retime/temporal-wire-v1.md — historical reconstruction boundary; successor contract required.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/doc.rs — strict feature/version retention.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/commands/mod.rs — exhaustive mutation and duplicate routing.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-export/src/lib.rs — sample extent and shared endpoint.
