## MODIFIED Requirements

### Requirement: Lane follows a retimed clip (make_room)

After a speed or speed-curve change the system SHALL compute `moved = new_end - old_end` for the retimed clip and SHALL shift every other clip on the same `track_id` whose `start >= old_end - TOUCH` (TOUCH = 1e-6) by `moved`, flooring each new start at 0, when either (a) `ripple` is true and `moved != 0` (both directions: shrinking pulls later clips left, growing pushes them right), or (b) the clip grew (`moved > 0`) and now covers another clip on its lane (`pushed`), regardless of `ripple`. Whenever (a) or (b) moves the lane, the other lanes SHALL follow as "Linked lanes follow the main lane" describes: the clips on other lanes wholly inside the retimed clip's old span are carried with its footage, and the rest follow a speed-up as the removal of the span `[old_end + moved, old_end]` and a slow-down as the insertion of `moved` seconds at `old_end`; so a slow-down that pushes moves the linked lanes even with `ripple` false. When neither condition holds (ripple false and the clip shrank, or grew into free space), later clips SHALL stay put, no other lane SHALL move, and a gap may remain. `make_room` SHALL receive the retimed clip as it was before the change, from which it takes `old_end` and the old time map.

Evidence: concat-project/src/commands/properties.rs:157, concat-project/src/commands/properties.rs:166, concat-project/src/commands/properties.rs:359, concat-project/src/commands/properties.rs:371, concat-project/src/commands/properties.rs:493-532, concat-project/src/commands/properties.rs:498, concat-project/src/commands/properties.rs:502-503, concat-project/src/commands/properties.rs:507-509, concat-project/src/commands/properties.rs:511-517, concat-project/src/commands/properties.rs:520-531, concat-project/src/placement.rs:19; tests concat-project/src/commands/linked_retime.rs `a_plain_speed_up_carries_nothing`, `a_retime_off_the_main_lane_carries_nothing`, `with_linkage_off_the_other_lanes_stay`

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

### Requirement: Linked lanes follow the main lane

Each timeline SHALL carry `linkage`, on unless turned off: the document SHALL hold `linkage: false` while it is off and leave the field out while it is on, and only `SetTimelineLinkage { timeline_id, on }` SHALL change it, as one undoable edit that reports not applied for an unknown timeline or an unchanged value. The main lane SHALL be the lowest lane holding a video or still clip (`Timeline::background_lane`), taken as it stood before the edit; a timeline without a picture has none. While `linkage` is on, an edit that closes up or opens the main lane SHALL move the clips on every other lane, counted in the main lane's time before the edit. The edits that do so are a ripple delete, a rippled trim, a speed or speed-curve change that moves its lane, a freeze frame's hold, and a clip added with `ripple` that makes room.

