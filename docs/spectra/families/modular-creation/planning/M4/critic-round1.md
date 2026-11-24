## Critical

### C1 — Layout geometry is not defined sufficiently to determine overflow or motion pivots

**Location:** `typography-profile-v1.md`, “Unicode and contextual layout” and “Layout, paint and motion” (especially lines 31, 53–55).

The profile specifies line-height, alignment, ink checks and “static advance-box center,” but never fixes:

- First-baseline placement relative to `box.y`.
- Which font metrics determine ascent/descent and empty-line height.
- How fallback faces with different metrics affect line boxes.
- Whether alignment uses advance width, ink bounds or their union.
- The vertical extent of a unit’s advance box.

These choices change wrapping acceptance, `paintOverflow`, pivots and actual pixels. Existing `concat-text::Setter::measure` is not an implicit answer: it derives metrics from legacy looks/own faces, while legacy painting centers and can enlarge the canvas. M4 explicitly rejects that geometry.

**Minimal fix:** Add a versioned metric policy defining baseline origin/pitch, metric-table precedence, fallback aggregation, empty-line metrics, alignment formula and unit advance-box construction. State whether negative bearings/overhang cause refusal or receive an explicitly computed inset. No autofit is necessary.

### C2 — The modifier invocation contract is incomplete at its typed injection boundary

**Location:** `typography-profile-v1.md:18–21`; reviewed M1 parameter-domain rules and M2 Curve signatures.

`text.mapUnits` names two injected parameter IDs and ordinary typed bindings, but does not specify:

- Whether IDs must be distinct and resolve to declared parameters.
- Whether ordinary bindings may also supply those parameters.
- The required declared domains, including zero-unit evaluation.
- Whether injected `phase` can exceed `[0,1]` after `phase.stagger`.
- Whether phase-dependent bindings may reach Curve’s static keys.
- The clock behavior of permitted unwired `scalar.curve@1/2`.

The last point matters: M2 forbids unwired `curve@1` in the module-time profile; unwired `curve@2` reads ambient `modulePhase`, not necessarily `text.mapUnits.phase`. Treating either as automatically reading the injected phase would silently change frozen descriptors.

**Minimal fix:** Specify reserved, distinct injection IDs; reject collisions with caller bindings; apply M1 domain-subset checks after per-invocation substitution; define empty-set validation; preserve static-key checks. Require explicit phase wiring inside modifier bodies, or explicitly document that `curve@2` retains ambient-module semantics and prohibit implicit `curve@1`. This remains a generic bounded compound—not a recipe.

## Warnings

### W1 — Derived layout identity should explicitly include the resolved shaping fingerprint

**Location:** `typography-profile-v1.md:31,47`, “Bounds, caching and cancellation.”

The identity tuple says **static payload digest**, occurrence and surface, while algorithm versions are explicitly required in the cache/runtime fingerprint. It is unclear whether the identity digest includes those versions and the fully resolved axes/faces.

Identical canonical inputs can produce different clusters, line breaks or unit counts after a segmentation/shaper upgrade. Cache separation alone does not ensure stale range/unit anchors reject.

**Minimal fix:** Define a `resolvedLayoutDigest` containing effective static inputs, resolved font selections, complete axes and algorithm/data fingerprints. Use it in layout identity, unit-set identity and range anchors; retain occurrence qualification separately.

### W2 — Paragraph bidi context must survive hard *line* separators

**Location:** `typography-profile-v1.md`, “Unicode and contextual layout.”

The profile lists LF, CRLF, CR, U+2028 and U+2029 as hard breaks, then describes wrapping “each hard paragraph.” A forced line break is not necessarily a new bidi paragraph: U+2028 is particularly important. Resetting bidi state at every listed separator can change neutrals, embeddings and base-direction resolution.

Existing `concat-text` uses `ParagraphBidiInfo` and `visual_runs(range)`; its legacy `.lines()` splitting should not become M4’s normative paragraph policy.

