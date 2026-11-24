# M4 Plan C — Pinned typography and composable style

## Why / What

Existing typography is useful but unsuitable as an exact module contract: host titles discover system fonts, cache legacy style renderings, and may omit failed titles. `WordRect`/`RevealMap` describes rectangular reveal coverage, not independently transformable glyph ownership.

Introduce immutable typed typography/style values, contextual layout, safe text-unit selection and modulePhase-driven motion. One agent can construct, expose, publish and recombine these through generic authoring; recipes remain examples.

## Owns / References / Non-goals / Impact

**Owns:** creation-typography; typography/style extensions only to creation-modules, composition-evaluation and module-authoring.

**References:** document-authority, templates, preview-rendering, export-pipeline, keyframes, clip-mask and mcp-tool-surface.

**Non-goals:** system substitution, network/font generation, arbitrary shaders, animated font metrics, autofit, automatic case conversion, vertical writing, dictionary hyphenation, legacy Text migration or M5 execution.

**Impact:** new strict descriptors, pinned-font preparation, layout/motion evaluator, generic controls, diagnostics and closure traversal. Existing Text APIs and tolerant legacy rendering remain unchanged.

## Concrete design

### Typed authoring surface

All descriptors are explicitly versioned `@1`; unknown fields fail. `P` denotes the disclosed profile surface-dimension limit. Numbers are finite; coordinates use composition-surface logical pixels.

| Descriptor | Inputs → output; defaults and constraints |
|---|---|
| `text.content` | UTF-8 string → `TextContent`; required, unchanged bytes, maximum 16 KiB |
| `style.type` | Nonempty ordered `FontRef[]`, size, lineHeight, language, direction, features → `TypeStyle`; size=48 px, `(0,P]`; lineHeight=1.2, `[0.5,4]`; language=`und`; direction=`auto|ltr|rtl` |
| `style.paint` | Fill Color → `PaintStyle`; white default. Stroke width=0 px, `[0,64]`, stroke Color black; no shadow initially |
| `text.layout` | TextContent, TypeStyle, SurfaceRef, box, align, overflow → `TextLayout<surface>`; box required, positive dimensions≤P; align=`start|center|end`, default start; overflow required |
| `text.units` | Layout, kind, order, boundaryPolicy → `UnitSet<layoutDigest>`; kind=`cluster|grapheme|word|line`; order=`logical|visual`, default logical; boundaryPolicy=`merge|error`, default error |
| `text.motion` | UnitSet, phase, delay, translation curves, rotation curve, opacity curve → `UnitMotion<layoutDigest>`; phase defaults resolved modulePhase; delay=0, `[0,1]` fraction per unit; translations±P px, rotation±360 deg, opacity `[0,1]`; identity defaults |
| `text.paint` | Layout, PaintStyle, optional matching UnitMotion → Picture on the original surface; incompatible layout identity rejected |
| `style.field` | Typed style plus enumerated field selector → exact field type; enables reuse of a paint color in ordinary shapes |

TypeStyle, content, box, alignment, font selection and unit topology are static-required. Paint colors and motion values may vary per sample without changing layout. Scalar curves consume explicit per-unit phase `modulePhase − ordinal×delay`, retaining M2 hold behavior. No absolute timeline fraction is introduced.

Style values are closed records, not CSS maps or inheritance. Bindings replace complete typed values; field-level customization uses explicit construction nodes. Precedence remains **definition default → instance binding → explicit override**. Parameter ranges must satisfy every consumer constraint.

M3 slots target complete exposed root inputs/parameters only. An explicit override overlapping a slot remains a save-time conflict.

### Font bytes, faces, axes and rights

Use M1 immutable ingested bytes, digest and collection face index—not family names or live paths. Initially admit TrueType-outline SFNT/TTC, including supported `gvar` variable faces. Reject CFF/CFF2, SVG, bitmap and color-font rendering until separately implemented.

Axis coordinates are static, unique sorted tags, explicitly materialized defaults, finite and within font-declared ranges. Unknown axes, unsupported variation tables and implicit optical sizing fail. The same coordinates reach shaping and outline extraction.

