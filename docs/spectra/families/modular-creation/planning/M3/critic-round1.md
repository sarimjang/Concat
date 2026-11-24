## Critical

### C1 — Indirect retime rejection conflicts with the existing timing contract

**Evidence:** M3 `design.md` operation matrix and `module-authoring/spec.md` require whole-batch refusal when an ordinary operation indirectly retimes a module. Existing `docs/spectra/specs/clip-timing/spec.md`, **Linked lanes follow the main lane**, requires carrying **every** fully enclosed other-lane clip through the main clip’s retime map. Actual implementation is identified there as `commands/linked_retime.rs`.

Marking ordinary FPS/off-grid **position-only** changes unready preserves their calculations. Rejecting a main-lane speed change because it would carry an enclosed module is different: it introduces an exception to an existing generic-operation guarantee.

**Minimal fix:** Obtain a narrowly scoped `clip-timing` owner/BOUNDARIES amendment for module-bearing mixed operations, then add the corresponding normative exception. Preserve the chosen refusal semantics; do not approximate retiming or silently exempt modules from linkage. Add a fixture distinguishing an enclosed module requiring retime from a later module requiring translation only.

### C2 — Module-template commit outcomes lack a defined authority/receipt contract

**Evidence:** M3 defines `moduleTemplate.save/list/instantiate`, atomic visibility, and `created-but-not-opened`. Its M0 inheritance explicitly covers instance intents committed into an existing Session. It does not identify the authority owning a template save or new-Project creation **before that Project has a Session**.

M0 implements document authority only. M1 explicitly introduces a separate workspace authority for publication; M2 explicitly adds artifact commit records. M3’s bundle requirements do not equivalently specify operation namespace, ledger retention, cancellation ordering, authorization revalidation, or atomic receipt installation.

Consequently, a successful creation whose reply is lost has no sufficiently specified retry path. “Committed receipt” in the design does not establish where it lives or how it survives failure to open.

**Minimal fix:** Define the bundle/creation authority adapter and reuse the established canonical-intent, ledger-first retry, reserved-capacity, revoke-ordering and minimal-outcome rules. Couple creation outcome metadata to the visibility commit; opening must not determine creation identity. Add lost-reply, revoked-before-commit, and retry-after-open-failure scenarios. Any change to predecessor authority semantics needs coordinated amendment; simply adding a properly scoped adapter need not redefine them.

## Warnings

### W1 — Flat timeline mirrors need an explicit strict-codec rule

**Evidence:** `concat-project/src/doc.rs:347–390` writes active-timeline clips twice: top-level `clips` and `timelines[].clips`. M3 retains existing Project fields while requiring exactly one module clip reference per instance.

Without distinguishing a compatibility mirror from authoritative clips, strict reference counting can reject the writer’s own output—or accept divergent mirror content depending on which representation it inspects.

**Minimal fix:** State that uniqueness is counted across authoritative timelines only; top-level active-timeline mirrors are derived and must match exactly, or specify their intentional omission in v3. Test mismatched kind, instance ID, duration and active-timeline selection in mirrors.

### W2 — Canonical-but-unready repair can deadlock under blanket readiness validation

**Evidence:** The design requires dedicated create/rebind/override/duration/upgrade operations to validate readiness of every affected instance. It also promises that known valid, unavailable-resource/off-profile instances remain editable and repairable.

An instance with two unavailable resources cannot necessarily repair either binding individually: the other resource keeps the result unready. A shared template slot can similarly affect several instances with independent problems.

**Minimal fix:** Explicitly provide an atomic multi-binding repair intent/batch, with readiness assessed on the final staged result, and document which non-rendering lifecycle operations remain allowed on unready instances. Add a two-fault repair test. Do not weaken exact-output refusal.

### W3 — Typed slot defaults and “missing fill” are underspecified

**Evidence:** The design allows typed slot constraints/defaults and explicit unbound template slots. The normative template requirement rejects “missing … slot keys” without defining whether an omitted fill with a valid default is missing, optional, or resolved.

**Minimal fix:** Define requiredness/default resolution and precedence, plus conflicts where multiple slot keys address the same instance binding. Validate the complete final binding map atomically. Add default-only instantiation, genuinely unbound required slot, fan-out constraint mismatch, and overlapping-target scenarios.

### W4 — Legacy listing can present module bundles as ordinary fillable templates

**Evidence:** M3 modifies legacy save/instantiate but leaves **Listing templates and slots** unchanged. Actual `concat-host/src/templates.rs:183–267` extracts display metadata directly and derives only placeholder-media slots; an unreadable Project can yield an empty slot list.

The new `moduleTemplate.list` is named but has no normative discovery/result contract. A gallery can therefore advertise zero ordinary slots for a bundle whose module slots remain unbound.

**Minimal fix:** Specify legacy listing classification/delegation without changing module-free behavior. Module-aware listing must expose readiness and typed module slots, never imply that an empty ordinary slot list means ready. Add a missing-module-manifest/embedded-module-data refusal test as well.

### W5 — Runtime mutations must bypass legacy normalization deliberately

**Evidence:** `Editor::apply_within` runs `tidy_touched` and HDR-following postprocessing after commands. `Clip.duration` documents a minimum of 1/60 second. M3’s raw decoder protection alone does not prevent these later paths from clamping a valid short module span or creating a canonical/projection mismatch.

**Minimal fix:** Add an explicit module-aware postprocessing invariant and test a one-frame module at FPS above 60, plus Undo/Redo and indirect position changes. Either preserve the supported M2 span exactly or declare a deliberate M3 restriction—not an accidental legacy clamp.

## Choices that are consistent

- Canonical validity versus runtime readiness is explicitly separated; ordinary off-grid translations/FPS changes are not silently repaired.
- Native M2 Picture evaluation followed by labeled reduced **outer** composition does not redefine M2’s exact profile or force Full.
- The effective-frame bridge agrees with the actual `quantise → plan_frame` path; endpoint/parity tests are specified.
- Three-way explicit upgrade, path-copy detach, independent duplication and live history/prepared/export pins preserve the family model.
- Ordinary `FillSlot` retaining module pins is consistent with immutable ResourceRefs and the legacy command’s media-ID-based behavior.
- Bundle closure includes resettable defaults and audience-specific redistribution permission; locator relocation does not redefine content identity.
- Visibility-before-open and preservation of separate publications are correctly distinguished.

**Disposition:** Planning needs the two critical amendments and targeted clarifications above. Planning approval is not runtime or apply authorization.

Read-only review; no candidates/parent reviews, edits, Cargo, git, network, or application execution used.
