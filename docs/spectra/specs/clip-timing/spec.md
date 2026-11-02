# clip-timing Specification

## Purpose

As-is baseline of how a clip's place and length on the timeline are defined and changed by edit commands: the timing fields of a project clip, speed changes (constant and curve), trims, splits, moves, ripple deletes, how later clips on the same lane follow ("ripple" / the GUI's "magnetic timeline"), and how the other lanes follow an edit of the main lane ("linkage", from upstream 1385c36b). Describes the code at HEAD e47a1051, and linkage at upstream 9e20c562; it is not a design target.

## Requirements

### Requirement: Clip timing fields

The system SHALL describe a project clip's timing with `start` (timeline seconds from the start of the timeline), `duration` (timeline seconds the clip occupies, equal to source seconds divided by `speed`), `source_start` (in-point, seconds into the media), `speed` (playback rate, 1 is normal) and an optional `speed_curve` of points `(at, speed[, slope])` where `at` is a fraction 0..=1 of the clip's timeline length; when a curve is set, `speed` holds the curve's mean. The system SHALL keep `duration` at or above `MIN_CLIP_DURATION` (1/60 s) and `speed` within `MIN_SPEED` 0.0625 to `MAX_SPEED` 16.

Evidence: concat-project/src/model.rs:1914, concat-project/src/model.rs:1932, concat-project/src/model.rs:1935, concat-project/src/model.rs:1937, concat-project/src/model.rs:1963, concat-project/src/model.rs:1968, concat-project/src/model.rs:1309, concat-project/src/model.rs:1878, concat-project/src/model.rs:1885

#### Scenario: Wire spelling of timing fields

- **WHEN** a clip is serialized to concat.json
- **THEN** its timing fields are written in camelCase as `start`, `duration`, `sourceStart`, `speed` and, only when present, `speedCurve`

### Requirement: Constant speed change holds source covered

The system SHALL apply `SetClipSpeed { clip_id, speed, ripple }` by clamping `speed` into 0.0625..=16, keeping the amount of source covered (`duration * speed` before the change) constant so that the new `duration = source_covered / speed` floored at `MIN_CLIP_DURATION`, clearing any `speed_curve`, leaving `start` and `source_start` unchanged, and then calling the shared lane-follow step (`make_room`) with the clip's old end. An unknown `clip_id` SHALL be a no-op. Because of the duration floor, the source covered is not preserved when `source_covered / speed` would fall below 1/60 s.

Evidence: concat-project/src/commands/properties.rs:144, concat-project/src/commands/properties.rs:155, concat-project/src/commands/properties.rs:156, concat-project/src/commands/properties.rs:163, concat-project/src/commands/properties.rs:165, concat-project/src/commands/properties.rs:166, concat-project/src/commands/mod.rs:731

#### Scenario: Doubling the speed halves the timeline length

- **WHEN** a 10 s clip at speed 1 receives `setClipSpeed { speed: 2 }`
- **THEN** its `duration` becomes 5 s, `speed` becomes 2, `speed_curve` becomes none, and `start` and `sourceStart` are unchanged

#### Scenario: Out-of-range speed

- **WHEN** `setClipSpeed` is sent with `speed: 100`
- **THEN** the clip's speed is set to 16

### Requirement: Speed curve change holds source covered

The system SHALL apply `SetClipSpeedCurve { clip_id, curve, ripple }` by discarding a curve that does not form a valid engine curve (treated as none), setting `speed_curve` to the curve, setting `speed` to the curve's mean (or the current speed when the curve is none) clamped to 0.0625..=16, setting `duration = source_covered / mean` floored at `MIN_CLIP_DURATION`, and then calling the same lane-follow step (`make_room`) as a constant speed change.

Evidence: concat-project/src/commands/properties.rs:348, concat-project/src/commands/properties.rs:357, concat-project/src/commands/properties.rs:360, concat-project/src/commands/properties.rs:366, concat-project/src/commands/properties.rs:371, concat-project/src/speed.rs:16, concat-project/src/speed.rs:32

#### Scenario: Removing a curve

- **WHEN** `setClipSpeedCurve { curve: null }` is applied to a curved clip
- **THEN** the curve is removed and the clip keeps a constant rate equal to its previous `speed` (the old curve mean)

### Requirement: Lane follows a retimed clip (make_room)

