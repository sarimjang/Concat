## Verdict: C — one narrow registration inconsistency remains

The substantive repairs address the previous **2C/3W at planning level**. I found no need to broaden M2 or require runtime tests before planning approval.

### C1 — authoritative References row still omits `chapter-overlays`

`docs/spectra/BOUNDARIES.md:179` now registers M3 as a reference-only consumer of the chapter cap. M3’s `proposal.md` also lists that reference.

However, **BOUNDARIES §c’s M3 row, line 274, still omits `chapter-overlays`**. Under §b rule 2, §c is explicitly normative when the tables disagree. Thus the intended reference-only consumption is not consistently registered.

**Minimal fix:** add `chapter-overlays` to the M3 row’s References column, limited to consuming the existing Video/Image cap through the typed timing adapter. No new Owns entry is needed for the currently specified behavior.

## Chapter adapter: within the referenced logical rule

I do **not** find an owner-policy exception necessary merely because retained windows use canonical arithmetic:

- Trigger remains successful ripple deletion under linkage of Video/Image on the pre-edit main lane.
- Module-only deletion does not trigger it.
- Remaining endpoints include only Video/Image on that same lane; Module does not prevent removal when that set becomes empty.
- The cap never extends an overlay or changes its start.
- The existing binary64 minimum constant is explicitly preserved as an exact rational value—not replaced with mathematical `1/60`.
- Duration/key changes and removals participate in the original transaction/history.
- Unfeatured overlays retain the existing helper.

Canonical comparison can differ from projected-f64 intermediate results, but that distinction is explicitly disclosed and falls within M3’s already-authorized retained-timing authority/adapters. The chapter requirement specifies the logical cap; it does not require bit-identical f64 intermediates.

This conclusion would change if implementation added Module to the trigger/end sets, replaced the deletion threshold, or changed chapter content rules. Those would require an owner exception.

## Previous findings rechecked

| Finding | Planning disposition |
|---|---|
| Placement-only `RemoveClips` missed chapter duration/removal | **Resolved:** named postprocessor, canonical updates, key rewindowing, deletion rules, scenarios and task 1.5 now agree. |
| Embedded Video audio escaped the tail guard | **Resolved:** actual required contributors include unmuted audio-bearing Video, with mute/no-audio controls and the explicit between-video-samples counterexample. |
| Legacy extent could double-count feature entries | **Resolved:** input partition is explicit; feature owners contribute once, generated parts stay excluded, including zero-visible-piece cases. |
| Generated entries could lose canonical lineage | **Resolved:** producer/consumer table covers media, Text/Shape, chapter pieces, Layer/SoundLayer, Transition and Module, with owner/part windows and failure handling. |
| Endpoint length alone could masquerade as audio preservation | **Resolved for planning:** named field/sample adapters, sample-index boundaries, sub-ms/nonzero-origin fixtures, audible endpoints and source landmarks are required. |

### W — implementation evidence remains outstanding, appropriately

The new adapters and fixtures are contracts, not demonstrated execution. In particular, preservation claims must await actual source conversion, generated-entry propagation, audible-placement and encode/mux/decode results. Current tasks correctly leave these unchecked; this is **not an additional planning blocker**.

**Bottom line:** fix the single §c reference omission. The inspected repairs otherwise close the prior review without changing the frozen extent policy or silently widening chapter ownership.
