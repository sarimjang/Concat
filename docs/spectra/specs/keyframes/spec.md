# keyframes Specification

## Purpose

Describes, as-is, user-set keyframes on clips (`ClipKey`) and on effect parameters (`ParamKey`): which properties can be keyed, the clip-fraction time domain of `at`, the half-frame same-key rule, easing, how keys are set, cleared, re-anchored by edits and played by the engine, and the MCP tools `keyframe_set`, `keyframe_clear` and `effect_key_set`.

## Requirements

### Requirement: Keyable clip properties

The system SHALL allow clip keys only on the thirteen `KeyProperty` values, with wire names `scale`, `offsetX`, `offsetY`, `rotation`, `opacity`, `volume`, `maskX`, `maskY`, `maskWidth`, `maskHeight`, `maskRotation`, `maskRoundness`, `maskFeather`; the seven `mask*` properties map one-to-one to `ClipMask` fields.

Evidence: concat-project/src/model.rs:1072-1110, concat-project/src/model.rs:1112-1151, concat-project/src/model.rs:1153-1184

#### Scenario: Unknown property name

- **WHEN** `KeyProperty::from_name("stretchX")` is asked
- **THEN** it returns `None` (stretch, crop, flips and fades are not keyable)

---
### Requirement: Key position is a fraction of the clip's timeline length

The system SHALL store each key's `at` as a fraction `0..=1` of the clip's timeline duration (not seconds, not source time), and the engine SHALL evaluate keys at `fraction = clamp((time - clip.start) / clip.duration, 0, 1)`.

Evidence: concat-project/src/model.rs:1294-1315, concat-core/src/timeline.rs:240-248, concat-core/src/timeline.rs:250-266

#### Scenario: Key at one quarter of a 20 s clip

- **WHEN** a key has `at = 0.25` on a clip starting at 10 s with duration 20 s
- **THEN** it takes effect at timeline time 15 s

---
### Requirement: Key values are absolute in the property's own units

The system SHALL store a clip key's `value` as the absolute number the inspector shows (mask keys in the `ClipMask` units), and on export SHALL send a keyed property's base as its neutral (1 for scale/opacity/volume, 0 for offsets/rotation) so the engine's multiplicative/additive tracks reproduce the absolute values; for mask properties the mask travels whole and each keyed track replaces that mask number outright; a keyed property no longer reads its constant.

Evidence: concat-project/src/model.rs:1294-1303, concat-project/src/model.rs:2320-2326, concat-export/src/flatten.rs:263-284, concat-export/src/flatten.rs:286-300, concat-core/src/animate.rs:288-299, concat-core/src/animate.rs:315-336

#### Scenario: Keyed opacity on a clip whose constant is 0

- **WHEN** a clip has `opacity = 0` and opacity keys 0 → 1
- **THEN** the export base opacity is 1.0 and the keys ride from 0 to 1

---
### Requirement: KEY_EPSILON identifies the same key

The system SHALL derive keyEpsilon in clipFraction as min(1, (0.5 / timelineFPS) / clipDurationSeconds), using the owning timeline's unrounded f64 frame rate and the relevant clip duration. Keys of the same property or effect parameter whose at differ by at most keyEpsilon SHALL match. Setting SHALL replace one nearest key, clearing SHALL remove one nearest key, and neighbour lookup SHALL exclude the inclusive band. Equal distances SHALL choose the earlier at, then original index. Nonpositive or nonfinite FPS/duration, or nonfinite computed epsilon, SHALL use exact-position-only matching rather than an assumed FPS or infinite tolerance. Stored at values SHALL remain clipFraction.

#### Scenario: One-frame keys on a long clip remain distinct

- **WHEN** same-property keys are set at 0.5 and 0.5 + 1/300000 on a 10000-second clip at 30fps
- **THEN** two keys are retained, one timeline frame apart, with keyEpsilon 1/600000

##### Example: Half-frame time tolerance

| FPS | Duration seconds | keyEpsilon clipFraction | One-frame fraction spacing |
| --- | --- | --- | --- |
| 24 | 10000 | 1/480000 | 1/240000 |
| 30 | 10000 | 1/600000 | 1/300000 |
| 60 | 10000 | 1/1200000 | 1/600000 |
| 30000/1001 | 10000 | 1001/600000000 | 1001/300000000 |

#### Scenario: Inclusive boundary and deterministic nearest

- **WHEN** a key at 0 is queried exactly keyEpsilon away or another query has equally distant matches at 0.25 and 0.75 with a band of 0.25
- **THEN** the boundary key matches, and the tie query at 0.5 chooses 0.25; set or clear affects one key only

#### Scenario: Invalid timing context

- **WHEN** duration or FPS is zero, negative or nonfinite
- **THEN** only an exactly equal key position matches and distinct positions are not merged



---
### Requirement: Easing is a cubic bezier with no hold mode

