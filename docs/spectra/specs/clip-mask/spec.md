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

---
### Requirement: Mask shapes and their wire names

The system SHALL support exactly the shapes `linear`, `mirror`, `circle`, `rectangle`, `heart`, `star` (lowercase on the wire), SHALL default to `circle`, and SHALL read an unknown or unreadable shape value as `circle` rather than failing.

Evidence: concat-project/src/model.rs:870-890, concat-project/src/model.rs:2216-2219, concat-core/src/mask.rs:19-37, concat-core/src/mask.rs:50-61

#### Scenario: Unknown shape name in a document

- **WHEN** a document's clip mask has `"shape": "hexagon"`
- **THEN** the mask is read with shape `circle` and the document still opens

---
### Requirement: Per-shape starting box and field defaults

The system SHALL give `ClipMask::of(shape)` the box (1.0, 1.0) for linear, (1.0, 0.33) for mirror, (0.8, 0.5) for rectangle and (0.66, 0.66) for circle, heart and star, centred with zero rotation, roundness, feather and no invert; and SHALL fill any field missing from a deserialised mask from `ClipMask::default()`, which is the circle's values, regardless of the shape given.

Evidence: concat-project/src/model.rs:927, concat-project/src/model.rs:954-958, concat-project/src/model.rs:969-990

#### Scenario: Rectangle sent without a size

- **WHEN** `clip_mask` is called with `mask: {"shape": "rectangle"}` and no `width`/`height`
- **THEN** the stored mask is a rectangle with `width = 0.66` and `height = 0.66` (the circle default), not 0.8 x 0.5

---
### Requirement: Mask value ranges and tidying

The system SHALL clamp `x` and `y` to `[-2.0, 2.0]`, `width` and `height` to `[0.01, 4.0]`, and `roundness` and `feather` to `[0, 1]`, SHALL leave `rotation` unwrapped, and SHALL replace a non-finite number with the value of a fresh mask of the same shape when tidying (on `updateClip` and when a document is read).

Evidence: concat-project/src/model.rs:960-967, concat-project/src/model.rs:992-1007, concat-project/src/model.rs:1024-1054, concat-project/src/model.rs:2557

#### Scenario: Oversized box is clamped

- **WHEN** a mask with `width = 10` is set via `updateClip`
- **THEN** the stored `width` is 4.0

---
### Requirement: Setting and removing a mask through updateClip

The system SHALL set a clip's mask only through the `updateClip` command's `patch.mask` (absent = unchanged, `null` = remove, value = replace after `ClipMask::tidy`), SHALL refuse the whole command with `NotANumber` when any mask number is non-finite, and SHALL keep the clip's mask keys when the mask is removed.

Evidence: concat-project/src/commands/mod.rs:138-150, concat-project/src/commands/properties.rs:64-66, concat-project/src/commands/mod.rs:1347-1357, concat-project/src/commands/mod.rs:1446-1448

#### Scenario: Removing the mask keeps its keys

- **WHEN** a clip has `maskX` keys and `updateClip` is applied with `patch.mask = null`
- **THEN** `Clip.mask` becomes `None` while the `maskX` keys stay in `Clip.keys`

#### Scenario: NaN in a mask is refused

- **WHEN** `updateClip` carries a mask with a non-finite `feather`
- **THEN** the command fails with `NotANumber` and nothing changes

---
### Requirement: MCP clip_mask tool is a pass-through to updateClip

The system SHALL expose MCP tool `clip_mask` with exactly the arguments `path`, `clipId`, `mask` (the `ClipMask` schema or `null`), SHALL reject any other argument as unknown, and SHALL translate the call into an `updateClip` edit whose patch contains only `mask`, without converting any coordinates.

Evidence: concat-mcp/src/tools.rs:4-11, concat-mcp/src/tools.rs:411-419, concat-mcp/src/tools.rs:967-981, concat-mcp/src/tools.rs:1267-1289

#### Scenario: Extra argument rejected

