## Verdict: **2 C / 4 W — revise before approval**

Read-only review of the requested M3 artifacts, family constraints, normative M0/M1/M2-retime documents and relevant implementation seams. No excluded review material read; no edits, commands, tests, network, app or provider calls performed. Test vectors below are **proposed**, not executed.

### C1 — Sub-minimum module mains break the inherited carried-clip containment guarantee

**References:** M3 `design.md:50–54`; M2 `temporal-wire-v1.md` §3; baseline `clip-timing`, “Linked lanes follow the main lane”; `commands/linked_retime.rs:74–79`.

M3 simultaneously permits:
- a main-lane module shorter than `1/60`;
- unchanged ordinary carry floor/start formulas;
- preservation of legacy timing guarantees.

These cannot all hold.

Concrete counterexample: main module `[0,1/60)` becomes `[0,1/120)` through a supported speed edit with ripple. A text clip covering the old main span is eligible. The prescribed formula gives:

```text
carried duration = max(1/120, 1/60) = 1/60
carried start    = max(min(0, 1/120 - 1/60), 0) = 0
```

The carried text now extends beyond the new main end and over the next main-lane clip. The source comment explicitly relies on the main itself never being shorter than a frame. That precondition disappears in M3.

**Actual owner decision needed:** retaining frozen M2 arithmetic means explicitly accepting and documenting this new mixed-timeline exception to the legacy containment guarantee. That needs the appropriate BOUNDARIES/clip-timing approval. Alternatively, preserving containment requires changing either short-main eligibility/duration policy or carry arithmetic; the latter changes fixed M2 and ordinary timing policy and requires an amendment/re-review.

Do **not** silently clamp direct module duration, shorten ordinary carried clips, or reject the retime merely because it includes modules.

**Planned regression:** short module main carrying Text, Layer, Module and rate-valid Video, with a following main clip; assert the selected policy, flags and Undo/reopen behavior.

### C2 — Native module sampling is specified, but export termination still has no module-aware contract

**References:** M3 `design.md:58–62`, task 2.3; M2 runtime profile “Output and native presentation sampling”; `concat-export/src/lib.rs:1223–1239`.

Branching before `build_timeline`’s ordinary quantization does not fix the separate `timeline_extent` calculation. That helper independently quantizes every clip’s start and duration, then determines the encoder/audio length. M3 does not specify its replacement or a mixed ordinary/module extent rule.

At 30 fps, a sole module `[0,1/120)` contains output sample `t=0`. The existing extent formula rounds its duration to zero and schedules **zero frames**, so the native evaluator never receives that valid sample. Longer off-grid terminal modules can similarly lose their final eligible sample.

**Minimal fix:** specify module-aware export sample bounds and the common mux endpoint:
- preserve the existing quantized extent calculation for ordinary entries;
- derive module contribution from canonical half-open intervals and the output sample lattice using checked arithmetic;
- combine contributions explicitly, including export-origin/range offsets;
- feed that shared resulting endpoint to video and audio.

This consumes M2’s fixed sampling contract; it must not round canonical module durations or revise ordinary clip quantization.

**Planned regressions:** sole `1/120` module at zero, terminal off-grid module after ordinary footage, exact-end exclusion, and nonzero export origin.

### W1 — The strict module-clip wire contract is not actually closed yet

**References:** M3 `design.md:15–21`; `creation-modules/spec.md`, “Strict version-gated Project instances”.

The text requires “明定 neutral/default” legacy fields but supplies neither their exhaustive table nor a versioned schema reference. Mirror equality likewise references an “已定 serialization projection” without defining whether omitted defaults and explicit defaults are equivalent.

This leaves implementers deciding which fields are legal, rejected or ignored—particularly `mediaId`, fades, opacity/blend, background, hold, audio fields and legacy extras. Those decisions affect both strict decoding and rendering.

**Minimal fix:** add a compact normative module-clip field table and mirror comparison procedure. Enumerate required/optional fields, exact neutral values, omission rules and unknown-field handling. Keep ordinary v2 tolerance unchanged. Include non-neutral legacy fields and omitted-versus-explicit defaults in planned raw-byte vectors.

### W2 — Indirect legacy mutations need an explicit canonical adapter inventory

**References:** M3 `design.md:48–54`, tasks 1.3–2.2; `commands/properties.rs:535–540`; `commands/clips.rs:937,985–1021`.

The design mentions an f64→canonical adapter, but the implementation plan does not enumerate all indirect writers. Existing same-lane shifts, linked insertion/removal and ripple deletion directly mutate `clip.start`. A projection-regeneration guard alone would either erase these moves or detect an inconsistency after staging.

Likewise, timeline duplication/copy paths can duplicate module owner references, violating the exactly-one-owner invariant unless fresh instance identities are minted.

**Minimal fix:** add an operation coverage table identifying:
- every legacy command that can indirectly move/remove modules;
- canonical placement updates versus full linked transport;
- timeline duplication/copy-paste identity handling;
- defined unsupported paths, with whole-batch refusal.

Add regressions for ordinary trim/add/delete moving modules on the same and linked lanes—not only speed carry—and timeline duplication followed by Undo/Redo. This need not expand M0’s generic whitelist.

### W3 — `setContentSpan` lacks a deterministic clock transformation

**References:** M3 `design.md:27,35–39,48`; M2 temporal record definitions.

The operation’s coverage gate is defined, but its resulting clock is not. For an existing `durationScale` or `linkedTransport` root, replacing `contentSpan` in place violates fixed M2 record invariants. Other plausible implementations—rebuilding a primitive, retaining playback duration, or preserving the existing nonlinear trajectory—produce different results.

**Minimal fix:** define the accepted request payload and resulting record construction for each supported root form, including whether duration or speed shape is preserved. Any operation that discards an accumulated transport must disclose that semantic change. Do not modify existing hashed records or silently reinterpret M2 tags.

This can be an M3 design decision if expressed entirely with existing M2 records; any new transformation primitive requires an M2 amendment.

### W4 — Module templates contradict the unchanged baseline bundle-layout requirement

**References:** M3 `templates/spec.md`; baseline templates, “Template bundle layout”.

The three MODIFIED requirements cover save/list/instantiate, but the untouched baseline still requires `template.json` to be “an ordinary project document.” M3 expressly permits a module template snapshot with removed required bindings and manifest obligations, which is not simply that existing ordinary template contract.

**Minimal fix:** add the narrow MODIFIED layout requirement: retain the existing layout for ordinary templates, and define the module-bearing specialization, strict manifest and snapshot validity rules. State that opening the snapshot directly cannot bypass required-slot obligations or represent successful instantiation.

### Areas without an additional finding

The current text adequately separates unknown canonical schemas from known runtime-unready state; preserves rational clock authority; specifies one complete linked transport; retains repair/upgrade/detach/history pins and qualified anchors; distinguishes native Picture evaluation from reduced outer preview; and addresses slot overlap/default closure rights.

The pre-Session draft-workspace ledger, authoritative folder commit record, lookup-first retry, separate `opened=false` creation outcome, cancellation/revocation ordering and cleanup accounting are substantially coherent with fixed M0/M1/M2. Their stated guarantees remain implementation obligations—not verified runtime behavior.
