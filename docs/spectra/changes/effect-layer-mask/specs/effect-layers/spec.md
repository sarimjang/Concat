## ADDED Requirements

### Requirement: Layer mask space and states

The system SHALL treat a `Layer` clip's `Clip.mask` as its `layer-mask`, evaluated over the output frame: for a layer, `clip-picture` SHALL equal `output-frame` (DD-5), so the mask's `x` is a fraction of the output width from the frame's centre, `y` a fraction of the output height, and `width`, `height` and `feather` fractions of the output's shorter side, with one output pixel as the narrowest edge band; the layer's `scale`, `offsetX`, `offsetY`, `rotation` and stretch SHALL NOT move the mask. At each output pixel the treated picture SHALL be kept over the untreated picture by the layer's strength at that time multiplied by the mask's coverage there (the same coverage arithmetic as a picture clip's shape mask). Three states SHALL be distinguishable: a layer with no mask treats the whole frame; a layer with a mask treats only where the coverage is above zero; a layer whose mask covers no pixel of the output frame (the empty layer-mask, canonically a shape lying wholly outside the frame, such as a `rectangle` at `x = 2`, `y = 2` with `width` and `height` 0.01 and `invert` false) treats no pixel, leaving every pixel equal to the frame drawn without that layer. `invert` SHALL treat the outside of the shape and leave the inside untreated; `feather` SHALL blend treated and untreated pictures across the edge band by the coverage. Keys on `maskX`, `maskY`, `maskWidth`, `maskHeight`, `maskRotation`, `maskRoundness` and `maskFeather` SHALL move the layer's mask over time at the layer's `clipFraction`; mask keys on a layer with no mask SHALL leave it treating the whole frame. A `SoundLayer` SHALL carry no layer-mask.

Evidence: concat-export/src/flatten.rs:66-86, concat-export/src/resolve.rs:221-289, concat-export/src/resolve.rs:346-366, concat-render/src/plan.rs:729-758, concat-render/src/gpu.rs:1662-1714, concat-render/src/gpu.rs:1894-1931

#### Scenario: Pixelate only inside the mask

- **WHEN** a video fills a 1920x1080 frame, a `Layer` above it carries `concat.pixelate` and the mask `{shape: rectangle, x: 0, y: 0, width: 0.4, height: 0.4}`, and the frame is exported or previewed
- **THEN** the picture is pixelated inside the 432x432 px box centred on the frame, and every pixel outside that box and its one-pixel edge band equals the frame drawn without the layer

#### Scenario: No mask treats the whole frame

- **WHEN** the same layer has no mask
- **THEN** the whole frame is pixelated, as before this change

##### Example: the three states on one 64x36 frame

| Layer mask | Pixels changed by the layer |
| --- | --- |
| none | the whole frame (more than three quarters of the pixels differ) |
| rectangle `x` 0, `y` 0, `width` and `height` 0.4 | only those inside the 14.4 x 14.4 px box centred at (32, 18) and its one-pixel edge band |
| rectangle `x` 2, `y` 2, `width` and `height` 0.01 | none: the frame equals the one drawn without the layer, byte for byte |

#### Scenario: An empty layer-mask treats nothing

- **WHEN** the layer's mask is `{shape: rectangle, x: 2, y: 2, width: 0.01, height: 0.01}`
- **THEN** every pixel of the frame equals the frame drawn without the layer

#### Scenario: Inverted layer-mask

- **WHEN** the mask of the first scenario has `invert: true`
- **THEN** the picture is pixelated outside the box and left untreated inside it

#### Scenario: Feathered edge

- **WHEN** the mask has `feather` 0.5
- **THEN** pixels in the edge band are between the treated and the untreated picture

#### Scenario: Keyed mask moves over time

- **WHEN** a layer from 0 s to 4 s has `maskX` keys -0.25 at `at` 0 and 0.25 at `at` 1
- **THEN** at 0 s the treated region is centred a quarter of the frame's width left of centre, and at the last frame it is centred near a quarter right of centre

#### Scenario: Preview and export agree

- **WHEN** a masked layer is drawn by `preview_frame` and by the export at the same timeline time
- **THEN** the mask's edges in the two frames are within 1 px of each other

## MODIFIED Requirements

### Requirement: Layer flattening for export

The system SHALL flatten a `Layer` clip into an `ExportClip` of kind `Layer` that is muted, has no audio, no media path, is `hidden` when its lane is not visible, and carries `fade_in`, `fade_out`, `effects` (the clip's `video_effects`), `opacity`, its lane index, `mask` (the clip's `Clip.mask`) and, as `animation`, only the clip's keys on the seven `mask*` properties; every other field (including `cutout`, `mask_dir`, and keys on any other property) takes the blank default (`None` / empty).

