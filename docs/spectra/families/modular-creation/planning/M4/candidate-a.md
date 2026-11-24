# M4 — creation-typography-style: Independent Plan A

## Why / What

Deliver reusable typography and style primitives, not privileged title recipes. Shape complete textual context before assigning motion; retain Unicode identities and immutable font dependencies throughout generic authoring, publication, instances and rendering.

Existing implementation provides useful foundations, not the required contract:

- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-text/src/lib.rs:1105–1340` performs bidi ordering and Rustybuzz shaping, but aggregates outlines by look and exposes word rectangles rather than persistent glyph/cluster identities.
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/titles.rs:480–700` loads fonts by path, hashes family/path and builds rectangle reveal maps. None establishes immutable typography identity.
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat/ui/inspector/text-panel.slint:25–55` mixes frame-relative legacy styles with byte-based selection callbacks; M4 needs separate typed controls.
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat/locales/en.json:969` explicitly describes system fallback. That remains legacy-only.

## Owns / References / Non-goals / Impact

**Owns:** creation-typography; only typography/style extensions of creation-modules, composition-evaluation and module-authoring.

**References:** reviewed M1 immutable graph/registry/resources; M2-wide v3 Picture, clocks, admission and artifacts; M3 instances, anchors, history and template slots; existing Text APIs, keyframes, preview/export and document-authority.

**Non-goals:** executor, network fonts, generation, arbitrary shaders, legacy Text migration, animated metrics, autofit, vertical writing, automatic text-anchor repair.

**Exact predecessor impact:** append new node/type descriptors and typography runtime fingerprint; preserve M1 node-v1, `text.basic`, M2 `sdr-rgba-module-time-v3`, Time128/wire2 and M3 moduleState schema2. New descriptors must use the registry’s extension mechanism; if its closed type vocabulary cannot accommodate them, require an explicit M1 schema amendment before implementation. No implicit v1 reinterpretation. M3 slots target exposed complete typed values, never private glyph records.

Apply remains blocked on M3 archive, owner handoffs and compatibility gates.

## Design

### 1. Static shaping and identity

Introduce immutable `TextLayout<S>` as derived, non-authoritative prepared data:

```text
layoutDigest, textDigest, qualifiedOccurrence, surface:S
paragraphs[{utf8Range, baseLevel}]
graphemes[{utf8Range}]
runs[{utf8Range, script, language, bidiLevel, fontRef}]
clusters[{utf8Ranges, graphemeIds, glyphIds}]
glyphs[{runId, glyphId, clusterId, advance, offset, inkBounds}]
lines[{logicalRanges, visualRunOrder, baseline}]
```

IDs are layout-scoped, not durable authoring addresses. Glyph IDs are meaningful only with their exact face/variation. Logical text offsets, visual order and glyph order remain separate. Preserve input bytes; never normalize NFC/NFD silently.

Pipeline: validate text → Unicode segmentation and paragraph bidi → script/language/font itemization → contextual shaping → bounded line-break measurement → final line shaping/bidi ordering → glyph geometry → motion. Whole-text shaping means retaining paragraph/run context, not forcing incompatible scripts or faces into one shaping call. Never shape animation units separately.

Fallback selects the first pinned face that shapes an entire supported script run without missing required glyphs. If no face covers it, refuse with its range; do not split joining sequences merely to maximize coverage. Paint-only changes never create shaping boundaries.

### 2. Concrete descriptors

All new descriptors are `@1`, closed-schema, with static-required metadata and range-subset checks.

