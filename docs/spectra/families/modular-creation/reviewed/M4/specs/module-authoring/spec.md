## Purpose

Expose reusable typography and source-aware edits through existing generic authoring and M3 lifecycle authority.

## ADDED Requirements

### Requirement: Source-aware typed typography editing
GUI/MCP SHALL expose the same typed schemas, constraints, resolved font identity, logical/visual unit ranges and located errors. Definition default, instance binding and explicit override precedence SHALL remain unchanged. Template slots SHALL target only M3-permitted complete root inputs/parameters; overlap and explicit-override conflicts SHALL retain existing refusal semantics. Derived glyph/layout IDs SHALL not become writable canonical objects.

Text edits SHALL be complete TextContent binding replacements or explicit local graph edits through M3. Range anchors SHALL include text digest, layout identity with resolvedLayoutDigest and validated UTF-8 ranges in addition to existing instance/node/base revision identity. Changed text/font/layout SHALL invalidate stale unit anchors rather than guess relocation. UI index encodings SHALL be explicitly converted and checked. Existing grants, busy gates, history, retry/receipt and repair semantics SHALL remain in force.

#### Scenario: Stale selection after text replacement
- **WHEN** an edit uses a range anchor from before a text or font change
- **THEN** it SHALL conflict without modifying newly inserted text or an unrelated instance

#### Scenario: Font repair and exact readiness
- **WHEN** a known font is unavailable
- **THEN** canonical save and authorized binding repair SHALL remain possible, while exact output SHALL refuse and the UI SHALL not promise system fallback

#### Scenario: Generic authoring to instance
- **WHEN** one agent constructs, exposes, publishes, packages, reopens, instantiates and detaches a typography/style graph
- **THEN** the complete editable structure, source identities and permissions SHALL remain, without requiring a recipe-specific API or multi-agent executor
