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

### Requirement: Adding an effect layer

The system SHALL place a new layer through `Command::AddLayerClip` (MCP tool `effect_layer_add`, command `addLayerClip`). When `sound` is false or absent it SHALL create a clip of kind `Layer` whose `video_effects` is exactly the one named package at its defaults; when `sound` is true it SHALL create a clip of kind `SoundLayer` whose `filters` holds that package and whose `video_effects` is empty. In both cases the duration is 5 seconds when none is given (floored at the minimum clip duration), and, when no lane is named, on the first free lane above the highest lane occupied over its span, minting a new top lane when none is free. The start is moved to the nearest free start on that lane. `effect_id` is not validated against the package kind.

Evidence: concat-project/src/commands/mod.rs:42, concat-project/src/commands/mod.rs:418-440, concat-project/src/commands/clips.rs:202-294, concat-mcp/src/tools.rs:403-407

#### Scenario: Layer added without lane or duration

- **WHEN** `addLayerClip` is applied with `effectId = "concat.pixelate"`, a `start`, and no `trackId` or `duration`
- **THEN** a `Layer` clip of 5 seconds is created on the first free lane above the occupied lanes over that span, with `video_effects = [concat.pixelate]` at default params

#### Scenario: Sound layer added

- **WHEN** `addLayerClip` is applied with `effectId = "concat.telephone"` and `sound = true`
- **THEN** a `SoundLayer` clip is created with `filters = [concat.telephone]`, empty `video_effects` and no media, on a lane above the picture

#### Scenario: Named lane is gone

- **WHEN** `addLayerClip` names a `trackId` that does not exist
- **THEN** the command fails with `TrackGone`

### Requirement: Layer flattening for export