**Minimal fix:** Separate paragraph segmentation from forced line segmentation. Preserve paragraph-resolved levels/context across line separators, apply final-line bidi rules, and specify base direction for empty/neutral paragraphs.

### W3 — Whitespace/control behavior needs a small explicit policy table

**Location:** `typography-profile-v1.md:35–37,47,53`.

“No trimming” and retention of source ranges are good, but do not determine:

- Tab advances/stops or refusal.
- U+0085, vertical-tab and form-feed treatment.
- Soft-hyphen behavior when its break is selected.
- Ownership of control-only content with no visible neighboring unit.
- Whether trailing spaces count against wrap width after line bidi processing.

The “default-ignorables may have no glyph but must retain semantics” requirement alone cannot implement discretionary hyphen presentation.

**Minimal fix:** Specify accepted behavior or located refusal for these cases. Give control-only ranges an explicit mapping without a motion ordinal. Preserve whitespace bytes independently of advance and paint decisions.

### W4 — Fallback selection and candidate-line measurement need an explicit ordering

**Location:** `typography-profile-v1.md:29,47,53`.

The pipeline performs font itemization before wrapping, but fallback eligibility is defined over the final contextual **line-run**. Different candidate breaks can therefore change both eligible faces and widths.

For example, no face may cover a whole paragraph run while separate final line-runs each have valid pinned coverage. A preliminary paragraph-level coverage refusal would incorrectly reject that case.

**Minimal fix:** State that preliminary shaping is provisional; each candidate final line resolves its own script/language/bidi runs and ordered fallback before measurement. Charge all candidate/face attempts to the same work budget. Define how unsupported coverage differs from geometric overflow when examining candidates.

### W5 — Emoji proof is narrower than the advertised presentation rule

**Location:** `typography-profile-v1.md:45–47`.

A nonempty single output glyph is useful evidence, but does not alone prove meaningful sequence components were honored. The specified special cases also omit emoji tag sequences; a black-flag base with ignored tag characters can otherwise appear to satisfy outline coverage while losing the requested presentation.

The explicit variation-selector mapping requirement is a strong improvement and should remain.

**Minimal fix:** Define the accepted sequence classes from pinned Unicode emoji data. Explicitly reject tag/unqualified/unsupported sequences unless supported by an appropriate whole-sequence proof. Document which controls may disappear and require that semantic modifiers are not merely discarded. This need not validate the cultural meaning of the glyph artwork.

### W6 — Paint ordering and stroke geometry need one precise definition

**Location:** `typography-profile-v1.md:55`.

“Stroke first, then fill” could mean globally, per unit or per glyph. Global stroke-then-fill and independently composed unit stroke/fill are not equivalent where glyph ink overlaps. Stroke joins/miter limits also affect the expanded bounds used for `paintOverflow`.

**Minimal fix:** Define the ordered elementary paint operations—preferably glyph-local stroke then fill in final visual order—and use that exact sequence for both static and grouped-motion paths. Pin join/cap/miter behavior and bounds treatment. State the existing backend tolerance for identity parity rather than implying arbitrary intermediate raster grouping is bit-identical.

## Boundary assessment

The overall architecture is coherent: contextual shaping precedes unit motion; conservative joining atoms and explicit boundary refusal are implementable; logical scheduling is separated from visual painting; styles remain complete typed values; and package traversal includes defaults, disconnected nodes and unused fallback fonts.

I found no need to change M1’s seven nodes, M2 `text.basic`, or M3 `requiredFeatures`. The fixes belong in new registry descriptors and the M4 profile.

The strict implementation must remain separate from legacy `Fonts`/`Titles`: their system fallback, mutable-path loading, look-aggregated paths, `WordRect` reveals, overscan and skip-on-error behavior cannot satisfy M4 unchanged. The proposal correctly recognizes that separation.

Read-only assessment only; no builds, edits, Git, network, app or provider operations. Unexecuted planned tests were not treated as defects.
