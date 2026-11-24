# M4 Plan B — Typed typography as reusable module data

## Why / What

Typography should be composable data, not a privileged effect menu. Introduce reusable typed styles, contextual text layout and cluster-safe motion through generic graph construction. One agent can author, publish, nest, instantiate and repair every supported composition.

**Owns:** creation-typography; typography/style extensions only to creation-modules, composition-evaluation and module-authoring.

**References:** contract-v3; reviewed M1; reviewed M2-wide, including its wide-time supplement; reviewed M3; BOUNDARIES a7/b1/c/e9; existing document-authority, templates, Text APIs, keyframes, preview/export and MCP budgets.

**Non-goals:** executor, network/font acquisition, font generation, arbitrary shaders, legacy Text migration, animated font metrics, autofit, vertical text, hyphenation dictionaries, arbitrary range styling, or changes to clock semantics.

**Impact:** additive registry types/descriptors, strict font/layout evaluator, generic inspector/MCP schema support and transitive package discovery. Apply requires M3 archive and predecessor compatibility/owner gates.

## Design

### 1. Styles are ordinary typed graph outputs

Add capability `typography-style-v1`, explicit new type identifiers and node descriptors. Do not reinterpret existing types or node versions.

| New descriptor | Concrete contract |
|---|---|
| `style.type@1` | Required ordered `FontRef[1..8]`; size Scalar(px), default 48, range 1..512; lineHeight Scalar(unitless), default 1.2, range 0.5..4; language enum from supported language/script table, default `und`; direction `auto/ltr/rtl`, default auto; features below. Outputs static `TypeStyleV1`. |
| `style.paint@1` | Required Color fill, default opaque white permitted in descriptor; outputs static `TextPaintV1`. No shadow/stroke in this version. |
| `style.layout@1` | Required positive integral width/height px within profile surface bounds; wrap `none/unicode`, default unicode; align `start/center/end`, default start; overflow fixed `clip`. Outputs static `TextLayoutV1`. |
| `text.layout@1` | Required UTF-8 Text, TypeStyleV1, TextLayoutV1 and SurfaceRef. Outputs occurrence-qualified, static `ShapedTextV1`; layout box begins at surface origin. |
| `text.units@1` | ShapedTextV1; mode `cluster/word/line`, default cluster; order `logical/visual`, default logical. Outputs bounded `TextUnitsV1`, retaining layout identity. |
| `text.paint@1` | ShapedTextV1 plus TextPaintV1 → Picture on its declared surface. |
| `text.motion@1` | TextUnitsV1, TextPaintV1, required Scalar(fraction) phase; stagger fraction default 0, range 0..1; ramp fraction default .2, range (0,1]; displacement x/y px default 0, range −4096..4096. Outputs Picture. |

All inputs are discoverable, connectable and exposable through generic operations. Static requirements propagate through compound calls. Parameter domains must satisfy every consumer after substitution.

For unit rank `i`, `q=clamp((phase−i·stagger)/ramp,0,1)`. Translation is `(1−q)·displacement`; opacity is `q`. Units retain original shaped positions. Paint in original visual glyph order, not stagger order. Existing Picture placement, masks, isolated opacity and effects provide further composition.

A published style is a normal compound returning typed values. There is no floating style library alias, hidden inheritance, or separate stylesheet authority.

### 2. Shape context before motion

Resolve immutable fonts, Unicode paragraph direction, script/language runs and line breaks before emitting movable units. Shape contextual runs with required neighboring context; final line shaping respects paragraph bidi analysis and line boundaries.

Retain:

- Original UTF-8 byte ranges, without normalization.
- Extended grapheme boundaries.
- Shaper cluster-to-glyph mappings and unsafe-break information.
- Logical source order separately from visual glyph order.
- Glyph IDs, offsets, advances, face identity and line baselines.

Motion atoms are the connected unions of graphemes and shaping clusters: combining sequences, ligatures and ZWJ sequences cannot be split. Cluster mode exposes these atoms—not characters. Word segmentation uses a pinned Unicode algorithm, not whitespace splitting; word/line requests intersecting an indivisible atom refuse with a located diagnostic rather than duplicate glyphs.

