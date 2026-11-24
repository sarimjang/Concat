## Purpose

Evaluate supported typed module graphs into real isolated Pictures with explicit geometry, color and sampling semantics. Keep structural validity distinct from runtime readiness and preserve existing non-module rendering behavior.

## ADDED Requirements

### Requirement: Executable typed composition IR
The runtime SHALL preserve M1 node-v1 signatures and evaluate supported generic compounds through resolved IR with ordered operations and qualified source maps. New primitives SHALL use separately versioned trusted descriptors, not recipe-specific code or changes to existing schemas. Missing or unsupported exact operations SHALL fail rather than be omitted. New nodes SHALL implement the complete versioned signatures/constraints/evaluation rules in runtime-profile-v2.md, including pointwise Scalar outputs without implicit Signal casts, static-required fields, bounded Curve interpolation, Repeat body/index/order and qualified surfaces.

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
Pictures SHALL retain fixed transparent composition-surfaces. Children SHALL be evaluated/clipped before explicit contract-v2 placement and parent clipping, without contain-fit. Group opacity/mask/effects SHALL operate once on the isolated result, never the parent backdrop. Affine information including shear/reflection SHALL be preserved or explicitly refused. The sdr-rgba-module-time-v2 profile SHALL use declared linear-premultiplied working surfaces and final sRGB straight-alpha output; unsupported color profiles SHALL not be silently tone-mapped. Exact output extent SHALL equal the resolved root surface at 1:1 logical-to-raster mapping; non-equal extents and unimplemented reduced-preview profiles SHALL be rejected. Input Color and supported raster leaves SHALL follow the transfer/primaries/alpha table explicitly inherited by runtime-profile-v2.md; unknown metadata requires an explicit supported interpretation binding rather than an assumed conversion.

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
Standalone root timing SHALL use canonical rational placement/content spans and declared rational output instants, selecting the half-open caller interval without snapping stored times. Module clocks SHALL follow runtime-profile-v2.md, preserving existing timelineTime/sourceTime/clipFraction meanings. Leaf media SHALL use the declared module-domain engine adapter and source_time_at followed by native PTS interval selection. Different source/output rates, valid VFR and repeated/dropped frames SHALL be supported without interpolation; missing/ambiguous/duplicate PTS, uncovered intervals and unsupported discontinuities SHALL fail exact output. Preview and exact output SHALL share resolved IR, clocks, selector and effective sample context. Ordinary clip quantization SHALL remain unchanged.

#### Scenario: Motion does not retime media
- **WHEN** stagger produces a phase before the Curve's first key
- **THEN** the motion SHALL hold its endpoint, visibility SHALL follow its explicit half-open window, and media SHALL continue using engine-derived sourceTime

#### Scenario: Native presentation intervals
- **GIVEN** PTS [0,.04,.10,.15] and validated terminal end .20
- **WHEN** mapped source times are .039, .04, .099 and .10
- **THEN** source IDs SHALL be 0,1,1,2; .20 SHALL be outside coverage, and nominal-rate indexing or pacing slack SHALL not substitute for selection

#### Scenario: Slow motion and off-grid placement
- **WHEN** 24fps content plays at 0.5x into 30fps output at an off-grid canonical start
- **THEN** valid repeated source samples SHALL be accepted, canonical start SHALL remain unchanged, and selection SHALL use actual engine-converted sourceTime rather than assume a floating-point floor formula

#### Scenario: Same-context parity
- **WHEN** exact preview and exact sequence output evaluate the same sample/profile
- **THEN** their pre-encoding frame selection and pixels SHALL agree under the declared backend tolerance

### Requirement: Immutable resources and non-aliasing caches
Execution SHALL use authorized M1 immutable resource bytes and pinned font face/variation identities. It SHALL not reopen mutable locators or silently substitute fonts. Cache identity SHALL cover root/qualified clock occurrence, effective bindings, content span/composed map digest, rational sample, PTS origin/index/terminal coverage, adapter/selector versions, extent/profile/quality, seed, resources and runtime version. Composition pixels SHALL not be keyed only by the selected video frame. Cached content SHALL not bypass scope checks.

#### Scenario: Repeated calls and source replacement
- **WHEN** calls share a definition but differ in size/color, or the original source path is replaced after preparation
- **THEN** cached results SHALL not alias and execution SHALL use verified pinned bytes or fail, never replacement path bytes

#### Scenario: One source fails
- **WHEN** one source, font, effect or device operation fails during exact evaluation
- **THEN** the composition SHALL fail without a successful partially omitted result

### Requirement: Coverage-preserving visual module clocks
Playback speed edits SHALL preserve authored content span and evaluate all visual descendants through the resolved clock. Primitive curve speeds SHALL be absolute positive content-seconds per caller-second, with duration derived from their integrated mean using shared engine semantics. Content-span edits SHALL be separate intents. Canonical validation SHALL reject values requiring silent normalization. Nested maps SHALL compose caller-to-child and invert in reverse order; half-open sampling and closed editing endpoints SHALL remain distinct.

#### Scenario: Constant and smooth retiming
- **GIVEN** content [0,8)
- **WHEN** playback becomes 2x
- **THEN** duration SHALL be 4 and the content-second-2 event SHALL occur at output-second-1 for video/text/mask/motion together
- **AND WHEN** speed is v(x)=1+6x²-4x³ instead
- **THEN** duration SHALL be 4 and output-second-2 SHALL map to content-second-2.75 under the profile's bounded numerical contract

#### Scenario: Nested order and exclusive end
- **GIVEN** parent speed 2 and child starting at parent content 2 with speed 0.5
- **WHEN** root output time is 3
- **THEN** child content time SHALL be 2 and inverse SHALL recover 3 within the declared bound; an exclusive child end SHALL not contribute a sample

