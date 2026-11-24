# Candidate A — Closed, versioned short-main transport

**Status:** proposed amendment, not policy acceptance or implementation. No files changed or tests run in this task. Evidence below describes the supplied isolated experiments, not product readiness.

## 1. Decision and bounded ownership

Adopt a **new module-main transport policy**, rather than globally reducing `MIN_CLIP_DURATION`.

The existing floor cannot ensure containment when the new main duration is smaller than that floor. Repair only:

- New-policy module-main carry envelopes.
- Persistence and subsequent manipulation of ordinary clips affected by that carry.
- Output sample extent for canonical module/short-timing intervals.

Preserve legacy-only behavior, linkage eligibility/TOUCH, trigger/push ordering, crossing/after rules, identities, rights, closed graphs, and M0 full-diff authorization.

Before resuming M3, amend BOUNDARIES and the family contract:

- M2 owns the new closed transport record and endpoint/envelope policy.
- M3 receives a narrowly enumerated `clip-timing` ownership exception covering timing fields/minimum, affected-clip edits and duplication, and module-main linkage behavior.
- M3’s existing composition-evaluation responsibility covers sample-extent integration. If export-pipeline requirements themselves change, register that limited ownership explicitly rather than changing them through a reference.
- Replace “module-free means v2” with “legacy-only, without retained required features, means v2.”

**Rejected alternatives:** global floor reduction changes unrelated projects; retaining an oversized floor violates containment; dropping affected clips violates carry obligations; copying prototype `extra` tags makes canonical semantics depend on tolerant parsing.

## 2. M2 closed-record/version strategy

Introduce a new envelope format and a distinct `linkedTransportV2` record. Proposed identifiers:

- `formatVersion:2`
- `endpointStrategyVersion:"module-endpoint-v2"`
- `envelopePolicyVersion:"module-main-contained-v1"`

Keep the existing continuous numeric kernel identifier only if its operations remain identical. Changing that kernel requires a separate numeric version.

The new record includes the existing prior digest, content span, immutable before/after operands, old placement, extension provenance, and reconstructed adjustment assertions, plus:

- Canonical result `{placement,duration}`.
- Checked legacy projection `{start,duration,end}`.
- Explicit envelope-policy version.
- Recomputed floor/cap/containment adjustment flags.

It accepts only compatible `moduleClock` main operands. Legacy-main transports retain their old record and policy. Version dispatch must be explicit throughout closure validation; an old record embedded in a new envelope retains its old interpretation.

Hashes cover every semantic field. Readers reconstruct results and flags from operands, not merely check that caller-supplied fields agree with each other. Unknown versions, malformed references, cycles, wrong domains, or inconsistent assertions reject the complete installation.

Old hashed records are never reinterpreted. Migration is an explicit new snapshot/digest with a semantic diff; published definitions remain immutable.

### Rational containment

Keep legacy binary64 eligibility separate from canonical containment.

For new main interval `[S,E)`, let `D=E−S>0`; let `x,y` be the new endpoint strategy’s canonical endpoint results:

```text
f  = min(pinnedOldMinimum, D)
d' = min(D, max(y − x, f))
s' = max(S, min(x, E − d'))
e' = s' + d'
```

All envelope arithmetic is checked rational arithmetic. `pinnedOldMinimum` must specify its exact value; this candidate uses the existing binary64 minimum’s canonical decimal rational, not an unannounced substitution of mathematical `1/60`.

The endpoint strategy retains the existing raw-boundary-to-canonical-window adapter, evaluates the immutable maps, then converts under the pinned numeric rules before applying this rational envelope.

The proof obligation is `S≤s'<e'≤E`, without epsilon. RN projections are derived, never authoritative. Do not import projected values back and silently change canonical endpoints. Large origins, indistinguishable projections, overflow, or unusable positive spans receive numeric diagnostics rather than epsilon widening.

Final transport still uses `prior ∘ H_inverse`, normalized to this canonical envelope exactly once. Preserve extension limits, derivative/error gates, work quotas, and separate raw/canonical endpoint provenance.

## 3. Ordinary clips: durable but narrow exception

Add a strict canonical ordinary-clip field:

```text
timingState = {
  schemaVersion:1,
  policy:"module-carried-short-v1",
  placement:RationalTime,
  duration:RationalTime
}
```

Legacy start/duration become checked projections for these clips. This field is not a module instance, ownership link, or live dependency on the former main.

Install it on ordinary clips whose accepted new-policy carry changes their timing. Retain it after growth, movement, duplication, paste, or main removal. This avoids context-dependent reinterpretation when a clip later becomes short again.

Project `requiredFeatures` includes `module-carried-short-v1`; the document uses v3 even after the last module disappears. Keep that requirement sticky during normal editing/saving. Undo may restore the complete earlier state; no implicit downgrade occurs through tidy, deletion, template capture, or reopen.

Validate feature/version consistency across every authoritative timeline and its checked active mirror, before tolerant decoding. Unknown features refuse open/install/overwrite. Templates containing only affected ordinary clips still require feature-aware handling; “no module instances” must not route them through a lossy legacy template path.

### Rate, fades, keys, and fallback

