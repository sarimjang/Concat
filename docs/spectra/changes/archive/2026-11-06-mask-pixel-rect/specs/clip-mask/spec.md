## ADDED Requirements

### Requirement: Setting a mask from a pixel rectangle

The system SHALL provide the edit command `setClipMaskRect` with fields `clipId`, `rect` (`x0`, `y0`, `x1`, `y1`), `space` (exactly one of `output-frame`, `clip-picture`, `media-source`), `unit` (exactly one of `px`, `fraction`; `mask-units` is not accepted), and optional `atTime` (timeline seconds), `shape` (`rectangle` by default, or `circle`, `heart`, `star`) and `invert` (false by default). It SHALL replace the clip's mask with `ClipMask::of(shape)` whose `x`, `y`, `width`, `height` and `rotation` are converted from the rectangle over the clip's `Geometry.fitted` picture, with `invert` as given and `roundness` and `feather` zero, and SHALL write no field other than `Clip.mask`. In `output-frame` the origin is the frame's top-left corner and a fraction is of the frame's width or height; in `clip-picture` the origin is the picture's centre and a `px` is a pixel of `Geometry.fitted`, a fraction one of its width or height; in `media-source` the origin is the media's top-left corner and a `px` is a pixel of the media item's probed size, before crop and flips; y is down in all three. The conversion SHALL be: picture size `(fw, fh)` and its centred corner computed as `Geometry::of` computes them; for `media-source`, each edge taken through the crop rectangle and then mirrored when the clip is flipped; for `output-frame`, the rectangle's centre taken relative to the placed picture centre, turned back by the clip's rotation and divided by the per-axis scale (scale times stretch), its size divided by the scale, and the mask's `rotation` set to minus the clip's rotation; and finally `x` = centre x / `fw`, `y` = centre y / `fh`, `width` and `height` = size / min(`fw`, `fh`).

Evidence: concat-project/src/mask_rect.rs:117-244, concat-project/src/commands/mask_rect.rs:33-126, concat-project/src/commands/mod.rs:1003-1028, concat-project/src/commands/mod.rs:1475, concat-core/src/mask.rs:318-353, concat-render/src/plan.rs:1129-1160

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

### Requirement: Pixel rectangle conversion over keyed placement

The system SHALL, for `space` `output-frame`, refuse `setClipMaskRect` with a message naming `atTime` when the clip has keys on `scale`, `offsetX`, `offsetY` or `rotation` and no `atTime` is given; when `atTime` is given it SHALL refuse a time outside `[start, start + duration]` of the clip and otherwise convert with each placement property's value at `at = (atTime - start) / duration`, as `Clip::value_at` computes it. `clip-picture` and `media-source` SHALL ignore placement keys.

Evidence: concat-project/src/commands/mask_rect.rs:70-95

#### Scenario: Keyed scale without atTime

- **WHEN** a clip's `scale` has keys and `setClipMaskRect` in `output-frame` carries no `atTime`
- **THEN** the command is refused with a message that names `atTime` and nothing changes

#### Scenario: Keyed scale with atTime

- **WHEN** a 4 s clip at 0 s has `scale` keys 1 at `at` 0 and 2 at `at` 1, and the box is given with `atTime` 2
- **THEN** the mask is converted at scale 1.5

### Requirement: Pixel rectangle refusals

The system SHALL refuse `setClipMaskRect` with `CommandError::MaskRect`, whose message says why, and change nothing, when: the clip does not exist on the active timeline; the clip is not a `Video` or `Image` clip (a `Layer` has no picture space); the clip's media has no known width and height; `x0 >= x1` or `y0 >= y1`; `shape` is `linear` or `mirror`; any of `maskX`, `maskY`, `maskWidth`, `maskHeight`, `maskRotation` is keyed; the space is `media-source` and the clip is stabilized; the space is `output-frame` and the clip is stretched unequally and turned by other than a multiple of 90 degrees; the box has no overlap of positive width and height with its space's picture (the output frame `0..W × 0..H` for `output-frame`, `Geometry.fitted` centred on its origin for `clip-picture`, the media's own size for `media-source`, each divided by its size for `fraction`), a box that only touches an edge counting as no overlap, while a box partly off the picture is converted as before; or the converted mask falls outside the range `ClipMask` holds (`x` and `y` within ±2, `width` and `height` within 0.01..4). A non-finite number SHALL be refused with `NotANumber`.

Evidence: concat-project/src/commands/mask_rect.rs:47-69, concat-project/src/mask_rect.rs:117-129, concat-project/src/mask_rect.rs:138-158, concat-project/src/mask_rect.rs:227-244, concat-project/src/mask_rect.rs:488-564, concat-project/src/commands/mask_rect.rs:407-493, concat-project/src/commands/mod.rs:1087-1093, concat-project/src/commands/mod.rs:1359-1361

#### Scenario: A layer has no picture to mask

- **WHEN** `setClipMaskRect` names a `Layer` clip
- **THEN** the command is refused and the layer keeps no mask

#### Scenario: A box wholly off the frame is refused, one over its edge is kept

- **WHEN** on a 1920×1080 timeline `setClipMaskRect` gives the `output-frame` `px` box `[3000, 100, 3200, 300]`, then the box `[1900, 100, 2000, 300]`
- **THEN** the first is refused with a message that the box is wholly outside the output frame and that frame's size, 1920 x 1080 px, and the clip keeps no mask
- **AND** the second sets a mask centred 990 px right of the picture's centre

#### Scenario: A box past the range is refused, not clamped

- **WHEN** a box converts to `width` 5
- **THEN** the command is refused rather than storing `width` 4

### Requirement: Pixel rectangle edits are one undo step

The system SHALL record a `setClipMaskRect` that changes the mask as one undoable step: undo restores the previous mask (or none) and redo applies the converted mask again.

Evidence: concat-project/src/commands/mask_rect.rs:122-125, concat-project/src/commands/mask_rect.rs:252-273

#### Scenario: Undo and redo

- **WHEN** a clip with no mask gets `setClipMaskRect`, then undo, then redo
- **THEN** the clip has no mask after the undo and the converted mask after the redo
