# composition-evaluation — Candidate Specification

Unregistered draft; no capability ownership or implementation authorization.

## Purpose
Evaluate supported graphs faithfully through a shared rendering contract with explicit sampling, isolation and resource limits.

## ADDED Requirements

### Requirement: Semantics-preserving compilation
The compiler SHALL produce resolved typed IR and a source map. It SHALL lower operations to existing representations only when their meaning is preserved. The first visual milestone SHALL provide a composable isolated Picture result and correct ordered group composition, not merely per-child approximations. Unsupported semantics SHALL produce explicit diagnostics rather than silently skipped content.

#### Scenario: Group opacity oracle
- **WHEN** two overlapping opaque shapes form a group whose opacity is 0.5
- **THEN** covered pixels SHALL have group alpha 0.5 before compositing onto the parent, including the overlap

##### Example: Incorrect flattening is rejected
- **GIVEN** two opaque rectangles overlap
- **WHEN** a lowering would assign opacity 0.5 to each rectangle instead of their composite
- **THEN** that lowering SHALL not be used for the group-opacity operation

#### Scenario: Unsupported affine combination
- **WHEN** a composed transform requires shear that the available lowering cannot represent faithfully
- **THEN** compilation SHALL use an explicitly supported exact path or return unsupportedCapability, not approximate with unrelated TSR values

### Requirement: Explicit time and coordinate context
Evaluation SHALL use declared coordinate spaces/units, timelineTime/sourceTime/clipFraction semantics and deterministic seed inputs. Existing source mapping functions SHALL remain authoritative. The initial aligned profile SHALL reject unsupported off-grid boundaries and nested media retime rather than silently quantizing stored values. Preview and export SHALL consume the same resolved plan for the same evaluation context.

#### Scenario: Off-grid boundary in initial profile
- **WHEN** an initial-profile module requests a start at 0.01 seconds on a 30 fps timeline
- **THEN** validation SHALL report the unsupported boundary without rewriting it

#### Scenario: Space mismatch
- **WHEN** output-frame fractions are connected to a clip-picture mask-units parameter without an explicit conversion
- **THEN** validation SHALL reject the binding

### Requirement: Initial nested temporal and spatial profile
A published definition SHALL not carry an independent playback duration in the initial profile. Nested CompoundCall SHALL inherit the root instance's clipFraction without an implicit child time remap; independent child duration SHALL be rejected. Stagger SHALL evaluate a motion signal at q=(p-index*delay)/span with nonnegative fractional delay and positive finite span. Curves SHALL hold their endpoint values outside their key domain; visibility changes require an explicit half-open visibility window. Stagger SHALL not modify media sourceTime.

Each composition-surface SHALL have a fixed intrinsic extent with transparent exterior and clip overflow behavior. Child surfaces SHALL not automatically fit parent extents. Column-vector placement SHALL use T(position)*T(pivot)*R(angle)*S(scale)*T(-pivot), with degrees and clockwise-positive rotation in y-down coordinates. Child output SHALL be evaluated/clipped before placement, then clipped to parent bounds. Unsupported overflow expansion SHALL be rejected.

#### Scenario: Reused definition has no hidden two-second duration
- **GIVEN** a definition with a linear Curve from 0 to 1 was previously used by a two-second timeline instance
- **WHEN** that definition is called inside an eight-second root instance evaluated at its fourth second
- **THEN** the Curve SHALL evaluate at clipFraction 0.5; a supplied childDuration of two seconds SHALL instead be refused by the initial profile

#### Scenario: Stagger endpoint behavior
- **WHEN** index 1 uses delay 0.25 and span 0.5 at root p=0
- **THEN** q=-0.5 SHALL hold the Curve's first value and SHALL not implicitly loop or hide the child

#### Scenario: Fixed child bounds
- **WHEN** a 100 by 100 child surface contains ink outside its bounds and is placed at x=80 in a 200 by 200 parent without scale
- **THEN** the child SHALL remain 100 by 100, its out-of-bounds ink SHALL be clipped, and placement SHALL not silently expand or fit it

### Requirement: Bounded evaluation and disposable caches
Validation SHALL enforce graph expansion and render-resource budgets before rejected allocation. Cache identities SHALL include the definition closure, effective bindings, assets/fonts, compiler/renderer version and evaluation context. Cache eviction SHALL NOT alter canonical structure.

#### Scenario: Nested repeat overflow
- **WHEN** individually bounded repeats expand beyond the configured total node or surface limit
- **THEN** compilation SHALL return resourceLimit before allocating the rejected expansion

#### Scenario: Font or sample context changes
- **WHEN** a pinned font identity or evaluation time/quality context changes
- **THEN** the previous incompatible shaping/render cache entry SHALL NOT be reused

#### Scenario: Legacy path
- **WHEN** a project contains no module instances
- **THEN** it SHALL retain the existing non-module evaluation path and pass the established applicable rendering regressions
