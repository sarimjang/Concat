# keyframes Specification

## Purpose

Describes, as-is, user-set keyframes on clips (`ClipKey`) and on effect parameters (`ParamKey`): which properties can be keyed, the clip-fraction time domain of `at`, the `KEY_EPSILON` same-key rule, easing, how keys are set, cleared, re-anchored by edits and played by the engine, and the MCP tools `keyframe_set`, `keyframe_clear` and `effect_key_set`.

## Requirements

### Requirement: Keyable clip properties

The system SHALL allow clip keys only on the thirteen `KeyProperty` values, with wire names `scale`, `offsetX`, `offsetY`, `rotation`, `opacity`, `volume`, `maskX`, `maskY`, `maskWidth`, `maskHeight`, `maskRotation`, `maskRoundness`, `maskFeather`; the seven `mask*` properties map one-to-one to `ClipMask` fields.

Evidence: concat-project/src/model.rs:1026-1064, concat-project/src/model.rs:1066-1105, concat-project/src/model.rs:1107-1138

#### Scenario: Unknown property name

- **WHEN** `KeyProperty::from_name("stretchX")` is asked
- **THEN** it returns `None` (stretch, crop, flips and fades are not keyable)

### Requirement: Key position is a fraction of the clip's timeline length

The system SHALL store each key's `at` as a fraction `0..=1` of the clip's timeline duration (not seconds, not source time), and the engine SHALL evaluate keys at `fraction = clamp((time - clip.start) / clip.duration, 0, 1)`.

Evidence: concat-project/src/model.rs:1248-1268, concat-core/src/timeline.rs:233-241, concat-core/src/timeline.rs:243-259

#### Scenario: Key at one quarter of a 20 s clip

- **WHEN** a key has `at = 0.25` on a clip starting at 10 s with duration 20 s
- **THEN** it takes effect at timeline time 15 s

### Requirement: Key values are absolute in the property's own units

The system SHALL store a clip key's `value` as the absolute number the inspector shows (mask keys in the `ClipMask` units), and on export SHALL send a keyed property's base as its neutral (1 for scale/opacity/volume, 0 for offsets/rotation) so the engine's multiplicative/additive tracks reproduce the absolute values; for mask properties the mask travels whole and each keyed track replaces that mask number outright; a keyed property no longer reads its constant.

Evidence: concat-project/src/model.rs:1248-1256, concat-project/src/model.rs:1806-1812, concat-export/src/flatten.rs:212-233, concat-export/src/flatten.rs:235-249, concat-core/src/animate.rs:288-299, concat-core/src/animate.rs:315-336

#### Scenario: Keyed opacity on a clip whose constant is 0

- **WHEN** a clip has `opacity = 0` and opacity keys 0 → 1
- **THEN** the export base opacity is 1.0 and the keys ride from 0 to 1

### Requirement: KEY_EPSILON identifies the same key

The system SHALL treat two keys on the same property (or the same effect parameter) whose `at` differ by at most `KEY_EPSILON = 0.002` (a fraction of clip length, not a duration) as the same key: setting replaces the nearest such key, clearing removes the nearest such key, and neighbour lookup skips keys within that distance.

Evidence: concat-project/src/model.rs:1270-1276, concat-project/src/model.rs:2171-2180, concat-project/src/model.rs:2210-2224, concat-project/src/model.rs:2226-2252, concat-project/src/model.rs:305-315

#### Scenario: Minimum spacing scales with clip length

- **WHEN** keys are set at `at = 0.100` and `at = 0.1015` on a 10 080 s clip
- **THEN** the second replaces the first (0.0015 <= 0.002, about 15 s apart on the timeline)

### Requirement: Easing is a cubic bezier with no hold mode

The system SHALL describe how a key is approached from the previous one with `KeyEase([x1, y1, x2, y2])`, serialised as a bare array, defaulting to linear `[0,0,1,1]`, reading legacy names `linear`/`in`/`out`/`inOut`, falling back to linear for anything unreadable, and clamping `x1`/`x2` to `0..=1`; between keys the engine SHALL interpolate `a + (b - a) * ease(t)`, hold the first key's value before it and the last key's value after it.

Evidence: concat-project/src/model.rs:1141-1235, concat-project/src/model.rs:1237-1246, concat-core/src/animate.rs:168-188

#### Scenario: Before the first key

- **WHEN** a property's only keys are at 0.3 and 0.7 and the playhead is at fraction 0.1
- **THEN** the value is the 0.3 key's value

### Requirement: setClipKey command

The system SHALL implement `setClipKey { clipId, property, at, value, ease? }` by clamping `at` to `0..=1`, clamping `value` like the field (scale to the scale range, opacity to `0..=1`, volume to `>= 0`, offsets and rotation unclamped, mask numbers via `ClipMask::clamp`), replacing a key within `KEY_EPSILON` or inserting one, keeping keys sorted by property then `at`, and reporting `applied` only when `keys` changed; an unknown clip id SHALL be a no-op, and a non-finite `at`, `value` or ease number SHALL refuse the command with `NotANumber`. The command SHALL NOT require the clip to have a mask for mask properties.

Evidence: concat-project/src/commands/mod.rs:451-468, concat-project/src/commands/properties.rs:171-205, concat-project/src/commands/mod.rs:1080-1085, concat-project/src/commands/mod.rs:1191-1193, concat-project/src/model.rs:2376-2385

#### Scenario: Mask key clamped

