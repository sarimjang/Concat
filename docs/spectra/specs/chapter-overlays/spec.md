# chapter-overlays Specification

## Purpose

`chapter-overlays` is a native clip kind that draws a chapter progress bar along the bottom of the frame and a "N / total" badge at the top right, computed at render time from the timeline's chapter markers and the current `timelineTime`. It replaces generating many title and shape clips from an outside script: the timeline holds one clip, and the picture stays right after any cut or marker edit without being regenerated.

## Requirements

### Requirement: Chapter overlay clip in the document

The model SHALL have a clip kind `chapterOverlay` (`ClipKind::ChapterOverlay`) with no media behind it, whose look is the clip's `chapterOverlay` field, a `ChapterOverlayStyle` of `barColor`, `currentColor`, `fillColor`, `textColor`, `badgeColor` (`#rrggbb` or `#rrggbbaa`), `height` (a fraction of the `output-frame` height, held to 0.02–0.2), `badge` (a boolean) and `badgePrefix` (a string). Every style field SHALL default when absent: `#00000099`, `#ffffff40`, `#3b82f6`, `#ffffff`, `#000000a6`, `0.05`, `true` and `""`. A clip of this kind SHALL be written with `kind: "chapterOverlay"` and its `chapterOverlay` style, and SHALL read back equal. The reader SHALL clear `mediaId` on such a clip and SHALL drop a `chapterOverlay` field from a clip of any other kind. A clip with no `chapterOverlay` style SHALL be drawn with the defaults. A document with no clip of this kind SHALL be read and written exactly as before this capability: no `chapterOverlay` field appears on any clip. The document version SHALL stay 2.

Evidence: concat-project/src/chapter_overlay.rs:20-68, concat-project/src/model.rs:99, concat-project/src/model.rs:2401, concat-project/src/doc.rs:288, concat-project/src/doc.rs:301-303; tests concat-project/src/chapter_overlay.rs `a_document_without_the_kind_saves_as_it_did`, `the_kind_and_its_look_round_trip`, `a_build_that_does_not_know_the_kind_drops_only_that_clip`, `a_look_on_another_kind_is_dropped_on_read`, `a_style_is_held_to_its_ranges`

#### Scenario: A document without the kind round-trips unchanged

- **WHEN** a document with video, title and shape clips and no chapter overlay is opened and saved
- **THEN** the saved document equals the one saved before this capability, with no `chapterOverlay` key anywhere

#### Scenario: The kind and its look round-trip

- **WHEN** a chapter overlay clip with `badgePrefix` `"法則 "` and `fillColor` `#ff0000` is saved and the document is opened again
- **THEN** the clip reads back with kind `chapterOverlay` and the same style

#### Scenario: A build that does not know the kind drops only that clip

- **WHEN** a saved document's chapter overlay clip has its kind replaced by a name this build does not know, and the document is opened
- **THEN** that clip is read as video with no media and dropped, every other clip and every marker is kept, and the document saves

##### Example: an older build's read

- **GIVEN** a saved document with a video clip `c1`, a chapter overlay clip `c2` and chapter markers at 0 and 4 s
- **WHEN** `c2`'s `kind` is rewritten to `"chapterOverlayFromTheFuture"` and the document is opened
- **THEN** the timeline holds `c1` alone, both markers are kept, and saving writes no `c2`

---
### Requirement: Adding a chapter overlay clip

The editor SHALL offer `addChapterOverlayClip { trackId?, start?, duration?, style?, name? }` as one undo step that mints a `c` id and returns it as `createdId`. `start` SHALL default to 0 and be floored at 0. `duration` SHALL default to the latest end of the timeline's other clips minus `start`, or 5 s when that is under 1 s or the timeline has no other clip. With no `trackId` the clip SHALL go on the first lane free for its span above the highest lane occupied over it, and on a new lane at the top when every lane above is taken; a `trackId` that names no lane SHALL be refused as a gone track. `style` SHALL default to the default style and `name` to `"Chapters"`. A `start` or `duration` that is NaN or infinite SHALL be refused as not finite.

