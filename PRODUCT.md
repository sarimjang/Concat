# Product

## Register

product

## Users

Concat serves people editing videos, tutorials, screen recordings and podcast clips locally. The current caption-review feature serves an editor checking automatically transcribed captions while working on the timeline and text inspector.

## Product Purpose

A local, native video editor with timeline editing, captions and export. Caption-review hints help the editor decide what to listen to again; they do not decide whether text is correct.

## Brand Personality

For caption-review hints, the user's confirmed direction is subdued, clear and nonblocking. Preserve the existing editor identity rather than introduce a new visual language.

## Anti-references

For this feature: no alarming error treatment for uncertain recognition, no confidence-as-accuracy claims, no blocking dialogs, no redesign of the editor, and no warning graphics in exported videos.

## Design Principles

- Reuse existing Slint components, theme tokens and localized strings.
- Keep the timeline and inspector consistent about the same caption.
- Preserve selection, dragging and trimming behavior.
- Keep speech data and processing local; do not require a new download for review hints.
- Treat absent confidence as unknown, never as a guarantee of accuracy.

## Accessibility & Inclusion

The approved feature contract requires readable explanatory text in the inspector and a warning glyph rather than color alone. Preserve existing keyboard and editing interactions. This document does not assert a product-wide WCAG conformance level.

## Sources and Scope

Project purpose and audience: README.md, About and Highlights. Caption-specific direction: user decisions recorded in concat-ps4 and docs/spectra/changes/caption-confidence-warning/. Existing UI conventions: src/crates/concat/ui/theme/theme.slint, icons.slint and primitives/tooltip.slint. This is a minimal context document, not a new product-wide branding policy.
