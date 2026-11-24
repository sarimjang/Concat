## Purpose

Extend the trusted module registry with explicit typography/style value types while retaining immutable graph, publication and dependency semantics.

## ADDED Requirements

### Requirement: Generic typed style and font closure
Typography nodes and style outputs SHALL be ordinary trusted registry extensions, discoverable and constructible with the existing generic operations. Existing node-v1 schemas and Project requiredFeatures SHALL not be reinterpreted or expanded implicitly. Styles SHALL be complete typed replacements or explicit field extraction, not a floating stylesheet/cascade. Registry resource traversal SHALL include every FontRef in effective/default/reset/disconnected data, including unused fallback entries; publication/package commit SHALL revalidate target-audience rights for the complete closure.

#### Scenario: Shared paint value
- **WHEN** a published PaintStyle fill is extracted and connected to an existing rectangle fill
- **THEN** type/unit checks SHALL apply without implicit property coercion, and a field with incompatible type SHALL fail

#### Scenario: Package depends on a private fallback face
- **WHEN** an unused fallback font or reset/default face lacks redistribution permission for the target audience
- **THEN** publication/packaging SHALL refuse rather than omit the dependency or widen its ACL

#### Scenario: Unsupported registry reader
- **WHEN** a reader lacks a required typography node/type descriptor
- **THEN** it SHALL refuse the complete canonical graph rather than partially save it as opaque extra data
