# clip-timing Specification

## Purpose

As-is baseline of how a clip's place and length on the timeline are defined and changed by edit commands: the timing fields of a project clip, speed changes (constant and curve), trims, splits, moves, ripple deletes, and how later clips on the same lane follow ("ripple" / the GUI's "magnetic timeline"). Describes the code at upstream 971ad1d9 (citations re-anchored from e47a1051, see docs/spectra/BOUNDARIES.md); it is not a design target.

## Requirements

### Requirement: Clip timing fields

The system SHALL describe a project clip's timing with `start` (timeline seconds from the start of the timeline), `duration` (timeline seconds the clip occupies, equal to source seconds divided by `speed`), `source_start` (in-point, seconds into the media), `speed` (playback rate, 1 is normal) and an optional `speed_curve` of points `(at, speed[, slope])` where `at` is a fraction 0..=1 of the clip's timeline length; when a curve is set, `speed` holds the curve's mean. The system SHALL keep `duration` at or above `MIN_CLIP_DURATION` (1/60 s) and `speed` within `MIN_SPEED` 0.0625 to `MAX_SPEED` 16.

Evidence: concat-project/src/model.rs:1763, concat-project/src/model.rs:1781, concat-project/src/model.rs:1784, concat-project/src/model.rs:1786, concat-project/src/model.rs:1812, concat-project/src/model.rs:1817, concat-project/src/model.rs:1294, concat-project/src/model.rs:1727, concat-project/src/model.rs:1734

#### Scenario: Wire spelling of timing fields

- **WHEN** a clip is serialized to concat.json
- **THEN** its timing fields are written in camelCase as `start`, `duration`, `sourceStart`, `speed` and, only when present, `speedCurve`

### Requirement: Constant speed change holds source covered

The system SHALL apply `SetClipSpeed { clip_id, speed, ripple }` by clamping `speed` into 0.0625..=16, keeping the amount of source covered (`duration * speed` before the change) constant so that the new `duration = source_covered / speed` floored at `MIN_CLIP_DURATION`, clearing any `speed_curve`, leaving `start` and `source_start` unchanged, and then calling the shared lane-follow step (`make_room`) with the clip's old end. An unknown `clip_id` SHALL be a no-op. Because of the duration floor, the source covered is not preserved when `source_covered / speed` would fall below 1/60 s.

Evidence: concat-project/src/commands/properties.rs:96, concat-project/src/commands/properties.rs:107, concat-project/src/commands/properties.rs:108, concat-project/src/commands/properties.rs:115, concat-project/src/commands/properties.rs:117, concat-project/src/commands/properties.rs:118, concat-project/src/commands/mod.rs:694

#### Scenario: Doubling the speed halves the timeline length

- **WHEN** a 10 s clip at speed 1 receives `setClipSpeed { speed: 2 }`
- **THEN** its `duration` becomes 5 s, `speed` becomes 2, `speed_curve` becomes none, and `start` and `sourceStart` are unchanged

#### Scenario: Out-of-range speed

- **WHEN** `setClipSpeed` is sent with `speed: 100`
- **THEN** the clip's speed is set to 16

### Requirement: Speed curve change holds source covered

The system SHALL apply `SetClipSpeedCurve { clip_id, curve, ripple }` by discarding a curve that does not form a valid engine curve (treated as none), setting `speed_curve` to the curve, setting `speed` to the curve's mean (or the current speed when the curve is none) clamped to 0.0625..=16, setting `duration = source_covered / mean` floored at `MIN_CLIP_DURATION`, and then calling the same lane-follow step (`make_room`) as a constant speed change.

Evidence: concat-project/src/commands/properties.rs:300, concat-project/src/commands/properties.rs:309, concat-project/src/commands/properties.rs:312, concat-project/src/commands/properties.rs:318, concat-project/src/commands/properties.rs:323, concat-project/src/speed.rs:16, concat-project/src/speed.rs:32

#### Scenario: Removing a curve

- **WHEN** `setClipSpeedCurve { curve: null }` is applied to a curved clip
- **THEN** the curve is removed and the clip keeps a constant rate equal to its previous `speed` (the old curve mean)

### Requirement: Lane follows a retimed clip (make_room)

After a speed or speed-curve change the system SHALL compute `moved = new_end - old_end` for the retimed clip and SHALL shift every other clip on the same `track_id` whose `start >= old_end - TOUCH` (TOUCH = 1e-6) by `moved`, flooring each new start at 0, when either (a) `ripple` is true and `moved != 0` (both directions: shrinking pulls later clips left, growing pushes them right), or (b) the clip grew (`moved > 0`) and now covers another clip on its lane (`pushed`), regardless of `ripple`. Clips on other lanes SHALL NOT move. When neither condition holds (ripple false and the clip shrank, or grew into free space), later clips SHALL stay put and a gap may remain.