Optional features are a bounded closed set: `kern`, `liga`, `clig`, `calt`, boolean, defaults enabled. Required script shaping remains enabled. Unsupported requested behavior fails rather than silently ignoring it.

Maximum eight fallback faces and sixteen axes per face. Resolve the complete contextual script run against the first ordered face that can shape it without missing glyphs; punctuation attaches by a versioned rule. Do not split a joining run into per-codepoint fallback fragments. Refuse when no single candidate supports the run.

Provenance declarations and license metadata remain inspectable evidence, not legal certification. Read/use authorization does not imply package/redistribution authorization. Check target-audience rights for every reachable font, including unused fallback faces and reset/default values, at validation and commit. No hidden audience expansion or subsetting.

### Unicode, layout and ownership

Pin Unicode segmentation/bidi/line-break data and shaper versions. Compute paragraph bidi, script/language runs and contextual shaping before deriving animation groups. Wrapping may reshape complete final line runs with correct context; never shape each animated letter independently.

Retain mappings among UTF-8 ranges, extended graphemes, shaping clusters, glyph IDs, bidi levels and visual positions. Motion groups are unions of intersecting graphemes and shaping clusters. A ligature crossing requested units either merges them explicitly or produces `inseparableTextUnits`.

Preserving Arabic glyph selection does **not** preserve joined appearance after separating glyphs. Initial Arabic/Indic motion therefore merges to contextual runs, or refuses finer selection under `error`. Logical ordering follows source ranges; visual ordering follows resolved line/run positions. Overlapping ink is not assigned by rectangles.

Reuse M2’s exact overflow meanings: wrap fails on remaining width/height overflow; clip performs no soft wrapping; error refuses overflow without soft wrapping. No autogrow.

Text edits replace whole TextContent bindings atomically. Source anchors include M3 instance/call/node identity, content digest and byte range; changed text invalidates old unit anchors rather than guessing relocation.

### Determinism, admission and cancellation

Separate caches:

- **Layout:** exact content, effective TypeStyle, ordered font identities/axes/features, language/direction, box/overflow/alignment, Unicode/shaper/layout versions.
- **Raster/composition:** layout digest plus paint, motion, qualified occurrence, resolved sample/clock context, surface, profile, raster implementation and backend.

Cached provenance is rebound to the current qualified invocation; cached bytes never confer read authority. Cache hits still undergo current authorization and memory admission.

Use deterministic CPU outline rasterization into M2-compatible working Pictures, followed by existing isolated composition. Pin the raster implementation and GPU backend during preparation; unsupported backend combinations refuse before execution. Do not promise cross-backend bit identity.

Reserve font/parser memory, layout bytes, glyph paths, raster surfaces and CPU/GPU slots separately. Initial maxima: 64 MiB/font, 256 MiB total pinned fonts/request, 4,096 glyphs/layout, 256 lines; additionally bound font-table traversal, shaping work and outline complexity.

Check cancellation between parsing tables, shaping runs, line candidates and raster tiles. Bound whole-string wrapping work rather than assuming linear behavior. Noninterruptible library calls retain permits and pins until completion; cancellation promises suppression of publication/delivery, not thread termination. Stale results cannot install caches or artifacts. GPU reservations remain until fences complete.

## Alternatives

- **Reuse Titles/RevealMap:** less implementation, but family discovery, omission-on-error and rectangular ownership violate exact typography.
- **Slice characters before shaping:** cheap animation, incorrect joining/ligatures; rejected.
- **Animate axes/reflow:** expressive but invalidates metrics and topology per sample; defer rather than hide unbounded layout costs.

## English requirements and scenarios

1. **The system SHALL preserve contextual shaping before unit motion.**  
   When `office` contains an `ffi` ligature, grapheme motion SHALL merge its inseparable units or return a located refusal; it SHALL not manufacture separately shaped letters.

2. **The system SHALL use only authorized immutable font identities.**  
   When the original font path changes after preparation, output SHALL remain based on pinned bytes. When redistribution permission is absent, publication SHALL fail without widening access.

