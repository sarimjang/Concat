# timeline-markers Specification

## Purpose

`timeline-markers` gives each timeline a list of markers at `timelineTime` positions, chapters or notes, so a chapter list lives in the project instead of in a script that recomputes it after every cut. Markers follow the main lane's `linkage` the way clips on other lanes do, and a read-only call turns the chapter markers into the YouTube chapter text a caller pastes or writes to a file.

## Requirements

### Requirement: Timeline carries markers

Each timeline SHALL carry `markers`, a list of markers in insertion order (readers sort by `time` where order matters). A marker SHALL hold `id` (minted by the editor with the prefix `mk`, unique in the project), `time` (`timelineTime` seconds, finite and at least 0), `label` (a string) and `kind` (`chapter` or `note`), plus a flattened map of fields this build does not model, written back unchanged. The document SHALL leave `markers` out while the list is empty, so a document without markers is written as it was before this capability. Reading a document SHALL NOT fail because of markers: a `markers` value that is not a list SHALL read as no markers; an entry that does not parse (no `id`, a `time` that is not a number, a negative `time`) SHALL be dropped and the other entries kept; a `kind` this build does not know SHALL read as `note`. A timeline made by `addTimeline` SHALL start with no markers. A document's marker ids SHALL be adopted by the editor's id mint, so a later minted id never repeats one.

Evidence: concat-project/src/model.rs:3005-3011, concat-project/src/model.rs:3019-3048, concat-project/src/model.rs:2108-2125, concat-project/src/commands/timelines.rs:51-57, concat-project/src/commands/mod.rs:1120-1122; tests concat-project/src/commands/markers.rs `a_document_without_markers_opens_and_saves_without_them`, `a_bad_marker_is_dropped_alone`, `markers_that_are_not_a_list_read_as_none`, `an_unknown_kind_reads_as_a_note_and_unknown_fields_round_trip`, `a_documents_marker_ids_are_never_minted_again`, `a_new_timeline_starts_without_markers`

#### Scenario: Older document opens without markers

- **WHEN** a document whose timelines have no `markers` field is opened and saved again
- **THEN** every timeline has an empty marker list and the saved timelines have no `markers` field

#### Scenario: A bad marker entry is dropped alone

- **WHEN** a document's timeline has `markers` `[{"id":"mk1","time":5,"label":"Intro","kind":"chapter"}, {"id":"mk2","time":"later","label":"x"}, {"id":"mk3","time":-1,"label":"y"}]`
- **THEN** the document opens with the one marker `mk1`, and the rest of the document is read as usual

#### Scenario: Unknown marker field round-trips

- **WHEN** a marker in a document carries a field this build does not model (for example `color`)
- **THEN** the field is kept and written back on save

#### Scenario: Unknown timeline field round-trips

- **WHEN** a document's timeline carries a field this build does not model (for example `chapterStyle`)
- **THEN** the field is kept in `extra` and written back on save, with no editing behaviour

---
### Requirement: Markers are saved in a version 2 document

The system SHALL write a project document at `version` 2 (upstream 0ddc8214), with each timeline's markers in it, and SHALL read a version 1 or version 2 document with its markers unchanged; a version 1 document needs no rewrite, because every field version 2 added defaults. A document whose `version` is above the build's SHALL be refused whole, so a build that reads only version 1 refuses a document with markers in it instead of opening it and dropping them on its next save.

Evidence: concat-project/src/doc.rs:40-49, concat-project/src/doc.rs:156-167, concat-project/src/doc.rs:347; tests concat-project/src/commands/markers.rs `markers_survive_a_save_and_reopen_as_a_version_two_document`, concat-project/src/lib.rs `a_document_from_a_newer_build_is_refused`

#### Scenario: Markers through a save and a reopen

- **WHEN** a timeline with a chapter marker at 0 s and a note at 4.25 s is saved and the written document is opened again
- **THEN** the written document's `version` is 2 and the reopened timeline has the same two markers, with the same ids, times, labels and kinds

---
### Requirement: Marker edits are undoable commands

The editor SHALL offer three edit commands, each one undo step:

- `addMarker { timelineId?, time, label, kind? }` SHALL add a marker to the timeline `timelineId` names, or to the active one when it is absent, with `time` floored at 0 and `kind` `chapter` when absent, and SHALL return the new marker's id as `createdId`. An unknown `timelineId` SHALL be a no-op.
- `updateMarker { markerId, time?, label?, kind? }` SHALL change only the fields given on the marker with that id, on whichever timeline holds it, with `time` floored at 0; moving a marker is an `updateMarker` with `time`. An unknown id, or fields equal to what the marker holds, SHALL be a no-op.
- `removeMarkers { markerIds }` SHALL remove every marker whose id is listed, on any timeline, skipping unknown ids; when none is removed it SHALL be a no-op.

A no-op SHALL report not applied and SHALL record no undo step. A `time` that is NaN or infinite SHALL be refused as not finite, as every other edit refuses one.

