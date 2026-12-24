## Purpose

Evaluate supported typed module graphs into real isolated Pictures with explicit geometry, color and sampling semantics. Keep structural validity distinct from runtime readiness and preserve existing non-module rendering behavior.

## ADDED Requirements

### Requirement: Executable typed composition IR
The runtime SHALL preserve M1 node-v1 signatures and evaluate supported generic compounds through resolved IR with ordered operations and qualified source maps. New primitives SHALL use separately versioned trusted descriptors, not recipe-specific code or changes to existing schemas. Missing or unsupported exact operations SHALL fail rather than be omitted. New nodes SHALL implement the complete versioned signatures/constraints/evaluation rules selected by explicit profile version: historical runtime-profile-v2.md or the v3 supersession in short-main-wide-time-v1.md, including pointwise Scalar outputs without implicit Signal casts, static-required fields, bounded Curve interpolation, Repeat body/index/order and qualified surfaces.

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
- **WHEN** Repeat calls Tile twice, wraps each distinct Picture surface with picture.place targeting the same parent surface passed through a surfaceRef parameter, and feeds composite.list
- **THEN** the declared List<CompositionItem<Target>> SHALL be valid in index order; a mismatching target SHALL fail, and direct implicit list-splicing into M1 composite.ordered items SHALL not be allowed

##### Example: Incoming-key easing
- **GIVEN** Curve keys (0,0,linear) and (1,8,bezier(0,0,1,0))
- **WHEN** phase is 0.5
- **THEN** the destination key's Bezier SHALL produce value 1, not the value 4 from the preceding key's linear ease

#### Scenario: Text box overflow modes
- **WHEN** wrap produces lines exceeding box height, or clip receives a long line
- **THEN** wrap SHALL return layoutOverflow while clip SHALL preserve hard line breaks without soft wrapping and clip to the positive-size box; error mode SHALL reject any horizontal or vertical overflow

### Requirement: Isolated affine and color-correct Pictures
Pictures SHALL retain fixed transparent composition-surfaces. Children SHALL be evaluated/clipped before explicit contract-v2 placement and parent clipping, without contain-fit. Group opacity/mask/effects SHALL operate once on the isolated result, never the parent backdrop. Affine information including shear/reflection SHALL be preserved or explicitly refused. The explicitly versioned sdr-rgba-module-time profiles SHALL use declared linear-premultiplied working surfaces and final sRGB straight-alpha output; unsupported color profiles SHALL not be silently tone-mapped. Exact output extent SHALL equal the resolved root surface at 1:1 logical-to-raster mapping; non-equal extents and unimplemented reduced-preview profiles SHALL be rejected. Input Color and supported raster leaves SHALL follow the transfer/primaries/alpha table explicitly inherited by runtime-profile-v2.md; unknown metadata requires an explicit supported interpretation binding rather than an assumed conversion.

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
Standalone root timing SHALL use canonical rational placement/content spans and declared rational output instants, selecting the half-open caller interval without snapping stored times. Module clocks SHALL follow their pinned profile/wire version (new v3 uses short-main-wide-time-v1.md), preserving existing timelineTime/sourceTime/clipFraction meanings. Leaf media SHALL dispatch by profile: historical v2 uses its declared source_time_at adapter, while v3 uses the core-owned module-wide-source-v1 checked trace; both feed their declared effective sourceTime to native PTS interval selection. Different source/output rates, valid VFR and repeated/dropped frames SHALL be supported without interpolation; missing/ambiguous/duplicate PTS, uncovered intervals and unsupported discontinuities SHALL fail exact output. Preview and exact output SHALL share resolved IR, clocks, selector and effective sample context. Ordinary clip quantization SHALL remain unchanged.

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
New clock/default/video descriptors SHALL not reinterpret M1 schemas or historical M2 root-phase pins. Migration SHALL be explicit and create a new graph digest. Historical unavailable profiles SHALL be labeled unavailable, not advertised as implemented. Canonical rational fields, f64 compatibility conversion, continuous numerical version and media-boundary rounding SHALL follow the pinned historical v2 contract or the separately versioned v3 supplement, never silently switch algorithms. The historical pure-time-v1 evaluator is not delivered by this change: a version-1 envelope, a version-1 record reference or a non-empty legacyRecords table SHALL be refused with a located unsupported-capability diagnostic and SHALL not be evaluated by the v3 kernel, and discovery SHALL report that evaluator separately as unavailable.

