# clip-mask Specification

## Purpose

Describes, as-is, a clip's shape mask (`ClipMask`): its stored fields and units, how commands and the MCP `clip_mask` tool set it, and how the renderer (CPU reference and GPU) interprets it over the clip's own picture rather than over the output frame. Animation of the mask's numbers is owned by the `keyframes` capability; this spec only states how keyed values reach the mask.

## Requirements

### Requirement: ClipMask fields and coordinate units

The system SHALL store a clip's mask as `Clip.mask: Option<ClipMask>` with fields `shape`, `x`, `y`, `width`, `height`, `rotation`, `roundness`, `feather`, `invert`, where `x` is the centre's offset from the picture's centre as a fraction of the picture's width (positive right), `y` is the offset as a fraction of the picture's height (positive down), `width` and `height` are fractions of the picture's shorter side, `rotation` is clockwise degrees about the mask centre, `roundness` and `feather` are `0..=1`, and `invert` keeps the outside of the shape.

Evidence: concat-project/src/model.rs:917-952, concat-project/src/model.rs:2347-2350, concat-core/src/mask.rs:94-121

#### Scenario: Offset units differ per axis, size units share the short side

- **WHEN** a mask has `x = 0.25`, `y = 0.25`, `width = 0.5`, `height = 0.5` on a 1920x1080 picture
- **THEN** its centre is 480 px right and 270 px down of the picture centre, and its box is 540 x 540 px (half the 1080 px shorter side each way)

#### Scenario: Invert is omitted from the document when false

- **WHEN** a mask with `invert = false` is serialised
- **THEN** the `invert` field is not written

### Requirement: Mask shapes and their wire names

The system SHALL support exactly the shapes `linear`, `mirror`, `circle`, `rectangle`, `heart`, `star` (lowercase on the wire), SHALL default to `circle`, and SHALL read an unknown or unreadable shape value as `circle` rather than failing.

Evidence: concat-project/src/model.rs:870-890, concat-project/src/model.rs:2216-2219, concat-core/src/mask.rs:19-37, concat-core/src/mask.rs:50-61

#### Scenario: Unknown shape name in a document

- **WHEN** a document's clip mask has `"shape": "hexagon"`
- **THEN** the mask is read with shape `circle` and the document still opens

### Requirement: Per-shape starting box and field defaults

The system SHALL give `ClipMask::of(shape)` the box (1.0, 1.0) for linear, (1.0, 0.33) for mirror, (0.8, 0.5) for rectangle and (0.66, 0.66) for circle, heart and star, centred with zero rotation, roundness, feather and no invert; and SHALL fill any field missing from a deserialised mask from `ClipMask::default()`, which is the circle's values, regardless of the shape given.

Evidence: concat-project/src/model.rs:927, concat-project/src/model.rs:954-958, concat-project/src/model.rs:969-990

#### Scenario: Rectangle sent without a size

- **WHEN** `clip_mask` is called with `mask: {"shape": "rectangle"}` and no `width`/`height`
- **THEN** the stored mask is a rectangle with `width = 0.66` and `height = 0.66` (the circle default), not 0.8 x 0.5

### Requirement: Mask value ranges and tidying

The system SHALL clamp `x` and `y` to `[-2.0, 2.0]`, `width` and `height` to `[0.01, 4.0]`, and `roundness` and `feather` to `[0, 1]`, SHALL leave `rotation` unwrapped, and SHALL replace a non-finite number with the value of a fresh mask of the same shape when tidying (on `updateClip` and when a document is read).

Evidence: concat-project/src/model.rs:960-967, concat-project/src/model.rs:992-1007, concat-project/src/model.rs:1024-1054, concat-project/src/model.rs:2557

#### Scenario: Oversized box is clamped

- **WHEN** a mask with `width = 10` is set via `updateClip`
- **THEN** the stored `width` is 4.0

### Requirement: Setting and removing a mask through updateClip