Evidence: concat-project/src/commands/mod.rs:980-1011, concat-project/src/commands/mod.rs:1316-1317, concat-project/src/commands/mod.rs:1445-1447, concat-project/src/commands/markers.rs:1085-1177; tests concat-project/src/commands/markers.rs `adding_moving_and_removing_undo_and_redo`, `a_no_op_records_no_step`, `a_negative_time_lands_on_zero_and_a_nan_is_refused`, `a_marker_goes_on_the_timeline_named`

#### Scenario: Adding, moving and removing undo and redo

- **WHEN** a chapter marker is added at 12 s, then moved to 20 s, then removed, and each step is undone and redone in turn
- **THEN** after each undo the marker list is as it was before that step, and after each redo it is as it was after it

#### Scenario: A move to the same time records nothing

- **WHEN** `updateMarker` sets a marker's `time` to the time it already has
- **THEN** the edit reports not applied and the undo history is unchanged

#### Scenario: A negative time lands on 0

- **WHEN** `addMarker` is sent with `time` -3
- **THEN** the marker is at 0 s

---
### Requirement: Markers follow the main lane under linkage

While a timeline's `linkage` is on, an edit that closes up or opens its main lane (as clip-timing's "Linked lanes follow the main lane" lists them: a ripple delete, a rippled trim, a speed or speed-curve change that moves its lane, a freeze frame's hold, a clip added with `ripple` that makes room) SHALL move the timeline's markers by the same rule it applies to a clip on another lane, counted in the main lane's time before the edit, with a marker's `time` in place of a clip's `start`:

- An insertion of `length` seconds at `at` SHALL move every marker whose `time >= at - JOIN_EPSILON` later by `length`.
- A removal of spans SHALL move every marker whose `time` is after a span's start earlier by the union length of the spans before its `time`, each span counted only up to that `time`, floored at 0. A marker inside a removed span SHALL land on the cut and SHALL NOT be deleted, whatever its `kind`.
- A marker before the edit SHALL stay where it is.

A ripple on any lane other than the main lane, an edit while `linkage` is off, and an edit that moves no lane (`moveClips`, a split, a removal or trim without `ripple`) SHALL leave every marker where it is.

Evidence: concat-project/src/commands/clips.rs:932, concat-project/src/commands/markers.rs:1178-1206; tests concat-project/src/commands/markers.rs `markers_follow_a_ripple_delete_on_the_main_lane`, `a_marker_inside_a_removed_span_lands_on_the_cut_whatever_its_kind`, `markers_follow_an_insertion_on_the_main_lane`, `markers_follow_a_rippled_trim_and_a_freeze`, `a_ripple_on_another_lane_moves_no_marker`, `with_linkage_off_a_main_lane_ripple_moves_no_marker`, `edits_that_move_no_lane_move_no_marker`

#### Scenario: Markers across a ripple delete

- **WHEN** the main lane holds clips at 0–4, 4–8 and 8–12 s, chapter markers are at 2, 6 and 10 s, and the clip at 4–8 s is removed with `ripple: true` on a linked timeline
- **THEN** the markers are at 2, 4 and 6 s, and there are still three

#### Scenario: Markers across an insertion

- **WHEN** a 4 s clip is added with `ripple: true` at 4 s on the main lane of a linked timeline whose markers are at 2 and 6 s
- **THEN** the markers are at 2 and 10 s

#### Scenario: Another lane or linkage off moves nothing

- **WHEN** a clip on a lane above the main lane is removed with `ripple: true`, or the main-lane removal above is made with `linkage` off
- **THEN** every marker keeps its `time`

---
### Requirement: Markers follow a retimed main-lane clip

