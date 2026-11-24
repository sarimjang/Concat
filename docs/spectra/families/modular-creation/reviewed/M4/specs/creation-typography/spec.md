## Purpose

Provide bounded, pinned-font contextual typography and safe text-unit motion as generic module building blocks rather than fixed title recipes.

## ADDED Requirements

### Requirement: Contextual shaping and explicit text identity
The system SHALL implement typography-profile-v1.md, preserving original UTF-8 bytes and contextual shaping before motion. Graphemes, shaping clusters, glyph IDs, logical ranges and visual order SHALL remain distinct. Required fallback SHALL use only pinned faces covering the declared contextual run; missing glyphs or unsupported presentation SHALL fail with located diagnostics, not system substitution or per-character reshaping.

#### Scenario: Ligature and combining sequence
- **WHEN** office contains an ffi ligature or decomposed e plus acute is shaped
- **THEN** inseparable glyph ownership SHALL remain intact and a partial atom request SHALL refuse; composed and decomposed input digests SHALL remain distinct

#### Scenario: Bidi and joining context
- **WHEN** Arabic لا سلام, Hebrew שלום 123 (ABC), or Devanagari क्षि is laid out
- **THEN** contextual forms/marks and logical versus visual ordering SHALL be preserved; unsupported finer joining-run motion SHALL refuse instead of fragmenting text

#### Scenario: Forced line versus paragraph separator
- **WHEN** RTL text is followed by U+2028 and neutral text
- **THEN** paragraph bidi context and paragraph-level script assignments SHALL persist across the forced line; no candidate SHALL cross that mandatory break, including in clip/error modes. U+2029 SHALL instead start a new paragraph whose neutral auto base is LTR

#### Scenario: Controls and discretionary text
- **WHEN** tab, soft hyphen or an unsupported emoji tag sequence is requested
- **THEN** the profile SHALL return its declared located refusal rather than silently discard the character; supported control-only ranges SHALL retain mappings without fabricated motion units

#### Scenario: Proof probes are not content admission
- **WHEN** removing an emoji component produces an unqualified counterfactual sequence
- **THEN** the proof path SHALL bypass only sequence-class admission and actually compare ordered glyph selection under the same face/context; probe failure SHALL refuse the original request rather than count as evidence

#### Scenario: Spacing and source-only mapping
- **WHEN** layout contains advance-only whitespace and control-only ranges
- **THEN** the former SHALL have deterministic visual-span ownership/order without fabricated paint glyphs, while the latter SHALL have mappings but no unit ordinal

### Requirement: Typed layout and generic unit modifiers
New descriptor signatures, constraints, static requirements and the bounded modifier-body registry SHALL match typography-profile-v1.md. Units SHALL retain layout-qualified identity and safe contiguous visual ownership. text.mapUnits SHALL expose index and phase to a pinned generic modifier compound; it SHALL not hardcode a title recipe or silently change media time. Painting SHALL keep visual glyph order and apply each unit opacity once after its glyph group is composed. Injection IDs SHALL be distinct declared parameters reserved from ordinary bindings; complete domains, static dependencies and empty-set validation SHALL follow the profile. Both Curve versions in modifier closures SHALL explicitly wire phase, without changing their frozen default semantics.

#### Scenario: Identity motion
- **WHEN** all unit transforms are identity and opacity is one
- **THEN** the output SHALL match the static new typography pipeline under the same backend, regardless of logical scheduling order

#### Scenario: Generic recomposition
- **WHEN** an agent builds an editorial card and a kinetic strip from empty drafts using the same style compound, numeric modifier bodies and existing mask/composite nodes
- **THEN** both SHALL publish, nest and reopen without a privileged recipe ID or flattened canonical authority

#### Scenario: Injection collision and empty units
- **WHEN** caller bindings collide with an injected ID, a phase domain exceeds the body declaration, or sample-dependent phase reaches static Curve keys
- **THEN** preparation SHALL refuse even if the UnitSet is empty; no body SHALL execute for an empty set

### Requirement: Versioned layout geometry and paint sequence
Baseline, hhea metric selection, fallback aggregation, empty lines, pitch, alignment hull and unit advance boxes SHALL follow typography-metrics-v1 in the profile. Glyph-local stroke then fill SHALL execute in final visual order with fixed stroke geometry and matching static/motion raster conventions. Identity parity SHALL use the declared M2 same-backend tolerance, not an unqualified bit-identity claim.

#### Scenario: Mixed metrics and empty line
- **GIVEN** font size 10, lineHeight 1.2, and used faces with scaled ascent/descent (8,2) and (11,4)
- **WHEN** the first line uses both and the next line is empty with the first face as primary
- **THEN** first baseline SHALL be box.y+11, next baseline box.y+23, and the empty line SHALL use metrics (8,2), not an arbitrary glyph-height estimate

### Requirement: Strict fonts and bounded layout policy
Fonts, axes, features, script/presentation support and overflow SHALL follow the declared profile. Shaping and outline extraction SHALL use identical pinned face/axis selections. Layout/paint metrics SHALL remain static per preparation; no hidden autofit, dynamic reflow, normalization or font download SHALL occur. Stroke overflow SHALL be validated separately without reflowing layout. Each candidate final line SHALL resolve its own ordered pinned fallback before measurement; provisional paragraph coverage failure SHALL not suppress a valid shorter-line candidate. All face/candidate/emoji-proof attempts SHALL share work limits.

#### Scenario: CJK wrapping and painted overflow
- **WHEN** pinned CJK text wraps or a static stroke expands ink beyond its box
- **THEN** Unicode breaks and wrap/clip/error rules SHALL determine success or located overflow without truncating content silently

#### Scenario: Unsupported presentation
- **WHEN** a requested emoji sequence, variable mechanism, color glyph or missing font cannot satisfy the declared profile
- **THEN** exact output SHALL refuse without dropping selectors, substituting component glyphs or asking the system for another font