Evidence: concat-project/src/commands/mod.rs:988-1004, concat-project/src/commands/mod.rs:1403-1408, concat-project/src/commands/mod.rs:1529-1531, concat-project/src/commands/chapter_overlay.rs:12-73; tests concat-project/src/chapter_overlay.rs `it_is_placed_over_the_picture_across_the_edit`, `on_an_empty_timeline_it_runs_five_seconds`, `a_gone_track_and_a_nan_are_refused`

#### Scenario: Placed over the picture across the edit

- **WHEN** the main lane holds clips from 0 to 12 s and `addChapterOverlayClip {}` is applied
- **THEN** a chapter overlay clip spans 0–12 s on a lane above the main lane, and one undo removes it

#### Scenario: A track that is gone is refused

- **WHEN** `addChapterOverlayClip { trackId: "nope" }` is applied
- **THEN** the edit is refused as a gone track and nothing changes

---
### Requirement: Changing a chapter overlay's look

`updateClip`'s `patch.chapterOverlay` SHALL replace a chapter overlay clip's style whole, held to its ranges, as one undo step. On a clip of any other kind it SHALL change nothing.

Evidence: concat-project/src/commands/mod.rs:198-201, concat-project/src/commands/properties.rs:89-93; tests concat-project/src/chapter_overlay.rs `the_patch_replaces_an_overlays_look_and_no_other_clips`

#### Scenario: The badge prefix is changed

- **WHEN** `updateClip { patch: { chapterOverlay: { badgePrefix: "Chapter " } } }` is applied to a chapter overlay clip
- **THEN** the clip's style has that prefix and every other field at its default, and an undo restores the old style

---
### Requirement: Chapters come from the timeline's chapter markers