The system SHALL set a clip's mask only through the `updateClip` command's `patch.mask` (absent = unchanged, `null` = remove, value = replace after `ClipMask::tidy`), SHALL refuse the whole command with `NotANumber` when any mask number is non-finite, and SHALL keep the clip's mask keys when the mask is removed.

Evidence: concat-project/src/commands/mod.rs:136-148, concat-project/src/commands/properties.rs:64-66, concat-project/src/commands/mod.rs:1297-1307, concat-project/src/commands/mod.rs:1389-1391

#### Scenario: Removing the mask keeps its keys

- **WHEN** a clip has `maskX` keys and `updateClip` is applied with `patch.mask = null`
- **THEN** `Clip.mask` becomes `None` while the `maskX` keys stay in `Clip.keys`

#### Scenario: NaN in a mask is refused

- **WHEN** `updateClip` carries a mask with a non-finite `feather`
- **THEN** the command fails with `NotANumber` and nothing changes

### Requirement: MCP clip_mask tool is a pass-through to updateClip

The system SHALL expose MCP tool `clip_mask` with exactly the arguments `path`, `clipId`, `mask` (the `ClipMask` schema or `null`), SHALL reject any other argument as unknown, and SHALL translate the call into an `updateClip` edit whose patch contains only `mask`, without converting any coordinates.

Evidence: concat-mcp/src/tools.rs:4-11, concat-mcp/src/tools.rs:335-345, concat-mcp/src/tools.rs:712-726, concat-mcp/src/tools.rs:828-850

#### Scenario: Extra argument rejected

- **WHEN** `clip_mask` is called with an additional field `rect`
- **THEN** the call fails with `invalid arguments: unknown field`rect``

#### Scenario: Values arrive unchanged

- **WHEN** `clip_mask` is called with `mask: {"shape":"rectangle","x":0.1,"y":-0.2,"width":0.3,"height":0.2}`
- **THEN** an `updateClip` edit with `patch.mask` holding those same numbers is applied

### Requirement: Mask is drawn over the clip's fitted picture

The system SHALL evaluate the mask in the clip's picture space: the `u,v` coordinates span `0..1` across the picture as it is seen (after crop and flips), the picture's width and height used for aspect and short-side units are `Geometry.fitted` (the crop rectangle contain-fitted into the output frame and multiplied by the layer's `overscan`, which is 1 for every picture except a title whose canvas grew past the frame to hold its ink, before the clip's scale and stretch), and the mask therefore moves, scales and rotates with the clip's placement.

Evidence: concat-project/src/model.rs:917-921, concat-render/src/plan.rs:345-359, concat-render/src/plan.rs:582-658, concat-render/src/plan.rs:297-302, concat-render/src/gpu.rs:58-62, concat-render/src/gpu.rs:231

#### Scenario: 4:3 source in a 16:9 frame

- **WHEN** a 1440x1080 clip (no crop, scale 1) sits in a 1920x1080 output and its mask has `x = 0.5`
- **THEN** the mask centre is offset by 720 px (half the 1440 px picture width), not 960 px

#### Scenario: Scaled clip carries its mask

- **WHEN** the clip's `scale` is set to 2
- **THEN** the mask's numbers are unchanged and the masked region doubles in size in the frame with the picture

### Requirement: Mask coverage arithmetic

The system SHALL compute coverage as a signed distance in short-side units: offset `dx = (u - 0.5 - x) * width/short`, `dy = (v - 0.5 - y) * height/short`, rotated back by the mask rotation, distance to the shape with half box `(width/2, height/2)` (each at least 1e-4) and corner radius `roundness * min(half_w, half_h)`, then `kept = 1 - smoothstep(-band/2, band/2, d)` with `band = max(feather * 0.5, one output pixel in short-side units)`, inverted when `invert` is set; the GPU shader SHALL run a line-for-line copy of this.