After a speed or speed-curve change the system SHALL compute `moved = new_end - old_end` for the retimed clip and SHALL shift every other clip on the same `track_id` whose `start >= old_end - TOUCH` (TOUCH = 1e-6) by `moved`, flooring each new start at 0, when either (a) `ripple` is true and `moved != 0` (both directions: shrinking pulls later clips left, growing pushes them right), or (b) the clip grew (`moved > 0`) and now covers another clip on its lane (`pushed`), regardless of `ripple`. Whenever (a) or (b) moves the lane, the other lanes SHALL follow as "Linked lanes follow the main lane" describes, a speed-up counting as the removal of the span `[old_end + moved, old_end]` and a slow-down as the insertion of `moved` seconds at `old_end`; so a slow-down that pushes moves the linked lanes even with `ripple` false. When neither condition holds (ripple false and the clip shrank, or grew into free space), later clips SHALL stay put, no other lane SHALL move, and a gap may remain.

Evidence: concat-project/src/commands/properties.rs:492, concat-project/src/commands/properties.rs:497, concat-project/src/commands/properties.rs:498, concat-project/src/commands/properties.rs:499, concat-project/src/commands/properties.rs:503, concat-project/src/commands/properties.rs:506, concat-project/src/commands/properties.rs:508-518, concat-project/src/placement.rs:19

#### Scenario: Magnetic speed-up closes the gap on the lane

- **WHEN** clip A (0–10 s) is followed by clip B at 10 s on the same lane and A receives `setClipSpeed { speed: 2, ripple: true }`
- **THEN** A ends at 5 s and B starts at 5 s

#### Scenario: Plain speed-up leaves the gap

- **WHEN** the same speed-up is sent with `ripple: false`
- **THEN** A ends at 5 s and B stays at 10 s

#### Scenario: Slow-down never overlaps even without ripple

- **WHEN** A (0–10 s) followed by B at 10 s receives `setClipSpeed { speed: 0.5, ripple: false }`
- **THEN** A ends at 20 s and B is pushed to 20 s

#### Scenario: A lane other than the main lane leads nothing

- **WHEN** a speed change with `ripple: true` shortens a clip on a lane that is not the timeline's main lane, or on any lane while the timeline's `linkage` is off
- **THEN** clips on any other lane (including detached audio, titles and captions) keep their `start`

### Requirement: Ripple is a per-command flag, not project state

The system SHALL carry ripple behaviour only as a `ripple: bool` field on each command that supports it (`SetClipSpeed`, `SetClipSpeedCurve`, `TrimClip`, `RemoveClips`, and the clip-adding `AddClip`/sequence commands), defaulting to false when absent on the wire. The flag decides whether a command closes or opens its own lane; whether the other lanes follow that is the timeline's `linkage`, which is project state ("Linked lanes follow the main lane"). The GUI SHALL derive that flag from its local preference: speed edits pass the raw `prefs.magnetic` field, and deletes use `closes_gap`, which returns true when `prefs.magnetic` is set and otherwise, when `prefs.magnetic()` (which also defaults to on for a phone that never chose) is true, only for deletions that all lie on the background lane.

Evidence: concat-project/src/commands/mod.rs:742, concat-project/src/commands/mod.rs:439, concat-project/src/commands/mod.rs:589, concat-project/src/commands/mod.rs:686, concat-project/src/commands/clips.rs:22, concat/src/studio.rs:5909, concat/src/studio.rs:1670, concat/src/studio.rs:8253, concat/src/prefs.rs:94, concat/src/prefs.rs:282

#### Scenario: API caller omits ripple

- **WHEN** an API or MCP caller sends `setClipSpeed` without a `ripple` field
- **THEN** the command behaves as `ripple: false`

### Requirement: Trim with optional ripple