| Descriptor | Ports and semantics |
|---|---|
| `style.paint` | `fill:Color=white`, `opacity:Scalar(unitless)=1`, range `[0,1]` → `PaintStyle`; both sample-dependent permitted |
| `style.typography` | Required ordered nonempty `FontRef[]`; size `48px`, range `[1,512]`; lineHeight `1.2`, range `[0.5,4]`; language `"und"`; direction `auto|ltr|rtl=auto`; features/axes below → static `TypographyStyle` |
| `style.paintPatch` | Optional typed fill/opacity fields → `PaintPatch`; absence means inherit |
| `style.paintMerge` | `base:PaintStyle`, bounded ordered `PaintPatch[]` → `PaintStyle`; last present field wins, no deep merge or string properties |
| `text.layout` | UTF-8 content, TypographyStyle, `SurfaceRef<S>`, box x/y px, positive w/h px; align `left|center|right=left`; overflow `wrap|clip|error=error` → static `TextLayout<S>` |
| `text.units` | Layout, unit `cluster|grapheme|word|line=cluster`, order `logical|visual=logical` → static `UnitSet<layoutDigest>` |
| `text.motion` | Layout, matching UnitSet, explicit resolved modulePhase, delay fraction `[0,1]=0`, span fraction `(0,1]=1`, endpoint transforms, PaintStyle → `Picture<S>` |

Motion endpoint transforms: translation x/y `[-8192,8192]px`, rotation `[-360,360]deg`, scale x/y `[0,8]`, alpha `[0,1]`; defaults identity. For unit ordinal `i`, `q=clamp((modulePhase−i×delay)/span,0,1)`; interpolate endpoints linearly. Pivot is the unit’s static advance-box center. Preserve original visual glyph compositing order even when motion scheduling uses logical order. No implicit visibility, retiming or timeline-fraction conversion.

A grapheme/word selection intersecting only part of a shaping cluster returns `unitBoundaryConflict`; no silent expansion. Cluster mode groups every glyph of that cluster. Word segmentation uses pinned Unicode rules, not whitespace splitting; words crossing lines become identified line fragments. Whitespace participates in ordering but paints nothing.

### 3. Font/layout policy

Initial support: local immutable OpenType/TrueType outline fonts and collection faces; static `wght`/`wdth` axes within font-declared bounds, maximum two axes. Reject unsupported axes, synthetic bold/italic, bitmap/SVG/COLR glyph painting and malformed tables. Features: `kern`, `liga`, `clig` booleans, default enabled; required script shaping features remain enabled.

Pin parser, shaper, Unicode bidi/grapheme/word/line-break data and rasterizer versions. Support horizontal Latin, Arabic, Hebrew, Devanagari, Han, Hiragana and Katakana through explicit conformance fixtures; other scripts return located unsupported until qualified.

Overflow inherits M2’s meanings: wrap allows soft breaks but rejects remaining ink/layout overflow; clip keeps hard lines and clips; error refuses overflow. No autogrowth. Motion clips to the declared box, then fixed surface.

All metrics, text, fonts, axes and layout styles are static per preparation. Paint and transforms may vary per sample. Layout edits produce new layout identities; stale range/unit selections fail rather than drifting.

### 4. Composition, authoring and authority

Expose style constructors, typed patches and compound outputs through M1 generic create/connect/expose/publish operations. A palette compound can drive rectangle fill and text paint; typography remains a separate static value. Type mismatches and dynamic-to-static connections fail structurally.

Resolution order remains definition default → instance binding → explicit override. Style merging is explicit graph computation, not another hidden precedence layer. Template slots bind exposed complete styles; M3 rejects conflicting explicit overrides and overlapping targets.

GUI/MCP expose byte ranges plus grapheme-readable selections, resolved faces, logical/visual order, cluster conflicts, overflow and unsupported features. Diagnostics include instance/call/node/port and layout fingerprint, never private locators. UI language does not determine content language.

Replacement text is a bounded whole-value binding edit. Existing range-based controls require the old text/layout digest; invalidated controls are reported before atomic commit. Canonical-valid missing-font instances remain repairable through M3 bindBatch; exact output requires readiness.

Font provenance includes immutable bytes, face/axes and declared license/source. Publication and packaging recheck every dependency’s redistribution rights, including defaults/reset resources. No family-name substitution, downloads or permission expansion.

### 5. Resource, cache and cancellation contract