Evidence: concat-core/src/mask.rs:1-17, concat-core/src/mask.rs:162-215, concat-render/src/plan.rs:355-358, concat-render/src/gpu.rs:158-168

#### Scenario: Hard edge still anti-aliased

- **WHEN** `feather = 0`
- **THEN** the coverage band is one output pixel wide in short-side units, not zero

#### Scenario: Linear and mirror ignore width

- **WHEN** the shape is `linear`
- **THEN** only the sign of the rotated `y` offset decides coverage; for `mirror`, `|y| - height/2` does

### Requirement: Mask weighs the picture after effects and with other mattes

The system SHALL apply the shape mask in the compositor as a multiplier on the layer's alpha together with the cutout matte, wipe edges and opacity, after the clip's effect chain has run over the picture.

Evidence: concat-render/src/plan.rs:19-22, concat-render/src/plan.rs:282-290, concat-render/src/gpu.rs:224-233

#### Scenario: Mask combined with cutout

- **WHEN** a clip has both a cutout matte and a circle mask
- **THEN** a pixel's alpha is the product of the matte's alpha and the circle's coverage (and opacity)

### Requirement: Mask reaches export for every picture clip

The system SHALL carry `Clip.mask` into the export plan for `Video` and `Image` clips, and for `Text` and `Shape` clips on the still each is painted to (an `Audio` clip's mask is dropped; `Layer`, `SoundLayer` and `Transition` clips do not take this path and their flattening carries no mask; `Layer` and `Transition` flattening is defined by the effect-layers capability), the monitor's painted stills carrying it alike, and convert it with `ClipMask::engine()` to the engine's `ShapeMask`, and SHALL evaluate the per-frame mask from the clip's mask plus its keyed numbers; a clip with keys on mask properties but no mask SHALL render unmasked.

Evidence: concat-export/src/flatten.rs:52-59, concat-export/src/flatten.rs:68-79, concat-export/src/flatten.rs:120-133, concat-export/src/flatten.rs:199-201, concat-host/src/titles.rs:338, concat-export/src/resolve.rs:351, concat-project/src/model.rs:1056-1069, concat-core/src/timeline.rs:258-266, concat-render/src/plan.rs:854, concat-text/src/lib.rs:18-25, concat-text/src/lib.rs:200-216, concat-host/src/titles.rs:321-328, concat-export/src/resolve.rs:352

#### Scenario: Mask keys without a mask

- **WHEN** a clip has `maskX` keys but `Clip.mask` is `None`
- **THEN** `mask_at` returns `None` and the picture is drawn whole

#### Scenario: Mask on a Text or Shape clip

- **WHEN** a `Text` or `Shape` clip has a `mask` value (and keys on its mask numbers) and the timeline is previewed or exported
- **THEN** the still it is painted to carries that mask and those keys, and only the masked part of the title or shape is drawn; the still is the output frame, grown by the same margin on both sides of each axis a title's ink runs past the frame's edge, so the mask's fractions are of that still, which is the frame itself for a shape and for a title inside the frame

## Known Gaps

- The "picture" size (`Geometry.fitted`) is not reported through MCP, so a caller writing a `clip-picture` box in px has to work it out; `output-frame` and `media-source` boxes do not need it (mask-pixel-rect, concat-egy.3.4).
- `setClipMaskRect` refuses a box with no overlap with its space's picture, but a `media-source` box wholly inside the cropped-away part of the source, or an `output-frame` box wholly in the letterbox beside a fitted clip, is still accepted and masks the clip away (mask-pixel-rect design DD-4).
- A box smaller than `MIN_SIZE` (1% of the fitted short side, about 10.8 px at 1080p) is refused; callers widen small detection boxes first (concat-egy.6.9).
- Region-sourced masks with "empty means not redacted" semantics do not exist; only the shape mask and the cutout matte exist (concat-egy.6.4).
- Mask tracking into keyframes does not exist (concat-egy.6.6).