The system SHALL describe how a key is approached from the previous one with `KeyEase([x1, y1, x2, y2])`, serialised as a bare array, defaulting to linear `[0,0,1,1]`, reading legacy names `linear`/`in`/`out`/`inOut`, falling back to linear for anything unreadable, and clamping `x1`/`x2` to `0..=1`; between keys the engine SHALL interpolate `a + (b - a) * ease(t)`, hold the first key's value before it and the last key's value after it.

Evidence: concat-project/src/model.rs:1187-1281, concat-project/src/model.rs:1283-1292, concat-core/src/animate.rs:168-188

#### Scenario: Before the first key

- **WHEN** a property's only keys are at 0.3 and 0.7 and the playhead is at fraction 0.1
- **THEN** the value is the 0.3 key's value

---
### Requirement: setClipKey command

The system SHALL implement `setClipKey { clipId, property, at, value, ease? }` by clamping `at` to `0..=1`, clamping `value` like the field (scale to the scale range, opacity to `0..=1`, volume to `>= 0`, offsets and rotation unclamped, mask numbers via `ClipMask::clamp`), replacing a key within the owning clip’s half-frame `keyEpsilon` or inserting one, keeping keys sorted by property then `at`, and reporting `applied` only when `keys` changed; an unknown clip id SHALL be a no-op, and a non-finite `at`, `value` or ease number SHALL refuse the command with `NotANumber`. The command SHALL NOT require the clip to have a mask for mask properties.

Evidence: concat-project/src/commands/mod.rs:500-517, concat-project/src/commands/properties.rs:229-263, concat-project/src/commands/mod.rs:1307-1312, concat-project/src/commands/mod.rs:1446-1448, concat-project/src/model.rs:2900-2909

#### Scenario: Mask key clamped

- **WHEN** `setClipKey` sets `maskWidth = 9` at `at = 0.5`
- **THEN** the stored key value is 4.0

#### Scenario: at out of range

- **WHEN** `setClipKey` is sent with `at = 1.4`
- **THEN** the key is stored at `at = 1.0`



---
### Requirement: Clearing clip keys

The system SHALL implement `clearClipKey { clipId, property, at }` as removing the nearest key on that property within the owning clip’s half-frame `keyEpsilon` of `at` (applied false when none), and `clearClipKeys { clipId, property }` as removing every key on that property, returning it to its constant.

Evidence: concat-project/src/commands/mod.rs:518-534, concat-project/src/commands/properties.rs:265-291, concat-project/src/model.rs:2778-2795

#### Scenario: Clearing where no key is

- **WHEN** `clearClipKey` targets `at = 0.5` on a 10-second 30fps clip and the nearest key is at 0.51
- **THEN** nothing is removed and `applied` is false



---
### Requirement: Effect parameter keys

The system SHALL store keys for an applied effect as `AppliedFilter.keys: map<param, [ParamKey{at, value, ease}]>` with the same clip-fraction `at`, the owning clip’s half-frame `keyEpsilon` and ease rules, and SHALL implement `setEffectKey`/`clearEffectKey`/`clearEffectKeys` against `video_effects[entry]` only (an out-of-range entry is a no-op) without clamping the value to the package's range.

Evidence: concat-project/src/model.rs:287-316, concat-project/src/model.rs:340-440, concat-project/src/commands/mod.rs:535-569, concat-project/src/commands/properties.rs:293-356

#### Scenario: Entry out of range

- **WHEN** `setEffectKey` names `entry = 5` on a clip with two video effects
- **THEN** nothing changes and `applied` is false

#### Scenario: Effect and clip key matching agree

- **WHEN** clip and effect keys are edited at the same fractions on the same timeline and clip duration
- **THEN** replacement, clearing and neighbour exclusion use the same half-frame band



---
### Requirement: Keys re-anchored by trim, split, freeze and merge but not by speed

The system SHALL re-window a clip's and its effects' keys (`rewindow_keys`) when a trim, split, freeze-frame split or merge changes the span the clip covers, so each key stays on the same picture instant and keys cut off are replaced by an edge key holding the ride's value there; a constant speed change (`setClipSpeed`) SHALL change the duration without re-windowing, so keys keep their fractions and stretch with the clip.

Evidence: concat-project/src/model.rs:2797-2864, concat-project/src/model.rs:2416-2446, concat-project/src/commands/clips.rs:353, concat-project/src/commands/clips.rs:394, concat-project/src/commands/clips.rs:468-475, concat-project/src/commands/clips.rs:681-687, concat-project/src/commands/clips.rs:762, concat-project/src/commands/properties.rs:105-180

#### Scenario: Split keeps keys on the picture