Evidence: concat-project/src/commands/properties.rs:444, concat-project/src/commands/properties.rs:449, concat-project/src/commands/properties.rs:450, concat-project/src/commands/properties.rs:451, concat-project/src/commands/properties.rs:454, concat-project/src/commands/properties.rs:457, concat-project/src/placement.rs:19

#### Scenario: Magnetic speed-up closes the gap on the lane

- **WHEN** clip A (0–10 s) is followed by clip B at 10 s on the same lane and A receives `setClipSpeed { speed: 2, ripple: true }`
- **THEN** A ends at 5 s and B starts at 5 s

#### Scenario: Plain speed-up leaves the gap

- **WHEN** the same speed-up is sent with `ripple: false`
- **THEN** A ends at 5 s and B stays at 10 s

#### Scenario: Slow-down never overlaps even without ripple

- **WHEN** A (0–10 s) followed by B at 10 s receives `setClipSpeed { speed: 0.5, ripple: false }`
- **THEN** A ends at 20 s and B is pushed to 20 s

#### Scenario: Other lanes are not rippled

- **WHEN** a speed change with `ripple: true` shortens a clip on lane v1
- **THEN** clips on any other lane (including detached audio, titles and captions) keep their `start`

### Requirement: Ripple is a per-command flag, not project state

The system SHALL carry ripple behaviour only as a `ripple: bool` field on each command that supports it (`SetClipSpeed`, `SetClipSpeedCurve`, `TrimClip`, `RemoveClips`, and the clip-adding `AddClip`/sequence commands), defaulting to false when absent on the wire. The GUI SHALL derive that flag from its local preference: speed edits pass the raw `prefs.magnetic` field, and deletes use `closes_gap`, which returns true when `prefs.magnetic` is set and otherwise, when `prefs.magnetic()` (which also defaults to on for a phone that never chose) is true, only for deletions that all lie on the background lane.

Evidence: concat-project/src/commands/mod.rs:705, concat-project/src/commands/mod.rs:439, concat-project/src/commands/mod.rs:589, concat-project/src/commands/mod.rs:681, concat-project/src/commands/clips.rs:22, concat/src/studio.rs:5826, concat/src/studio.rs:1638, concat/src/studio.rs:8014, concat/src/prefs.rs:94, concat/src/prefs.rs:282

#### Scenario: API caller omits ripple

- **WHEN** an API or MCP caller sends `setClipSpeed` without a `ripple` field
- **THEN** the command behaves as `ripple: false`

### Requirement: Trim with optional ripple

