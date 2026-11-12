# clip-timing Specification

## Purpose

As-is baseline of how a clip's place and length on the timeline are defined and changed by edit commands: the timing fields of a project clip, speed changes (constant and curve), trims, splits, moves, ripple deletes, how later clips on the same lane follow ("ripple" / the GUI's "magnetic timeline"), and how the other lanes follow an edit of the main lane ("linkage", from upstream 1385c36b). Describes the code at HEAD e47a1051, and linkage at upstream 9e20c562; it is not a design target.

## Requirements

### Requirement: Clip timing fields

The system SHALL describe a project clip's timing with `start` (timeline seconds from the start of the timeline), `duration` (timeline seconds the clip occupies, equal to source seconds divided by `speed`), `source_start` (in-point, seconds into the media), `speed` (playback rate, 1 is normal) and an optional `speed_curve` of points `(at, speed[, slope])` where `at` is a fraction 0..=1 of the clip's timeline length; when a curve is set, `speed` holds the curve's mean. The system SHALL keep `duration` at or above `MIN_CLIP_DURATION` (1/60 s) and `speed` within `MIN_SPEED` 0.0625 to `MAX_SPEED` 16.

Evidence: concat-project/src/model.rs:2265, concat-project/src/model.rs:2283, concat-project/src/model.rs:2286, concat-project/src/model.rs:2288, concat-project/src/model.rs:2314, concat-project/src/model.rs:2319, concat-project/src/model.rs:1329, concat-project/src/model.rs:2228, concat-project/src/model.rs:2235

#### Scenario: Wire spelling of timing fields

- **WHEN** a clip is serialized to concat.json
- **THEN** its timing fields are written in camelCase as `start`, `duration`, `sourceStart`, `speed` and, only when present, `speedCurve`

---
### Requirement: Constant speed change holds source covered

The system SHALL apply `SetClipSpeed { clip_id, speed, ripple }` by clamping `speed` into 0.0625..=16, keeping the amount of source covered (`duration * speed` before the change) constant so that the new `duration = source_covered / speed` floored at `MIN_CLIP_DURATION`, clearing any `speed_curve`, leaving `start` and `source_start` unchanged, and then calling the shared lane-follow step (`make_room`) with the clip's old end. An unknown `clip_id` SHALL be a no-op. Because of the duration floor, the source covered is not preserved when `source_covered / speed` would fall below 1/60 s.

Evidence: concat-project/src/commands/properties.rs:154, concat-project/src/commands/properties.rs:165, concat-project/src/commands/properties.rs:166, concat-project/src/commands/properties.rs:173, concat-project/src/commands/properties.rs:175, concat-project/src/commands/properties.rs:176, concat-project/src/commands/mod.rs:772

#### Scenario: Doubling the speed halves the timeline length

- **WHEN** a 10 s clip at speed 1 receives `setClipSpeed { speed: 2 }`
- **THEN** its `duration` becomes 5 s, `speed` becomes 2, `speed_curve` becomes none, and `start` and `sourceStart` are unchanged

#### Scenario: Out-of-range speed

- **WHEN** `setClipSpeed` is sent with `speed: 100`
- **THEN** the clip's speed is set to 16

---
### Requirement: Speed curve change holds source covered

The system SHALL apply `SetClipSpeedCurve { clip_id, curve, ripple }` by discarding a curve that does not form a valid engine curve (treated as none), setting `speed_curve` to the curve, setting `speed` to the curve's mean (or the current speed when the curve is none) clamped to 0.0625..=16, setting `duration = source_covered / mean` floored at `MIN_CLIP_DURATION`, and then calling the same lane-follow step (`make_room`) as a constant speed change.

Evidence: concat-project/src/commands/properties.rs:358, concat-project/src/commands/properties.rs:367, concat-project/src/commands/properties.rs:370, concat-project/src/commands/properties.rs:376, concat-project/src/commands/properties.rs:381, concat-project/src/speed.rs:16, concat-project/src/speed.rs:32

#### Scenario: Removing a curve

- **WHEN** `setClipSpeedCurve { curve: null }` is applied to a curved clip
- **THEN** the curve is removed and the clip keeps a constant rate equal to its previous `speed` (the old curve mean)

---
### Requirement: Lane follows a retimed clip (make_room)