Initial limits: 64 KiB text, 16,384 graphemes, 32,768 glyphs, 256 lines, eight fonts, 256 motion units and 32 style patches; stricter inherited limits also apply. Bound candidate line measurements, total shaped input work, outline complexity and raster bytes. Exceeding a limit refuses rather than truncates.

Layout cache keys include effective static bindings, text bytes, ordered font pins, axes/features, Unicode/shaper versions, box and qualified occurrence. Pixel keys additionally include paint, motion, resolved module sample and M2 context. ACL checks remain independent of cache hits.

Reserve CPU/memory/GPU work through M2 admission. Cancel stops scheduling and delivery; permits/pins survive until actual work/fences finish. Reuse immutable publications, receipt replay and M3 history pins without introducing a second authority.

## Alternatives and causal falsifiers

1. **Independent character rendering** loses joining/ligatures → retain contextual glyph layout → falsified if zero-motion output differs from static shaped output.
2. **WordRect reveal masks** lack glyph ownership and bidi identity → layout-bound unit sets → falsified if an `ffi` ligature or combining sequence can be partially moved without refusal.
3. **Family/path cache identity** permits machine-dependent output → immutable font closure plus versioned layout keys → falsified if changing the original font path alters a prepared result.

## English requirements and acceptance scenarios

The system **SHALL** preserve complete contextual shaping before motion, reject ambiguous unit boundaries, and expose all supported construction through generic authoring.

| Input/scenario | Required observation |
|---|---|
| `office AV`, ligatures enabled | Whole-run kerning retained; selecting one grapheme inside `ffi` refuses |
| `é` versus `e\u0301` | Distinct content digests; combining sequence moves together |
| Arabic `لا سلام` | Joining preserved; logical scheduling differs explicitly from visual scheduling |
| `שלום 123 (ABC)` | Correct bidi levels/order; numbers do not inherit naïve RTL reversal |
| Devanagari `क्षि` | Reordered marks remain owned by their shaping cluster |
| `中文、日本語かな` | Pinned CJK fallback and Unicode wrapping; oversized line refuses |
| `👩🏽‍💻 🇹🇼` | Grapheme boundaries preserved; unsupported color glyph rendering fails explicitly |
| Empty text, newlines, whitespace | Deterministic layout/order; transparent rendering without fabricated glyphs |

**WHEN** identical contextual samples are previewed and exported, **THEN** glyph identities and pre-encoding output SHALL satisfy M2 parity.

**WHEN** text or font repair invalidates unit anchors, **THEN** stale edits SHALL fail atomically with actionable diagnostics.

**WHEN** publication succeeds but instance installation fails, **THEN** its original artifact/ACL/receipt SHALL remain unchanged.

Two generic examples:

- **Editorial card:** shared palette → rectangle background + centered CJK headline; line units rise 24px while fading in.
- **Multilingual kinetic strip:** pinned Arabic/Latin layout → logical cluster stagger with rotation/scale; explicit shape-mask, then isolated group opacity. No recipe-specific node or tool.

## Proposed tasks

- [ ] Confirm owner handoffs and registry extension compatibility.
- [ ] Specify closed descriptors, units, defaults and constraint propagation.
- [ ] Implement immutable-font-only shaping adapter.
- [ ] Add segmentation, bidi and glyph/cluster provenance.
- [ ] Implement bounded layout and overflow.
- [ ] Implement unit-boundary validation and motion.
- [ ] Add style constructors, patches and composition.
- [ ] Extend generic schema discovery and authoring.
- [ ] Integrate M3 anchors, repair, overrides and history.
- [ ] Integrate localized GUI diagnostics and typed controls.
- [ ] Implement cache/admission/cancellation accounting.
- [ ] Add multilingual, package-rights, replay, parity and legacy-regression fixtures.

Planning only; no edits, builds or tests performed.

### Critical Files for Implementation
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-text/src/lib.rs — Contextual shaping and glyph provenance.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/titles.rs — Separate strict module typography from legacy title caching.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat/src/studio/text.rs — Typed editing and font-selection integration.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/templates.rs — Verify strict closure packaging rather than legacy path copying.