The system SHALL apply `TrimClip { clip_id, edge, delta, ripple }` as follows. Without ripple, the trim SHALL stay within the gap around the clip on its lane (`room_around`). A tail (`End`) trim SHALL change `duration` by `delta`, floored at `MIN_CLIP_DURATION`. A head (`Start`) trim SHALL move `start` by the shift and advance `source_start` by the source consumed over the shift (constant rate share, or the curve's own share), never before source 0, keeping the remaining pixels from sliding. With `ripple` true, a head trim SHALL keep the clip's original `start` (only the in-point moves) and every later clip on the same lane SHALL move by the change in length (`start >= old_end - JOIN_EPSILON` for a tail trim, `start >= anchor + JOIN_EPSILON` for a head trim), floored at 0.

Evidence: concat-project/src/commands/clips.rs:273, concat-project/src/commands/clips.rs:287, concat-project/src/commands/clips.rs:302, concat-project/src/commands/clips.rs:314, concat-project/src/commands/clips.rs:343, concat-project/src/commands/clips.rs:354, concat-project/src/commands/clips.rs:362, concat-project/src/commands/clips.rs:765

#### Scenario: Magnetic head trim

- **WHEN** a clip at 2 s with `sourceStart` 0 and speed 1 is head-trimmed by `delta: 1` with `ripple: true`
- **THEN** the clip still starts at 2 s, its `sourceStart` becomes 1, its duration shrinks by 1 s, and later clips on the lane move 1 s left

### Requirement: Split keeps source continuity

The system SHALL apply `SplitClips { clip_ids, time }` by cutting each named clip at `offset = time - start` (skipped when within `MIN_CLIP_DURATION` of either edge): the head keeps the id, `start` and `source_start` with `duration = offset`; the minted tail starts at `start + offset` with `duration - offset` and `source_start = source_start + offset * speed`, or under a curve the source the curve consumed up to the cut. Neither piece moves other clips.

Evidence: concat-project/src/commands/clips.rs:376, concat-project/src/commands/clips.rs:384, concat-project/src/commands/clips.rs:387, concat-project/src/commands/clips.rs:394, concat-project/src/commands/clips.rs:399, concat-project/src/commands/clips.rs:976

#### Scenario: Split at 4 s of a speed-2 clip

- **WHEN** a clip starting at 0 with `sourceStart` 10 and speed 2 is split at time 4
- **THEN** the tail starts at 4 s with `sourceStart` 18

### Requirement: Moves land in the nearest gap that holds the group

The system SHALL apply `MoveClips { moves }` through `Timeline::resolve_moves`: unknown clip ids are dropped, an unknown destination track leaves the clip on its current lane, requested starts are floored at 0, and the whole group is shifted in time by the single amount nearest zero (candidates: 0, the shift that lands the earliest at 0, and every shift that butts a moved clip against a staying clip on its lane) such that no moved clip covers a staying clip. If two moved clips would cover each other on the same lane, the system SHALL apply nothing (no-op). Moves SHALL NOT ripple other clips.

Evidence: concat-project/src/commands/clips.rs:251, concat-project/src/commands/clips.rs:256, concat-project/src/placement.rs:74, concat-project/src/placement.rs:80, concat-project/src/placement.rs:97, concat-project/src/placement.rs:129, concat-project/src/placement.rs:136

#### Scenario: Move onto an occupied span

- **WHEN** a clip is moved to a start that would cover another clip on the destination lane
- **THEN** it lands at the nearest start where it covers nothing, not at the requested start

#### Scenario: Self-overlapping move set

- **WHEN** one `moveClips` asks two clips to occupy overlapping spans on the same lane
- **THEN** no clip moves and the edit reports not applied

### Requirement: Ripple delete closes gaps per lane

The system SHALL apply `RemoveClips { clip_ids, ripple }` by removing the named clips and, when `ripple` is true and anything was removed, pulling each remaining clip left by the union length of the removed spans on its own `track_id` that start before it (each span counted only up to the clip's start), flooring at 0. Lanes with no removed clip SHALL NOT move.

Evidence: concat-project/src/commands/clips.rs:729, concat-project/src/commands/clips.rs:751, concat-project/src/commands/clips.rs:775, concat-project/src/commands/clips.rs:779, concat-project/src/commands/clips.rs:786, concat-project/src/commands/mod.rs:673

#### Scenario: Overlapping removed spans count once

- **WHEN** two removed clips on one lane overlap by 5 s and a third clip sits after both
- **THEN** the third clip moves left by the union of the two spans, not their sum

### Requirement: Batch is all-or-nothing

The system SHALL apply `Batch { commands }` to a staged copy of the project and commit it only when every command succeeds, recording the batch as one undo step; each command in the batch sees the state left by the previous ones.

Evidence: concat-project/src/commands/mod.rs:1203

#### Scenario: Several magnetic speed changes in one batch

- **WHEN** a batch holds several `setClipSpeed { ripple: true }` commands
- **THEN** each one ripples relative to the clip end at the moment it runs, and one undo restores all of them

### Requirement: MCP clip_speed forwards to setClipSpeed

The system SHALL expose the MCP tool `clip_speed` as a direct forward of the `setClipSpeed` edit command, with its input schema cut from the API's generated command schema (so the `ripple` field and its doc comment appear in the schema). The tool's description SHALL mention only `speed` (0.0625–16) and that the timeline length changes.

Evidence: concat-mcp/src/tools.rs:355, concat-mcp/src/tools.rs:357, concat-mcp/src/schema.rs:4

#### Scenario: Reading the tool list

- **WHEN** an MCP client lists tools
- **THEN** `clip_speed`'s description does not mention `ripple`, unlike `clip_trim` and `clips_remove`

## Known Gaps

- concat-egy.3.1 — `clip_speed` MCP description and docs/MCP.md do not mention the existing `ripple` flag; agents do not discover it (concat-mcp/src/tools.rs:357).
- concat-egy.3.2 — Ripple only moves clips on the same `track_id`; there is no timeline-wide / linked-lane ripple (detached audio via `detached_from`, title/caption lanes, BGM lanes stay put) (concat-project/src/commands/properties.rs:452).
- concat-egy.3.3 — MCP `timeline_read` summary omits `speedCurve`, so a curved clip's timing cannot be reconstructed by an agent (concat-mcp/src/summary.rs:122).
