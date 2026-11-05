## Purpose

`chapter-overlays` is a native clip kind that draws a chapter progress bar along the bottom of the frame and a "N / total" badge at the top right, computed at render time from the timeline's chapter markers and the current `timelineTime`. It replaces generating many title and shape clips from an outside script: the timeline holds one clip, and the picture stays right after any cut or marker edit without being regenerated.

## ADDED Requirements

### Requirement: Chapter overlay clip in the document

The model SHALL have a clip kind `chapterOverlay` (`ClipKind::ChapterOverlay`) with no media behind it, whose look is the clip's `chapterOverlay` field, a `ChapterOverlayStyle` of `barColor`, `currentColor`, `fillColor`, `textColor`, `badgeColor` (`#rrggbb` or `#rrggbbaa`), `height` (a fraction of the `output-frame` height, held to 0.02–0.2), `badge` (a boolean) and `badgePrefix` (a string). Every style field SHALL default when absent: `#00000099`, `#ffffff40`, `#3b82f6`, `#ffffff`, `#000000a6`, `0.05`, `true` and `""`. A clip of this kind SHALL be written with `kind: "chapterOverlay"` and its `chapterOverlay` style, and SHALL read back equal. The reader SHALL clear `mediaId` on such a clip and SHALL drop a `chapterOverlay` field from a clip of any other kind. A clip with no `chapterOverlay` style SHALL be drawn with the defaults. A document with no clip of this kind SHALL be read and written exactly as before this capability: no `chapterOverlay` field appears on any clip. The document version SHALL stay 2.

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

### Requirement: Adding a chapter overlay clip

The editor SHALL offer `addChapterOverlayClip { trackId?, start?, duration?, style?, name? }` as one undo step that mints a `c` id and returns it as `createdId`. `start` SHALL default to 0 and be floored at 0. `duration` SHALL default to the latest end of the timeline's other clips minus `start`, or 5 s when that is under 1 s or the timeline has no other clip. With no `trackId` the clip SHALL go on the first lane free for its span above the highest lane occupied over it, and on a new lane at the top when every lane above is taken; a `trackId` that names no lane SHALL be refused as a gone track. `style` SHALL default to the default style and `name` to `"Chapters"`. A `start` or `duration` that is NaN or infinite SHALL be refused as not finite.

#### Scenario: Placed over the picture across the edit

- **WHEN** the main lane holds clips from 0 to 12 s and `addChapterOverlayClip {}` is applied
- **THEN** a chapter overlay clip spans 0–12 s on a lane above the main lane, and one undo removes it

#### Scenario: A track that is gone is refused

- **WHEN** `addChapterOverlayClip { trackId: "nope" }` is applied
- **THEN** the edit is refused as a gone track and nothing changes

### Requirement: Changing a chapter overlay's look

`updateClip`'s `patch.chapterOverlay` SHALL replace a chapter overlay clip's style whole, held to its ranges, as one undo step. On a clip of any other kind it SHALL change nothing.

#### Scenario: The badge prefix is changed

- **WHEN** `updateClip { patch: { chapterOverlay: { badgePrefix: "Chapter " } } }` is applied to a chapter overlay clip
- **THEN** the clip's style has that prefix and every other field at its default, and an undo restores the old style

### Requirement: Chapters come from the timeline's chapter markers

