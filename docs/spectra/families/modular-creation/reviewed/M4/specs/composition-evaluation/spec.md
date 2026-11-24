## Purpose

Evaluate typography through bounded prepared layout and native Pictures while preserving M2-wide time, isolation, resources and authority.

## ADDED Requirements

### Requirement: Prepared typography identity and isolated rendering
Layout payloads, qualified layout handles and UnitMotion SHALL follow typography-profile-v1.md. resolvedLayoutDigest SHALL include effective static inputs, actual resolved face/axis selections and algorithm/data fingerprints; layout identity, UnitSet and range anchors SHALL incorporate it in addition to qualified occurrence. Layout cache identity SHALL include every static shaping/layout input and algorithm/font fingerprint; pixel identity SHALL additionally include paint, modifier body/bindings, qualified occurrence and M2 sample/clock/backend context. Cross-layout UnitMotion SHALL reject. Typography SHALL return native Pictures with fixed surfaces and declared color/alpha adapters, not legacy title PNG pseudo-clips or rectangle-sliced glyph ownership.

#### Scenario: Same content under different contexts
- **WHEN** identical text bytes use different face axes, layout boxes, nested clocks or occurrences
- **THEN** cached layout/provenance/pixels SHALL not alias, and replacing an original font path SHALL not alter prepared pinned output

#### Scenario: Nested module retime
- **WHEN** a containing module changes its supported clock
- **THEN** text modifiers SHALL consume the same resolved modulePhase as the surrounding module content, without reinterpreting timeline clipFraction

#### Scenario: Shaper upgrade invalidates selection
- **WHEN** unchanged text/style inputs resolve under a different shaping or Unicode-data fingerprint
- **THEN** resolvedLayoutDigest and old unit/range anchor validity SHALL change even if a cache entry with the old canonical input digest exists

### Requirement: Bounded typography work and draining cancellation
The profile's text/font/glyph/unit/line/measurement/outline/raster/body limits and stricter M2 limits SHALL all apply. Exceeding them SHALL fail rather than truncate or substitute. Cache hits SHALL still require authorization/admission. Cancellation and staleness SHALL suppress installation/delivery while permits/pins remain until actual parsing, shaping, raster or GPU completion.

#### Scenario: Adversarial shaping input
- **WHEN** combining sequences, bidi controls, malformed tables or line-measurement work exceed declared bounds
- **THEN** evaluation SHALL return a bounded diagnostic without uncontrolled allocation, panic or partial successful publication

#### Scenario: Cancelled noninterruptible work
- **WHEN** a shaping or GPU call continues after cancellation
- **THEN** its reservations SHALL remain charged and no late exact artifact SHALL be published
