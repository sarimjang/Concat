## Purpose

Evaluate supported typed module graphs into real isolated Pictures with explicit geometry, color and sampling semantics. Keep structural validity distinct from runtime readiness and preserve existing non-module rendering behavior.

## ADDED Requirements

### Requirement: Executable typed composition IR
The runtime SHALL preserve M1 node-v1 signatures and evaluate supported generic compounds through resolved IR with ordered operations and qualified source maps. New primitives SHALL use separately versioned trusted descriptors, not recipe-specific code or changes to existing schemas. Missing or unsupported exact operations SHALL fail rather than be omitted. New nodes SHALL implement the complete versioned signatures/constraints/evaluation rules in runtime-profile-v1.md, including pointwise Scalar outputs without implicit Signal casts, static-required fields, bounded Curve interpolation, Repeat body/index/order and qualified surfaces.

#### Scenario: Nested recomposition
- **WHEN** Tile is called twice with different bindings in Pair and Pair is used again
- **THEN** actual output pixels, extents and source locations SHALL remain distinct without canonical flattening

#### Scenario: Structural validity is insufficient
- **WHEN** a structurally valid publication requires an unavailable runtime node
- **THEN** preparation SHALL return a located unsupported-capability diagnostic without claiming successful rendering

#### Scenario: Curve bindings and Repeat are explicit
- **WHEN** a Curve is connected to a numeric binding or Repeat invokes a body
- **THEN** derived value constraints SHALL satisfy the target, duplicate Curve keys SHALL be rejected, and repeat occurrences SHALL have stable index-qualified identities and declared output order

#### Scenario: Repeat item list has an explicit consumer
- **WHEN** Repeat calls Tile twice, wraps each distinct Picture surface with picture.place targeting the same parent surface, and feeds composite.list
- **THEN** the declared List<CompositionItem<Target>> SHALL be valid in index order; a mismatching target SHALL fail, and direct implicit list-splicing into M1 composite.ordered items SHALL not be allowed

##### Example: Incoming-key easing
- **GIVEN** Curve keys (0,0,linear) and (1,8,bezier(0,0,1,0))
- **WHEN** phase is 0.5
- **THEN** the destination key's Bezier SHALL produce value 1, not the value 4 from the preceding key's linear ease

#### Scenario: Text box overflow modes
- **WHEN** wrap produces lines exceeding box height, or clip receives a long line
- **THEN** wrap SHALL return layoutOverflow while clip SHALL preserve hard line breaks without soft wrapping and clip to the positive-size box; error mode SHALL reject any horizontal or vertical overflow

### Requirement: Isolated affine and color-correct Pictures
Pictures SHALL retain fixed transparent composition-surfaces. Children SHALL be evaluated/clipped before explicit contract-v1 placement and parent clipping, without contain-fit. Group opacity/mask/effects SHALL operate once on the isolated result, never the parent backdrop. Affine information including shear/reflection SHALL be preserved or explicitly refused. The initial sdr-rgba-v1 profile SHALL use declared linear-premultiplied working surfaces and final sRGB straight-alpha output; unsupported color profiles SHALL not be silently tone-mapped. Exact output extent SHALL equal the resolved root surface at 1:1 logical-to-raster mapping; non-equal extents and unimplemented reduced-preview profiles SHALL be rejected. Input Color and supported raster leaves SHALL follow the transfer/primaries/alpha table in runtime-profile-v1.md; unknown metadata requires an explicit supported interpretation binding rather than an assumed conversion.

#### Scenario: Group opacity oracle
- **WHEN** two overlapping opaque shapes are grouped with opacity 0.5
- **THEN** working alpha SHALL be 0.5 in all covered areas before parent composition, not 0.75 in their overlap

##### Example: No implicit fit
- **GIVEN** a 100 by 100 child Picture is placed at x=80 in a 200 by 200 parent without scale
- **WHEN** it is composited
- **THEN** its extent SHALL remain 100 by 100 and overflow SHALL follow child-then-parent clipping

#### Scenario: Root extent and Color interpretation
- **WHEN** a 100 by 100 root requests exact 200 by 100 output, or Color(0.5,0.5,0.5,1) is evaluated
- **THEN** the extent mismatch SHALL be rejected rather than fit/stretch, and the sRGB Color SHALL encode near 128 rather than 188 under the specified quantization oracle

#### Scenario: Affine or profile unsupported
- **WHEN** a backend cannot preserve a required affine operation or an input requires an unsupported HDR profile
- **THEN** exact preparation SHALL fail rather than approximate or silently convert

### Requirement: Shared explicit sample context
Standalone root timing SHALL use declared rational FPS and frame-grid indices with bounded sample range, deriving existing timelineTime/clipFraction without changing their semantics. Nested calls SHALL inherit root phase, Stagger SHALL affect only motion signals and media SHALL use engine source_time_at. The initial Video profile SHALL accept only verified gap-free CFR sources with the same FPS as the root, unit speed, no hold/reverse/speedCurve and sufficient source span; it SHALL select the corresponding exact source index after engine mapping. VFR, differing FPS, irregular/duplicate PTS and off-grid restricted boundaries/source-in SHALL be refused, not repaired. Preview and exact output SHALL share resolved IR and effective sample context; approximations SHALL be explicitly labeled and forbidden in exact output.

#### Scenario: Motion does not retime media
- **WHEN** stagger produces a phase before the Curve's first key
- **THEN** the motion SHALL hold its endpoint, visibility SHALL follow its explicit half-open window, and media SHALL continue using engine-derived sourceTime

#### Scenario: Decoder selection outside initial profile
- **WHEN** a 24 fps source is bound to a 30 fps root, or verified PTS contain a gap
- **THEN** preparation SHALL reject the unsupported source profile rather than choose nearest frames or silently duplicate/hold

#### Scenario: Same-context parity
- **WHEN** exact preview and exact sequence output evaluate the same sample/profile
- **THEN** their pre-encoding frame selection and pixels SHALL agree under the declared backend tolerance

### Requirement: Immutable resources and non-aliasing caches
Execution SHALL use authorized M1 immutable resource bytes and pinned font face/variation identities. It SHALL not reopen mutable locators or silently substitute fonts. Cache identity SHALL cover root/occurrence, effective bindings, sample, extent/profile/quality, seed, resources and runtime version. Cached content SHALL not bypass scope checks.

#### Scenario: Repeated calls and source replacement
- **WHEN** calls share a definition but differ in size/color, or the original source path is replaced after preparation
- **THEN** cached results SHALL not alias and execution SHALL use verified pinned bytes or fail, never replacement path bytes

#### Scenario: One source fails
- **WHEN** one source, font, effect or device operation fails during exact evaluation
- **THEN** the composition SHALL fail without a successful partially omitted result