- **WHEN** `clip_mask` is called with an additional field `rect`
- **THEN** the call fails with `invalid arguments: unknown field`rect``

#### Scenario: Values arrive unchanged

- **WHEN** `clip_mask` is called with `mask: {"shape":"rectangle","x":0.1,"y":-0.2,"width":0.3,"height":0.2}`
- **THEN** an `updateClip` edit with `patch.mask` holding those same numbers is applied

---
### Requirement: Mask is drawn over the clip's fitted picture

The system SHALL evaluate the mask in the clip's picture space: the `u,v` coordinates span `0..1` across the picture as it is seen (after crop and flips), the picture's width and height used for aspect and short-side units are `Geometry.fitted` (the crop rectangle contain-fitted into the output frame and multiplied by the layer's `overscan`, which is 1 for every picture except a title whose canvas grew past the frame to hold its ink, before the clip's scale and stretch), and the mask therefore moves, scales and rotates with the clip's placement.

Evidence: concat-project/src/model.rs:917-921, concat-render/src/plan.rs:345-359, concat-render/src/plan.rs:582-658, concat-render/src/plan.rs:297-302, concat-render/src/gpu.rs:58-62, concat-render/src/gpu.rs:231

#### Scenario: 4:3 source in a 16:9 frame

- **WHEN** a 1440x1080 clip (no crop, scale 1) sits in a 1920x1080 output and its mask has `x = 0.5`
- **THEN** the mask centre is offset by 720 px (half the 1440 px picture width), not 960 px

#### Scenario: Scaled clip carries its mask

- **WHEN** the clip's `scale` is set to 2
- **THEN** the mask's numbers are unchanged and the masked region doubles in size in the frame with the picture

---
### Requirement: Mask coverage arithmetic

The system SHALL compute coverage as a signed distance in short-side units: offset `dx = (u - 0.5 - x) * width/short`, `dy = (v - 0.5 - y) * height/short`, rotated back by the mask rotation, distance to the shape with half box `(width/2, height/2)` (each at least 1e-4) and corner radius `roundness * min(half_w, half_h)`, then `kept = 1 - smoothstep(-band/2, band/2, d)` with `band = max(feather * 0.5, one output pixel in short-side units)`, inverted when `invert` is set; the GPU shader SHALL run a line-for-line copy of this.

Evidence: concat-core/src/mask.rs:1-17, concat-core/src/mask.rs:162-215, concat-render/src/plan.rs:355-358, concat-render/src/gpu.rs:158-168

#### Scenario: Hard edge still anti-aliased

- **WHEN** `feather = 0`
- **THEN** the coverage band is one output pixel wide in short-side units, not zero

#### Scenario: Linear and mirror ignore width

- **WHEN** the shape is `linear`
- **THEN** only the sign of the rotated `y` offset decides coverage; for `mirror`, `|y| - height/2` does

---
### Requirement: Mask weighs the picture after effects and with other mattes

The system SHALL apply the shape mask in the compositor as a multiplier on the layer's alpha together with the cutout matte, wipe edges and opacity, after the clip's effect chain has run over the picture.

Evidence: concat-render/src/plan.rs:19-22, concat-render/src/plan.rs:282-290, concat-render/src/gpu.rs:224-233

#### Scenario: Mask combined with cutout

- **WHEN** a clip has both a cutout matte and a circle mask
- **THEN** a pixel's alpha is the product of the matte's alpha and the circle's coverage (and opacity)

---
### Requirement: Mask reaches export for every picture clip

