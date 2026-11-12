# sound-layers Specification

## Purpose

As-is baseline of how Concat treats the soundtrack with sound layers: clips of `ClipKind::SoundLayer` (wire `"soundLayer"`) that carry an audio chain in `filters` and run it over the mix of every audible clip for their span, whatever lane they sit on. A sound layer is placed by the same `AddLayerClip` command (MCP `effect_layer_add` with `sound: true`) as a picture adjustment layer, but its pipeline is separate: flatten to a hidden `ExportClip`, `audio_buses` to `AudioBus`, a bus stage in the FFmpeg mix graph, and mixed stretches in playback. Picture layers are covered by effect-layers. This capability is frozen with no owner change (see BOUNDARIES b: sound-layers); any delta must first be routed to an owner there. Describes current code behaviour only; evidence paths are relative to `src/crates/`.

## Requirements

### Requirement: Sound layer clip model

The system SHALL represent a sound layer as a clip of kind `SoundLayer` (serialised as `"soundLayer"`) with no media behind it, whose audio chain lives in `filters`, whose wet/dry strength is the clip's `opacity`, and whose ramps are the clip's `fade_in` / `fade_out`. On load, a `SoundLayer` clip SHALL keep no `media_id` (it is cleared) and is dropped only when its lane is gone. The document round-trips the kind unchanged.

Evidence: concat-project/src/model.rs:68-79, concat-project/src/model.rs:2292-2294, concat-project/src/model.rs:2311, concat-project/src/model.rs:2358-2362, concat-project/src/doc.rs:271-289, concat-project/src/lib.rs:4452-4536

#### Scenario: Sound layer carries chain, strength and ramps

- **WHEN** a clip of kind `SoundLayer` exists on the timeline
- **THEN** its chain is read from `filters`, its wet/dry from `opacity`, its ramps from `fade_in`/`fade_out`, and no media item is referenced

#### Scenario: Sound layer with a stale media id

- **WHEN** a project file holds a `soundLayer` clip with a non-empty `mediaId`
- **THEN** loading keeps the clip and clears its `mediaId`

### Requirement: Creating a sound layer

The system SHALL create a sound layer through `Command::AddLayerClip` (command `addLayerClip`, MCP tool `effect_layer_add`) with `sound = true`: a clip of kind `SoundLayer` whose `filters` is exactly `[effect_id]` at its default params and whose `video_effects` is empty. Duration defaults to 5 seconds and is floored at the minimum clip duration; with no `trackId` it goes on the first free lane above the highest lane occupied over its span (a new top lane when none is free), the same placement as a picture layer; a named lane that does not exist fails with `TrackGone`; the start is moved to the nearest free start on the lane; an empty name becomes `effect_id`. `effect_id` is not checked to exist or to be an audio package. The MCP tool forwards its arguments to `addLayerClip` unchanged.

Evidence: concat-project/src/commands/mod.rs:45, concat-project/src/commands/mod.rs:417-443, concat-project/src/commands/clips.rs:202-249, concat-project/src/commands/clips.rs:1062-1087, concat-mcp/src/tools.rs:407-412

#### Scenario: Sound layer added with defaults

- **WHEN** `effect_layer_add` is called with `effectId = "concat.telephone"`, `sound = true`, a `start`, and no `trackId` or `duration`
- **THEN** a 5-second `SoundLayer` clip is created above the lanes occupied over that span, with `filters = [concat.telephone]` and empty `videoEffects`

#### Scenario: Picture package as a sound layer

- **WHEN** `addLayerClip` is applied with `sound = true` and a picture package id
- **THEN** a `SoundLayer` clip is created anyway, holding that id in `filters`

### Requirement: Sound layer flattening for export

The system SHALL flatten a `SoundLayer` clip into an `ExportClip` of kind `SoundLayer` that is always `hidden`, has `volume = 0`, `has_audio = Some(false)`, no media path, `muted = track.muted || clip.muted == Some(true)`, and carries only `fade_in`, `fade_out`, `opacity`, its lane index, and `filter_chain` = the clip's `filters` composed by the built-in catalogue's audio chain (enabled entries of audio packages with an FFmpeg backend, in order; others contribute nothing). Every other field, including `mask` and `effects`, takes the blank default. The lane's `visible` flag is not read.

Evidence: concat-export/src/flatten.rs:108-123, concat-export/src/chains.rs:19-21, concat-effects/src/catalogue.rs:1268-1296, concat-export/src/lib.rs:343-390

#### Scenario: Sound layer on a hidden lane

- **WHEN** a `SoundLayer` sits on a lane with `visible = false` and `muted = false`
- **THEN** its flattened clip is unmuted and still reaches the audio buses

#### Scenario: Disabled entries are dropped

- **WHEN** a sound layer's `filters` is `[A (enabled), B (disabled)]`, both audio packages
- **THEN** its `filter_chain` holds only A's FFmpeg fragment

### Requirement: Sound layers stay out of picture and clip sound

The system SHALL keep a flattened `SoundLayer` out of the composited picture and out of the set of clips summed into the mix: the picture set takes only visual kinds and `Layer`, and the sound set takes only `Audio` and `Video` clips. In playback, `audible` likewise takes only `Audio` and `Video` clips as sound sources.