After a speed or speed-curve change the system SHALL compute `moved = new_end - old_end` for the retimed clip and SHALL shift every other clip on the same `track_id` whose `start >= old_end - TOUCH` (TOUCH = 1e-6) by `moved`, flooring each new start at 0, when either (a) `ripple` is true and `moved != 0` (both directions: shrinking pulls later clips left, growing pushes them right), or (b) the clip grew (`moved > 0`) and now covers another clip on its lane (`pushed`), regardless of `ripple`. Whenever (a) or (b) moves the lane, the other lanes SHALL follow as "Linked lanes follow the main lane" describes: the clips on other lanes wholly inside the retimed clip's old span are carried with its footage, and the rest follow a speed-up as the removal of the span `[old_end + moved, old_end]` and a slow-down as the insertion of `moved` seconds at `old_end`; so a slow-down that pushes moves the linked lanes even with `ripple` false. When neither condition holds (ripple false and the clip shrank, or grew into free space), later clips SHALL stay put, no other lane SHALL move, and a gap may remain. `make_room` SHALL receive the retimed clip as it was before the change, from which it takes `old_end` and the old time map.

Evidence: concat-project/src/commands/properties.rs:167, concat-project/src/commands/properties.rs:176, concat-project/src/commands/properties.rs:369, concat-project/src/commands/properties.rs:381, concat-project/src/commands/properties.rs:503-542, concat-project/src/commands/properties.rs:508, concat-project/src/commands/properties.rs:512-513, concat-project/src/commands/properties.rs:517-519, concat-project/src/commands/properties.rs:521-527, concat-project/src/commands/properties.rs:530-541, concat-project/src/placement.rs:19; tests concat-project/src/commands/linked_retime.rs `a_plain_speed_up_carries_nothing`, `a_retime_off_the_main_lane_carries_nothing`, `with_linkage_off_the_other_lanes_stay`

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
- **THEN** clips on any other lane (including detached audio, titles and captions) keep their `start` and `duration`

#### Scenario: Plain speed-up carries nothing

- **WHEN** a main-lane clip under a caption is sped up with `ripple: false` on a linked timeline
- **THEN** the caption keeps its `start` and `duration`

---
### Requirement: Ripple is a per-command flag, not project state

The system SHALL carry ripple behaviour only as a `ripple: bool` field on each command that supports it (`SetClipSpeed`, `SetClipSpeedCurve`, `TrimClip`, `RemoveClips`, and the clip-adding `AddClip`/sequence commands), defaulting to false when absent on the wire. The flag decides whether a command closes or opens its own lane; whether the other lanes follow that is the timeline's `linkage`, which is project state ("Linked lanes follow the main lane"). The GUI SHALL derive that flag from its local preference: speed edits pass the raw `prefs.magnetic` field, and deletes use `closes_gap`, which returns true when `prefs.magnetic` is set and otherwise, when `prefs.magnetic()` (which also defaults to on for a phone that never chose) is true, only for deletions that all lie on the background lane.

Evidence: concat-project/src/commands/mod.rs:783, concat-project/src/commands/mod.rs:480, concat-project/src/commands/mod.rs:630, concat-project/src/commands/mod.rs:727, concat-project/src/commands/clips.rs:22, concat/src/studio/text.rs:374, concat/src/studio.rs:1830, concat/src/studio/menus.rs:318, concat/src/prefs.rs:116, concat/src/prefs.rs:310

#### Scenario: API caller omits ripple

- **WHEN** an API or MCP caller sends `setClipSpeed` without a `ripple` field
- **THEN** the command behaves as `ripple: false`

---
### Requirement: Trim with optional ripple

