# creation-typography — Candidate Specification

Unregistered draft; no capability ownership or implementation authorization.

## Purpose
Compose editable text, layout, style and motion without treating style as a fixed template list or breaking text shaping.

## ADDED Requirements

### Requirement: Independent content layout style and motion
The system SHALL retain separate editable content, declared layout/overflow rules, style/font-role bindings and motion selectors. Changing content, aspect or duration SHALL re-evaluate the supported dependencies while preserving valid explicit overrides.

#### Scenario: Long bilingual replacement
- **WHEN** a short Chinese/English heading is replaced with a longer heading
- **THEN** layout SHALL follow its declared wrap/fit/clip/error policy rather than silently clipping under an unrelated default

### Requirement: Shaping-aware animation units
Fonts SHALL be resolved and text shaped before cluster/word motion is applied. Animation SHALL not split joined glyph clusters into independently rasterized Unicode code points. Existing WordRect/reveal data SHALL not be advertised as full cluster animation until that contract is implemented.

#### Scenario: Joined sequences
- **WHEN** text includes Arabic joining, ligatures and multi-code-point emoji
- **THEN** animation units SHALL preserve shaped-cluster identity and baseline/layout relationships

### Requirement: Versioned style packages
A style package SHALL use the same module/dependency and asset contracts as other compounds. Fonts, textures and decorative resources SHALL retain provenance and pinned identity. Image, narration and music generation SHALL remain separately authorized capabilities, not implicit effects of applying a style.

#### Scenario: Style references a missing watercolor asset
- **WHEN** a style's pinned texture cannot be resolved
- **THEN** the system SHALL diagnose the missing asset and SHALL NOT silently generate, download or substitute it