While `linkage` is on, a speed or speed-curve change of a main-lane clip that moves its lane (clip-timing's "Lane follows a retimed clip (make_room)") SHALL carry every marker whose `time` lies inside the clip's old span (`time >= start - TOUCH` and `time <= old_end + TOUCH`) through the same old-to-new time map that carries clips on other lanes: in proportion at a constant rate, through the engine's source map under a curve. A marker at the old end SHALL end at the new end. Markers after the old span SHALL follow the ripple as "Markers follow the main lane under linkage" describes, and no marker SHALL be moved twice by one edit. A speed change that moves no lane SHALL move no marker.

Evidence: concat-project/src/commands/linked_retime.rs:66-71, concat-project/src/commands/linked_retime.rs:136, concat-project/src/commands/markers.rs:1208-1218; tests concat-project/src/commands/markers.rs `a_speed_up_carries_the_markers_over_the_clip`, `a_slow_down_carries_the_markers_over_the_clip`, `a_marker_on_the_old_end_ends_on_the_new_one`, `a_speed_up_that_moves_no_lane_moves_no_marker`, `a_curve_carries_the_markers_through_the_engine_map`

#### Scenario: Speed-up and slow-down

- **WHEN** a main-lane clip spans 0–4 s, the next clip starts at 4 s, markers are at 2 s and 6 s, and the first clip receives `setClipSpeed { speed: 2, ripple: true }`
- **THEN** the markers are at 1 s and 4 s; with `speed: 0.5` instead they are at 4 s and 10 s

---
### Requirement: Chapter text for YouTube

The API SHALL answer `timeline.chapters { path, timelineId? }` for an open project with `{text, chapters}` and SHALL change nothing: not the project, its undo history or its unsaved state. It SHALL read the timeline `timelineId` names, or the active one, and SHALL refuse an unknown `timelineId` as not found. It SHALL take only the markers of kind `chapter`, ordered by `time` (equal times in insertion order). Each chapter's stamp SHALL be its `time` floored to whole seconds (after adding 1e-6, so float drift does not lose a second), written `M:SS` below one hour and `H:MM:SS` from one hour. `text` SHALL be one line per chapter, `<stamp> <label>`, with the label's runs of whitespace (newlines included) collapsed to single spaces and trimmed, lines joined by `\n` with no trailing newline. `chapters` SHALL list, in the same order, `{markerId, time, stamp, label}`. A timeline with no chapter marker SHALL be refused as invalid, and so SHALL one whose first chapter's stamp is not `0:00`, with a message naming that chapter's stamp, because YouTube reads chapters only when the first starts at 0:00. Writing the text to a file SHALL be left to the caller; `export.run` SHALL NOT write chapter files. The MCP tool `timeline_chapters` SHALL forward `timeline.chapters` and return its reply as it is.

Evidence: concat-project/src/commands/markers.rs:1220-1318, concat-api/src/message.rs:378-387, concat-api/src/lib.rs:611-613, concat-api/src/lib.rs:1185-1208; tests concat-project/src/commands/markers.rs `chapters_are_the_chapter_markers_in_time_order`, `stamps_floor_to_the_second`, `no_chapter_at_the_start_or_none_at_all_is_refused`; concat-api/src/lib.rs `chapters_are_the_text_youtube_reads_and_change_nothing`, `chapters_are_refused_without_a_chapter_at_zero_or_a_timeline`; concat-api/src/rpc.rs `timeline_chapters_has_its_shape_on_the_wire`

#### Scenario: Chapters in order

- **WHEN** a timeline has a chapter marker "Intro" at 0 s, a note at 30 s, a chapter "法則 01" at 65.4 s and a chapter "Outro" at 3725 s, added in the order Outro, Intro, note, 法則 01
- **THEN** `text` is `0:00 Intro\n1:05 法則 01\n1:02:05 Outro`

##### Example: stamps

| `time` (s) | stamp |
| --- | --- |
| 0 | `0:00` |
| 59.9999999 | `1:00` |
| 605.7 | `10:05` |
| 3599.4 | `59:59` |
| 3600 | `1:00:00` |
| 36000 | `10:00:00` |

#### Scenario: No chapter at 0:00

- **WHEN** the earliest chapter marker is at 4 s (after a clip was inserted at the head of the main lane, say)
- **THEN** `timeline.chapters` is refused as invalid with a message naming `0:04`, and nothing changes

#### Scenario: No chapters

- **WHEN** a timeline has no marker of kind `chapter`
- **THEN** `timeline.chapters` is refused as invalid

---
### Requirement: MCP marker tools

The MCP server SHALL offer `marker_add`, the edit command `addMarker` beside the project's `path`, replying with the timeline summary as other edit tools do, and `timeline_chapters`, read-only. `updateMarker` and `removeMarkers` SHALL be reached through `edit_apply`, which takes any edit command, and `marker_add`'s description SHALL name them; they get no tool of their own, so the tool list stays within the size an agent's context is held to (`the_tool_list_fits_an_agents_context`). The timeline summary (`timeline_read` and every edit's reply) SHALL list the active timeline's markers as `markers: [{id, time, label, kind}]` ordered by `time`, `time` rounded to 4 decimals, when it has any, and SHALL leave `markers` out when it has none.

Evidence: concat-mcp/src/tools.rs:658-671, concat-mcp/src/summary.rs:82-92, concat-mcp/src/summary.rs:221-229; tests concat-mcp/src/summary.rs `markers_are_listed_in_time_order_and_left_out_when_there_are_none`, concat-mcp/src/tools.rs `marker_add_edits_and_timeline_chapters_only_reads`; journey .claude/skills/verify-concat/features/journeys/markers-chapters.json

#### Scenario: An agent sees what it added

- **WHEN** an agent calls `marker_add` with `time` 12 and `label` "Part 2"
- **THEN** the reply's `createdId` names the marker and `timeline.markers` holds `{id, time: 12, label: "Part 2", kind: "chapter"}`

#### Scenario: Moving and removing go through edit_apply

- **WHEN** an agent calls `edit_apply` with `{"op": "updateMarker", "markerId": <id>, "time": 20}` and then `{"op": "removeMarkers", "markerIds": [<id>]}`
- **THEN** the first reply lists the marker at 20 s and the second lists no `markers`
