# effect-layers Specification

## Purpose

As-is baseline of how Concat applies video effects: per-clip effect chains (`videoEffects`) and adjustment layers (`ClipKind::Layer`, resolved to a `Treatment` / `PlannedTreatment`) that treat the composited stack beneath them. `ClipKind::SoundLayer` (wire `"soundLayer"`) is placed by the same `AddLayerClip` command but treats the audio mix, not the picture; its mix behaviour is out of scope here (see BOUNDARIES b: sound-layers). Describes current code behaviour only; evidence paths are relative to `src/crates/`.

## Requirements

### Requirement: Layer clip model

The system SHALL represent an adjustment layer as a clip of kind `Layer` that has no media behind it, whose effect chain lives in `video_effects`, whose strength is the clip's `opacity`, and whose ramps are the clip's `fade_in` / `fade_out`.

Evidence: concat-project/src/model.rs:62-67

#### Scenario: Layer carries chain, strength and ramps

- **WHEN** a clip of kind `Layer` exists on the timeline
- **THEN** its effects are read from `video_effects`, its strength from `opacity`, and its ramp-in/ramp-out from `fade_in`/`fade_out`, and no media item is referenced

---
### Requirement: Adding an effect layer

The system SHALL place a new layer through `Command::AddLayerClip` (MCP tool `effect_layer_add`, command `addLayerClip`). When `sound` is false or absent it SHALL create a clip of kind `Layer` whose `video_effects` is exactly the one named package at its defaults; when `sound` is true it SHALL create a clip of kind `SoundLayer` whose `filters` holds that package and whose `video_effects` is empty. In both cases the duration is 5 seconds when none is given (floored at the minimum clip duration), and, when no lane is named, on the first free lane above the highest lane occupied over its span, minting a new top lane when none is free. The start is moved to the nearest free start on that lane. `effect_id` is not validated against the package kind.

Evidence: concat-project/src/commands/mod.rs:43, concat-project/src/commands/mod.rs:419-441, concat-project/src/commands/clips.rs:202-294, concat-mcp/src/tools.rs:405-409

#### Scenario: Layer added without lane or duration

- **WHEN** `addLayerClip` is applied with `effectId = "concat.pixelate"`, a `start`, and no `trackId` or `duration`
- **THEN** a `Layer` clip of 5 seconds is created on the first free lane above the occupied lanes over that span, with `video_effects = [concat.pixelate]` at default params

#### Scenario: Sound layer added

- **WHEN** `addLayerClip` is applied with `effectId = "concat.telephone"` and `sound = true`
- **THEN** a `SoundLayer` clip is created with `filters = [concat.telephone]`, empty `video_effects` and no media, on a lane above the picture

#### Scenario: Named lane is gone

- **WHEN** `addLayerClip` names a `trackId` that does not exist
- **THEN** the command fails with `TrackGone`

---
### Requirement: Layer flattening for export

The system SHALL flatten a `Layer` clip into an `ExportClip` of kind `Layer` that is muted, has no audio, no media path, is `hidden` when its lane is not visible, and carries `fade_in`, `fade_out`, `effects` (the clip's `video_effects`), `opacity`, its lane index, `mask` (the clip's `Clip.mask`) and, as `animation`, only the clip's keys on the seven `mask*` properties; every other field (including `cutout`, `mask_dir`, and keys on any other property) takes the blank default (`None` / empty).

Evidence: concat-export/src/flatten.rs:66-86, concat-export/src/lib.rs:384-392

#### Scenario: Mask on a layer is carried

- **WHEN** a `Layer` clip in the document has a `mask` value and `maskX` keys
- **THEN** the flattened `ExportClip` for it has that `mask` and the `maskX` keys, and no key on any other property

#### Scenario: A duplicated layer keeps its mask

- **WHEN** a layer with a mask is made like another through `MatchClip` (what a copy, a paste and a duplicate end with)
- **THEN** the flattened copy carries the same mask

---
### Requirement: Layer resolution to Treatment

The system SHALL resolve each flattened `Layer` clip into a `Treatment { start, end, track, effects, strength, ramp_in, ramp_out, mask, mask_keys }` kept beside the engine timeline (not inside it), where `start`/`end` are quantised to the output frame grid, `effects` are the enabled chain entries whose package has a shader, `strength = opacity` clamped to 0..1, ramps are the fades floored at 0, `mask` is the flattened mask converted with `ClipMask::engine()`, and `mask_keys` are the flattened `mask*` keys. A layer whose filtered chain is empty SHALL produce no treatment.