For ordinary Video/Audio, retain the existing rate/curve scaling and allowed-rate checks, using the finalized duration ratio. Retain fade scaling/capping and constant-versus-nonlinear key treatment; do not rename `clipFraction`.

An out-of-range ordinary rate follows the existing **not-carried, then ripple** fallback, with an explicit outcome. It receives no false containment or source-preservation claim. Previously retained timing state remains valid.

A carried Module never uses that media-rate fallback. Its complete clock must pass numeric/resource validation or the transaction fails atomically; kind alone is not grounds to skip it.

## 4. M3 mutation and routing contract

The implementation inventory must cover **direct and indirect writers**, not only dedicated module commands:

| Operation family | Required handling |
|---|---|
| Carry, speed/curve, duration, generic timing patches | Feature-aware canonical write; no hidden minimum reinflation |
| Move/lane move, placement, ripple/push, insert/delete, markers | Preserve exact duration; update placement once; authorize complete staged diff |
| Duplicate, clipboard copy/paste, cross-timeline/project paste | Clone validated authoritative payload before placement; fresh identities; retain feature and rights |
| Trim, split, merge, freeze, reverse, replacement/FillSlot, generated clips | Explicit per-command adapter or located atomic refusal; never accidental tidy repair |
| Tidy, migrations, HDR postprocessing, mirrors | Validate/rebuild projections without changing canonical timing |
| Undo/Redo, save/autosave, reopen/import, templates | Preserve canonical fields and required features atomically |

For affected ordinary trim/split, accept only positive representable results; split preserves source/key semantics through the existing shared adapters. Merge requires compatible timing policies. Until an adapter is specified and tested, reject that affected operation—not unrelated ordinary operations.

Studio menus, shortcuts, clipboard, RPC/MCP, batches, and internal generated commands must converge on these adapters. Dedicated duplication must not pass through ordinary `AddTextClip + MatchClip`. Preserve source immutability, locked-track checks, placement behavior, history/mint atomicity, and existing authority boundaries.

Module trim/split/reverse/freeze remain outside this amendment.

## 5. Coverage claims and output extent

Keep three claims distinct:

1. **Logical coverage:** declared content span and versioned transport correspondence.
2. **Engine conversion:** actual rational source endpoints after adapters.
3. **Decoded coverage:** native presentation intervals and selected samples.

`duration × speed` establishes neither general engine equality nor decoded footage equality. M2’s temporal-error budget is not an approved ordinary-source-span tolerance.

For export, obtain the actual canonical timeline instant `tₙ` from one shared origin adapter. For module/feature-bearing intervals, include precisely indices satisfying `s≤tₙ<e`. With lattice `tₙ=O+nΔ`, derive the checked integer range using rational ceil operations; a span entirely between samples contributes none.

Set frame count to the maximum of unchanged legacy extent and one past the largest qualifying canonical index. Render and audio mixing consume that same output-relative endpoint `NΔ`; retain `O+NΔ` separately as timeline-coordinate provenance. Never add the origin twice.

This preserves sampling rather than forcing every short clip to appear. Actual origin wiring, audio rounding, decoder behavior, and mux duration remain acceptance obligations.

## 6. Evidence and remaining gates

| Evidence | Supported conclusion / limit |
|---|---|
| Initial spike | Injected short-main carry exceeded the new envelope; tidy/reopen restored `1/60`. Not a reachable implemented Module workflow. |
| Candidate round two | Tested Editor carry, history, codec/reopen and non-ripple main deletion preserved marked short fixtures. Prototype only. |
| Nine dedicated duplicates | Tested Text/Layer/Video copies retained payload, fresh identity and short-gap placement. Studio route remained unfixed. |
| Engine measurements | `16667→16666→16668 µs` at 1×/2×/4×. Fixture observations, not a general bound or approved tolerance. |
| 3370 lattice cases | Membership-oracle agreement; no actual exporter, decoder, audio or mux validation. |
| Recorded suites | 382 project tests, 76 core tests and two doctests passed in isolation; not exhaustive feature conformance. |

**Sequenced tasks:** register owner exceptions; freeze new wire/reconstruction goldens; implement strict feature persistence; complete command/routing matrix; integrate shared sample extent; then run real end-to-end fixtures.

Required scenarios include forged records, old-hash stability, repeated nonlinear carry, TOUCH edges, large-origin rejection, invalid-rate fallback, post-reopen duplication, ripple deletion, mixed-batch rollback, last-module removal, retained-reader refusal, and nonzero-origin audio/video export.

Open acceptance decisions: final identifier allocation, projection representability limits, complete per-command adapter availability, and any desired decoded-fidelity promise beyond declared-policy sampling. None is settled by the spike.

### Critical Files for Implementation
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/docs/spectra/BOUNDARIES.md — Register bounded ownership exceptions.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/docs/spectra/families/modular-creation/reviewed/M2-retime/temporal-wire-v1.md — Preserve old semantics; basis for a new wire supplement.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/docs/spectra/changes/module-instance-lifecycle/design.md — Persistence and mutation-routing contract.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/commands/linked_retime.rs — Carry envelope and ordinary fallback integration.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-export/src/lib.rs — Sample extent and shared audio endpoint.