The system SHALL apply `TrimClip { clip_id, edge, delta, ripple }` as follows. Without ripple, the trim SHALL stay within the gap around the clip on its lane (`room_around`). A tail (`End`) trim SHALL change `duration` by `delta`, floored at `MIN_CLIP_DURATION`. A head (`Start`) trim SHALL move `start` by the shift and advance `source_start` by the source consumed over the shift (constant rate share, or the curve's own share), never before source 0, keeping the remaining pixels from sliding. With `ripple` true, a head trim SHALL keep the clip's original `start` (only the in-point moves) and every later clip on the same lane SHALL move by the change in length (`start >= old_end - JOIN_EPSILON` for a tail trim, `start >= anchor + JOIN_EPSILON` for a head trim), floored at 0. A rippled trim that changed the length SHALL also move the other lanes as "Linked lanes follow the main lane" describes: a shortening by `d` as the removal of `[old_end - d, old_end]` (tail) or `[anchor, anchor + d]` (head), a lengthening by `d` as the insertion of `d` at `old_end` (tail) or `anchor` (head).

Evidence: concat-project/src/commands/clips.rs:273, concat-project/src/commands/clips.rs:288, concat-project/src/commands/clips.rs:303, concat-project/src/commands/clips.rs:315, concat-project/src/commands/clips.rs:344, concat-project/src/commands/clips.rs:355, concat-project/src/commands/clips.rs:363-385, concat-project/src/commands/clips.rs:814

#### Scenario: Magnetic head trim

- **WHEN** a clip at 2 s with `sourceStart` 0 and speed 1 is head-trimmed by `delta: 1` with `ripple: true`
- **THEN** the clip still starts at 2 s, its `sourceStart` becomes 1, its duration shrinks by 1 s, and later clips on the lane move 1 s left

### Requirement: Split keeps source continuity

The system SHALL apply `SplitClips { clip_ids, time }` by cutting each named clip at `offset = time - start` (skipped when within `MIN_CLIP_DURATION` of either edge): the head keeps the id, `start` and `source_start` with `duration = offset`; the minted tail starts at `start + offset` with `duration - offset` and `source_start = source_start + offset * speed`, or under a curve the source the curve consumed up to the cut. Neither piece moves other clips.

Evidence: concat-project/src/commands/clips.rs:394, concat-project/src/commands/clips.rs:402, concat-project/src/commands/clips.rs:405, concat-project/src/commands/clips.rs:412, concat-project/src/commands/clips.rs:417, concat-project/src/commands/clips.rs:1101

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

The system SHALL apply `RemoveClips { clip_ids, ripple }` by removing the named clips and, when `ripple` is true and anything was removed, pulling each remaining clip left by the union length of the removed spans on its own `track_id` that start before it (each span counted only up to the clip's start), flooring at 0. Lanes with no removed clip SHALL NOT move, except that the spans removed from the main lane (the main lane as it stood before the removal) move the other lanes as "Linked lanes follow the main lane" describes.

Evidence: concat-project/src/commands/clips.rs:767, concat-project/src/commands/clips.rs:792, concat-project/src/commands/clips.rs:824, concat-project/src/commands/clips.rs:828, concat-project/src/commands/clips.rs:835, concat-project/src/commands/mod.rs:678

#### Scenario: Overlapping removed spans count once

- **WHEN** two removed clips on one lane overlap by 5 s and a third clip sits after both
- **THEN** the third clip moves left by the union of the two spans, not their sum

### Requirement: Linked lanes follow the main lane

Each timeline SHALL carry `linkage`, on unless turned off: the document SHALL hold `linkage: false` while it is off and leave the field out while it is on, and only `SetTimelineLinkage { timeline_id, on }` SHALL change it, as one undoable edit that reports not applied for an unknown timeline or an unchanged value. The main lane SHALL be the lowest lane holding a video or still clip (`Timeline::background_lane`), taken as it stood before the edit; a timeline without a picture has none. While `linkage` is on, an edit that closes up or opens the main lane SHALL move the clips on every other lane, counted in the main lane's time before the edit. The edits that do so are a ripple delete, a rippled trim, a speed or speed-curve change that moves its lane, a freeze frame's hold, and a clip added with `ripple` that makes room.

- An insertion of `length` seconds at `at` SHALL move every clip on another lane whose `start >= at - JOIN_EPSILON` later by `length`.
- A removal of spans SHALL first delete every `Text` clip on another lane that lies wholly inside one span (within `JOIN_EPSILON` at each end). It SHALL then move every clip on another lane that starts after a span's start earlier by the union length of the spans before its start, each span counted only up to that start, floored at 0. So a clip that started inside a removed span lands on the cut.
- A clip on another lane that starts before the edit SHALL stay where it is, including one that runs across the edit.

A ripple on any lane other than the main lane, and any edit while `linkage` is off, SHALL move only its own lane. MCP SHALL expose `timeline_linkage { path, timelineId, on }` as a forward of `setTimelineLinkage`, and the descriptions of `clip_trim` and `clips_remove` SHALL say that on the main lane the other lanes follow while linkage is on.

Evidence: concat-project/src/model.rs:2595, concat-project/src/model.rs:3026-3035, concat-project/src/commands/timelines.rs:93-103, concat-project/src/commands/mod.rs:848, concat-project/src/commands/clips.rs:842-864, concat-project/src/commands/clips.rs:866-920, concat-project/src/commands/clips.rs:784-801, concat-project/src/commands/clips.rs:363-385, concat-project/src/commands/clips.rs:647-661, concat-project/src/commands/clips.rs:960-975, concat-project/src/commands/properties.rs:499-518, concat-mcp/src/tools.rs:376-380, concat-mcp/src/tools.rs:394-398, concat-mcp/src/tools.rs:434-438; upstream tests concat-project/src/lib.rs `ripple_delete_on_the_main_lane_pulls_the_linked_lanes`, `a_ripple_on_another_lane_leads_nothing`, `a_freeze_on_the_main_lane_moves_the_linked_lanes_along`

#### Scenario: A ripple delete on the main lane pulls the linked lanes

- **GIVEN** a linked timeline whose main lane holds 10 s clips at 0, 10 and 20 s, another lane clips at 15 and 25 s, and captions at 12–15 s, 22–25 s and 8–12 s
- **WHEN** the main-lane clip at 10 s is removed with `ripple: true`
- **THEN** the main-lane clip that was at 20 s starts at 10 s, the other-lane clip that was at 15 s (inside what went) starts at 10 s, the one at 25 s starts at 15 s, the caption at 22–25 s starts at 12 s, the caption at 8–12 s (across the cut) stays at 8 s, and the caption at 12–15 s is gone

#### Scenario: Linkage off

- **WHEN** the same removal is made after `setTimelineLinkage { on: false }`
- **THEN** only the main lane closes up, and every clip on the other lanes keeps its `start`

### Requirement: Batch is all-or-nothing

The system SHALL apply `Batch { commands }` to a staged copy of the project and commit it only when every command succeeds, recording the batch as one undo step; each command in the batch sees the state left by the previous ones.

Evidence: concat-project/src/commands/mod.rs:1258

#### Scenario: Several magnetic speed changes in one batch

- **WHEN** a batch holds several `setClipSpeed { ripple: true }` commands
- **THEN** each one ripples relative to the clip end at the moment it runs, and one undo restores all of them

### Requirement: MCP clip_speed forwards to setClipSpeed

The system SHALL expose the MCP tool `clip_speed` as a direct forward of the `setClipSpeed` edit command, with its input schema cut from the API's generated command schema (so the `ripple` field and its doc comment appear in the schema). The tool's description SHALL state `speed` (0.0625–16), that the timeline length changes, and what `ripple: true` does to the later clips on the lane, as `clip_trim` and `clips_remove` state theirs. Unlike theirs, it says nothing of linkage (Known Gaps).

Evidence: concat-mcp/src/tools.rs:445-450, concat-mcp/src/schema.rs:4

#### Scenario: Reading the tool list

- **WHEN** an MCP client lists tools
- **THEN** `clip_speed`'s description mentions `ripple: true`, and its schema has a `ripple` property

## Known Gaps

- concat-egy.3.2 — Linkage moves the other lanes by what the main lane gained or lost, never by what happened to the footage inside a retimed clip. A clip on another lane that lies within a sped-up or slowed main-lane clip keeps its timeline `start` and `duration`, so it no longer sits over the footage it was placed against. A clip that runs across the edit stays as it is; it is not stretched, split or refused. A ripple on any other lane still moves that lane alone. (concat-project/src/commands/properties.rs:508-518, concat-project/src/commands/clips.rs:866-920)
- concat-egy.3.16 — A speed-up on the main lane counts as removing the end of the clip's old span, so every caption or title wholly over that end is deleted, although its footage is still there, now earlier. The edit can be undone, but the reply does not say what was deleted. Observed through MCP on the synced build (89caf885): a 4 s clip under captions at 0.5–1.5 s, 2.5–3.5 s and 4.5–5 s, sped ×2 with `ripple: true`, kept the first caption at 0.5 s (off its words), deleted the second, and moved the third to 2.5 s with the next clip. (concat-project/src/commands/properties.rs:510-511, concat-project/src/commands/clips.rs:904-912)
- concat-egy.3.16 — The description of `clip_speed` says nothing of linkage (nor does any for `setClipSpeedCurve`, which has no tool of its own and goes through `edit_apply`), and `timeline_read`'s summary does not report a timeline's `linkage`, so an agent learns neither that a speed change on the main lane moves and deletes clips on other lanes nor whether linkage is on. (concat-mcp/src/tools.rs:445-450)