Whole-text shaping means no per-letter reshaping for animation. Arabic joining may visually separate during intentional translation, but its original glyph selection and positioning remain preserved.

### 3. Bounded fonts and layout

Initial support: horizontal Latin, Greek, Cyrillic, Arabic, Hebrew, Devanagari, Han, Hiragana and Katakana, plus explicitly supported monochrome emoji sequences.

Use validated OpenType outline fonts from M1 immutable ingestion. Each FontRef fixes blob digest, face index and static variation selection. Permit only `wght`, `wdth`, `opsz`, within font-declared ranges; omitted axes use the face’s declared defaults. No synthesized bold/italic or automatic optical sizing.

Optional features are whole-text `kern` and `liga` booleans, both default true. Required script features stay enabled; unknown feature requests refuse.

Fallback follows the explicit ordered list, choosing a face for an entire shaping-safe span, never replacing isolated missing characters inside a joining sequence. If no face covers and shapes that span, return `unsupportedCoverage`. Color/bitmap emoji and unsupported variation mechanisms refuse explicitly.

Layout is deterministic Unicode wrapping with no autofit, ellipsis or autogrowth. Bound input to 16 KiB, 4,096 graphemes, 16,384 glyphs, 256 lines and 65,536 total shaped-input units across measurement attempts, additionally constrained by M2 admission. Exhaustion refuses; it never truncates text silently.

All metrics are static per effective binding set. Phase changes only translation/alpha. Text/style edits recompute layout; no sample-dependent reflow.

### 4. Clock, caches and isolated rendering

Use `phase.module@1` explicitly in examples and authoring defaults. Never derive phase from absolute timeline fraction. Consume M2-wide Time128/context-v2/wire2 unchanged.

Layout cache identity includes text bytes, effective style/layout, complete ordered font references, variations/features, language/direction, Unicode/shaper versions and occurrence-qualified surface. Pixel caches additionally include effective motion inputs, M2 sample/clock context, runtime/backend and color profile.

Return native isolated Pictures, not title PNG pseudo-clips. Preserve fixed surfaces, child clipping, parent clipping and group-alpha semantics. Cancel suppresses delivery; pins and permits remain until actual shaping/render work drains.

### 5. Editing, overrides and templates

Preserve precedence **definition default → instance binding → explicit override**, independently for each exposed parameter. Structured style values are complete typed replacements, not implicit field merges. Authors wanting field-level customization expose size, fill or other constructor inputs separately.

Template slots target only M3-permitted complete root inputs/parameters. A whole-style slot and separate field slots require distinct exposed parameters; overlapping mutation targets and existing explicit overrides retain M3’s save-time refusal. Required/default policy and readiness gates remain unchanged.

Selection anchors extend M3 provenance with `{textDigest, layoutFingerprint, byteRange, unitKind}`. These are derived inspection anchors, not new canonical mutable glyph IDs. Mutations still target root parameters or explicit local-graph ownership.

Any text edit invalidates old range anchors; reject stale anchors instead of guessing correspondence. Stable node/parameter anchors survive text replacement. Nested editing uses M3 detach/path-copy and only repins the intended instance. Upgrade remains three-way and atomic.

GUI and MCP expose identical typed controls, resolved value provenance, effective font list, boundary/order visualization and located errors. GUI character indices require validated UTF-8/grapheme conversion. Module font errors must not reuse legacy copy promising system fallback.

Canonical-valid missing-font instances remain editable/saveable with readiness diagnostics. Bind batches may partially repair resources; exact preview/export and template instantiation require final readiness. History, replay, permission checks and package closure include effective, default and reset-reachable styles/fonts.

## Alternatives

- **Preset/effect IDs:** simpler UI, but prevent independent generic composition.
- **Per-character image slices:** inexpensive, but corrupt ligatures, joining and overlapping ink.
- **CSS-like cascade:** expressive, but creates competing override and slot authority.

Choose typed values and retained shaped glyph geometry. The trade-off is deliberately limited first-release typography rather than misleading universal support.

## Three causal chains

