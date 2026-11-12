## MODIFIED Requirements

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