- **WHEN** `setClipKey` sets `maskWidth = 9` at `at = 0.5`
- **THEN** the stored key value is 4.0

#### Scenario: at out of range

- **WHEN** `setClipKey` is sent with `at = 1.4`
- **THEN** the key is stored at `at = 1.0`

### Requirement: Clearing clip keys

The system SHALL implement `clearClipKey { clipId, property, at }` as removing the nearest key on that property within `KEY_EPSILON` of `at` (applied false when none), and `clearClipKeys { clipId, property }` as removing every key on that property, returning it to its constant.

Evidence: concat-project/src/commands/mod.rs:469-485, concat-project/src/commands/properties.rs:207-233, concat-project/src/model.rs:2254-2271

#### Scenario: Clearing where no key is

- **WHEN** `clearClipKey` targets `at = 0.5` and the nearest key is at 0.51
- **THEN** nothing is removed and `applied` is false

### Requirement: Effect parameter keys

The system SHALL store keys for an applied effect as `AppliedFilter.keys: map<param, [ParamKey{at, value, ease}]>` with the same clip-fraction `at`, `KEY_EPSILON` and ease rules, and SHALL implement `setEffectKey`/`clearEffectKey`/`clearEffectKeys` against `video_effects[entry]` only (an out-of-range entry is a no-op) without clamping the value to the package's range.

Evidence: concat-project/src/model.rs:252-281, concat-project/src/model.rs:305-405, concat-project/src/commands/mod.rs:486-520, concat-project/src/commands/properties.rs:235-298

#### Scenario: Entry out of range

- **WHEN** `setEffectKey` names `entry = 5` on a clip with two video effects
- **THEN** nothing changes and `applied` is false

### Requirement: Keys re-anchored by trim, split, freeze and merge but not by speed

The system SHALL re-window a clip's and its effects' keys (`rewindow_keys`) when a trim, split, freeze-frame split or merge changes the span the clip covers, so each key stays on the same picture instant and keys cut off are replaced by an edge key holding the ride's value there; a constant speed change (`setClipSpeed`) SHALL change the duration without re-windowing, so keys keep their fractions and stretch with the clip.

Evidence: concat-project/src/model.rs:2273-2340, concat-project/src/model.rs:1897-1927, concat-project/src/commands/clips.rs:298, concat-project/src/commands/clips.rs:339, concat-project/src/commands/clips.rs:396-403, concat-project/src/commands/clips.rs:598-604, concat-project/src/commands/clips.rs:670, concat-project/src/commands/properties.rs:95-122

#### Scenario: Split keeps keys on the picture

- **WHEN** a clip with opacity keys at 0.0 and 1.0 is split at its midpoint
- **THEN** the head has keys at 0.0 and 1.0 (its 1.0 key holding the ride's mid value) and the tail has keys at 0.0 (the mid value) and 1.0

#### Scenario: Speed change stretches keys

- **WHEN** a 10 s clip with a key at `at = 0.5` is set to speed 2 (now 5 s)
- **THEN** the key stays at `at = 0.5`, now 2.5 s into the clip

### Requirement: Document reading tidies keys

The system SHALL, when reading a document, drop clip keys whose `at` is outside `0..=1` or whose value is non-finite, clamp values to their field's range (rotation unwrapped), and sort keys by property then `at`.

Evidence: concat-project/src/model.rs:2045-2062, concat-project/src/model.rs:2376-2385

#### Scenario: Hand-edited key past the end

- **WHEN** a document contains a key with `at = 1.2`
- **THEN** that key is dropped on read

### Requirement: MCP keyframe tools

The system SHALL expose MCP `keyframe_set` → `setClipKey`, `keyframe_clear` → `clearClipKey` (marked destructive) and `effect_key_set` → `setEffectKey`, each a direct command pass-through with schema cut from the API, describing `at` as a fraction of the clip's length and `value` in the property's own units; clearing all keys of a property or an effect key SHALL be reachable only through `edit_apply`.

Evidence: concat-mcp/src/tools.rs:374-386, concat-mcp/src/tools.rs:393-398, concat-mcp/src/tools.rs:257-262, concat-project/src/commands/mod.rs:257

#### Scenario: Clearing a whole property from MCP

- **WHEN** an agent wants to remove every `maskX` key
- **THEN** it must call `edit_apply` with `{"op":"clearClipKeys","clipId":…,"property":"maskX"}`; no typed tool exists

### Requirement: MCP summary reports keyed property names only

The system SHALL report, in a clip's MCP project summary, a `keyframed` list of the distinct property names that have keys, without their positions or values.

Evidence: concat-mcp/src/summary.rs:154-162

#### Scenario: Reading keys back

- **WHEN** a clip has three `maskX` keys and one `opacity` key
- **THEN** the summary shows `"keyframed": ["opacity", "maskX"]` (stored order: by `KeyProperty` declaration, then `at`)

## Known Gaps

- `KEY_EPSILON` is a fraction of clip length, so the minimum distinct-key spacing on a 2.8 h clip is about 20 s; no seconds- or frame-based spacing exists (concat-egy.6.3).
- No hold/step interpolation; an instant switch needs two keys within one frame, which `KEY_EPSILON` forbids on long clips (concat-egy.6.3, proposed as optional extension in that task).
- The MCP summary hides key positions/values (and the mask itself), so an agent cannot read keys back without the full document (concat-egy.3.3).
- Converting a mask track (e.g. from detection/tracking) into keys has no command (concat-egy.6.6).