#### Scenario: Old graph is not silently retimed
- **WHEN** a graph contains a historical implicit-root-phase or video-v1 descriptor
- **THEN** v2 SHALL refuse that combination or require explicit migration, rather than reinterpret its pin

#### Scenario: Historical record without its evaluator
- **WHEN** a v3 request carries a version-1 envelope, a Ref with recordVersion 1 or a non-empty legacyRecords table
- **THEN** preparation SHALL return a located unsupportedCapability diagnostic naming the historical evaluator, distinct from malformed input, and validation, publication and package reopen SHALL reach the same result; a duplicate digest across tables or an old-to-new reference SHALL instead be reported as malformed; the runtime SHALL not produce a v3-computed duration for it

### Requirement: Complete linked transport handoff
M2 SHALL supply M3 explicitly versioned immutable clock/transport interfaces; historical records retain runtime-profile-v2 semantics and new records follow short-main-wide-time-v1.md. Eligible carried modules SHALL use F_old composed with the inverse final transport, preserving content and internal keys without module-kind omission or average-rate approximation. Legacy membership/TOUCH/trigger/ripple scope and unfeatured legacy envelopes SHALL remain unchanged. New-policy module-main envelopes SHALL use their explicitly versioned bounded rule, not reinterpret the old floor. Main source-span changes SHALL be normalized before inverse evaluation; endpoint derivative extension SHALL be limited to original TOUCH eligibility. Final transport SHALL align the restricted interval to the selected policy's reconstructed canonical result: historical or legacy-compatible records import the legacy envelope; module-main-contained-v1 reconstructs the checked wide bounded envelope with legacyEnvelope=null. Projections remain provenance. All adjustments SHALL be disclosed without promising unadjusted footage timing.

#### Scenario: Nonlinear event following
- **WHEN** an unfloored non-adjusted main curve edit carries a contained module
- **THEN** internal events between keys SHALL follow continuous transport, not just its endpoint ratio, and neither graph keys nor the carried clip SHALL be retimed twice

#### Scenario: Floor and endpoint accommodations
- **WHEN** main source coverage changes through its minimum-duration floor, a carried span is floored near the new end, or original TOUCH includes a slight endpoint excursion
- **THEN** the adapter SHALL construct a defined positive transport before inverse, preserve full module content within the envelope reconstructed by its explicit policy and record the adjustment; save/reopen/Undo SHALL retain that exact descriptor

#### Scenario: Membership and main module
- **WHEN** linkage is off, a span crosses the original inclusion boundary, or a module is itself the retimed main clip
- **THEN** original membership rules SHALL apply, and a module main SHALL supply its real clock operand rather than a placeholder legacy clip.speed; same-duration reshaping without a push SHALL not introduce a new carry trigger

### Requirement: Reconstructible temporal records
Temporal maps SHALL serialize the closed records and operand variants for their explicit version (historical temporal-wire-v1.md or new short-main-wide-time-v1.md), including persisted derived-duration assertions, numeric/adapter versions, local/absolute translations, immutable referenced maps and verified adjustment flags. Caller placement plus duration SHALL determine canonical end. Legacy projected start/duration/end SHALL remain separately validated provenance; independently converted ends SHALL not become a second authority. Historical linkedTransport SHALL reconstruct legacyResult under temporal-wire-v1 only where its separately advertised evaluator is available. linkedTransportV2 SHALL preserve prior.contentSpan and reconstruct endpointResults and reconstruction using its closed two-policy table: legacy-compatible includes a verified legacyEnvelope, whereas module-contained requires null and derives canonical timing from its wide envelope rule. Only then SHALL policy-specific flags be validated; self-consistent supplied flags SHALL not legitimize a forged window.

#### Scenario: Decimal addition and repeated transport
- **GIVEN** raw start 0.1, duration 0.2 and binary64 end 0.30000000000000004
- **THEN** canonical caller end SHALL be 3/10 while start/duration projections remain unchanged
- **AND WHEN** a previously transported nonlinear module is retimed as main and the result is saved/reopened
- **THEN** hashes, durations, flags and local-map reconstruction SHALL remain identical under the pinned numeric version