3. **The system SHALL preserve canonical authoring and exact readiness separately.**  
   When a known font/backend is unavailable, saving and authorized structural repair SHALL remain possible; exact preview/export SHALL refuse with instance/node/font/range diagnostics.

4. **The system SHALL suppress cancelled or stale delivery without releasing active reservations prematurely.**  
   When cancellation races rasterization or publication, M2’s authority ordering SHALL determine the outcome; already committed work SHALL not be silently undone.

## Multilingual acceptance matrix

| Fixture | Required outcome |
|---|---|
| `office`, `AV` | Ligature ownership and kerning survive identity motion; feature changes invalidate layout |
| `é` versus `e\u0301` | Distinct canonical bytes; accent remains attached; no automatic normalization |
| `السَّلَام` | Correct contextual forms/marks; run motion supported, unsafe finer motion refused/merged |
| `אבג 123 (ABC)` with isolates | Stable bidi ordering; logical/visual stagger visibly differ without lost characters |
| `क्षि` | Conjunct/pre-base vowel preserved; unsafe segmentation refused |
| `繁體中文、日本語。` | Pinned-face coverage and deterministic legal wrapping; height overflow diagnosed |
| `👩🏽‍💻`, `✈️` | Located refusal for unsupported emoji/color/variation presentation; no component substitution |
| Missing glyph, invalid face/axis | Exact refusal, never system fallback or `.notdef` success |
| Excess combining marks, deep bidi controls, malformed tables | Bounded failure; no panic, uncontrolled allocation or late cancelled delivery |

Cold/warm and shuffled sample evaluation must agree within the pinned backend’s declared tolerance.

## Two generic compositions

- **Editorial bilingual card:** publish a TypeStyle/PaintStyle compound; compose static Chinese heading, Latin subtitle, rectangle rule and background; stagger complete lines upward with opacity.
- **Arabic announcement:** reuse the paint color through `style.field`, assemble a contrasting geometric frame and Arabic contextual-run layout; rotate/translate the whole shaped run while applying isolated group opacity.

Both must be built from blank drafts through generic add/connect/expose/bind/publish, nested again, packaged and reopened without recipe identifiers.

## Three causal chains and falsifiers

1. Live font identity → immutable bytes/face/axes → replay stability. **Falsifier:** replacing a source path changes prepared output.
2. Character slicing → contextual layout plus ownership unions → intact clusters. **Falsifier:** identity motion changes glyph IDs, advances or marks.
3. Early permit release → draining reservations → bounded cancellation load. **Falsifier:** cancel storms exceed admitted memory/work or publish late artifacts.

## Predecessor impact and implementation proposals

Preserve M1 node-v1 schemas, M2 `text.basic`, Time128/wire2/profile-v3 and M3 lifecycle semantics. **Explicit extension required:** new value-type discriminants and required feature `creation-typography-v1` extend M1/M3 closed schemas. Require owner-approved compatibility handoff, old-reader whole-refusal and closure traversal tests; do not silently reinterpret existing v1 values.

- [ ] Approve typed-value/required-feature extension and archive gates.
- [ ] Specify descriptors, bounds and generic schemas.
- [ ] Implement pinned-font validation and rights traversal.
- [ ] Implement contextual layout and mappings.
- [ ] Implement safe units and motion.
- [ ] Integrate raster/backend preparation and isolated Picture output.
- [ ] Implement caches, admission and cancellation barriers.
- [ ] Add GUI/MCP typed controls, localized diagnostics and atomic repair.
- [ ] Verify history, upgrade, slots, packaging and replay.
- [ ] Add multilingual/adversarial fixtures and both generic compositions.
- [ ] Run compatibility, tool-budget and owner conformance gates.

Apply requires M3 archive and all owner/compatibility gates. No implementation or tests were run.

### Critical Files for Implementation
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-text/src/lib.rs — `Setter::set` contextual shaping and glyph mappings.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/titles.rs — keep strict module rendering separate from legacy cache/omission behavior.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/model.rs — existing TextStyle/CustomFont compatibility boundary.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat/src/studio/text.rs — font selection and typed authoring integration.
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/templates.rs — preserve legacy packaging while consuming strict module closure rules.