The system SHALL carry `Clip.mask` into the export plan for `Video` and `Image` clips, and for `Text` and `Shape` clips on the still each is painted to (an `Audio` clip's mask is dropped; `Layer`, `SoundLayer` and `Transition` clips do not take this path and their flattening carries no mask; `Layer` and `Transition` flattening is defined by the effect-layers capability), the monitor's painted stills carrying it alike, and convert it with `ClipMask::engine()` to the engine's `ShapeMask`, and SHALL evaluate the per-frame mask from the clip's mask plus its keyed numbers; a clip with keys on mask properties but no mask SHALL render unmasked.

Evidence: concat-export/src/flatten.rs:52-59, concat-export/src/flatten.rs:69-85, concat-export/src/flatten.rs:126-139, concat-export/src/flatten.rs:205-207, concat-host/src/titles.rs:338, concat-export/src/resolve.rs:380, concat-project/src/model.rs:1056-1069, concat-core/src/timeline.rs:258-266, concat-render/src/plan.rs:871, concat-text/src/lib.rs:18-25, concat-text/src/lib.rs:200-216, concat-host/src/titles.rs:321-328, concat-export/src/resolve.rs:381

#### Scenario: Mask keys without a mask

- **WHEN** a clip has `maskX` keys but `Clip.mask` is `None`
- **THEN** `mask_at` returns `None` and the picture is drawn whole

#### Scenario: Mask on a Text or Shape clip

- **WHEN** a `Text` or `Shape` clip has a `mask` value (and keys on its mask numbers) and the timeline is previewed or exported
- **THEN** the still it is painted to carries that mask and those keys, and only the masked part of the title or shape is drawn; the still is the output frame, grown by the same margin on both sides of each axis a title's ink runs past the frame's edge, so the mask's fractions are of that still, which is the frame itself for a shape and for a title inside the frame

---
### Requirement: Setting a mask from a pixel rectangle

The system SHALL provide the edit command `setClipMaskRect` with fields `clipId`, `rect` (`x0`, `y0`, `x1`, `y1`), `space` (exactly one of `output-frame`, `clip-picture`, `media-source`), `unit` (exactly one of `px`, `fraction`; `mask-units` is not accepted), and optional `atTime` (timeline seconds), `shape` (`rectangle` by default, or `circle`, `heart`, `star`) and `invert` (false by default). It SHALL replace the clip's mask with `ClipMask::of(shape)` whose `x`, `y`, `width`, `height` and `rotation` are converted from the rectangle over the clip's `Geometry.fitted` picture, with `invert` as given and `roundness` and `feather` zero, and SHALL write no field other than `Clip.mask`. In `output-frame` the origin is the frame's top-left corner and a fraction is of the frame's width or height; in `clip-picture` the origin is the picture's centre and a `px` is a pixel of `Geometry.fitted`, a fraction one of its width or height; in `media-source` the origin is the media's top-left corner and a `px` is a pixel of the media item's probed size, before crop and flips; y is down in all three. The conversion SHALL be: picture size `(fw, fh)` and its centred corner computed as `Geometry::of` computes them; for `media-source`, each edge taken through the crop rectangle and then mirrored when the clip is flipped; for `output-frame`, the rectangle's centre taken relative to the placed picture centre, turned back by the clip's rotation and divided by the per-axis scale (scale times stretch), its size divided by the scale, and the mask's `rotation` set to minus the clip's rotation; and finally `x` = centre x / `fw`, `y` = centre y / `fh`, `width` and `height` = size / min(`fw`, `fh`).

Evidence: concat-project/src/mask_rect.rs:121-248, concat-project/src/commands/mask_rect.rs:33-147, concat-project/src/commands/mod.rs:1005-1036, concat-project/src/commands/mod.rs:1532, concat-core/src/mask.rs:318-353, concat-render/src/plan.rs:1146-1177

#### Scenario: A box on a picture that fills the frame

- **WHEN** a 1920x1080 video clip fills a 1920x1080 frame and `setClipMaskRect` is applied with `rect` (860, 440)-(1060, 640), `space` `output-frame`, `unit` `px`
- **THEN** the clip's mask is a rectangle with `x` 0, `y` 0, `width` and `height` 200/1080, and rotation 0

#### Scenario: The same box in fractions

- **WHEN** the same clip gets `rect` (860/1920, 440/1080)-(1060/1920, 640/1080), `space` `output-frame`, `unit` `fraction`
- **THEN** the mask equals the one the `px` box gave

##### Example: conversions the tests assert

| Clip | Box | Mask (x, y, width, height, rotation) |
| --- | --- | --- |
| 1440x1080 media fitted in 1920x1080 (bars) | output-frame px (240, 0)-(600, 270) | (-0.375, -0.375, 1/3, 0.25, 0) |
| 1920x1080 media, scale 2, offsetX 0.1, in 1920x1080 | output-frame px (1152, 540)-(1352, 740) | (50/1920, 50/1080, 100/1080, 100/1080, 0) |
| 1920x1080 media, rotation 90, in 1920x1080 | output-frame px (860, 590)-(1060, 690) | (100/1920, 0, 200/1080, 100/1080, -90) |
| 1920x1080 media, crop left 0.25, in 1920x1080 | media-source px (480, 0)-(840, 270) | (-0.375, -0.375, 1/3, 0.25, 0) |
| same, flipped left to right | media-source px (480, 0)-(840, 270) | (0.375, -0.375, 1/3, 0.25, 0) |
| 1440x1080 media fitted in 1920x1080 | clip-picture fraction (-0.5, -0.5)-(0, 0) | (-0.25, -0.25, 2/3, 0.5, 0) |
| 1440x1080 media fitted in 1920x1080 | clip-picture px (-720, -540)-(0, 0) | (-0.25, -0.25, 2/3, 0.5, 0) |

#### Scenario: The rendered mask lands on the requested pixels

- **WHEN** a clip that is fitted with bars, one that fills the frame and is moved, and one that is turned each get a `setClipMaskRect` box in `output-frame` px, and the frame is drawn by `preview_frame` at the timeline's size
- **THEN** the drawn picture's bounding box is the requested rectangle to within 1 px on every edge

#### Scenario: Old masks read and write as before

- **WHEN** a document whose clips carry masks set through `updateClip` or `clip_mask` is opened and saved without using `setClipMaskRect`
- **THEN** the saved document is byte-identical to the one read

---
### Requirement: Pixel rectangle conversion over keyed placement

The system SHALL, for `space` `output-frame`, refuse `setClipMaskRect` with a message naming `atTime` when the clip has keys on `scale`, `offsetX`, `offsetY` or `rotation` and no `atTime` is given; when `atTime` is given it SHALL refuse a time outside `[start, start + duration]` of the clip and otherwise convert with each placement property's value at `at = (atTime - start) / duration`, as `Clip::value_at` computes it. `clip-picture` and `media-source` SHALL ignore placement keys. A `Layer` SHALL ignore its placement and placement keys in every space, so the `atTime` requirement does not apply to it.

Evidence: concat-project/src/commands/mask_rect.rs:82-125

#### Scenario: Keyed scale without atTime

- **WHEN** a clip's `scale` has keys and `setClipMaskRect` in `output-frame` carries no `atTime`
- **THEN** the command is refused with a message that names `atTime` and nothing changes

#### Scenario: Keyed scale with atTime

- **WHEN** a 4 s clip at 0 s has `scale` keys 1 at `at` 0 and 2 at `at` 1, and the box is given with `atTime` 2
- **THEN** the mask is converted at scale 1.5

---
### Requirement: Pixel rectangle refusals

The system SHALL refuse `setClipMaskRect` with `CommandError::MaskRect`, whose message says why, and change nothing, when: the clip does not exist on the active timeline; the clip is not a `Video`, `Image` or `Layer` clip (a `Text`, `Shape`, `Transition`, `ChapterOverlay`, `SoundLayer` or `Audio` clip has no picture a box can mask, and the message no longer lists a layer); the clip is a `Layer` and the space is `media-source`, with a message that a layer has no media; the clip's media has no known width and height; `x0 >= x1` or `y0 >= y1`; `shape` is `linear` or `mirror`; any of `maskX`, `maskY`, `maskWidth`, `maskHeight`, `maskRotation` is keyed; the space is `media-source` and the clip is stabilized; the space is `output-frame` and the clip is stretched unequally and turned by other than a multiple of 90 degrees; the box has no overlap of positive width and height with its space's picture (the output frame `0..W × 0..H` for `output-frame`, `Geometry.fitted` centred on its origin for `clip-picture`, the media's own size for `media-source`, each divided by its size for `fraction`), a box that only touches an edge counting as no overlap, while a box partly off the picture is converted as before; or the converted mask falls outside the range `ClipMask` holds (`x` and `y` within ±2, `width` and `height` at most 4). A converted `width` or `height` below `ClipMask::MIN_SIZE` (0.01 of the picture's shorter side, about 10.8 px at 1080p) SHALL NOT be refused: that side SHALL be widened to `MIN_SIZE` around the same centre, the other side kept, and the edit's reply SHALL carry `notes`, a list of sentences, with one saying the box was widened to the smallest a mask holds. `addRedactionLayers`, which converts its boxes the same way, SHALL widen and note them likewise. A reply with nothing to note SHALL leave `notes` out, in the API's edit view and in the MCP summary alike. A non-finite number SHALL be refused with `NotANumber`.

Evidence: concat-project/src/notes.rs:1-26, concat-project/src/mask_rect.rs:236-243, concat-project/src/mask_rect.rs:257-258, concat-project/src/editor.rs:268-269, concat-host/src/session.rs:276-279, concat-mcp/src/summary.rs:94-96, concat-project/src/commands/mask_rect.rs:47-81, concat-project/src/mask_rect.rs:121-133, concat-project/src/mask_rect.rs:142-162, concat-project/src/mask_rect.rs:231-248, concat-project/src/mask_rect.rs:545-621, concat-project/src/commands/mask_rect.rs:376-423, concat-project/src/commands/mask_rect.rs:532-697, concat-project/src/commands/mod.rs:1130-1143, concat-project/src/commands/mod.rs:1409-1411

#### Scenario: A title or a sound layer has no picture to mask

- **WHEN** `setClipMaskRect` names a `Text` clip or a `SoundLayer` clip
- **THEN** the command is refused with a message beginning "Only a video or a still" and the clip keeps no mask

#### Scenario: A box wholly off the frame is refused, one over its edge is kept

- **WHEN** on a 1920×1080 timeline `setClipMaskRect` gives the `output-frame` `px` box `[3000, 100, 3200, 300]`, then the box `[1900, 100, 2000, 300]`
- **THEN** the first is refused with a message that the box is wholly outside the output frame and that frame's size, 1920 x 1080 px, and the clip keeps no mask
- **AND** the second sets a mask centred 990 px right of the picture's centre

#### Scenario: A box past the range is refused, not clamped

- **WHEN** a box converts to `width` 5
- **THEN** the command is refused rather than storing `width` 4

#### Scenario: A layer is accepted

- **WHEN** `setClipMaskRect` names a `Layer` clip with an `output-frame` box that overlaps the frame
- **THEN** the command is accepted and the layer's mask is the converted box

#### Scenario: A media-source box on a layer is refused

- **WHEN** `setClipMaskRect` names a `Layer` clip with `space` `media-source`
- **THEN** the command is refused with the message "A layer has no media, so there is no media-source box; its picture is the output frame, so give the box in output-frame (clip-picture is the same frame, origin its centre)." and the layer keeps no mask

---

#### Scenario: A box narrower than the smallest is widened

- **WHEN** `setClipMaskRect` gets the `output-frame` `px` box (958, 500)-(962, 600) on a clip filling a 1920x1080 timeline
- **THEN** the clip's mask is at `x` 0, `y` 10/1080, `width` 0.01 (not 4/1080) and `height` 100/1080, and the reply's `notes` holds one sentence saying the box was widened

---
### Requirement: Pixel rectangle edits are one undo step

The system SHALL record a `setClipMaskRect` that changes the mask as one undoable step: undo restores the previous mask (or none) and redo applies the converted mask again.

Evidence: concat-project/src/commands/mask_rect.rs:143-146, concat-project/src/commands/mask_rect.rs:273-294

#### Scenario: Undo and redo

- **WHEN** a clip with no mask gets `setClipMaskRect`, then undo, then redo
- **THEN** the clip has no mask after the undo and the converted mask after the redo

---
### Requirement: Pixel rectangle on an effect layer

The system SHALL accept `setClipMaskRect` on a `Layer` clip and convert the box over the layer's picture, which is the output frame (effect-layers DD-5): the conversion SHALL be the one `Setting a mask from a pixel rectangle` defines with `Geometry.fitted` equal to the output frame `W × H` at the frame's top-left corner, no crop, no flips and the identity placement, so for `output-frame` `x` = ((x0 + x1)/2 − W/2)/W, `y` = ((y0 + y1)/2 − H/2)/H, `width` = (x1 − x0)/min(W, H), `height` = (y1 − y0)/min(W, H) and `rotation` 0, each edge first multiplied by W or H for `fraction`; `clip-picture` SHALL be the same frame with its origin at the centre. The layer's `scale`, `offsetX`, `offsetY`, `rotation`, `stretchX` and `stretchY`, and keys on them, SHALL NOT be read, so the layer needs no `atTime`; an `atTime` given is still refused outside the layer's span. Every other refusal of `Pixel rectangle refusals` and the undo step of `Pixel rectangle edits are one undo step` SHALL apply to a layer as to a picture clip, the output frame being its picture for the off-picture refusal. Video and Image conversion SHALL be unchanged.

Evidence: concat-project/src/commands/mask_rect.rs:51-71, concat-project/src/commands/mask_rect.rs:96-125, concat-project/src/mask_rect.rs:12-16, concat-project/src/mask_rect.rs:121-248, concat-project/src/commands/mod.rs:1005-1023, concat-project/src/commands/mask_rect.rs:450-596

#### Scenario: A frame box on a layer is the box on the frame

- **WHEN** on a 1920x1080 timeline `setClipMaskRect` names a `Layer` with `rect` (0, 0)-(480, 270), `space` `output-frame`, `unit` `px`
- **THEN** the layer's mask is a rectangle with `x` −0.375, `y` −0.375, `width` 480/1080, `height` 270/1080 and `rotation` 0
- **AND** the `fraction` box (860/1920, 440/1080)-(1060/1920, 640/1080) gives `x` 0, `y` 0, `width` and `height` 200/1080
- **AND** the `clip-picture` `px` box (−960, −540)-(−480, −270) gives the same mask as the first box

#### Scenario: A layer's placement does not move its box

- **WHEN** the layer has `scale` 2, `offsetX` 0.2, `offsetY` −0.1, `rotation` 30, `stretchX` 1.5 and keys on `rotation`, and `setClipMaskRect` gives the `output-frame` `px` box (860, 440)-(1060, 640) with no `atTime`
- **THEN** the command is accepted and the mask is `x` 0, `y` 0, `width` and `height` 200/1080, as on an unplaced layer

#### Scenario: The rendered layer mask lands on the requested pixels

- **WHEN** a red full-frame picture on a 400x300 timeline is under a `concat.mono` layer that gets the `output-frame` `px` box (100, 60)-(260, 200), and `preview_frame` draws the frame at the timeline's size
- **THEN** the pixels the layer changed have the bounding box (100, 60)-(260, 200) to within 1 px on every edge, and every pixel outside the box widened by 1 px equals the frame drawn without the layer

## Known Gaps

- The "picture" size (`Geometry.fitted`) is not reported through MCP, so a caller writing a `clip-picture` box in px has to work it out; `output-frame` and `media-source` boxes do not need it (mask-pixel-rect, concat-egy.3.4).
- `setClipMaskRect` refuses a box with no overlap with its space's picture, but a `media-source` box wholly inside the cropped-away part of the source, or an `output-frame` box wholly in the letterbox beside a fitted clip, is still accepted and masks the clip away (mask-pixel-rect design DD-4).
- Region-sourced masks with "empty means not redacted" semantics do not exist; only the shape mask and the cutout matte exist (concat-egy.6.4).
- Mask tracking into keyframes does not exist (concat-egy.6.6).