### Requirement: Versioned temporal compatibility
New clock/default/video descriptors SHALL not reinterpret M1 schemas or historical M2 root-phase pins. Migration SHALL be explicit and create a new graph digest. Historical unavailable profiles SHALL be labeled unavailable, not advertised as implemented. Canonical rational fields, f64 compatibility conversion, continuous numerical version and media-boundary rounding SHALL follow runtime-profile-v2.md.

#### Scenario: Old graph is not silently retimed
- **WHEN** a graph contains a historical implicit-root-phase or video-v1 descriptor
- **THEN** v2 SHALL refuse that combination or require explicit migration, rather than reinterpret its pin

### Requirement: Complete linked transport handoff
M2 SHALL supply M3 the versioned immutable clock/transport interface in runtime-profile-v2.md. Eligible carried modules SHALL use F_old composed with the inverse final transport, preserving content and internal keys without module-kind omission or average-rate approximation. Legacy membership/envelope/TOUCH/ripple rules SHALL remain unchanged. Main source-span changes SHALL be normalized before inverse evaluation; endpoint derivative extension SHALL be limited to original TOUCH eligibility. Final transport SHALL align the restricted interval to canonical start/duration imported from the applicable endpoint strategy and legacy floor arithmetic, with the separate raw f64 end retained as provenance and disclose all floor/coverage/rounding/TOUCH accommodations, not promise unadjusted footage timing in those cases.

#### Scenario: Nonlinear event following
- **WHEN** an unfloored non-adjusted main curve edit carries a contained module
- **THEN** internal events between keys SHALL follow continuous transport, not just its endpoint ratio, and neither graph keys nor the carried clip SHALL be retimed twice

#### Scenario: Floor and endpoint accommodations
- **WHEN** main source coverage changes through its minimum-duration floor, a carried span is floored near the new end, or original TOUCH includes a slight endpoint excursion
- **THEN** the adapter SHALL construct a defined positive transport before inverse, preserve full module content within the legacy carried envelope and record the adjustment; save/reopen/Undo SHALL retain that exact descriptor

#### Scenario: Membership and main module
- **WHEN** linkage is off, a span crosses the original inclusion boundary, or a module is itself the retimed main clip
- **THEN** original membership rules SHALL apply, and a module main SHALL supply its real clock operand rather than a placeholder legacy clip.speed; same-duration reshaping without a push SHALL not introduce a new carry trigger

### Requirement: Reconstructible temporal records
Temporal maps SHALL serialize the closed records and operand variants in temporal-wire-v1.md, including persisted derived-duration assertions, numeric/adapter versions, local/absolute translations, immutable referenced maps and verified adjustment flags. Caller placement plus duration SHALL determine canonical end. Legacy projected start/duration/end SHALL remain separately validated provenance; independently converted ends SHALL not become a second authority. linkedTransport SHALL preserve prior.contentSpan and reconstruct the entire legacyResult from old projections, compatible operand/endpoint strategies and pinned floor arithmetic before validating flags; self-consistent supplied flags SHALL not legitimize a forged window.

#### Scenario: Decimal addition and repeated transport
- **GIVEN** raw start 0.1, duration 0.2 and binary64 end 0.30000000000000004
- **THEN** canonical caller end SHALL be 3/10 while start/duration projections remain unchanged
- **AND WHEN** a previously transported nonlinear module is retimed as main and the result is saved/reopened
- **THEN** hashes, durations, flags and local-map reconstruction SHALL remain identical under the pinned numeric version

### Requirement: Checked temporal precision and media conversion
The runtime SHALL execute the checked arithmetic, correctly rounded rational conversion, outward interval validation and inverse-error propagation in temporal-wire-v1.md. Collapsed spans, zero/underflowed derivative bounds and exceeded precision budgets SHALL fail explicitly. Source selection SHALL use the pinned effective sourceTime; reference enclosures crossing PTS boundaries SHALL be disclosed without changing the selector. Certified interior samples crossing source endpoints solely through engine conversion SHALL use the documented bounded module-only accommodation, with raw/effective time provenance, not decoder clamping or false missing-resource diagnostics.

#### Scenario: Interior terminal sample
- **GIVEN** a flat speed-one curve over source [0,1) and module sample 0.9999996
- **WHEN** engine conversion produces sourceTime 1
- **THEN** canonical membership SHALL not be lost by pre-call rounding and the documented engine-trace accommodation SHALL produce an interior effective time with recorded error/provenance

#### Scenario: Nested leaf input boundary
- **GIVEN** an identity-derived exact clock witness of 1/3 and a nested leaf starting at 1/3
- **THEN** membership SHALL remain active and engineInput SHALL preserve 1/3 rather than Dec(nominal); a just-before-start or exact-end witness SHALL remain inactive

#### Scenario: Converted main windows and forged transport
- **WHEN** original f64 eligibility includes an endpoint beyond the microsecond-rounded legacy main window
- **THEN** side-specific reconstructed extension allowances SHALL include the actual conversion/projection gaps without widening membership
- **AND WHEN** a record alters prior content span, supplies a forged legacyResult with matching flags, or mismatches its endpoint strategy
- **THEN** canonical validation SHALL reject it

#### Scenario: Numerically unresolvable domain
- **WHEN** a large origin and tiny span collapse in required binary64 evaluation, or deep composition exceeds the precision bound
- **THEN** evaluation SHALL return a numeric diagnostic without identity fallback or widened frame tolerance

#### Scenario: Presentation evidence and backend identity
- **WHEN** an explicit stream has nonzero origin or reordered B-frames
- **THEN** presentation-order evidence SHALL determine selection; contradictory final sample durations SHALL fail, aggregate container duration SHALL not invent terminal coverage, and a prepared decoder SHALL not silently change backend
