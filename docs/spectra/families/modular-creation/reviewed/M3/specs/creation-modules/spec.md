## Purpose

Persist editable Project instances of immutable module graphs, including the reviewed M2-retime clock contract, without changing predecessor definition semantics or ordinary Project behavior.

## ADDED Requirements

### Requirement: Strict version-gated Project instances
Module or retained-timing feature-bearing Projects SHALL use document version 3, sticky requiredFeatures and the canonical schema2/Time128 model in feature-integration-v1.md. Rational caller placement and the M2 root clock duration assertion SHALL be authoritative; legacy clip start/duration SHALL be checked projections, with canonical and binary64-added ends kept distinct. Each instance SHALL have exactly one owning clip across authoritative timelines. All raw-byte ingress SHALL detect duplicate keys and module/version inconsistencies before tolerant parsing. Unknown canonical/numeric schemas, malformed closures, invalid IDs/references or projections SHALL reject installation and overwrite. Only legacy-only Projects without either feature SHALL retain version-2 behavior; deleting the last module or affected clip SHALL not silently downgrade a feature-bearing Project. Legacy migrations SHALL not reinterpret module pins.

#### Scenario: Mirrors are not additional owners
- **WHEN** top-level clips/tracks/video differ from the selected authoritative timeline projection or active selection is invalid
- **THEN** opening SHALL fail without repairing selection, dropping entries or saving a partial Project
- **AND** matching mirror copies SHALL not count as additional instance owners; module neutral-field omission SHALL equal its explicit declared default, and video mirrors SHALL contain exactly the specified four legacy projection fields

#### Scenario: Canonical end differs from projected end
- **GIVEN** placement 1/10 and duration 1/5
- **WHEN** saved and reopened
- **THEN** canonical end SHALL remain 3/10 while legacy binary64 end remains 0.30000000000000004

#### Scenario: Known unready versus unknown canonical
- **WHEN** a known-schema instance lacks a resource or runtime implementation
- **THEN** its complete canonical data SHALL remain saveable and reopenable with diagnostics
- **AND WHEN** its canonical schema is unknown
- **THEN** normal installation/autosave SHALL refuse rather than overwrite from partial parsing

### Requirement: Closed feature records and retained lifetime
Module clips SHALL follow the exhaustive required/neutral field table in feature-integration-v1.md; unknown or non-neutral legacy fields SHALL reject rather than be ignored. Retained ordinary timingState SHALL be typed, versioned, authoritative and independent of a surviving main module. All timelines, history, duplication/paste, templates and save/reopen SHALL preserve required features. Generic extra/style matching SHALL not mint, erase or reinterpret timingState.

#### Scenario: Main removed but timing remains
- **WHEN** the main module is removed and a surviving retained short clip is saved, reopened and duplicated
- **THEN** its canonical timing and required version SHALL remain, with a fresh duplicate identity and no 1/60 reinflation

#### Scenario: Neutral field spelling
- **WHEN** a module clip omits opacity or explicitly supplies opacity 1
- **THEN** both SHALL normalize to the same declared neutral value; opacity 0.5, mediaId with a file identity or unknown hold fields SHALL reject

### Requirement: Independent customization and explicit upgrade
Instance binding/override resolution SHALL preserve default, binding and explicit-override precedence. Duplicate SHALL mint fresh clip/instance identities with independent customization and retained immutable pins/seed. Upgrade SHALL compare the old pin, local changes and explicit incoming digest, require complete conflict resolution bound to base/incoming fingerprints, and install atomically. It SHALL not select latest implicitly or modify clock content span as an upgrade side effect.

#### Scenario: One incompatible upgrade target
- **WHEN** an incoming definition removes or incompatibly changes one customized target
- **THEN** the complete upgrade SHALL conflict without changing other targets, pins or history

### Requirement: Editable local detach and retained pins
Detach SHALL preserve graph structure, bindings, clock, placement, seed and rights while establishing project-local editing ownership. Nested graph edits SHALL path-copy and rehash ancestors, repinning only selected instances; no published definition or unrelated instance SHALL change. Live history/redo/prepared/export owners SHALL retain all required closure/resource pins until released. Reopening SHALL not imply restoration of prior Session Undo history.

#### Scenario: Detach remains editable
- **WHEN** a nested component is detached and changed
- **THEN** editable nodes SHALL remain available and the other instance SHALL preserve its original pin and pixels

#### Scenario: Removed but history-pinned resource
- **WHEN** the last live clip using a resource is removed while Undo or an export retains it
- **THEN** its bytes SHALL not be collected until those owners release their pins
