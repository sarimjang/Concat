## RENAMED Requirements

- FROM: `### Requirement: KEY_EPSILON identifies the same key`
- TO: `### Requirement: Half-frame tolerance identifies the same key`

## MODIFIED Requirements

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


### Requirement: setClipKey command

The system SHALL implement `setClipKey { clipId, property, at, value, ease? }` by clamping `at` to `0..=1`, clamping `value` like the field (scale to the scale range, opacity to `0..=1`, volume to `>= 0`, offsets and rotation unclamped, mask numbers via `ClipMask::clamp`), replacing a key within the owning clip’s half-frame `keyEpsilon` or inserting one, keeping keys sorted by property then `at`, and reporting `applied` only when `keys` changed; an unknown clip id SHALL be a no-op, and a non-finite `at`, `value` or ease number SHALL refuse the command with `NotANumber`. The command SHALL NOT require the clip to have a mask for mask properties.

Evidence: concat-project/src/commands/mod.rs:500-517, concat-project/src/commands/properties.rs:229-263, concat-project/src/commands/mod.rs:1307-1312, concat-project/src/commands/mod.rs:1446-1448, concat-project/src/model.rs:2900-2909

#### Scenario: Mask key clamped

- **WHEN** `setClipKey` sets `maskWidth = 9` at `at = 0.5`
- **THEN** the stored key value is 4.0

#### Scenario: at out of range

- **WHEN** `setClipKey` is sent with `at = 1.4`
- **THEN** the key is stored at `at = 1.0`

### Requirement: Clearing clip keys

The system SHALL implement `clearClipKey { clipId, property, at }` as removing the nearest key on that property within the owning clip’s half-frame `keyEpsilon` of `at` (applied false when none), and `clearClipKeys { clipId, property }` as removing every key on that property, returning it to its constant.

Evidence: concat-project/src/commands/mod.rs:518-534, concat-project/src/commands/properties.rs:265-291, concat-project/src/model.rs:2778-2795

#### Scenario: Clearing where no key is

- **WHEN** `clearClipKey` targets `at = 0.5` on a 10-second 30fps clip and the nearest key is at 0.51
- **THEN** nothing is removed and `applied` is false

### Requirement: Effect parameter keys

The system SHALL store keys for an applied effect as `AppliedFilter.keys: map<param, [ParamKey{at, value, ease}]>` with the same clip-fraction `at`, the owning clip’s half-frame `keyEpsilon` and ease rules, and SHALL implement `setEffectKey`/`clearEffectKey`/`clearEffectKeys` against `video_effects[entry]` only (an out-of-range entry is a no-op) without clamping the value to the package's range.

Evidence: concat-project/src/model.rs:287-316, concat-project/src/model.rs:340-440, concat-project/src/commands/mod.rs:535-569, concat-project/src/commands/properties.rs:293-356

#### Scenario: Entry out of range

- **WHEN** `setEffectKey` names `entry = 5` on a clip with two video effects
- **THEN** nothing changes and `applied` is false

#### Scenario: Effect and clip key matching agree

- **WHEN** clip and effect keys are edited at the same fractions on the same timeline and clip duration
- **THEN** replacement, clearing and neighbour exclusion use the same half-frame band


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

## ADDED Requirements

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