- **WHEN** a clip with opacity keys at 0.0 and 1.0 is split at its midpoint
- **THEN** the head has keys at 0.0 and 1.0 (its 1.0 key holding the ride's mid value) and the tail has keys at 0.0 (the mid value) and 1.0

#### Scenario: Speed change stretches keys

- **WHEN** a 10 s clip with a key at `at = 0.5` is set to speed 2 (now 5 s)
- **THEN** the key stays at `at = 0.5`, now 2.5 s into the clip

Rewindow comparisons SHALL derive the band from the clip's old duration and owning timeline FPS. Absorbed keys SHALL use the destination clip's new duration. Existing ordering of clamped endpoint keys and synthesized edge keys SHALL be retained without introducing proximity deduplication.

#### Scenario: Rewindow uses the old duration

- **WHEN** a clip's duration has already been reduced before its keys are rewindowed
- **THEN** edge matching still uses the old-duration half-frame band, for both clip and effect keys



---
### Requirement: Document reading tidies keys

The system SHALL, when reading a document, drop clip keys whose `at` is outside `0..=1` or whose value is non-finite, clamp values to their field's range (rotation unwrapped), and sort keys by property then `at`.

Evidence: concat-project/src/model.rs:2569-2586, concat-project/src/model.rs:2900-2909

#### Scenario: Hand-edited key past the end

- **WHEN** a document contains a key with `at = 1.2`
- **THEN** that key is dropped on read

Reading and saving SHALL NOT merge valid keys by proximity. Existing legacy-mask parameter conversion SHALL retain each valid converted key's position and easing and the value produced by the existing conversion, rather than reinserting through interactive nearest-key matching. Document version and clipFraction storage SHALL remain unchanged.

#### Scenario: Dense keys survive current and legacy reads

- **WHEN** a current document or a legacy-mask document has valid keys closer than the former 0.002 fraction threshold
- **THEN** loading and saving preserve every valid key position, easing and corresponding value without proximity collapse



---
### Requirement: MCP keyframe tools

The system SHALL expose MCP `keyframe_set` → `setClipKey`, `keyframe_clear` → `clearClipKey` (marked destructive) and `effect_key_set` → `setEffectKey`, each a direct command pass-through with schema cut from the API, describing `at` as a fraction of the clip's length and `value` in the property's own units; clearing all keys of a property or an effect key SHALL be reachable only through `edit_apply`.

Evidence: concat-mcp/src/tools.rs:483-495, concat-mcp/src/tools.rs:502-507, concat-mcp/src/tools.rs:348-353, concat-project/src/commands/mod.rs:276

#### Scenario: Clearing a whole property from MCP

- **WHEN** an agent wants to remove every `maskX` key
- **THEN** it must call `edit_apply` with `{"op":"clearClipKeys","clipId":…,"property":"maskX"}`; no typed tool exists

---
### Requirement: MCP summary reports keyed property names only

The system SHALL report, in a clip's MCP project summary, a `keyframed` list of the distinct property names that have keys, without their positions or values.

Evidence: concat-mcp/src/summary.rs:173-181

#### Scenario: Reading keys back

- **WHEN** a clip has three `maskX` keys and one `opacity` key
- **THEN** the summary shows `"keyframed": ["opacity", "maskX"]` (stored order: by `KeyProperty` declaration, then `at`)

---
### Requirement: Window key editing shares precise timeline tolerance

The window SHALL use the same owning-timeline FPS and clip-duration tolerance as key commands for selection, toggling, moving, ease editing, neighbour stepping and ruler grouping. Display f32 coordinates SHALL NOT be the sole identity of an existing key; operations SHALL resolve to its original f64 position. Key navigation SHALL retain that f64 timeline time through authoritative playhead storage, property evaluation and GUI FrameSpec requests, narrowing only drawing coordinates. The visible non-drop-frame timecode SHALL be computed from precise time and frame rate or integer frame count without a lossy f32 seconds round trip; typed frame positions and frame stepping SHALL retain the same precision. Key-difference command generation SHALL match keys one-to-one, exact positions first, then nearest matching under the shared tolerance, so replay produces the intended key set. Before application the batch SHALL be replayed on a staged copy; if existing commands cannot faithfully express a dense legacy-key edit, the window SHALL reject the entire edit with an explanation and preserve the original document rather than collapse keys or partially apply it. Existing custom key bindings and marker UI behavior SHALL remain unchanged.

#### Scenario: Dense key UI identity

- **WHEN** two distinct valid f64 key positions narrow to the same f32 drawing coordinate
- **THEN** an operation identifying one row resolves that row's original key rather than modifying the other key

#### Scenario: Long-clip navigation reaches the actual next frame

- **GIVEN** a 10000-second 30fps clip has Scale 1 at 0.5 and Scale 2 at 0.5 + 1/300000
- **WHEN** the window moves from the first key to the next key
- **THEN** the authoritative playhead and preview request use the original f64 target time, the visible timecode is 01:23:20:01, and the Scale field reads 200 percent; moving back shows 01:23:20:00 and 100 percent without changing the stored keys

#### Scenario: Key-difference replay

- **WHEN** a GUI edit changes a dense run of keys and generates a command batch
- **THEN** replaying an accepted batch yields the intended positions, values and easing without matching two targets to one original key; an unrepresentable edit is refused atomically with the original keys preserved

## Known Gaps

- No hold/step interpolation; it remains outside the completed half-frame precision change (D-4).
- The MCP summary hides key positions/values, so an agent cannot read keys back without the full document.
- Converting a mask track (e.g. from detection/tracking) into keys has no command (concat-egy.6.6).