1. Independent character shaping loses context → shape once, retain atomic glyph groups → joining/ligatures survive motion. **Falsifier:** at fully revealed zero displacement, glyph IDs or positions differ from static output.
2. Hidden style inheritance obscures ownership → explicit typed bindings and existing precedence → predictable reset/upgrade/slots. **Falsifier:** template fill changes a value protected by an explicit override.
3. Font names and stale ranges drift → pinned bytes plus fingerprinted anchors → reproducible output and safe editing. **Falsifier:** replacing an original file changes prepared output, or an old range edits newly inserted text.

## English requirements and acceptance scenarios

**R1 — Generic authoring SHALL remain sufficient.**  
Given an empty draft, an agent constructs and publishes:

- **Editorial lower-third:** pinned style compound, two static bilingual text blocks, rectangle backing and isolated group opacity.
- **Kinetic poster:** the same style compound with overridden size/fill, cluster rise-in motion driven by modulePhase, rotated placement and shape mask.

Both are nested in another compound, instantiated, detached and package-round-tripped without recipe IDs or flattened authority.

**R2 — Unicode boundaries SHALL be explicit.**

| Fixture | Required observation |
|---|---|
| `office AV` | Ligature atomicity and kerning preserved; `liga=false` produces a distinct layout identity. |
| `é` versus `é` | Separate source digests; decomposed mark remains attached. |
| `السَّلَام 2026` | Contextual joining/marks preserved; logical and visual stagger distinguishable. |
| `שלום (ABC) 12` | Bidi punctuation and numeric order match static layout. |
| `क्षि नमस्ते` | Conjunct and dependent vowel never split by motion. |
| `繁體中文、日本語。` | Unicode line breaks and explicit fallback; no whitespace-only word assumption. |
| `👩🏽‍💻` | Atomic supported monochrome sequence, or located refusal; never fragmented fallback. |
| Thai/vertical request | Explicit unsupported capability, not approximate success. |

**R3 — Temporal and lifecycle invariants SHALL survive.**  
Nested nonlinear retiming must move text, masks and media under the same resolved module clock. Undo/reopen preserve pins and layout. Stale anchors, revoked permissions, cancellation, overflow budgets and unsupported glyphs must fail without partial publication.

## Implementation tasks

- [ ] Freeze capability/type schemas and predecessor compatibility matrix.
- [ ] Add generic style constructors, parameter constraints and publication tests.
- [ ] Implement immutable font/axis/feature validation and rights closure.
- [ ] Implement bounded contextual shaping and Unicode mapping.
- [ ] Implement static layout and cluster-safe unit extraction.
- [ ] Implement native Picture painting and modulePhase motion.
- [ ] Integrate cache identity, admission, cancellation and pins.
- [ ] Add anchored inspector/MCP editing, diagnostics and localized copy.
- [ ] Verify override/reset/upgrade/detach/history behavior.
- [ ] Verify template slots, required features and package round trips.
- [ ] Add multilingual, clock, alpha and failure-injection acceptance tests.
- [ ] Gate apply on M3 archive and owner handoffs.

## Exact predecessor impact and evidence

No M1 node-v1, M2 text.basic/profile/clock, M3 instance schema or slot-target semantics change. New types require explicit registry capability negotiation and whole refusal by unsupported readers. If existing registry serialization cannot add these identifiers, propose a separately reviewed registry-format extension before implementation—not an implicit v1 change.

Source inspection found contextual shaping in `Setter::set`, but collapsed outline paths and WordRect output are insufficient for glyph motion. Host Titles loads system/path fonts; legacy inspector uses frame fractions; RevealMap provides rectangles, not cluster identity. These remain legacy paths. No tests or builds were run.

### Critical Files for Implementation

- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-text/src/lib.rs — Contextual shaping, glyph retention and bounded layout.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/titles.rs — Separate strict module font/cache execution from legacy titles.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat/src/studio/text.rs — Typed editing and font-selection integration.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat/ui/inspector/text-panel.slint — Source-aware controls and diagnostics.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/templates.rs — Preserve M3 slot semantics and transitive style/font packaging.
