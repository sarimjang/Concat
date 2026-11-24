# mask-tracking Specification

## Purpose

`mask-tracking` tracks a caller-supplied rectangular region across a media item's pictures using on-device CPU Lucas-Kanade optical flow within the region of interest, detects tracking loss explicitly, simplifies the resulting translation trajectory into mask keyframes, and atomically applies the mask and its `maskX`/`maskY` keyframes onto an eligible `Video` or `Layer` clip in one undoable step.

## Requirements

### Requirement: ROI translation tracking with explicit loss rejection

The system SHALL track a caller-supplied rectangular region across ordered decoded pictures using CPU pyramidal Lucas-Kanade optical flow (`Pyramid::of`, `Pyramid::flow`) over Shi-Tomasi corners (`Pyramid::corners`) bounded to the current region of interest, estimating rigid 2D translation `(dx, dy)` per step with forward-backward consistency checking and preserving the seed rectangle's width and height. The tracker SHALL NOT use `stabilize-space` in any public API or edit command. When the region of interest has insufficient valid feature correspondences, fails consistency or residual checks, or leaves the frame bounds, the tracker SHALL stop and report explicit tracking loss with the `sourceTime` (`lostAt`) and reason rather than silently continuing with a drifted box.

#### Scenario: Translating window tracked across frames

- **WHEN** a synthetic sequence moves a textured rectangular target smoothly across the frame over 30 frames with no occlusion
- **THEN** the tracker finishes with no `lostAt` and every frame's tracked rectangle overlaps at least 98% of the true target area while keeping the seed rectangle's width and height

#### Scenario: Occluded or untextured region reports explicit loss

- **WHEN** the tracked target becomes fully occluded by a solid flat overlay or loses trackable texture mid-sequence
- **THEN** the tracker reports `lostAt` at or before the occluded frame with a non-empty `lostReason` and does not emit drifted boxes past that point


<!-- @trace
source: mask-tracking
updated: 2026-11-23
code:
  - src/crates/concat-api/src/contract.rs
  - src/crates/concat-api/src/lib.rs
  - src/crates/concat-api/src/mask_track.rs
  - src/crates/concat-api/src/message.rs
  - src/crates/concat-mcp/src/backend.rs
  - src/crates/concat-mcp/src/tools.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-vision/src/lib.rs
  - src/crates/concat-vision/src/track_region.rs
tests:
  - src/crates/concat-api/tests/mask_track_e2e.rs
-->

---
### Requirement: Trajectory simplification into mask keyframes

The system SHALL simplify the raw per-sample translation trajectory using Ramer-Douglas-Peucker simplification in `media-source` pixel coordinates with a configurable pixel deviation tolerance (`tolerancePx`), always retaining the first and last sample points. Simplification SHALL keep the keyframe count bounded while ensuring that linearly interpolated rectangles between consecutive simplified keyframes maintain at least 98% spatial coverage of the target on every visible frame of a piecewise-linear translating target, without enlarging the mask dimensions beyond the seed rectangle.

#### Scenario: Linear drag simplifies to endpoints

- **WHEN** a target translates at constant velocity across 60 frames with no direction change
- **THEN** simplification retains 2 keyframes (start and end) and interpolated boxes cover at least 98% of the target on every frame

##### Example: Piecewise-linear drag simplification

- **GIVEN** a 200x120 px textured target translating linearly from `(100, 100)` to `(400, 100)` over frames 0..=29 and then to `(400, 300)` over frames 30..=59 on a 1280x720 sequence
- **WHEN** tracking and simplification run with default `tolerancePx`
- **THEN** the simplified trajectory has fewer than 10 keyframes (versus 60 raw samples), every visible frame has at least 98% target spatial coverage, and every emitted box has width 200 px and height 120 px


<!-- @trace
source: mask-tracking
updated: 2026-11-23
code:
  - src/crates/concat-api/src/contract.rs
  - src/crates/concat-api/src/lib.rs
  - src/crates/concat-api/src/mask_track.rs
  - src/crates/concat-api/src/message.rs
  - src/crates/concat-mcp/src/backend.rs
  - src/crates/concat-mcp/src/tools.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-vision/src/lib.rs
  - src/crates/concat-vision/src/track_region.rs
tests:
  - src/crates/concat-api/tests/mask_track_e2e.rs
-->

---
### Requirement: Background mask-tracking job over media frames