- An insertion of `length` seconds at `at` SHALL move every clip on another lane whose `start >= at - JOIN_EPSILON` later by `length`.
- A removal of spans SHALL first delete every `Text` clip on another lane that lies wholly inside one span (within `JOIN_EPSILON` at each end). It SHALL then move every clip on another lane that starts after a span's start earlier by the union length of the spans before its start, each span counted only up to that start, floored at 0. So a clip that started inside a removed span lands on the cut.
- A clip on another lane that starts before the edit SHALL stay where it is, including one that runs across the edit.
- A speed or speed-curve change of a main-lane clip spanning `[start, old_end]` before and `[start, new_end]` after SHALL carry every clip on another lane that lies wholly inside the old span (`clip.start >= start - TOUCH` and `clip.start + clip.duration <= old_end + TOUCH`) through the retimed clip's old-to-new time map `T`, and SHALL NOT delete it. `T(t)` is `start` at or before `start` and `new_end` at or after `old_end`; between them it is `start + (t - start) * (new_end - start) / (old_end - start)` when the retimed clip has a constant rate both before and after, and otherwise the engine's `timeline_time_of` of the retimed clip after the change applied to the engine's `source_time_at` of the clip before it, `new_end` where either has no answer, held to `[start, new_end]`. A carried clip SHALL get `duration' = max(T(start + duration) - T(start), MIN_CLIP_DURATION)` and `start' = max(min(T(start), new_end - duration'), start)`, so one held to `MIN_CLIP_DURATION` ends no later than `new_end` and is neither run over the next clip nor deleted with the removed span; with `r = duration' / duration`, its `fade_in` and `fade_out` SHALL become `min(fade * r, duration')`. When the map is not the constant-rate proportion, each key `at` of the carried clip (its own keys and its filters' and video effects' parameter keys) SHALL become `(T(start + at * duration) - start') / duration'` held to `0..=1`; `at` stays a fraction of the clip's timeline length, and under a constant-rate map the keys SHALL NOT change. A carried `Video` or `Audio` clip SHALL also have its `speed`, and the `speed` and `slope` of each of its own speed-curve points, divided by `r`, so it covers the same source; when any of those would leave 0.0625..=16 the clip SHALL NOT be carried and SHALL follow the removal or insertion instead. Carried clips SHALL NOT be moved again by the removal or insertion of the same edit. Clips on other lanes that run across `start` or `old_end`, and those after the old span, SHALL follow the removal or insertion as above. Lane visibility SHALL NOT matter.

A ripple on any lane other than the main lane, and any edit while `linkage` is off, SHALL move only its own lane. MCP SHALL expose `timeline_linkage { path, timelineId, on }` as a forward of `setTimelineLinkage`, and the descriptions of `clip_trim`, `clips_remove` and `clip_speed` SHALL say that on the main lane the other lanes follow while linkage is on.

Evidence: concat-project/src/model.rs:2616, concat-project/src/model.rs:3089-3098, concat-project/src/commands/timelines.rs:96-106, concat-project/src/commands/mod.rs:852, concat-project/src/commands/clips.rs:842-864, concat-project/src/commands/clips.rs:866-921, concat-project/src/commands/clips.rs:784-801, concat-project/src/commands/clips.rs:363-385, concat-project/src/commands/clips.rs:647-661, concat-project/src/commands/clips.rs:961-976, concat-project/src/commands/properties.rs:503-531, concat-project/src/commands/linked_retime.rs:16-117, concat-project/src/commands/linked_retime.rs:124-138, concat-mcp/src/tools.rs:376-380, concat-mcp/src/tools.rs:394-398, concat-mcp/src/tools.rs:434-438, concat-mcp/src/tools.rs:445-450; upstream tests concat-project/src/lib.rs `ripple_delete_on_the_main_lane_pulls_the_linked_lanes`, `a_ripple_on_another_lane_leads_nothing`, `a_freeze_on_the_main_lane_moves_the_linked_lanes_along`; tests concat-project/src/commands/linked_retime.rs `a_speed_up_carries_the_captions_over_the_footage`, `a_slow_down_stretches_what_lies_over_the_clip`, `a_curve_carries_through_the_engine_map`, `detached_sound_is_retimed_with_its_picture`, `footage_past_the_fastest_rate_is_left_to_the_upstream_rule`, `a_clip_across_the_edit_keeps_the_upstream_rule`, `a_floored_caption_at_the_end_stays_inside_the_clip`, `a_floored_clip_never_runs_past_the_new_end`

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

### Requirement: MCP clip_speed forwards to setClipSpeed

The system SHALL expose the MCP tool `clip_speed` as a direct forward of the `setClipSpeed` edit command, with its input schema cut from the API's generated command schema (so the `ripple` field and its doc comment appear in the schema). The tool's description SHALL state `speed` (0.0625–16), that the timeline length changes, and what `ripple: true` does to the later clips on the lane, as `clip_trim` and `clips_remove` state theirs. It SHALL also say that on the main lane the other lanes follow while linkage is on (`timeline_linkage`), and that clips wholly inside the retimed clip's span on other lanes are remapped with its footage rather than deleted.

Evidence: concat-mcp/src/tools.rs:445-450, concat-mcp/src/tools.rs:1861-1877, concat-mcp/src/schema.rs:4

#### Scenario: Reading the tool list

- **WHEN** an MCP client lists tools
- **THEN** `clip_speed`'s description mentions `ripple: true` and linkage, and its schema has a `ripple` property