Evidence: concat-export/src/resolve.rs:221-237, concat-export/src/resolve.rs:346-366

#### Scenario: Layer with only non-shader or disabled effects

- **WHEN** a layer's chain contains only disabled entries or packages without a shader
- **THEN** no `Treatment` is produced and the layer has no visual effect

#### Scenario: Layer with a shader effect

- **WHEN** a 4-second layer at timeline second 10 with `concat.pixelate` and opacity 0.5 is resolved
- **THEN** a `Treatment` with `start = 10`, `end = 14` (frame-quantised), `strength = 0.5` and one effect is produced, with `mask = None` when the layer has no mask

---
### Requirement: Treatment parameters and strength over time

The system SHALL resolve a treatment's shader passes at a time `t` with keyed parameters evaluated at the fraction `(t - start) / (end - start)` clamped to 0..1, and SHALL compute strength at `t` as `strength × min(1, (t - start)/ramp_in, (end - t)/ramp_out)` (each ramp term applied only when that ramp is > 0 and `t` is inside it), clamped to 0..1. A treatment covers `t` when `start <= t < end`.

Evidence: concat-export/src/resolve.rs:237-289

#### Scenario: Ramp in

- **WHEN** a treatment has strength 1.0, `ramp_in = 2`, and `t` is 1 second after its start
- **THEN** its strength at `t` is 0.5

---
### Requirement: Live treatments per frame

The system SHALL, for each output frame, take the treatments that cover the frame time, sort them by ascending track, convert each through `Treatment::planned_at` to a `PlannedTreatment { track, effects, strength, mask }` (passes, strength and the mask with its keyed numbers resolved at that time, the keys at the fraction `(t - start) / (end - start)` clamped to 0..1), and attach them to the `FramePlan` before the compositor renders it. The paused-preview path SHALL build its `PlannedTreatment`s through the same `Treatment::planned_at`.

Evidence: concat-export/src/lib.rs:2409-2418, concat-export/src/lib.rs:2973-2982, concat-export/src/resolve.rs:239-274, concat-render/src/plan.rs:729-758

#### Scenario: Two overlapping layers

- **WHEN** layers on tracks 3 and 2 both cover time `t`
- **THEN** the frame plan carries two `PlannedTreatment`s ordered track 2 then track 3

---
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

---
### Requirement: Treatments around a packaged transition

The system SHALL, when a packaged transition span covers the frame, split the planned treatments into those whose track is below the transition clip's own lane (applied to both the outgoing and incoming stages before they are combined) and the rest (applied, with every layer above the transition's lane, over the combined picture). The same split SHALL apply when the package's shader cannot run and the two stages are dissolved instead.

Evidence: concat-export/src/lib.rs:2395-2404, concat-export/src/lib.rs:2553-2566, concat-export/src/lib.rs:2605-2631, concat-export/src/lib.rs:2638-2655

#### Scenario: Layer under the incoming lane

- **WHEN** a treatment's track is lower than the lane of a live transition clip
- **THEN** the treatment is applied to both the from- and to-stage plans before the transition shader combines them

---
### Requirement: Per-clip effect chain

The system SHALL resolve a non-layer clip's effect chain to the enabled entries of `effects` whose package has a shader, in their applied order, and SHALL evaluate keyed parameters at the clip's own fraction of time (`engine_clip.fraction_at(time)`) each frame. Unknown package ids SHALL contribute no pass.

Evidence: concat-export/src/resolve.rs:446-449, concat-export/src/resolve.rs:517-529, concat-export/src/lib.rs:2009-2053, concat-effects/src/catalogue.rs:1249-1263

#### Scenario: Disabled entry in chain

- **WHEN** a clip's `videoEffects` is `[A (enabled), B (disabled), C (enabled)]` and all have shaders
- **THEN** the passes run are A then C

---
### Requirement: Per-layer render order

The system SHALL render a picture layer in this order: the cutout matte is multiplied into the decoded frame's alpha before the layer is planned (see vision-analysis); then crop/flips/fit (when the plan draws them) and the clip's effect passes run over the picture; then the shape mask (`clip.mask`, as `PlannedLayer.shape`), fades and wipes weigh it in the placed quad; then placement and blend. The export and preview paths SHALL NOT populate `PlannedLayer.mask`; a cutout reaches the compositor only as frame alpha.