Evidence: concat-export/src/lib.rs:1113-1129, concat-host/src/playback.rs:215-224

#### Scenario: Sound layer contributes no sound of its own

- **WHEN** a timeline holds only a `SoundLayer` and a silent video
- **THEN** no clip is summed into the mix and the export is written without a mixed soundtrack

### Requirement: Audio bus selection and lane order

The system SHALL turn flattened sound layers into `AudioBus` values through `audio_buses`, keeping only clips of kind `SoundLayer` that are not muted, ordered by lane index from the bottom up and then by start, with `start`, `duration`, `filter_chain`, `strength = opacity` clamped to 0..1, and the fades; a bus SHALL be dropped unless it is audible (non-empty chain, strength > 0, duration > 0). Export and playback both read buses from this function. The lane a sound layer sits on affects only this order: every bus treats the whole mix regardless of lane position.

Evidence: concat-export/src/lib.rs:1297-1320, concat-media/src/audio.rs:109-120, concat-export/src/lib.rs:1200, concat-host/src/playback.rs:251

#### Scenario: Two overlapping sound layers

- **WHEN** sound layer A on lane 3 and sound layer B on lane 2 overlap in time
- **THEN** the buses are ordered B then A, so B's chain runs first and A's chain runs over B's output

#### Scenario: Muted or empty sound layer

- **WHEN** a sound layer's lane is muted, its clip `muted` is true, its opacity is 0, or its composed chain is empty
- **THEN** no bus is produced for it and the mix is untouched over its span

### Requirement: Bus stage in the mix graph

The system SHALL apply each audible bus, in the given order, as one stage over the summed mix: the mix is split three ways and re-summed as (mix) + (mix through the bus ramp at `-strength`) + (mix gated to the span by ~2 ms edges, run through the chain, then through the same ramp at `+strength`). The ramp fades in over `fade_in` from the span start and out over `fade_out` into the span end, each clamped to at least the edge length and at most the duration. Outside the span the mix passes unchanged; the chain hears only what plays inside the span and its tail past the span end is cut. Every bus chain SHALL be validated (no `;`, `[`, `]`, newline) before any file is opened.

Evidence: concat-media/src/audio.rs:82-107, concat-media/src/audio.rs:306-348, concat-media/src/audio.rs:489-500, concat-media/src/audio.rs:190-199, concat-media/src/audio.rs:606-646

#### Scenario: Full-strength layer

- **WHEN** a bus with strength 1 and no fades runs from 2 s to 4 s
- **THEN** between 2 s and 4 s the output is the chain's output in place of the mix, and before 2 s and after 4 s the mix is unchanged

#### Scenario: Half-strength layer

- **WHEN** a bus has strength 0.5
- **THEN** inside its span the output is half the untreated mix plus half the treated mix

### Requirement: Export mixing with sound layers

The system SHALL, when an export has at least one audible clip, mix the clips' audio pieces with `mix_to_file_with(&mix, &audio_buses(resolved), timeline_end, …)` and mux the result with the rendered picture; when no clip is audible it SHALL write the picture alone and no bus is applied.

Evidence: concat-export/src/lib.rs:1192-1208

#### Scenario: Sound layer over an audible clip

- **WHEN** an export holds an unmuted audio clip from 0 s to 6 s and a telephone sound layer from 2 s to 4 s
- **THEN** the exported soundtrack is treated only from 2 s to 4 s

### Requirement: Playback of sound layers

The system SHALL, in playback, group audible buses by start into runs that touch or overlap and add one mixed span per run: a `ClipSpec` with a `bus` carrying every audible clip spec that overlaps the run (whole) and the run's layers in the order `audio_buses` gave them. The span is decoded once through `mix_pcm`, the exporter's own mix graph, into the cache. Until the span is decoded the clips beneath play untreated; once it is cached, the clips are silenced inside the span's range and the span plays in their place.

Evidence: concat-host/src/playback.rs:28-32, concat-host/src/playback.rs:214-251, concat-host/src/playback.rs:262-337, concat-host/src/playback.rs:928-972, concat-host/src/playback.rs:474-481, concat-host/src/playback.rs:1330-1361, concat-media/src/audio.rs:767-797

#### Scenario: Overlapping layers form one span

- **WHEN** sound layers cover 1–2 s and 1.5–2.5 s and another covers 6–7 s
- **THEN** playback adds two mixed spans, 1–2.5 s (both layers) and 6–7 s

#### Scenario: Before the span is decoded

- **WHEN** playback reaches a sound layer's span whose mix is not cached yet
- **THEN** the clips beneath are heard untreated rather than silence

### Requirement: Mute semantics

The system SHALL silence a sound layer's treatment (drop its bus) when its lane is muted or its clip `muted` is `Some(true)` (set by `updateClip` `patch.muted`); muting a sound layer does not mute the clips beneath it. Lane visibility SHALL have no effect on a sound layer. This differs from a picture `Layer`, which flattens as always muted and is switched off by lane visibility.