A chapter overlay clip's chapters SHALL be the markers of its timeline whose kind is `chapter`, sorted by `time` (markers at the same time in insertion order), each label with its runs of white space collapsed to one space; note markers SHALL NOT be chapters. The overlay's end SHALL be the earlier of the clip's end and the latest end of the timeline's clips that are not chapter overlays (the clip's end when there is no such clip). Chapter i SHALL span `[t_i, t_{i+1})` and the last chapter `[t_last, end)`; a marker at or after the end SHALL NOT be a chapter, and a span of no length SHALL be dropped before chapters are numbered. Segment i of the bar SHALL span the fraction `[(t_i − t_0)/(end − t_0), (t_{i+1} − t_0)/(end − t_0)]` of the frame's width.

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

### Requirement: The current chapter and its progress

At `timelineTime` t inside the clip, the current chapter SHALL be the chapter with `t_i <= t < t_{i+1}`, so a frame exactly on a chapter marker belongs to the chapter that marker starts, at progress 0. The progress within it SHALL be `(t − t_i)/(t_{i+1} − t_i)`. Before the first chapter, at or after the end, and with no chapters, there SHALL be no current chapter.

#### Scenario: On a marker and between markers

- **WHEN** the chapters are 0–3, 3–9 and 9–12 s
- **THEN** at 3 s the current chapter is the second at progress 0, at 6 s the second at progress 0.5, and at 12 s there is none

### Requirement: Drawing the bar and the badge

While there is a current chapter, the overlay SHALL draw a bar along the bottom of the `output-frame`, full width and `height` of the frame tall, divided into one segment per chapter with a transparent gap between segments: chapters before the current one filled with `fillColor`; the current one in `barColor` under `currentColor`, filled with `fillColor` from its left edge for the fraction of its width equal to its progress; later ones in `barColor`. Each segment SHALL show its chapter's label centred in `textColor` (fully opaque for the current chapter, at 70% opacity for the others), shrunk to fit the segment and clipped at its edges. When `badge` is true it SHALL draw at the top right the text `badgePrefix + N + " / " + total` on a `badgeColor` plate, N being the current chapter's number from 1 padded with zeros to the digits of total. When there is no current chapter the overlay SHALL draw nothing.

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

### Requirement: Edits redraw without regeneration

The overlay's chapters SHALL be computed from the document every time the timeline is rendered, so adding, removing or moving a chapter marker, a ripple that moves markers, or a trim that changes where the other clips end SHALL change what the overlay draws at a given `timelineTime` with no command other than that edit. The document SHALL hold only the one overlay clip, and no other clip SHALL be created for it.

#### Scenario: A marker moved

- **WHEN** a chapter marker is moved from 6 s to 4 s with `updateMarker`
- **THEN** at 5 s the overlay draws the chapter that marker starts, where before it drew the previous one

#### Scenario: A ripple delete on the main lane

- **WHEN** a 4 s clip before the second chapter marker is removed with ripple under linkage
- **THEN** the marker moves back by 4 s with the footage and the overlay's segments and current chapter at a given time follow it

### Requirement: Preview and export draw the same frames

The overlay SHALL be drawn by the same render input in the window's monitor, in `preview.frame` and in an export: each chapter's span becomes two frame-sized stills, the bar in that chapter's state and the same bar with the current segment filled, the latter revealed from the segment's left edge by a `linear` `shape-mask` whose `maskX` is keyed linearly across the span. A frame of the preview and the same frame of the export SHALL match, and timelines without a chapter overlay clip SHALL render as before.

#### Scenario: Preview matches export

- **WHEN** a project with a chapter overlay is previewed at a time mid-chapter, at a time on a marker and in the last chapter, and exported
- **THEN** each preview frame matches the export's frame at the same time

##### Example: three times on a 320×180 project

- **GIVEN** footage from 0 to 12 s, chapter markers `開場` at 0 s, `Prompt tips` at 4 s and `結尾` at 8 s, and an overlay over 0–12 s
- **WHEN** `preview_frame` renders 2.0, 4.0 and 10.0 s at 320×180 and the export is decoded at the same times
- **THEN** each pair differs by a mean of under 3 levels inside the bar and the badge

### Requirement: Labels in any script

Labels and the badge SHALL be set by concat-text's title layout in the bundled family, each character the family lacks taken from the faces `Fonts` holds in order: the machine's fonts, the base fonts, then the script fallbacks with the Noto Sans CJK SC subset, so Chinese and English labels both draw.

#### Scenario: A Chinese and an English label

- **WHEN** the chapters are labelled `開場` and `Prompt tips`
- **THEN** both labels are drawn as readable text in the bar

### Requirement: Timing like any clip

A chapter overlay clip SHALL be moved, trimmed, split, removed and rippled by the clip-timing rules as any clip on a lane that is not the main lane: it SHALL NOT be a main-lane candidate, it SHALL follow a main-lane ripple under linkage as other lanes' clips do, and it SHALL NOT be deleted as a title inside a removed range is. A split SHALL give two clips with the same style, each drawing the timeline's chapters over its own span.

#### Scenario: Split keeps the look

- **WHEN** a chapter overlay clip is split at 5 s
- **THEN** both parts are chapter overlay clips with the same style, and the frames either side of 5 s show the same bar

### Requirement: Agents reach it without a new tool

An agent SHALL add a chapter overlay with `edit_apply`'s `addChapterOverlayClip` and change its look with `clip_update`'s `patch.chapterOverlay`; no MCP tool SHALL be added for it, and the tool list SHALL stay within `the_tool_list_fits_an_agents_context`'s limits.

#### Scenario: Added through edit_apply

- **WHEN** an agent calls `edit_apply` with `{"op": "addChapterOverlayClip"}`
- **THEN** the summary's `createdId` names a clip of kind `chapterOverlay`

## Known Gaps

- A Concat build that reads version 2 documents but predates this capability (0.2.9 and the fork's builds before it) reads the kind as video with no media and drops the clip; its next save loses that one clip, while the markers and every other clip are kept.
- The overlay clip does not shrink with a ripple; past the end of the other clips it draws nothing and adds no frames to an export, but the timeline's own length (`timeline_read`, the window) still runs to the clip's end.
- On a machine with no Chinese system font, a rare Traditional Chinese character outside the Noto Sans CJK SC subset (beyond Big5 level 1) draws as a missing-glyph box, as it does in a title.
