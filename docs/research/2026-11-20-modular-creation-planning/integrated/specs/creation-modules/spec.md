# creation-modules — Candidate Specification

Unregistered draft; no capability ownership or implementation authorization.

## Purpose
Preserve composable, editable module definitions and instances rather than treating recipes as fixed product code or flattened media.

## ADDED Requirements

### Requirement: Canonical typed reusable definitions
The system SHALL preserve stable node/port identities, typed edges, explicit ordered outputs, exposed parameters and pinned compound dependencies. Published definitions SHALL be immutable and content-addressed. Compound outputs SHALL be usable through supported compatible interfaces just like primitive outputs. Cycles, type errors and unresolved references SHALL be rejected before publication.

#### Scenario: Previously unshipped composition
- **WHEN** an agent authors a supported composition absent from shipped examples, publishes it, and uses it inside another composition
- **THEN** the system SHALL preserve both graphs without requiring composition-specific product code

#### Scenario: Type mismatch
- **WHEN** an Audio value is connected to a shape-mask input
- **THEN** validation SHALL identify the incompatible edge and leave the submitted canonical draft unchanged

#### Scenario: Acyclic depth versus cycle
- **WHEN** a graph has a valid acyclic path exceeding the configured depth limit
- **THEN** validation SHALL report resourceLimit rather than incorrectly report a cycle

### Requirement: Pinned instances and explicit lifecycle
Instances SHALL retain definition digests, slot/parameter bindings, explicit overrides and stable source identities across save/reopen. Publishing a new version SHALL NOT update existing instances automatically. Explicit upgrade SHALL compare old definition, new definition and overrides, rejecting conflicts atomically. Detach SHALL preserve an editable project-local graph and its dependency closure.

#### Scenario: Removed overridden parameter
- **WHEN** an instance overrides headingColor and an upgrade removes that parameter
- **THEN** updateConflict SHALL leave the original version and override intact

#### Scenario: Independent detached instance
- **WHEN** one of two instances is detached and its internal layout changes
- **THEN** the other instance and published definition SHALL remain unchanged

#### Scenario: Derived cache removal
- **WHEN** all compiled/render caches are deleted and the project reopens
- **THEN** canonical graphs, bindings and overrides SHALL remain available for editing and recompilation

### Requirement: Explicit parameters and faithful bindings
Parameters SHALL declare types, units/spaces, ranges, defaults and target bindings. The effective value SHALL be selected from default, instance binding and explicit override in that order. Content, aspect or duration changes SHALL revalidate dependent layout and media availability without silently changing unsupported time mappings or discarding overrides.

#### Scenario: Duration exceeds supported media span
- **WHEN** a duration change requires an unsupported media retime or exceeds the declared source span
- **THEN** the change SHALL be refused with a binding/time-profile diagnostic rather than silently retiming or truncating the source

### Requirement: Portable authorized resources
Used definition closures SHALL travel with the project/package. Asset and font identities, provenance and packaging permissions SHALL be retained. Resolving or publishing resources SHALL obey caller read/write scopes; missing or unlicensed resources SHALL NOT trigger automatic network access.

#### Scenario: Pinned font unavailable
- **WHEN** exact export cannot resolve a pinned font and no accepted replacement binding exists
- **THEN** export SHALL fail with a font diagnostic instead of silently substituting

### Requirement: Strict canonical payload and safe packaging
Module canonical payload SHALL be validated as a whole, including known-node fields, unique identities, references, dependency closure and digests. It SHALL not use legacy silently-drop/tidy recovery for malformed graphs. Package import SHALL refuse path traversal, symlink escape and configured expansion-limit violations before writing outside an authorized staging area. Invalid source bytes SHALL remain available for diagnosis without being overwritten by a partial reconstruction.

#### Scenario: Malformed known primitive
- **WHEN** a supported primitive contains an invalid required field
- **THEN** the module payload SHALL fail as a whole and SHALL NOT be saved as a graph missing that node

#### Scenario: Dangling edge or digest mismatch
- **WHEN** an otherwise recognized graph contains a dangling edge or mismatched pinned dependency digest
- **THEN** loading/commit SHALL fail without replacing the original canonical payload

#### Scenario: Escaping package
- **WHEN** package content attempts parent traversal, symlink escape or excessive expanded allocation
- **THEN** import SHALL refuse without writing outside authorized staging or partially publishing the package

### Requirement: Version-gated preservation
Documents using module structure SHALL require a compatible document version and capabilities. Unsupported readers SHALL refuse rather than reinterpret or save a flattened-only representation. Existing module-free projects SHALL retain the legacy path. Module-bearing legacy template bundle operations SHALL remain unavailable until their definition/resource closure preservation is implemented and verified.

#### Scenario: Supported old reader encounters a module document
- **WHEN** a retained compatibility-baseline reader opens a document requiring the next module-capable version
- **THEN** it SHALL refuse the document without autosaving or overwriting it

#### Scenario: Unknown required primitive
- **WHEN** a reader cannot resolve a required primitive version
- **THEN** it SHALL preserve source data for diagnostics and prohibit destructive save or successful exact export