Evidence: concat-export/src/flatten.rs:69-85, concat-export/src/flatten.rs:111-114, concat-project/src/commands/properties.rs:42-46, concat-project/src/model.rs:253-256, concat-export/src/lib.rs:1305

#### Scenario: Muting the sound layer's lane

- **WHEN** the lane holding a sound layer is muted
- **THEN** the mix over its span is heard untreated, and clips on other lanes are still heard

### Requirement: Timeline editing treats a sound layer as a lane clip

The system SHALL move, trim, split and remove a `SoundLayer` through the same kind-agnostic code as any clip: `moveClips` places it in the nearest gap on its target lane; `splitClips` clones it (the tail keeps `filters`; the head loses `fade_out`, the tail `fade_in`); a ripple trim or ripple delete moves later clips on that clip's own lane and, when that lane is the timeline's main lane and its `linkage` is on, the clips on the other lanes as clip-timing "Linked lanes follow the main lane" describes, sound layers included: one after the edit moves with it, one that runs across the edit stays, and one that starts inside what was removed lands at the cut (a sound layer is never removed with the footage, as a caption wholly inside it is). A ripple on any other lane, or any ripple with `linkage` off, moves only its own lane. A head trim cannot extend a sound layer earlier than its start because the extension is clamped by `source_start` (0 for a sound layer).

Evidence: concat-project/src/commands/clips.rs:294-312, concat-project/src/placement.rs:67-80, concat-project/src/commands/clips.rs:436-476, concat-project/src/commands/clips.rs:357-429, concat-project/src/commands/clips.rs:810-848, concat-project/src/commands/clips.rs:858-872, concat-project/src/commands/clips.rs:909-964, concat-project/src/model.rs:2949-2956

#### Scenario: Ripple delete on the picture lane

- **WHEN** a sound layer sits on lane 3 over 10–15 s, the timeline's `linkage` is on, and a 4-second clip before it on lane 1, the main lane, is ripple-deleted
- **THEN** lane 1's later clips move left by 4 s and the sound layer moves with them, to 6–11 s

#### Scenario: Ripple delete on the picture lane with linkage off

- **WHEN** the same clip is ripple-deleted after `setTimelineLinkage { on: false }`
- **THEN** lane 1's later clips move left by 4 s and the sound layer stays at 10–15 s

#### Scenario: Head trim outward

- **WHEN** `trimClip` with `edge = start` and a negative `delta` is applied to a sound layer
- **THEN** its start and duration do not change

### Requirement: No mask on a sound layer

The system SHALL accept and store a `mask` on a `SoundLayer` clip through `updateClip` (no kind check), but flatten SHALL drop it (`mask = None`), and no sound-layer stage reads a mask or region.

Evidence: concat-project/src/commands/properties.rs:65-66, concat-export/src/flatten.rs:111-123, concat-export/src/lib.rs:389-390

#### Scenario: Mask set on a sound layer

- **WHEN** `updateClip` sets a rectangle `mask` on a sound layer
- **THEN** the document keeps the mask and the export and playback are unchanged by it

## Known Gaps

- A sound layer counts toward the export's length: `timeline_extent` takes the end of every resolved clip, including hidden and muted `SoundLayer` clips, so a sound layer past the last picture or sound extends the file with the bare canvas (the timeline's canvas colour, laid over black unless the codec keeps alpha; see export-pipeline "Alpha codecs and the canvas") and silence (concat-export/src/lib.rs:1230-1237).
- `AddLayerClip` does not check that `effect_id` exists or that it is an audio package when `sound = true`; a picture package composes to an empty chain, so the layer is a silent no-op with no error (concat-project/src/commands/clips.rs:202-249, concat-effects/src/catalogue.rs:1277-1285). Already listed in BOUNDARIES.
- Sound-layer chain parameters cannot be keyframed: the audio chain is composed from each entry's static `params`, and `setEffectKey` addresses `video_effects` only (concat-effects/src/catalogue.rs:1286, concat-project/src/commands/mod.rs:542).
- A sound layer can still drift from the material it treats: with `linkage` off, or when a lane other than the main lane is rippled, the ripple moves only that lane; with `linkage` on, a sound layer that runs across a ripple on the main lane stays where it was. A speed change of a main-lane clip remaps a sound layer wholly over the clip's old span to the new speed (linked-retime), except after a `ripple: false` speed-up or a curve reshape that keeps the mean speed, where the sound layer stays where it was (concat-project/src/commands/clips.rs:922-959, concat-project/src/commands/properties.rs:512-541, concat-project/src/commands/linked_retime.rs:124-138; concat-egy.3.2, BOUNDARIES D-3).
- A head trim cannot lengthen a sound layer (or any media-less clip) because the clamp `-source_start / speed` is 0 for it (concat-project/src/commands/clips.rs:368-370).
- A `mask` can be written on a sound layer and is silently ignored (concat-project/src/commands/properties.rs:65-66).
- Clip `muted` on a sound layer reuses the field documented as "a video clip's embedded audio is detached" (concat-project/src/model.rs:2373-2375); the meaning differs per kind.