The API SHALL offer `maskTrack.start`, `maskTrack.status`, and `maskTrack.cancel`. `maskTrack.start` SHALL accept `path` (an open project folder), `mediaId` (a video item in that project's bin), `seedRect` (`x0`, `y0`, `x1`, `y1`), `space` (`media-source` or `output-frame`), `unit` (`px` or `fraction`), and optional `start`, `end`, `every` (all `sourceTime` seconds) and `tolerancePx` (positive finite pixels). It SHALL decode samples in order through `concat-host`'s frame-stepping reader (`frames::each`) without writing frame files, run one background job at a time, and reply `{job, mediaId, start, end, every, samples}`. While a mask-tracking job runs, another `maskTrack.start` SHALL be refused with code `busy`. `maskTrack.status {job?}` SHALL report `state` as one of `running`, `finished`, `failed`, or `cancelled`, along with `done`, `samples`, `rawSamples`, `simplifiedCount`, `keyframes`, and when tracking was lost, `lostAt` and `lostReason`. `maskTrack.cancel {job?}` SHALL stop the running job and report `cancelled`. The job SHALL NOT mutate the project document, undo history, or unsaved state, and SHALL make no network requests.

#### Scenario: Job runs to completion without mutating project

- **WHEN** a caller invokes `maskTrack.start` with valid parameters on a video in the bin and polls `maskTrack.status`
- **THEN** `state` transitions from `running` to `finished`, `keyframes` holds the simplified trajectory, and the project document and undo history remain unchanged

#### Scenario: Concurrent mask-tracking job is refused as busy

- **WHEN** a caller invokes `maskTrack.start` while another mask-tracking job is still `running`
- **THEN** the second request is refused with error code `busy` and the first job continues uninterrupted

#### Scenario: Invalid start arguments are refused before creating a job

- **WHEN** `maskTrack.start` receives an unknown `mediaId`, a non-positive box (`x0 >= x1` or `y0 >= y1`), non-finite numbers, `start >= end`, `end` past media duration, `every <= 0`, or an unsupported `space` or `unit`
- **THEN** the request is refused with a message naming the invalid field and no job is started


<!-- @trace
source: mask-tracking
updated: 2026-11-23
code:
  - src/crates/concat-api/src/contract.rs
  - src/crates/concat-api/src/lib.rs
  - src/crates/concat-api/src/mask_track.rs
  - src/crates/concat-api/src/message.rs
  - src/crates/concat-mcp/src/backend.rs
  - src/crates/concat-mcp/src/tools.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-vision/src/lib.rs
  - src/crates/concat-vision/src/track_region.rs
tests:
  - src/crates/concat-api/tests/mask_track_e2e.rs
-->

---
### Requirement: Atomic applyMaskTrack edit command and v1 clip admission

The system SHALL provide the edit command `applyMaskTrack` accepting `clipId`, `points` (ordered `{sourceTime, rect}` entries), `space` (`media-source` or `output-frame`), `unit` (`px` or `fraction`), optional `shape` (`rectangle` by default), optional `invert` (`false` by default), and optional `lostAt`. Before mutating any project state, `applyMaskTrack` SHALL validate all v1 admission constraints and refuse the entire command with a descriptive error (leaving the project and undo history unchanged) if any constraint fails:
- `clipId` MUST reference an existing `Video` or `Layer` clip on the active timeline.
- The clip MUST play at constant 1x speed (no speed curve, no freeze) and its `start`, `duration` (and `source_start` for `Video` clips) MUST align to the active timeline's output frame grid within microsecond rounding tolerance.
- The clip MUST NOT have keyframes on `scale`, `offsetX`, `offsetY`, or `rotation`, and MUST NOT have stabilization enabled.
- `lostAt` MUST be absent; a trajectory that reported tracking loss SHALL NOT be partially applied.
- `points` MUST contain at least one valid rectangle, be strictly ordered by `sourceTime`, and cover the full target clip span.
- For `Layer` clips, `space` MUST be `output-frame` (`media-source` SHALL be refused because a layer has no media).

When all validations pass, `applyMaskTrack` SHALL convert each point's rectangle into `clip-picture` `mask-units` using `concat-project`'s pixel-rectangle conversion, map each point's `sourceTime` to `clipFraction` via the engine's unique `Clip::timeline_time_of` mapping, set `Clip.mask` to the initial converted mask, replace any prior `maskX` and `maskY` keyframes on that clip with the converted keyframes written through `set_key_with_tolerance` (using the active timeline's `KeyTolerance`), and record the entire operation as a single undoable step.

#### Scenario: Eligible clip receives mask and keyframes in one undo step

- **WHEN** `applyMaskTrack` is called on a frame-aligned 1x `Video` clip with a valid 3-point trajectory covering the full clip span
- **THEN** `Clip.mask` is set to the converted rectangle, `maskX` and `maskY` keyframes are written at the mapped `clipFraction` positions, and a single undo restores the project document field for field

#### Scenario: Ineligible clip or lost track is refused atomically

- **WHEN** `applyMaskTrack` is called with a `lostAt` value, a clip with speed != 1x, a clip with a speed curve or freeze, a clip whose `start` or `duration` is off the output frame grid, a clip with keyed placement, a stabilized clip, or a `Layer` clip with `space: "media-source"`
- **THEN** the command is refused with a sentence naming the reason, and the clip's mask, keyframes, and undo history remain unchanged

##### Example: v1 clip admission rules

| Clip or Input Condition | Result |
| --- | --- |
| 1x `Video` aligned to 30 fps grid, no placement keys, full-span points, no `lostAt` | Accepted; `Clip.mask` + `maskX`/`maskY` written in 1 undo step |
| `Layer` aligned to 30 fps grid, `space: "output-frame"`, full-span points | Accepted; `layer-mask` + `maskX`/`maskY` written in 1 undo step |
| `Video` at speed 2.0 or with speed curve | Refused; project unchanged |
| `Video` with `start = 1.01` s on 30 fps timeline (off frame grid) | Refused; project unchanged |
| Trajectory carrying `lostAt: 2.5` | Refused; no partial keyframes written |
| `Layer` with `space: "media-source"` | Refused naming layer/media-source; project unchanged |


<!-- @trace
source: mask-tracking
updated: 2026-11-23
code:
  - src/crates/concat-api/src/contract.rs
  - src/crates/concat-api/src/lib.rs
  - src/crates/concat-api/src/mask_track.rs
  - src/crates/concat-api/src/message.rs
  - src/crates/concat-mcp/src/backend.rs
  - src/crates/concat-mcp/src/tools.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-vision/src/lib.rs
  - src/crates/concat-vision/src/track_region.rs
tests:
  - src/crates/concat-api/tests/mask_track_e2e.rs
-->

---
### Requirement: MCP mask_track tool and capability negotiation

The MCP server SHALL expose a single tool `mask_track` that starts a mask-tracking job when given `path`, `mediaId`, and `seedRect` (with optional `space`, `unit`, `start`, `end`, `every`, `tolerancePx`), waits on an existing job when given `job`, and cancels a job when given `job` and `cancel: true`, waiting up to `timeoutSeconds` (default 60, maximum 600) per call and returning the job status. The API `version` reply SHALL include capability `"mask-tracking"`. When connected to a window whose `version` capabilities omit `"mask-tracking"` or which answers with an unknown `maskTrack.start` variant, `mask_track` SHALL report that the window is an older build and instruct the caller to update Concat without starting a job. The total serialized size of MCP `tools/list` SHALL remain under 150,000 bytes.

#### Scenario: Older window without mask-tracking capability

- **WHEN** `mask_track` is invoked against a window whose `version` capabilities do not include `"mask-tracking"`
- **THEN** the tool returns a message stating the window is an older build and to update Concat, without sending `maskTrack.start`

#### Scenario: Tool list stays within MCP budget

- **WHEN** MCP `tools/list` is serialized after adding `mask_track`
- **THEN** the total byte length is strictly less than 150,000 bytes

<!-- @trace
source: mask-tracking
updated: 2026-11-23
code:
  - src/crates/concat-api/src/contract.rs
  - src/crates/concat-api/src/lib.rs
  - src/crates/concat-api/src/mask_track.rs
  - src/crates/concat-api/src/message.rs
  - src/crates/concat-mcp/src/backend.rs
  - src/crates/concat-mcp/src/tools.rs
  - src/crates/concat-project/src/commands/mask_track.rs
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-vision/src/lib.rs
  - src/crates/concat-vision/src/track_region.rs
tests:
  - src/crates/concat-api/tests/mask_track_e2e.rs
-->