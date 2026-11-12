## MODIFIED Requirements

### Requirement: Linked lanes follow the main lane

Each timeline SHALL carry `linkage`, on unless turned off: the document SHALL hold `linkage: false` while it is off and leave the field out while it is on, and only `SetTimelineLinkage { timeline_id, on }` SHALL change it, as one undoable edit that reports not applied for an unknown timeline or an unchanged value. The main lane SHALL be the lowest lane holding a video or still clip (`Timeline::background_lane`), taken as it stood before the edit; a timeline without a picture has none. While `linkage` is on, an edit that closes up or opens the main lane SHALL move the clips on every other lane, counted in the main lane's time before the edit. The edits that do so are a ripple delete, a rippled trim, a speed or speed-curve change that moves its lane, a freeze frame's hold, and a clip added with `ripple` that makes room.

- An insertion of `length` seconds at `at` SHALL move every clip on another lane whose `start >= at - JOIN_EPSILON` later by `length`.
- A removal of spans SHALL first delete every `Text` clip on another lane that lies wholly inside one span (within `JOIN_EPSILON` at each end). It SHALL then move every clip on another lane that starts after a span's start earlier by the union length of the spans before its start, each span counted only up to that start, floored at 0. So a clip that started inside a removed span lands on the cut.
- A clip on another lane that starts before the edit SHALL stay where it is, including one that runs across the edit.
- A `Transition` clip on another lane SHALL instead follow by its centre `c = start + duration / 2`, keeping its `duration`, so it stays centred on the cut it was laid over: an insertion SHALL move it later by `length` when `c >= at - JOIN_EPSILON`, and a removal SHALL move its centre earlier by the union length of the spans before `c` (each counted only up to `c`), so a centre inside a removed span lands on the cut, its `start` then floored at 0. A transition whose centre lies before an insertion, or before every removed span, SHALL stay where it is.
- A speed or speed-curve change of a main-lane clip spanning `[start, old_end]` before and `[start, new_end]` after SHALL carry every clip on another lane that lies wholly inside the old span (`clip.start >= start - TOUCH` and `clip.start + clip.duration <= old_end + TOUCH`) through the retimed clip's old-to-new time map `T`, and SHALL NOT delete it. `T(t)` is `start` at or before `start` and `new_end` at or after `old_end`; between them it is `start + (t - start) * (new_end - start) / (old_end - start)` when the retimed clip has a constant rate both before and after, and otherwise the engine's `timeline_time_of` of the retimed clip after the change applied to the engine's `source_time_at` of the clip before it, `new_end` where either has no answer, held to `[start, new_end]`. A carried clip SHALL get `duration' = max(T(start + duration) - T(start), MIN_CLIP_DURATION)` and `start' = max(min(T(start), new_end - duration'), start)`, so one held to `MIN_CLIP_DURATION` ends no later than `new_end` and is neither run over the next clip nor deleted with the removed span; with `r = duration' / duration`, its `fade_in` and `fade_out` SHALL become `min(fade * r, duration')`. When the map is not the constant-rate proportion, each key `at` of the carried clip (its own keys and its filters' and video effects' parameter keys) SHALL become `(T(start + at * duration) - start') / duration'` held to `0..=1`; `at` stays a fraction of the clip's timeline length, and under a constant-rate map the keys SHALL NOT change. A carried `Video` or `Audio` clip SHALL also have its `speed`, and the `speed` and `slope` of each of its own speed-curve points, divided by `r`, so it covers the same source; when any of those would leave 0.0625..=16 the clip SHALL NOT be carried and SHALL follow the removal or insertion instead. Carried clips SHALL NOT be moved again by the removal or insertion of the same edit. Clips on other lanes that run across `start` or `old_end`, and those after the old span, SHALL follow the removal or insertion as above. Lane visibility SHALL NOT matter.

A ripple on any lane other than the main lane, and any edit while `linkage` is off, SHALL move only its own lane. MCP SHALL expose `timeline_linkage { path, timelineId, on }` as a forward of `setTimelineLinkage`, and the descriptions of `clip_trim`, `clips_remove` and `clip_speed` SHALL say that on the main lane the other lanes follow while linkage is on.

Evidence: concat-project/src/commands/clips.rs `follow_main`, concat-project/src/model.rs:2956, concat-project/src/model.rs:3436-3445, concat-project/src/commands/timelines.rs:96-106, concat-project/src/commands/mod.rs:889, concat-project/src/commands/clips.rs:885-907, concat-project/src/commands/clips.rs:909-964, concat-project/src/commands/clips.rs:827-844, concat-project/src/commands/clips.rs:406-428, concat-project/src/commands/clips.rs:690-704, concat-project/src/commands/clips.rs:1004-1019, concat-project/src/commands/properties.rs:513-541, concat-project/src/commands/linked_retime.rs:16-117, concat-project/src/commands/linked_retime.rs:124-138, concat-mcp/src/tools.rs:381-385, concat-mcp/src/tools.rs:399-403, concat-mcp/src/tools.rs:439-443, concat-mcp/src/tools.rs:450-455; upstream tests concat-project/src/lib.rs `ripple_delete_on_the_main_lane_pulls_the_linked_lanes`, `a_ripple_on_another_lane_leads_nothing`, `a_freeze_on_the_main_lane_moves_the_linked_lanes_along`; tests concat-project/src/commands/linked_retime.rs `a_speed_up_carries_the_captions_over_the_footage`, `a_slow_down_stretches_what_lies_over_the_clip`, `a_curve_carries_through_the_engine_map`, `detached_sound_is_retimed_with_its_picture`, `footage_past_the_fastest_rate_is_left_to_the_upstream_rule`, `a_clip_across_the_edit_keeps_the_upstream_rule`, `a_floored_caption_at_the_end_stays_inside_the_clip`, `a_floored_clip_never_runs_past_the_new_end`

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
