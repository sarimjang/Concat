## ADDED Requirements

### Requirement: Pixel rectangle on an effect layer

The system SHALL accept `setClipMaskRect` on a `Layer` clip and convert the box over the layer's picture, which is the output frame (effect-layers DD-5): the conversion SHALL be the one `Setting a mask from a pixel rectangle` defines with `Geometry.fitted` equal to the output frame `W × H` at the frame's top-left corner, no crop, no flips and the identity placement, so for `output-frame` `x` = ((x0 + x1)/2 − W/2)/W, `y` = ((y0 + y1)/2 − H/2)/H, `width` = (x1 − x0)/min(W, H), `height` = (y1 − y0)/min(W, H) and `rotation` 0, each edge first multiplied by W or H for `fraction`; `clip-picture` SHALL be the same frame with its origin at the centre. The layer's `scale`, `offsetX`, `offsetY`, `rotation`, `stretchX` and `stretchY`, and keys on them, SHALL NOT be read, so the layer needs no `atTime`; an `atTime` given is still refused outside the layer's span. Every other refusal of `Pixel rectangle refusals` and the undo step of `Pixel rectangle edits are one undo step` SHALL apply to a layer as to a picture clip, the output frame being its picture for the off-picture refusal. Video and Image conversion SHALL be unchanged.

Evidence: concat-project/src/commands/mask_rect.rs:51-71, concat-project/src/commands/mask_rect.rs:96-125, concat-project/src/mask_rect.rs:12-16, concat-project/src/mask_rect.rs:121-248, concat-project/src/commands/mod.rs:1003-1021, concat-project/src/commands/mask_rect.rs:450-596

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

## MODIFIED Requirements

### Requirement: Pixel rectangle refusals

The system SHALL refuse `setClipMaskRect` with `CommandError::MaskRect`, whose message says why, and change nothing, when: the clip does not exist on the active timeline; the clip is not a `Video`, `Image` or `Layer` clip (a `Text`, `Shape`, `Transition`, `ChapterOverlay`, `SoundLayer` or `Audio` clip has no picture a box can mask, and the message no longer lists a layer); the clip is a `Layer` and the space is `media-source`, with a message that a layer has no media; the clip's media has no known width and height; `x0 >= x1` or `y0 >= y1`; `shape` is `linear` or `mirror`; any of `maskX`, `maskY`, `maskWidth`, `maskHeight`, `maskRotation` is keyed; the space is `media-source` and the clip is stabilized; the space is `output-frame` and the clip is stretched unequally and turned by other than a multiple of 90 degrees; the box has no overlap of positive width and height with its space's picture (the output frame `0..W × 0..H` for `output-frame`, `Geometry.fitted` centred on its origin for `clip-picture`, the media's own size for `media-source`, each divided by its size for `fraction`), a box that only touches an edge counting as no overlap, while a box partly off the picture is converted as before; or the converted mask falls outside the range `ClipMask` holds (`x` and `y` within ±2, `width` and `height` within 0.01..4). A non-finite number SHALL be refused with `NotANumber`.

Evidence: concat-project/src/commands/mask_rect.rs:47-81, concat-project/src/mask_rect.rs:121-133, concat-project/src/mask_rect.rs:142-162, concat-project/src/mask_rect.rs:231-248, concat-project/src/mask_rect.rs:492-568, concat-project/src/commands/mask_rect.rs:376-423, concat-project/src/commands/mask_rect.rs:532-697, concat-project/src/commands/mod.rs:1093-1099, concat-project/src/commands/mod.rs:1365-1367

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

### Requirement: Pixel rectangle conversion over keyed placement

The system SHALL, for `space` `output-frame`, refuse `setClipMaskRect` with a message naming `atTime` when the clip has keys on `scale`, `offsetX`, `offsetY` or `rotation` and no `atTime` is given; when `atTime` is given it SHALL refuse a time outside `[start, start + duration]` of the clip and otherwise convert with each placement property's value at `at = (atTime - start) / duration`, as `Clip::value_at` computes it. `clip-picture` and `media-source` SHALL ignore placement keys. A `Layer` SHALL ignore its placement and placement keys in every space, so the `atTime` requirement does not apply to it.

Evidence: concat-project/src/commands/mask_rect.rs:82-125

#### Scenario: Keyed scale without atTime

- **WHEN** a clip's `scale` has keys and `setClipMaskRect` in `output-frame` carries no `atTime`
- **THEN** the command is refused with a message that names `atTime` and nothing changes

#### Scenario: Keyed scale with atTime

- **WHEN** a 4 s clip at 0 s has `scale` keys 1 at `at` 0 and 2 at `at` 1, and the box is given with `atTime` 2
- **THEN** the mask is converted at scale 1.5