The system SHALL flatten a `Layer` clip into an `ExportClip` of kind `Layer` that is muted, has no audio, no media path, is `hidden` when its lane is not visible, and carries only `fade_in`, `fade_out`, `effects` (the clip's `video_effects`), `opacity`, and its lane index; every other field (including `mask`, `cutout`, `mask_dir`) takes the blank default (`None` / empty).

Evidence: concat-export/src/flatten.rs:68-79, concat-export/src/lib.rs:388-390

#### Scenario: Mask on a layer is not carried

- **WHEN** a `Layer` clip in the document has a `mask` value
- **THEN** the flattened `ExportClip` for it has `mask = None`

### Requirement: Layer resolution to Treatment

The system SHALL resolve each flattened `Layer` clip into a `Treatment { start, end, track, effects, strength, ramp_in, ramp_out }` kept beside the engine timeline (not inside it), where `start`/`end` are quantised to the output frame grid, `effects` are the enabled chain entries whose package has a shader, `strength = opacity` clamped to 0..1, and ramps are the fades floored at 0. A layer whose filtered chain is empty SHALL produce no treatment. Resolution SHALL NOT read any mask field for a layer.

Evidence: concat-export/src/resolve.rs:221-231, concat-export/src/resolve.rs:309-336, concat-export/src/resolve.rs:488-500

#### Scenario: Layer with only non-shader or disabled effects

- **WHEN** a layer's chain contains only disabled entries or packages without a shader
- **THEN** no `Treatment` is produced and the layer has no visual effect

#### Scenario: Layer with a shader effect

- **WHEN** a 4-second layer at timeline second 10 with `concat.pixelate` and opacity 0.5 is resolved
- **THEN** a `Treatment` with `start = 10`, `end = 14` (frame-quantised), `strength = 0.5` and one effect is produced, with no mask or region data

### Requirement: Treatment parameters and strength over time

The system SHALL resolve a treatment's shader passes at a time `t` with keyed parameters evaluated at the fraction `(t - start) / (end - start)` clamped to 0..1, and SHALL compute strength at `t` as `strength × min(1, (t - start)/ramp_in, (end - t)/ramp_out)` (each ramp term applied only when that ramp is > 0 and `t` is inside it), clamped to 0..1. A treatment covers `t` when `start <= t < end`.

Evidence: concat-export/src/resolve.rs:233-264

#### Scenario: Ramp in

- **WHEN** a treatment has strength 1.0, `ramp_in = 2`, and `t` is 1 second after its start
- **THEN** its strength at `t` is 0.5

### Requirement: Live treatments per frame

The system SHALL, for each output frame, take the treatments that cover the frame time, sort them by ascending track, convert each to a `PlannedTreatment { track, effects, strength }` (passes and strength resolved at that time), and attach them to the `FramePlan` before the compositor renders it. The paused-preview path SHALL build `PlannedTreatment`s from the same `Treatment` list.

Evidence: concat-export/src/lib.rs:2286-2322, concat-export/src/lib.rs:2653-2656, concat-export/src/lib.rs:2889-2896, concat-render/src/plan.rs:733-742

#### Scenario: Two overlapping layers

- **WHEN** layers on tracks 3 and 2 both cover time `t`
- **THEN** the frame plan carries two `PlannedTreatment`s ordered track 2 then track 3

### Requirement: GPU treatment application over the stack beneath

The system SHALL, in the GPU compositor, for each planned treatment in ascending track order: draw the previous ground plus every layer whose track is strictly lower than the treatment's track into a pooled texture; when strength <= 0 or the treatment has no effects, use that texture as the new ground unchanged; otherwise run the treatment's passes over the whole-frame texture (with clip start 0, so a shader's `clip_time` reads the timeline clock) and, when strength < 1, blend the treated texture over the untreated by the strength. Layers on the treatment's track or above SHALL be drawn over the result untreated. "Beneath" means every lower track index, not only the same lane.

Evidence: concat-render/src/gpu.rs:1647-1711, concat-render/src/plan.rs:246-249

#### Scenario: Layer above two lanes

- **WHEN** clips sit on tracks 0 and 1, a treatment is on track 2, and a title is on track 3
- **THEN** tracks 0 and 1 are composited, the treatment's effects run over the full frame of that composite, and track 3 is drawn over the treated result untreated

#### Scenario: Zero strength

- **WHEN** a live treatment's strength at the frame is 0
- **THEN** the stack beneath is passed through unchanged

### Requirement: Treatments around a packaged transition

The system SHALL, when a packaged transition span covers the frame, split the planned treatments into those whose track is below the transition clip's own lane (applied to both the outgoing and incoming stages before they are combined) and the rest (applied, with every layer above the transition's lane, over the combined picture). The same split SHALL apply when the package's shader cannot run and the two stages are dissolved instead.

Evidence: concat-export/src/lib.rs:2395-2404, concat-export/src/lib.rs:2557-2570, concat-export/src/lib.rs:2609-2635, concat-export/src/lib.rs:2642-2659

#### Scenario: Layer under the incoming lane

- **WHEN** a treatment's track is lower than the lane of a live transition clip
- **THEN** the treatment is applied to both the from- and to-stage plans before the transition shader combines them

### Requirement: Per-clip effect chain

The system SHALL resolve a non-layer clip's effect chain to the enabled entries of `effects` whose package has a shader, in their applied order, and SHALL evaluate keyed parameters at the clip's own fraction of time (`engine_clip.fraction_at(time)`) each frame. Unknown package ids SHALL contribute no pass.

Evidence: concat-export/src/resolve.rs:417-420, concat-export/src/resolve.rs:488-500, concat-export/src/lib.rs:2009-2053, concat-effects/src/catalogue.rs:1249-1263

#### Scenario: Disabled entry in chain

- **WHEN** a clip's `videoEffects` is `[A (enabled), B (disabled), C (enabled)]` and all have shaders
- **THEN** the passes run are A then C

### Requirement: Per-layer render order

The system SHALL render a picture layer in this order: the cutout matte is multiplied into the decoded frame's alpha before the layer is planned (see vision-analysis); then crop/flips/fit (when the plan draws them) and the clip's effect passes run over the picture; then the shape mask (`clip.mask`, as `PlannedLayer.shape`), fades and wipes weigh it in the placed quad; then placement and blend. The export and preview paths SHALL NOT populate `PlannedLayer.mask`; a cutout reaches the compositor only as frame alpha.

Evidence: concat-render/src/plan.rs:17-22, concat-render/src/gpu.rs:1728-1787, concat-export/src/lib.rs:1901-1910, concat-export/src/lib.rs:1833-1847, concat-export/src/lib.rs:1339-1364, concat-render/src/plan.rs:854

#### Scenario: Pixelate on a clip with a shape mask

- **WHEN** a clip has `videoEffects = [concat.pixelate]` and a rectangle `mask`
- **THEN** pixelate runs over the whole picture first and the rectangle then limits where the pixelated picture is kept

#### Scenario: Pixelate on a clip with a cutout

- **WHEN** a clip has a cutout and `videoEffects = [concat.pixelate]`
- **THEN** the cutout's alpha is applied to the decoded frame before pixelate runs, so pixelate averages the already-cut (premultiplied) picture

### Requirement: GPU-only shipped compositor

The system SHALL render exports and previews with `WgpuCompositor` (on the machine's GPU or its software adapter); the CPU compositor (`reference`) SHALL exist only under `cfg(test)` as a parity oracle and does not apply effects or treatments. When no GPU and no software adapter is available the export SHALL fail with the `NO_RENDERER` message.

Evidence: concat-render/src/lib.rs:18-28, concat-render/src/reference.rs:46-57, concat-export/src/lib.rs:1471-1476

#### Scenario: No renderer

- **WHEN** `WgpuCompositor::new()` returns `None`
- **THEN** `best_compositor()` returns an error carrying `NO_RENDERER`

### Requirement: Pixelate effect package

The system SHALL provide `concat.pixelate` (kind effect, category Distort, intensity parameter `size`) with integer parameter `size` in 2..64 px, default 16, whose shader replaces each `size`-pixel block with the premultiplied average of 16 bilinear taps across the block and un-premultiplies the result.

Evidence: concat-effects/packages/concat.pixelate/effect.toml:1-25, concat-effects/packages/concat.pixelate/effect.wgsl:1-19

#### Scenario: Default pixelate

- **WHEN** `concat.pixelate` is applied with no params
- **THEN** blocks are 16 pixels across, each the average of 16 taps inside the block

### Requirement: Transition clip model and placement

The system SHALL represent a placed transition as a clip of kind `Transition` (wire `"transition"`) with no media, whose package and knobs are the one link of its `video_effects`. `addTransitionClip` SHALL create one at the named package's defaults, lasting 1 s when no duration is given and never less than `MIN_TRANSITION` (0.1 s), on the named lane (`TrackGone` when it does not exist) or else on the first free lane above the highest lane occupied over its span (a new lane on top when every lane above is taken), at the nearest free start. Flattening SHALL make it a silent `Transition` export clip, hidden when its lane is hidden or its link is disabled. At render it SHALL carry the outgoing picture into the incoming one across a cut beneath its lane within its span, each side extended into the span by a silent stand-in, or play over the single shot when there is no cut. A transition still stored on a clip's `transitionIn` SHALL be drawn as a transition clip centred on that cut on a lane of its own just above.

Evidence: concat-project/src/model.rs:84-93, concat-project/src/commands/mod.rs:441-462, concat-project/src/commands/clips.rs:251-292, concat-project/src/model.rs:2250, concat-export/src/flatten.rs:83-100, concat-export/src/lib.rs:654-679, concat-export/src/lib.rs:845-872

#### Scenario: A transition laid with no lane

- **WHEN** `addTransitionClip` names `concat.push`, no lane and no duration, at the cut between two clips on the main lane
- **THEN** a `Transition` clip of 1 s is placed on the first free lane above the main lane, or on a new lane on top when there is none, and its only `video_effects` link is `concat.push`

## Known Gaps

- The desktop GUI no longer adds picture effects to a clip's own `videoEffects`: the Effects shelf lays a `Layer` (concat/ui/workspace/media-pane.slint:2765-2777), and the inspector shows a clip's Effects tab only when a chain already exists (concat/ui/workspace/config-pane.slint:273-283). Per-clip picture chains are created only through API/MCP `clip_update`, templates or older projects.

- A layer/treatment has no mask or region channel: `Treatment`, `PlannedTreatment` and the flattened layer carry no mask, so an adjustment layer always treats the full frame beneath it. Tracked by concat-egy.6.2.