Evidence: concat-render/src/plan.rs:17-22, concat-render/src/gpu.rs:1739-1798, concat-export/src/lib.rs:1901-1910, concat-export/src/lib.rs:1833-1847, concat-export/src/lib.rs:1339-1364, concat-render/src/plan.rs:871

#### Scenario: Pixelate on a clip with a shape mask

- **WHEN** a clip has `videoEffects = [concat.pixelate]` and a rectangle `mask`
- **THEN** pixelate runs over the whole picture first and the rectangle then limits where the pixelated picture is kept

#### Scenario: Pixelate on a clip with a cutout

- **WHEN** a clip has a cutout and `videoEffects = [concat.pixelate]`
- **THEN** the cutout's alpha is applied to the decoded frame before pixelate runs, so pixelate averages the already-cut (premultiplied) picture

---
### Requirement: GPU-only shipped compositor

The system SHALL render exports and previews with `WgpuCompositor` (on the machine's GPU or its software adapter); the CPU compositor (`reference`) SHALL exist only under `cfg(test)` as a parity oracle and does not apply effects or treatments. When no GPU and no software adapter is available the export SHALL fail with the `NO_RENDERER` message.

Evidence: concat-render/src/lib.rs:18-28, concat-render/src/reference.rs:46-57, concat-export/src/lib.rs:1471-1476

#### Scenario: No renderer

- **WHEN** `WgpuCompositor::new()` returns `None`
- **THEN** `best_compositor()` returns an error carrying `NO_RENDERER`

---
### Requirement: Pixelate effect package

The system SHALL provide `concat.pixelate` (kind effect, category Distort, intensity parameter `size`) with integer parameter `size` in 2..64 px, default 16, whose shader replaces each `size`-pixel block with the premultiplied average of 16 bilinear taps across the block and un-premultiplies the result.

Evidence: concat-effects/packages/concat.pixelate/effect.toml:1-25, concat-effects/packages/concat.pixelate/effect.wgsl:1-19

#### Scenario: Default pixelate

- **WHEN** `concat.pixelate` is applied with no params
- **THEN** blocks are 16 pixels across, each the average of 16 taps inside the block

---
### Requirement: Transition clip model and placement

The system SHALL represent a placed transition as a clip of kind `Transition` (wire `"transition"`) with no media, whose package and knobs are the one link of its `video_effects`. `addTransitionClip` SHALL create one at the named package's defaults, lasting 1 s when no duration is given and never less than `MIN_TRANSITION` (0.1 s), on the named lane (`TrackGone` when it does not exist) or else on the first free lane above the highest lane occupied over its span (a new lane on top when every lane above is taken), at the nearest free start. Flattening SHALL make it a silent `Transition` export clip, hidden when its lane is hidden or its link is disabled. At render it SHALL carry the outgoing picture into the incoming one across a cut beneath its lane within its span, each side extended into the span by a silent stand-in, or play over the single shot when there is no cut. A transition still stored on a clip's `transitionIn` SHALL be drawn as a transition clip centred on that cut on a lane of its own just above.

Evidence: concat-project/src/model.rs:84-93, concat-project/src/commands/mod.rs:442-463, concat-project/src/commands/clips.rs:251-292, concat-project/src/model.rs:2250, concat-export/src/flatten.rs:89-106, concat-export/src/lib.rs:654-679, concat-export/src/lib.rs:845-872

#### Scenario: A transition laid with no lane

- **WHEN** `addTransitionClip` names `concat.push`, no lane and no duration, at the cut between two clips on the main lane
- **THEN** a `Transition` clip of 1 s is placed on the first free lane above the main lane, or on a new lane on top when there is none, and its only `video_effects` link is `concat.push`

---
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

## Known Gaps

- The desktop GUI no longer adds picture effects to a clip's own `videoEffects`: the Effects shelf lays a `Layer` (concat/ui/workspace/media-pane.slint:2765-2777), and the inspector shows a clip's Effects tab only when a chain already exists (concat/ui/workspace/config-pane.slint:273-283). Per-clip picture chains are created only through API/MCP `clip_update`, templates or older projects.