A chapter overlay clip's chapters SHALL be the markers of its timeline whose kind is `chapter`, sorted by `time` (markers at the same time in insertion order), each label with its runs of white space collapsed to one space; note markers SHALL NOT be chapters. The overlay's end SHALL be the earlier of the clip's end and the latest end of the timeline's clips that are not chapter overlays (the clip's end when there is no such clip). Chapter i SHALL span `[t_i, t_{i+1})` and the last chapter `[t_last, end)`; a marker at or after the end SHALL NOT be a chapter, and a span of no length SHALL be dropped before chapters are numbered. Segment i of the bar SHALL span the fraction `[(t_i − t_0)/(end − t_0), (t_{i+1} − t_0)/(end − t_0)]` of the frame's width.

Evidence: concat-project/src/chapter_overlay.rs:107-146, concat-project/src/chapter_overlay.rs:169-180; tests concat-project/src/chapter_overlay.rs `the_spans_follow_the_chapter_markers_and_end_with_the_footage`, `segments_are_each_chapters_share_of_the_bar`, `a_note_is_not_a_chapter_and_labels_are_collapsed`, `no_chapter_markers_draw_no_chapter`

#### Scenario: Segments follow the markers

- **WHEN** a timeline whose other clips end at 12 s has chapter markers at 0, 3 and 9 s and a note at 5 s, and an overlay clip spans 0–20 s
- **THEN** the overlay has three chapters, 0–3, 3–9 and 9–12 s, whose segments span 0–0.25, 0.25–0.75 and 0.75–1 of the width

##### Example: chapter spans

| Chapter markers (s) | Other clips end (s) | Overlay clip (s) | Chapters (s) |
| --- | --- | --- | --- |
| 0, 3, 9 | 12 | 0–20 | 0–3, 3–9, 9–12 |
| 2, 2, 6 | 10 | 0–10 | 2–6, 6–10 |
| 0, 4, 15 | 12 | 0–12 | 0–4, 4–12 |
| none | 12 | 0–12 | none |

---
### Requirement: The current chapter and its progress

At `timelineTime` t inside the clip, the current chapter SHALL be the chapter with `t_i <= t < t_{i+1}`, so a frame exactly on a chapter marker belongs to the chapter that marker starts, at progress 0. The progress within it SHALL be `(t − t_i)/(t_{i+1} − t_i)`. Before the first chapter, at or after the end, and with no chapters, there SHALL be no current chapter.

Evidence: concat-project/src/chapter_overlay.rs:151-165; tests concat-project/src/chapter_overlay.rs `the_current_chapter_starts_on_its_marker`, `nothing_is_current_before_the_first_chapter_or_outside_the_clip`

#### Scenario: On a marker and between markers

- **WHEN** the chapters are 0–3, 3–9 and 9–12 s
- **THEN** at 3 s the current chapter is the second at progress 0, at 6 s the second at progress 0.5, and at 12 s there is none

---
### Requirement: Drawing the bar and the badge

While there is a current chapter, the overlay SHALL draw a bar along the bottom of the `output-frame`, full width and `height` of the frame tall, divided into one segment per chapter with a transparent gap between segments: chapters before the current one filled with `fillColor`; the current one in `barColor` under `currentColor`, filled with `fillColor` from its left edge for the fraction of its width equal to its progress; later ones in `barColor`. Each segment SHALL show its chapter's label centred in `textColor` (fully opaque for the current chapter, at 70% opacity for the others), shrunk to fit the segment and clipped at its edges. When `badge` is true it SHALL draw at the top right the text `badgePrefix + N + " / " + total` on a `badgeColor` plate, N being the current chapter's number from 1 padded with zeros to the digits of total. When there is no current chapter the overlay SHALL draw nothing.

Evidence: concat-project/src/chapter_overlay.rs:184-187, concat-text/src/chapters.rs:119-163, concat-text/src/chapters.rs:218-297, concat-host/src/chapter_overlay.rs:35-89; tests concat-project/src/chapter_overlay.rs `the_badge_pads_its_number_to_the_totals_digits`, concat-text/src/chapters.rs `played_chapters_are_filled_and_later_ones_are_ground`, `the_filled_picture_fills_the_current_chapter`, `segments_have_a_gap_and_nothing_is_drawn_above_the_bar`, `every_label_is_drawn_in_its_segment`, `a_label_too_long_for_its_segment_stays_inside_it`, `the_badge_sits_top_right_and_can_be_left_off`, concat-host/src/chapter_overlay.rs `the_badge_can_be_left_off_and_takes_its_prefix`, `without_chapter_markers_nothing_is_drawn`

#### Scenario: The badge text

- **WHEN** the current chapter is the first of ten with prefix `"法則 "`, and the third of eight with prefix `"Chapter "`
- **THEN** the badges read `法則 01 / 10` and `Chapter 3 / 8`

#### Scenario: The badge switched off

- **WHEN** the style's `badge` is false
- **THEN** the bar is drawn and the top right of the frame is untouched

#### Scenario: No chapter markers

- **WHEN** the timeline has only note markers
- **THEN** a frame inside the overlay clip is the same as the frame without the overlay

##### Example: notes only

- **GIVEN** note markers at 1 and 5 s, no chapter marker, and an overlay clip over 0–8 s
- **WHEN** the timeline is rendered at 3 s
- **THEN** the overlay contributes no still to the render input

---
### Requirement: Edits redraw without regeneration

The overlay's chapters SHALL be computed from the document every time the timeline is rendered, so adding, removing or moving a chapter marker, a ripple that moves markers, or a trim that changes where the other clips end SHALL change what the overlay draws at a given `timelineTime` with no command other than that edit. The document SHALL hold only the one overlay clip, and no other clip SHALL be created for it.

Evidence: concat-host/src/titles.rs:236-239, concat-host/src/titles.rs:495-557; tests concat-project/src/chapter_overlay.rs `a_marker_moved_changes_the_chapter_at_the_same_time`, `a_chapter_added_or_removed_changes_the_count`, `a_ripple_delete_on_the_main_lane_moves_the_chapters_under_the_overlay`, concat-host/src/chapter_overlay.rs `a_marker_moved_or_a_ripple_redraws_the_same_time`; journey .claude/skills/verify-concat/features/journeys/chapter-overlay.json (`redrawn_after_the_move`)

#### Scenario: A marker moved

- **WHEN** a chapter marker is moved from 6 s to 4 s with `updateMarker`
- **THEN** at 5 s the overlay draws the chapter that marker starts, where before it drew the previous one

#### Scenario: A ripple delete on the main lane

- **WHEN** a 4 s clip before the second chapter marker is removed with ripple under linkage
- **THEN** the marker moves back by 4 s with the footage and the overlay's segments and current chapter at a given time follow it

---
### Requirement: Preview and export draw the same frames

The overlay SHALL be drawn by the same render input in the window's monitor, in `preview.frame` and in an export: each chapter's span becomes two frame-sized stills, the bar in that chapter's state and the same bar with the current segment filled, the latter revealed from the segment's left edge by a `linear` `shape-mask` whose `maskX` is keyed linearly across the span. A frame of the preview and the same frame of the export SHALL match, and timelines without a chapter overlay clip SHALL render as before.

Evidence: concat-host/src/chapter_overlay.rs:35-115, concat-host/src/titles.rs:495-557, concat-export/src/lib.rs:203-209, concat-export/src/resolve.rs:314-334, concat-export/src/resolve.rs:396, concat-export/src/flatten.rs:54-57; tests concat-host/src/chapter_overlay.rs `each_chapter_is_a_still_and_its_fill_over_the_chapters_span`, `a_chapter_cut_by_the_clip_starts_its_fill_part_way`, `titles_rejoin_the_overlay_as_stacked_stills_on_its_lane`, concat-export/src/lib.rs `a_lanes_upper_picture_is_drawn_over_its_lower_and_under_the_next_lane`, `without_an_upper_picture_a_lane_is_one_track`; journey .claude/skills/verify-concat/features/journeys/chapter-overlay.json (`same_mid_chapter`, `same_on_the_marker`, `same_last_chapter`, `same_badge`)

#### Scenario: Preview matches export

- **WHEN** a project with a chapter overlay is previewed at a time mid-chapter, at a time on a marker and in the last chapter, and exported
- **THEN** each preview frame matches the export's frame at the same time

##### Example: three times on a 320×180 project

- **GIVEN** footage from 0 to 12 s, chapter markers `開場` at 0 s, `Prompt tips` at 4 s and `結尾` at 8 s, and an overlay over 0–12 s
- **WHEN** `preview_frame` renders 2.0, 4.0 and 10.0 s at 320×180 and the export is decoded at the same times
- **THEN** each pair differs by a mean of under 3 levels inside the bar and the badge

---
### Requirement: Labels in any script

Labels and the badge SHALL be set by concat-text's title layout in the bundled family, each character the family lacks taken from the faces `Fonts` holds in order: the machine's fonts, the base fonts, then the script fallbacks with the Noto Sans CJK SC subset, so Chinese and English labels both draw.

Evidence: concat-text/src/chapters.rs:188-213, concat-text/src/lib.rs `Fonts::with_system`; tests concat-text/src/chapters.rs `every_label_is_drawn_in_its_segment`; journey .claude/skills/verify-concat/features/journeys/chapter-overlay.json (labels `開場`, `Prompt tips`, `結尾`)

#### Scenario: A Chinese and an English label

- **WHEN** the chapters are labelled `開場` and `Prompt tips`
- **THEN** both labels are drawn as readable text in the bar

---
### Requirement: Timing like any clip

A chapter overlay clip SHALL be moved, trimmed, split, removed and rippled by the clip-timing rules as any clip on a lane that is not the main lane: it SHALL NOT be a main-lane candidate, it SHALL follow a main-lane ripple under linkage as other lanes' clips do, and it SHALL NOT be deleted merely for lying inside a removed range as a title is. After a successful RemoveClips with ripple and linkage enabled removes a Video or Image clip from the pre-edit main lane, all remaining chapter overlays SHALL have their end capped at the latest end of remaining Video or Image clips on that same lane, after existing ripple shifts. This cap SHALL NOT extend a shorter overlay or alter its start. Overlays whose capped span is shorter than MIN_CLIP_DURATION, and all overlays when that lane has no remaining Video or Image, SHALL be removed. This adjustment SHALL belong to the same undo step as the removal; undo SHALL restore the original clips and markers together. Other edits SHALL retain their existing behavior. A split SHALL give two clips with the same style, each drawing the timeline's chapters over its own span.

Evidence: concat-project/src/model.rs `ClipKind::is_visual`, concat-project/src/chapter_overlay.rs:107-120; tests concat-project/src/chapter_overlay.rs `it_is_placed_over_the_picture_across_the_edit`, `a_split_gives_two_overlays_with_one_look`, `a_ripple_delete_on_the_main_lane_moves_the_chapters_under_the_overlay`

#### Scenario: Split keeps the look

- **WHEN** a chapter overlay clip is split at 5 s
- **THEN** both parts are chapter overlay clips with the same style, and the frames either side of 5 s show the same bar


#### Scenario: Main-lane ripple deletion shortens stored overlays

- **WHEN** the middle 4-second picture of a linked 12-second main lane is removed with ripple and a chapter overlay spans 0–12 seconds
- **THEN** the overlay is stored as 0–8 seconds, and with no other longer clips the timeline duration is 8 seconds

##### Example: Caps do not extend short overlays

| Shifted overlay span | Remaining main picture end | Result |
| --- | --- | --- |
| 0–12 | 8 | 0–8 |
| 0–6 | 8 | 0–6 |
| 9–12 | 8 | removed |

#### Scenario: All main pictures removed with undo

- **WHEN** a linked ripple deletion removes every picture from the pre-edit main lane while chapter overlays and an upper-lane picture remain
- **THEN** all chapter overlays are removed, the upper-lane picture is not removed by the overlay adjustment, and one undo restores footage, overlays and markers

#### Scenario: Non-triggering edits retain prior behavior

- **WHEN** deletion has ripple disabled, linkage disabled, removes pictures only from another lane, or removes no existing picture
- **THEN** this overlay end cap is not applied

#### Scenario: Save and reopen preserves the adjustment

- **WHEN** a project is saved and reopened after a qualifying deletion or its undo
- **THEN** its stored overlay spans and presence match the edited or restored state


<!-- @trace
source: chapter-overlay-follow-end
updated: 2026-11-24
code:
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-project/src/commands/chapter_overlay.rs
  - src/crates/concat-project/src/commands/clips.rs
-->

---
### Requirement: Agents reach it without a new tool

An agent SHALL add a chapter overlay with `edit_apply`'s `addChapterOverlayClip` and change its look with `clip_update`'s `patch.chapterOverlay`; no MCP tool SHALL be added for it, and the tool list SHALL stay within `the_tool_list_fits_an_agents_context`'s limits.

Evidence: concat-project/src/commands/mod.rs:988-1004, concat-project/src/commands/mod.rs:198-201; tests concat-mcp/src/schema.rs `the_tool_list_fits_an_agents_context`; journey .claude/skills/verify-concat/features/journeys/chapter-overlay.json (`edit_apply` `addChapterOverlayClip`)

#### Scenario: Added through edit_apply

- **WHEN** an agent calls `edit_apply` with `{"op": "addChapterOverlayClip"}`
- **THEN** the summary's `createdId` names a clip of kind `chapterOverlay`