### Requirement: Checked temporal precision and media conversion
The runtime SHALL execute the checked arithmetic, correctly rounded rational conversion, outward interval validation and inverse-error propagation for its pinned numeric version. V3 SHALL use the wide codec/core entry in short-main-wide-time-v1.md, leaving historical wire-v1 evaluation to its separately advertised evaluator. A v3 clock SHALL map the exact start and the exact closed editing end to exact endpoints; an interior sample whose raw content time leaves the half-open span solely through bounded rounding SHALL use the single offset-domain accommodation in short-main-wide-time-v1.md §9.2, whose decimal value SHALL itself be strictly inside the span, with its kind and size recorded, and SHALL return a numeric-precision diagnostic when that bound cannot be proven; no exclusive-end or out-of-span value SHALL ever be returned. The v3 temporal error budget SHALL default to one microsecond and MAY only be lowered. Collapsed spans, zero/underflowed derivative bounds and exceeded precision budgets SHALL fail explicitly. Source selection SHALL use the pinned effective sourceTime; reference enclosures crossing PTS boundaries SHALL be disclosed without changing the selector. Certified interior samples crossing source endpoints solely through engine conversion SHALL use the documented bounded module-only accommodation, with raw/effective time provenance, not decoder clamping or false missing-resource diagnostics.

#### Scenario: Interior terminal sample
- **GIVEN** a flat speed-one curve over source [0,1) and module sample 0.9999996
- **WHEN** engine conversion produces sourceTime 1
- **THEN** canonical membership SHALL not be lost by pre-call rounding and the documented engine-trace accommodation SHALL produce an interior effective time with recorded error/provenance

#### Scenario: Interior clock sample at rounding
- **GIVEN** a v3 curve clock over content [0,100/240) with mean speed 2, whose derived duration exceeds 5/24 by less than 1e-17 seconds
- **WHEN** output sample 5 at 24 frames per second is evaluated
- **THEN** the sample SHALL be active, its effective content time SHALL be inside [0,100/240) and later than sample 4, and a clockEnd accommodation SHALL be recorded
- **AND** a leaf video with that same curve placed directly in a root whose half-open caller interval contains sample 5 SHALL also yield a source time inside its source span at that sample
- **AND** caller-local time 0 SHALL return exactly 0, and the exact derived duration SHALL be inactive

##### Example: Shortest decimal at the excluded end
- **GIVEN** content [0,16/240) with a flat speed-one curve at 30 frames per second, and content [0,348/240) with a linear speed curve from 1 to 2 at 30 frames per second
- **WHEN** sample 2 of the first and sample 29 of the second are evaluated
- **THEN** both effective content times SHALL be strictly less than their span ends

#### Scenario: Child exactly filling an accommodated parent
- **WHEN** a parent sample receives a clockEnd accommodation and its effective time equals or passes a child's half-open end
- **THEN** the child SHALL be inactive with transparent output and a recorded boundary sensitivity, not an error or a promoted sample

#### Scenario: Nested leaf input boundary
- **GIVEN** an identity-derived exact clock witness of 1/3 and a nested leaf starting at 1/3
- **THEN** membership SHALL remain active and engineInput SHALL preserve 1/3 rather than Dec(nominal); a just-before-start or exact-end witness SHALL remain inactive

#### Scenario: Converted main windows and forged transport
- **WHEN** original f64 eligibility includes an endpoint beyond the microsecond-rounded legacy main window
- **THEN** side-specific reconstructed extension allowances SHALL include the actual conversion/projection gaps without widening membership
- **AND WHEN** a record alters prior content span, supplies a forged result for its declared record version with matching flags, or mismatches its endpoint strategy
- **THEN** canonical validation SHALL reject it

#### Scenario: Numerically unresolvable domain
- **WHEN** a large origin and tiny span collapse in required binary64 evaluation, or deep composition exceeds the precision bound
- **THEN** evaluation SHALL return a numeric diagnostic without identity fallback or widened frame tolerance

#### Scenario: Presentation evidence and backend identity
- **WHEN** an explicit stream has nonzero origin or reordered B-frames
- **THEN** presentation-order evidence SHALL determine selection; contradictory final sample durations SHALL fail, aggregate container duration SHALL not invent terminal coverage, and a prepared decoder SHALL not silently change backend

