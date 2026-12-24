## Purpose

Define strict, typed, version-pinned module structures and safe standalone packages that agents can create and compose without flattening them into clips. M1 provides authoring validity, not rendering or Project instance support.

## ADDED Requirements

### Requirement: Strict canonical module definitions
Definitions SHALL retain stable unique node/port identities, explicit typed parameter bindings/defaults, ordered outputs and pinned compound references under supported schema/node versions. The server SHALL reject duplicate JSON keys, unknown fields, invalid values and dangling or incompatible bindings without dropping or tidying data. Parameter constraints SHALL include required numeric domain/ranges and target compatibility, with defaults and all bindings validated; a parameter reference's declared domain SHALL be a subset of its target constraints after compound substitution. Positive integral surface dimensions SHALL not be inferred from Scalar(px) alone. Canonical digest SHALL preserve semantic array order while normalizing unordered map order and excluding private locators, ACLs and transient handles.

#### Scenario: Parameter constraints survive composition
- **WHEN** a Tile surface width parameter is given 0, 1.5, or a broader nonintegral declared domain
- **THEN** validation SHALL refuse it even if its default is valid; valid integral values SHALL still obey the configured dimension bounds

#### Scenario: Canonical identity
- **WHEN** object-key order alone changes
- **THEN** definitionDigest SHALL remain equal, while changing ordered outputs SHALL change the digest

##### Example: Whole-graph refusal
- **GIVEN** a rectangle graph whose width expects positive px
- **WHEN** width is a negative value or a binding supplies fraction without conversion
- **THEN** the entire transformation/publication SHALL be refused and the original snapshot SHALL remain unchanged

### Requirement: Registered compound authoring and bounded closure
A trusted finite registry SHALL describe the M1 literal/parameter/surface/rectangle/ordered-composite/CompoundCall signatures and distinguish authorable from executable. Validation SHALL check all nodes and pinned transitive closure, with actual cycle detection distinct from depth and expanded-occurrence limits. Shared dependency DAGs SHALL not be classified as cycles. Surface identities SHALL be qualified by root graph/definition identity, stable call-node path and local surfaceId, with parameters substituted per call. Matching local IDs in repeated calls SHALL not make distinct child surfaces interchangeable.

#### Scenario: Previously unshipped composition
- **WHEN** an author creates Tile from generic rectangle and parameter operations, composes two pinned Tiles in Pair, then references Pair in a third compound
- **THEN** all graphs, explicit placements, typed interfaces and exact dependencies SHALL survive package round-trip without generating clips or requiring a recipe ID

##### Example: Explicit child placement
- **GIVEN** Tile has a 100 by 100 composition-surface and Pair has a 240 by 100 surface
- **WHEN** Pair connects two Tile Pictures at x=0 and x=120 through ordered-composite placement
- **THEN** the authoring graph SHALL preserve both distinct child surfaces and ordered placements without implicit fit

#### Scenario: Repeated definition has distinct surfaces
- **WHEN** two calls to the same Tile digest have different call paths and dimensions
- **THEN** their surface identities SHALL remain distinct; a cross-child connection without an explicit compatible placement/conversion SHALL fail

#### Scenario: Expansion is not uniqueness
- **WHEN** a small set of shared definitions expands beyond a configured occurrence limit
- **THEN** validation SHALL return resourceLimit; an actual dependency back-edge SHALL instead return cycle

### Requirement: Fixed resource identities and non-executable packages
Resources SHALL have blob identity, provenance and explicit packing permission; fonts SHALL additionally identify face selection and variations. Authorized local ingestion SHALL produce verified immutable bytes used by publication. Private locators SHALL not enter portable definitions. Packages SHALL admit only supported declarative records and regular supported resource blobs under finite parsing/expansion limits, refusing path traversal, links, devices or executable entries. Provenance URLs SHALL never be automatically dereferenced.

#### Scenario: Validation-to-publication replacement
- **WHEN** a resource path is replaced or its packing authorization changes after validation
- **THEN** publication SHALL use only the authorized verified snapshot or refuse; it SHALL not publish changed live-path bytes, fetch, generate or silently substitute

#### Scenario: Private digest probing
- **WHEN** a caller guesses a digest without read permission
- **THEN** content, private paths and cross-ACL existence information SHALL not be returned

### Requirement: Standalone compatibility boundary
M1 SHALL version and validate standalone module packages independently of existing Project documents and SHALL not write module-bearing Projects or change legacy template/FillSlot behavior. Unsupported package versions or required features SHALL be refused whole. Discovery SHALL distinguish structural validation/publication from unavailable evaluation, preview and instance capabilities.

#### Scenario: Future capability is not claimed
- **WHEN** a caller discovers M1 capabilities or requests an unimplemented execution operation
- **THEN** no successful rendering or instance result SHALL be returned and the capability SHALL be identified as unsupported