The system SHALL apply `TrimClip { clip_id, edge, delta, ripple }` as follows. Without ripple, the trim SHALL stay within the gap around the clip on its lane (`room_around`). A tail (`End`) trim SHALL change `duration` by `delta`, floored at `MIN_CLIP_DURATION`. A head (`Start`) trim SHALL move `start` by the shift and advance `source_start` by the source consumed over the shift (constant rate share, or the curve's own share), never before source 0, keeping the remaining pixels from sliding. With `ripple` true, a head trim SHALL keep the clip's original `start` (only the in-point moves) and every later clip on the same lane SHALL move by the change in length (`start >= old_end - JOIN_EPSILON` for a tail trim, `start >= anchor + JOIN_EPSILON` for a head trim), floored at 0. A rippled trim that changed the length SHALL also move the other lanes as "Linked lanes follow the main lane" describes: a shortening by `d` as the removal of `[old_end - d, old_end]` (tail) or `[anchor, anchor + d]` (head), a lengthening by `d` as the insertion of `d` at `old_end` (tail) or `anchor` (head).

Evidence: concat-project/src/commands/clips.rs:316, concat-project/src/commands/clips.rs:331, concat-project/src/commands/clips.rs:346, concat-project/src/commands/clips.rs:358, concat-project/src/commands/clips.rs:387, concat-project/src/commands/clips.rs:398, concat-project/src/commands/clips.rs:406-428, concat-project/src/commands/clips.rs:857

#### Scenario: Magnetic head trim

- **WHEN** a clip at 2 s with `sourceStart` 0 and speed 1 is head-trimmed by `delta: 1` with `ripple: true`
- **THEN** the clip still starts at 2 s, its `sourceStart` becomes 1, its duration shrinks by 1 s, and later clips on the lane move 1 s left

---
### Requirement: Split keeps source continuity

The system SHALL apply `SplitClips { clip_ids, time }` by cutting each named clip at `offset = time - start` (skipped when within `MIN_CLIP_DURATION` of either edge): the head keeps the id, `start` and `source_start` with `duration = offset`; the minted tail starts at `start + offset` with `duration - offset` and `source_start = source_start + offset * speed`, or under a curve the source the curve consumed up to the cut. Neither piece moves other clips.

Evidence: concat-project/src/commands/clips.rs:437, concat-project/src/commands/clips.rs:445, concat-project/src/commands/clips.rs:448, concat-project/src/commands/clips.rs:455, concat-project/src/commands/clips.rs:460, concat-project/src/commands/clips.rs:1149

#### Scenario: Split at 4 s of a speed-2 clip

- **WHEN** a clip starting at 0 with `sourceStart` 10 and speed 2 is split at time 4
- **THEN** the tail starts at 4 s with `sourceStart` 18

---
### Requirement: Moves land in the nearest gap that holds the group

The system SHALL apply `MoveClips { moves }` through `Timeline::resolve_moves`: unknown clip ids are dropped, an unknown destination track leaves the clip on its current lane, requested starts are floored at 0, and the whole group is shifted in time by the single amount nearest zero (candidates: 0, the shift that lands the earliest at 0, and every shift that butts a moved clip against a staying clip on its lane) such that no moved clip covers a staying clip. If two moved clips would cover each other on the same lane, the system SHALL apply nothing (no-op). Moves SHALL NOT ripple other clips.

Evidence: concat-project/src/commands/clips.rs:294, concat-project/src/commands/clips.rs:299, concat-project/src/placement.rs:74, concat-project/src/placement.rs:80, concat-project/src/placement.rs:97, concat-project/src/placement.rs:129, concat-project/src/placement.rs:136

#### Scenario: Move onto an occupied span

- **WHEN** a clip is moved to a start that would cover another clip on the destination lane
- **THEN** it lands at the nearest start where it covers nothing, not at the requested start

#### Scenario: Self-overlapping move set

- **WHEN** one `moveClips` asks two clips to occupy overlapping spans on the same lane
- **THEN** no clip moves and the edit reports not applied

---
### Requirement: Ripple delete closes gaps per lane

The system SHALL apply `RemoveClips { clip_ids, ripple }` by removing the named clips and, when `ripple` is true and anything was removed, pulling each remaining clip left by the union length of the removed spans on its own `track_id` that start before it (each span counted only up to the clip's start), flooring at 0. Lanes with no removed clip SHALL NOT move, except that the spans removed from the main lane (the main lane as it stood before the removal) move the other lanes as "Linked lanes follow the main lane" describes.

Evidence: concat-project/src/commands/clips.rs:810, concat-project/src/commands/clips.rs:835, concat-project/src/commands/clips.rs:867, concat-project/src/commands/clips.rs:871, concat-project/src/commands/clips.rs:878, concat-project/src/commands/mod.rs:719

#### Scenario: Overlapping removed spans count once

- **WHEN** two removed clips on one lane overlap by 5 s and a third clip sits after both
- **THEN** the third clip moves left by the union of the two spans, not their sum

---
### Requirement: Linked lanes follow the main lane

Each timeline SHALL carry `linkage`, on unless turned off: the document SHALL hold `linkage: false` while it is off and leave the field out while it is on, and only `SetTimelineLinkage { timeline_id, on }` SHALL change it, as one undoable edit that reports not applied for an unknown timeline or an unchanged value. The main lane SHALL be the lowest lane holding a video or still clip (`Timeline::background_lane`), taken as it stood before the edit; a timeline without a picture has none. While `linkage` is on, an edit that closes up or opens the main lane SHALL move the clips on every other lane, counted in the main lane's time before the edit. The edits that do so are a ripple delete, a rippled trim, a speed or speed-curve change that moves its lane, a freeze frame's hold, and a clip added with `ripple` that makes room.

- An insertion of `length` seconds at `at` SHALL move every clip on another lane whose `start >= at - JOIN_EPSILON` later by `length`.
- A removal of spans SHALL first delete every `Text` clip on another lane that lies wholly inside one span (within `JOIN_EPSILON` at each end). It SHALL then move every clip on another lane that starts after a span's start earlier by the union length of the spans before its start, each span counted only up to that start, floored at 0. So a clip that started inside a removed span lands on the cut.
- A clip on another lane that starts before the edit SHALL stay where it is, including one that runs across the edit.
- A `Transition` clip on another lane SHALL instead follow by its centre `c = start + duration / 2`, keeping its `duration`, so it stays centred on the cut it was laid over: an insertion SHALL move it later by `length` when `c >= at - JOIN_EPSILON`, and a removal SHALL move its centre earlier by the union length of the spans before `c` (each counted only up to `c`), so a centre inside a removed span lands on the cut, its `start` then floored at 0. A transition whose centre lies before an insertion, or before every removed span, SHALL stay where it is.
- A speed or speed-curve change of a main-lane clip spanning `[start, old_end]` before and `[start, new_end]` after SHALL carry every clip on another lane that lies wholly inside the old span (`clip.start >= start - TOUCH` and `clip.start + clip.duration <= old_end + TOUCH`) through the retimed clip's old-to-new time map `T`, and SHALL NOT delete it. `T(t)` is `start` at or before `start` and `new_end` at or after `old_end`; between them it is `start + (t - start) * (new_end - start) / (old_end - start)` when the retimed clip has a constant rate both before and after, and otherwise the engine's `timeline_time_of` of the retimed clip after the change applied to the engine's `source_time_at` of the clip before it, `new_end` where either has no answer, held to `[start, new_end]`. A carried clip SHALL get `duration' = max(T(start + duration) - T(start), MIN_CLIP_DURATION)` and `start' = max(min(T(start), new_end - duration'), start)`, so one held to `MIN_CLIP_DURATION` ends no later than `new_end` and is neither run over the next clip nor deleted with the removed span; with `r = duration' / duration`, its `fade_in` and `fade_out` SHALL become `min(fade * r, duration')`. When the map is not the constant-rate proportion, each key `at` of the carried clip (its own keys and its filters' and video effects' parameter keys) SHALL become `(T(start + at * duration) - start') / duration'` held to `0..=1`; `at` stays a fraction of the clip's timeline length, and under a constant-rate map the keys SHALL NOT change. A carried `Video` or `Audio` clip SHALL also have its `speed`, and the `speed` and `slope` of each of its own speed-curve points, divided by `r`, so it covers the same source; when any of those would leave 0.0625..=16 the clip SHALL NOT be carried and SHALL follow the removal or insertion instead. Carried clips SHALL NOT be moved again by the removal or insertion of the same edit. Clips on other lanes that run across `start` or `old_end`, and those after the old span, SHALL follow the removal or insertion as above. Lane visibility SHALL NOT matter.

A ripple on any lane other than the main lane, and any edit while `linkage` is off, SHALL move only its own lane. MCP SHALL expose `timeline_linkage { path, timelineId, on }` as a forward of `setTimelineLinkage`, and the descriptions of `clip_trim`, `clips_remove` and `clip_speed` SHALL say that on the main lane the other lanes follow while linkage is on.

Evidence: concat-project/src/commands/clips.rs:922-976, concat-project/src/model.rs:2956, concat-project/src/model.rs:3436-3445, concat-project/src/commands/timelines.rs:96-106, concat-project/src/commands/mod.rs:889, concat-project/src/commands/clips.rs:885-907, concat-project/src/commands/clips.rs:909-964, concat-project/src/commands/clips.rs:827-844, concat-project/src/commands/clips.rs:406-428, concat-project/src/commands/clips.rs:690-704, concat-project/src/commands/clips.rs:1004-1019, concat-project/src/commands/properties.rs:513-541, concat-project/src/commands/linked_retime.rs:16-117, concat-project/src/commands/linked_retime.rs:124-138, concat-mcp/src/tools.rs:381-385, concat-mcp/src/tools.rs:399-403, concat-mcp/src/tools.rs:439-443, concat-mcp/src/tools.rs:450-455; upstream tests concat-project/src/lib.rs `ripple_delete_on_the_main_lane_pulls_the_linked_lanes`, `a_ripple_on_another_lane_leads_nothing`, `a_freeze_on_the_main_lane_moves_the_linked_lanes_along`; tests concat-project/src/commands/linked_retime.rs `a_speed_up_carries_the_captions_over_the_footage`, `a_slow_down_stretches_what_lies_over_the_clip`, `a_curve_carries_through_the_engine_map`, `detached_sound_is_retimed_with_its_picture`, `footage_past_the_fastest_rate_is_left_to_the_upstream_rule`, `a_clip_across_the_edit_keeps_the_upstream_rule`, `a_floored_caption_at_the_end_stays_inside_the_clip`, `a_floored_clip_never_runs_past_the_new_end`

#### Scenario: A ripple delete on the main lane pulls the linked lanes

- **GIVEN** a linked timeline whose main lane holds 10 s clips at 0, 10 and 20 s, another lane clips at 15 and 25 s, and captions at 12–15 s, 22–25 s and 8–12 s
- **WHEN** the main-lane clip at 10 s is removed with `ripple: true`
- **THEN** the main-lane clip that was at 20 s starts at 10 s, the other-lane clip that was at 15 s (inside what went) starts at 10 s, the one at 25 s starts at 15 s, the caption at 22–25 s starts at 12 s, the caption at 8–12 s (across the cut) stays at 8 s, and the caption at 12–15 s is gone

#### Scenario: Linkage off

- **WHEN** the same removal is made after `setTimelineLinkage { on: false }`
- **THEN** only the main lane closes up, and every clip on the other lanes keeps its `start`

#### Scenario: Captions over a sped-up main-lane clip follow its footage

- **WHEN** a linked timeline's main lane holds a 4 s clip at 0 s followed by another at 4 s, captions sit at 0.5–1.5 s, 2.5–3.5 s and 4.5–5 s, and the first clip receives `setClipSpeed { speed: 2, ripple: true }`
- **THEN** no caption is deleted, the first two are carried with the footage and the third follows the removal

##### Example: concat-egy.3.16

| Caption before | After the ×2 speed-up | Why |
| --- | --- | --- |
| 0.5–1.5 s | 0.25–0.75 s | wholly inside, carried |
| 2.5–3.5 s | 1.25–1.75 s | wholly inside, carried (was deleted) |
| 4.5–5 s | 2.5–3 s | after the old span, follows the removal |

#### Scenario: A slow-down stretches what lies over the clip

- **WHEN** the same 4 s clip with captions at 0.5–1.5 s (fades 0.2 s in and out) and 3.5–4 s receives `setClipSpeed { speed: 0.5, ripple: true }`
- **THEN** the captions lie at 1–3 s with fades of 0.4 s and at 7–8 s, and a clip on another lane at 4 s or later moves 4 s later

#### Scenario: Detached sound is retimed with its picture

- **WHEN** a 4 s main-lane clip at speed 1 whose sound was detached onto another lane at 0–4 s is sped up ×2 with `ripple: true`
- **THEN** the detached sound lies at 0–2 s with speed 2 and covers the same source

#### Scenario: A caption held to a frame ends on the new end

- **WHEN** a caption lies on the last 1/60 s of a 4 s main-lane clip at 0 s (3.98333–4 s), and the clip is sped up ×16 with `ripple: true`
- **THEN** the caption is not deleted and lies at 0.23333–0.25 s: held to `MIN_CLIP_DURATION`, it ends on the clip's new end of 0.25 s rather than at 0.26563 s over the next clip

#### Scenario: A clip that runs across the edit stays

- **WHEN** a caption runs from 1 s to 5 s across the end of a 4 s main-lane clip at 0 s sped up ×2 with `ripple: true`, and another runs from 3 s to 5 s
- **THEN** the first keeps its `start` of 1 s and its `duration` (it starts before the removed span `[2, 4]`), and the second lands on the cut at 2 s with its `duration` (it starts inside the removed span), as before this change

---

#### Scenario: A transition stays centred on its cut

- **WHEN** a linked timeline's main lane holds 4 s clips at 0, 4 and 8 s, a 1 s `Transition` clip on the lane above lies at 3.5–4.5 s over the cut at 4 s and another at 7.5–8.5 s over the cut at 8 s, and the first clip receives `setClipSpeed { speed: 0.5, ripple: true }`
- **THEN** the cut that was at 4 s is at 8 s and the transition over it lies at 7.5–8.5 s; the other lies at 11.5–12.5 s

##### Example: concat-egy.18

| Edit on the main lane | Transition before | After | Why |
| --- | --- | --- | --- |
| First 4 s clip slowed ×0.5 (insertion of 4 s at 4) | 3.5–4.5 s | 7.5–8.5 s | centre 4 ≥ 4, moves 4 s later |
| First 4 s clip sped up ×2 (removal of [2, 4]) | 3.5–4.5 s | 1.5–2.5 s | centre 4 moves back 2 s, onto the cut at 2 |
| Clip at 4–8 s removed with ripple (removal of [4, 8]) | 7.5–8.5 s | 3.5–4.5 s | centre 8 moves back 4 s, onto the cut at 4 |
| Same removal | 3.5–4.5 s | 3.5–4.5 s | centre 4 is not after the span's start: stays on the cut at 4 |

---
### Requirement: Batch is all-or-nothing

The system SHALL apply `Batch { commands }` to a staged copy of the project and commit it only when every command succeeds, recording the batch as one undo step; each command in the batch sees the state left by the previous ones.

Evidence: concat-project/src/commands/mod.rs:1450

#### Scenario: Several magnetic speed changes in one batch

- **WHEN** a batch holds several `setClipSpeed { ripple: true }` commands
- **THEN** each one ripples relative to the clip end at the moment it runs, and one undo restores all of them

---
### Requirement: MCP clip_speed forwards to setClipSpeed

The system SHALL expose the MCP tool `clip_speed` as a direct forward of the `setClipSpeed` edit command, with its input schema cut from the API's generated command schema (so the `ripple` field and its doc comment appear in the schema). The tool's description SHALL state `speed` (0.0625–16), that the timeline length changes, and what `ripple: true` does to the later clips on the lane, as `clip_trim` and `clips_remove` state theirs. It SHALL also say that on the main lane the other lanes follow while linkage is on (`timeline_linkage`), and that clips wholly inside the retimed clip's span on other lanes are remapped with its footage rather than deleted.

Evidence: concat-mcp/src/tools.rs:450-455, concat-mcp/src/tools.rs:2264-2280, concat-mcp/src/schema.rs:4

#### Scenario: Reading the tool list

- **WHEN** an MCP client lists tools
- **THEN** `clip_speed`'s description mentions `ripple: true` and linkage, and its schema has a `ripple` property

## Known Gaps

- concat-egy.3.16 — A ripple delete's reply does not say which captions it deleted; an agent finds out only by comparing the timeline summary before and after (concat-mcp/src/tools.rs:398-404).
- linked-retime — The clips over a retimed main-lane clip are carried only when the speed change moves its lane (`ripple` with a change of length, or a slow-down that pushes): a speed-up with `ripple: false`, or a reshaped curve with the same mean, leaves them on the old time over footage that now plays elsewhere. A carried `Video` or `Audio` clip under a curved map gets one constant rate, so its ends meet the footage and its middle only approximately. A clip that runs across the retimed clip's start or old end keeps the upstream rule, and a carried clip can then overlap it on the same lane.
- concat-egy.18 — A placed `Transition` clip (upstream 9ce13fff) is still not tied to its cut in the document: it is found over a cut beneath its lane only at export (`cut_under`). While `linkage` is on, an edit on the main lane moves it by its centre and keeps it centred on its cut ("Linked lanes follow the main lane"); with `linkage` off, or after a ripple on another lane, it stays where it was and can end up over one shot or another cut (concat-export/src/lib.rs:710-711, concat-export/src/lib.rs:807, concat-project/src/commands/clips.rs:966-976).