### Requirement: Versioned wide timing execution
The v3 profile SHALL implement the closed Time128 codec, explicit record/version reference matrix, rateRational, curveWideF64 and wide adapters in short-main-wide-time-v1.md. Old record hash preimages and numeric semantics SHALL remain unchanged; old-to-new references SHALL be prohibited. Known rational provenance SHALL not be discarded through F64 or guessed from a decimal. Every time-bearing owner SHALL have an explicit compatible version. Storage validity SHALL not imply arithmetic/render readiness; overflow, unsupported conversion or runtime failure SHALL produce diagnostics and prevent successful artifact publication.

#### Scenario: Wide final placement
- **WHEN** a checked envelope produces a final value outside i64 but inside the new supported Time128 operation domain
- **THEN** the new version SHALL retain that exact value without narrowing through ordinary Rational APIs; old records SHALL remain interpretable only under their own version

#### Scenario: Constant and curve semantics are distinct
- **WHEN** a new rational-rate record receives exact content span 1/240 and rate 1
- **THEN** its asserted duration SHALL be exactly 1/240, without decimal round-trip
- **AND WHEN** a separately versioned F64 curve has a different derived duration
- **THEN** its declared numeric semantics SHALL remain explicit rather than silently converting the graph into a constant

### Requirement: Contained module-main envelope policy
New module-main transport SHALL use the exact rational 1/60 reference floor capped by positive parent duration and reconstruct canonical placement/duration with checked wide arithmetic. Zero endpoint-request width MAY be floor-expanded; reversed requests and nonpositive parent duration SHALL fail. Underlying continuous transport SHALL remain invertible. Prior span, operands, endpoints, projections and flags SHALL be reconstructed rather than trusted. Successful carried objects SHALL remain canonically contained; ordinary rate-invalid fallback SHALL not be misrepresented as successful containment, and Modules SHALL not take that fallback.

#### Scenario: Short main and historical floor
- **WHEN** a new-policy main shrinks from 1/60 to 1/120
- **THEN** its successfully carried window SHALL fit within the new main and carry the new policy version; historical records SHALL not be silently reconstructed using that floor

### Requirement: Checked wide media and output boundaries
The v3 evaluator SHALL use a core-owned wide source-map trace, not merely wide storage followed by unchecked i64 calls. Affine wide semantics and curve consumed-offset rounding SHALL be explicit new adapter rules; ordinary APIs SHALL retain their current behavior. V3 source-boundary accommodation SHALL use only the offset-domain sequence in short-main-wide-time-v1.md §6 as amended by §9.3: the candidate SHALL be Dec128(core-offset), or the largest admissible decimal strictly below the source length when the core offset or its enclosure reaches that length within the temporal budget; it SHALL not inherit the historical absolute-F64/nextDown fallback. Native PTS comparisons SHALL use exact lifts, while seek/frame/audio/mux boundaries SHALL enforce their actual representability and work limits. Feature sample extent SHALL use the same effective origin/lattice as feature evaluation and share one output-local endpoint with video/audio planning, without inventing samples for between-frame intervals.

#### Scenario: Interior-free short interval
- **WHEN** a canonical interval lies wholly between output sample instants
- **THEN** it SHALL contribute no invented frame; a sole interval containing sample zero SHALL include that sample in the output bound

#### Scenario: Wide source origin at terminal rounding
- **GIVEN** a valid active curve leaf with source origin 10^18, length 1 and an unrounded core offset near 0.9999996
- **WHEN** consumed-offset conversion reaches 1 but the declared interior-enclosure and error checks succeed
- **THEN** effective sourceTime SHALL be the checked wide origin plus the exact decimal of the actual unrounded offset, without converting the absolute source origin to F64
- **AND WHEN** the enclosure excess and width exceed the temporal budget, an active, coverage or positive-map proof fails, or checked addition fails
- **THEN** the result SHALL be a numeric diagnostic, not an invented inside sample

#### Scenario: Two-policy transport reconstruction
- **WHEN** legacy-compatible or module-contained transport is reconstructed at a raw boundary or a TOUCH-eligible exterior request
- **THEN** its exact policy table SHALL determine branches, producerVersion, numericPath and every flag; module-contained SHALL not require a legacyEnvelope

#### Scenario: Downstream conversion is not available
- **WHEN** an admitted stored record cannot satisfy a checked native seek, frame-counter or other required runtime boundary
- **THEN** the operation SHALL fail with a located diagnostic rather than round canonical time or publish a partial successful artifact