Evidence: concat-export/src/flatten.rs:66-86, concat-export/src/lib.rs:384-392

#### Scenario: Mask on a layer is carried

- **WHEN** a `Layer` clip in the document has a `mask` value and `maskX` keys
- **THEN** the flattened `ExportClip` for it has that `mask` and the `maskX` keys, and no key on any other property

#### Scenario: A duplicated layer keeps its mask

- **WHEN** a layer with a mask is made like another through `MatchClip` (what a copy, a paste and a duplicate end with)
- **THEN** the flattened copy carries the same mask

### Requirement: Layer resolution to Treatment

The system SHALL resolve each flattened `Layer` clip into a `Treatment { start, end, track, effects, strength, ramp_in, ramp_out, mask, mask_keys }` kept beside the engine timeline (not inside it), where `start`/`end` are quantised to the output frame grid, `effects` are the enabled chain entries whose package has a shader, `strength = opacity` clamped to 0..1, ramps are the fades floored at 0, `mask` is the flattened mask converted with `ClipMask::engine()`, and `mask_keys` are the flattened `mask*` keys. A layer whose filtered chain is empty SHALL produce no treatment.

Evidence: concat-export/src/resolve.rs:221-237, concat-export/src/resolve.rs:346-366

#### Scenario: Layer with only non-shader or disabled effects

- **WHEN** a layer's chain contains only disabled entries or packages without a shader
- **THEN** no `Treatment` is produced and the layer has no visual effect

#### Scenario: Layer with a shader effect

- **WHEN** a 4-second layer at timeline second 10 with `concat.pixelate` and opacity 0.5 is resolved
- **THEN** a `Treatment` with `start = 10`, `end = 14` (frame-quantised), `strength = 0.5` and one effect is produced, with `mask = None` when the layer has no mask

### Requirement: Live treatments per frame

The system SHALL, for each output frame, take the treatments that cover the frame time, sort them by ascending track, convert each through `Treatment::planned_at` to a `PlannedTreatment { track, effects, strength, mask }` (passes, strength and the mask with its keyed numbers resolved at that time, the keys at the fraction `(t - start) / (end - start)` clamped to 0..1), and attach them to the `FramePlan` before the compositor renders it. The paused-preview path SHALL build its `PlannedTreatment`s through the same `Treatment::planned_at`.

Evidence: concat-export/src/lib.rs:2409-2418, concat-export/src/lib.rs:2973-2982, concat-export/src/resolve.rs:239-274, concat-render/src/plan.rs:729-758

#### Scenario: Two overlapping layers

- **WHEN** layers on tracks 3 and 2 both cover time `t`
- **THEN** the frame plan carries two `PlannedTreatment`s ordered track 2 then track 3

### Requirement: GPU treatment application over the stack beneath

The system SHALL, in the GPU compositor, for each planned treatment in ascending track order: draw the previous ground plus every layer whose track is strictly lower than the treatment's track into a pooled texture; when strength <= 0 or the treatment has no effects, use that texture as the new ground unchanged; otherwise run the treatment's passes over the whole-frame texture (with clip start 0, so a shader's `clip_time` reads the timeline clock); when the treatment has no mask and strength >= 1, use the treated texture as the new ground; otherwise draw the untreated texture and over it the treated texture at the strength, weighted per pixel by the mask's coverage over the output frame (`PlannedTreatment::shape_uniform`), and use that as the new ground. Layers on the treatment's track or above SHALL be drawn over the result untreated. "Beneath" means every lower track index, not only the same lane.

Evidence: concat-render/src/gpu.rs:1662-1714, concat-render/src/gpu.rs:1874-1931, concat-render/src/plan.rs:246-249, concat-render/src/plan.rs:747-758

#### Scenario: Layer above two lanes

- **WHEN** clips sit on tracks 0 and 1, a treatment is on track 2, and a title is on track 3
- **THEN** tracks 0 and 1 are composited, the treatment's effects run over the full frame of that composite, and track 3 is drawn over the treated result untreated

#### Scenario: Zero strength

- **WHEN** a live treatment's strength at the frame is 0
- **THEN** the stack beneath is passed through unchanged

#### Scenario: Masked treatment

- **WHEN** a live treatment has a mask
- **THEN** pixels where the mask's coverage is 0 are the stack beneath unchanged, byte for byte
