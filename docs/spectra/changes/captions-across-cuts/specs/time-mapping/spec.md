## MODIFIED Requirements

### Requirement: Mapping a media item's source time onto a timeline

The system SHALL map a source instant of a media item onto one timeline by applying the engine's source-to-timeline map to every clip of that timeline that plays the item: a `Video` or `Audio` clip whose `media_id` is the item, or whose enhanced copy stands in for the item (its `enhanced.original` is the item). A clip showing the enhanced copy SHALL be asked for the instant less `enhanced.offset`, the seconds into the item the copy starts at (a copy of only the span the clip shows starts partway in, and the clip's in-point is then in the copy's seconds); a copy whose offset is negative or more than 360000 s, which only a document written by hand holds, SHALL NOT yield hits for the item. The source instant SHALL first be rounded to whole microseconds, as every time entering the engine is. Each clip whose source span holds the instant yields one hit `{clipId, trackId, timelineTime, clipStart, clipEnd, hidden}`: `timelineTime`, `clipStart` and `clipEnd` are timeline seconds taken from the same engine clip (the project's `start` and `duration` rounded to whole microseconds) — the mapped instant, the clip's start and the clip's end — so that `timelineTime` lies in `[clipStart, clipEnd)`; `hidden` is true when the clip's lane is hidden (`visible: false`), which leaves the lane's picture out of the composite and does not silence its sound. A hit SHALL also carry `run` and `runEnd` when its clip is part of a run: a clip K continues clip C when K plays the item, is on C's lane, starts within 1 µs (`TOUCH`) of C's end, and its source span, in the item's seconds, starts within 2 µs of where C's ends (when several clips would, the earliest on the timeline does); a run is a chain of two or more clips, each continuing the one before. `run` SHALL be the id of the run's first clip and `runEnd` the end of its last clip, the same on a hit in any of its clips; both SHALL be absent when the clip continues nothing and nothing continues it. The hits SHALL be ordered by `timelineTime`, then by lane from the top: the lane drawn on top first, which is the last in the timeline's `tracks` (the stack is stored bottom first). The result SHALL be empty when no clip plays that instant (it was cut out, or the item is not on the timeline). `Image`, `Text`, `Shape`, `Layer`, `SoundLayer` and `Transition` clips SHALL NOT yield hits, nor SHALL the export's transition stand-ins, which exist only in the export, and a clip pointed at a reversed copy of the item SHALL NOT yield hits for the item. A project clip SHALL be converted to the engine's `Clip` (its `start`, `duration`, `source_start` and `speed`, and the same speed curve the export builds for it) for the map, not mapped with separate arithmetic.

Evidence: concat-project/src/source_map.rs:31-40, concat-project/src/source_map.rs:44-69, concat-project/src/source_map.rs:91-122, concat-project/src/source_map.rs:139-207, concat-project/src/source_map.rs:228-255

#### Scenario: Footage used twice

- **WHEN** media M plays from source 10 s to 20 s in clip A at timeline 0 s at speed 1 on one lane, and from 15 s to 25 s in clip B at timeline 30 s at speed 1 on another lane, and source 17 s is asked
- **THEN** the hits are A at 7 s and B at 32 s, in that order

#### Scenario: Footage cut out

- **WHEN** the same timeline is asked for source 30 s of M
- **THEN** there are no hits

#### Scenario: Enhanced clip

- **WHEN** a clip shows the enhanced copy of M with `enhanced.original` M
- **THEN** source instants of M map through that clip

#### Scenario: Enhanced copy of only the clip's span

- **WHEN** a clip at timeline 0 s shows copy C of M with `enhanced.offset` 10 s and its in-point 3 s into C (M from 13 s to 17 s), and source 15 s of M is asked
- **THEN** the hit is that clip at 2 s, as it is once the clip is switched back to M with its in-point at 13 s

#### Scenario: Footage on a hidden lane

- **WHEN** clip B's lane is hidden and source 22 s of M is asked
- **THEN** the one hit is B at 37 s with `hidden` true

#### Scenario: Sound detached from a clip

- **WHEN** the sound of a clip playing M from source 10 s at timeline 0 s has been detached onto the lane above it, so the muted picture clip and its sound clip both play M there, and source 12 s is asked
- **THEN** there are two hits at 2 s: the sound clip's first, then the picture clip's

#### Scenario: A clip split in three

- **WHEN** a clip playing M from source 10 s to 20 s at timeline 0 s has been split at timeline 3 s and 6 s into C1, C2 and C3, and source 11 s is asked
- **THEN** the one hit is C1 at 1 s with `run` C1 and `runEnd` 10 s; asked for 14 s and 18 s, the hits are C2 and C3, each with `run` C1 and `runEnd` 10 s

#### Scenario: A gap is not a continuation

- **WHEN** C2 of the previous scenario is moved 1 s later on its lane, leaving a gap
- **THEN** a hit in C1 has no `run`, and a hit in C3 has `run` C2 and `runEnd` 11 s

##### Example: hits on a timeline with clips A and B

| Source instant of M | Hits |
| ------------------- | ---- |
| 12 | A at 2 |
| 17 | A at 7, B at 32 |
| 22 | B at 37 |
| 20 | B at 35 (A's span ends at 20, exclusive) |
| 30 | none |

### Requirement: timeline.mapSourceTime request and reply

The system SHALL answer the read-only RPC `timeline.mapSourceTime { path, mediaId, sourceTimes, timelineId? }` with `{ times: [{ sourceTime, hits: [{ clipId, trackId, timelineTime, clipStart, clipEnd, hidden, run?, runEnd? }] }] }`, one entry per asked source time in the order asked, `sourceTime` repeating the value as asked, each mapped as in "Mapping a media item's source time onto a timeline" on the timeline `timelineId` names, or the project's active timeline when it is absent. A source time past 6 120 000 s, beyond the reach of any clip (a source start of at most 360000 s plus 360000 s played at speed 16), SHALL have no hits. It SHALL fail without effect when the project is not open (`NotOpen`), when `mediaId` is not in the project's bin (`NotFound`, naming the id), when `timelineId` names no timeline (`NotFound`, naming the id), when `sourceTimes` is empty or holds more than 10000 values (`Invalid`), or when a source time is negative or not finite (`Invalid`, naming its index). It SHALL NOT change the project, its undo history or its unsaved state. The MCP tool `timeline_map_source` SHALL wrap it with the same arguments and reply.

Evidence: concat-api/src/message.rs:46, concat-api/src/message.rs:282-298, concat-api/src/message.rs:900-926, concat-api/src/lib.rs:583-593, concat-api/src/lib.rs:1249-1316, concat-mcp/src/tools.rs:316-322

#### Scenario: Two times asked at once

- **WHEN** an agent asks `timeline.mapSourceTime` for M with `sourceTimes: [17, 30]` on the timeline of the previous requirement
- **THEN** the reply has two entries: 17 with hits A at 7 and B at 32, and 30 with no hits

#### Scenario: Unknown media

- **WHEN** `mediaId` names no item in the bin
- **THEN** the call fails with `NotFound` naming the id

#### Scenario: Read only

- **WHEN** a saved project is asked `timeline.mapSourceTime`
- **THEN** its document, its undo history and its unsaved state are the same as before the call

### Requirement: MCP captions_add places captions in timeline or source seconds

The system SHALL expose MCP `captions_add { path, captions, mediaId?, style?, offsetY? }` where each caption is either `{start, end, text}` in timeline seconds or `{sourceStart, sourceEnd, text}` in source seconds of the media item `mediaId`; a key whose value is `null`, `mediaId` included, SHALL count as absent. It SHALL check the whole call before applying anything, and fail with "invalid arguments" and change nothing when a top-level field is unknown; when an entry lacks a string `text`; when an entry carries a key other than `start`, `end`, `sourceStart`, `sourceEnd` and `text` (naming the key and the entry's index); when an entry does not carry exactly one complete pair, `start` with `end` or `sourceStart` with `sourceEnd` (naming the entry's index); when a pair is not numeric or breaks `start >= 0` and `end > start`, or `sourceStart >= 0` and `sourceEnd > sourceStart` (naming the entry's index); when an entry uses source seconds and `mediaId` is absent; or when `mediaId` is present and no entry uses source seconds. Source-timed entries SHALL be placed through `timeline.mapSourceTime` on the project's active timeline, asked in as many requests as its 10000-value limit needs: the caption starts at the first hit of `sourceStart` whose lane is not hidden, or at its first hit when every hit is on a hidden lane; when `sourceStart` has no hit, the instant 1 µs later is used in its place (it fell in the seam between two clips that continue each other). The caption ends at the first hit of `sourceEnd` that is in the clip it starts in, or in the same run (`run`) at or after the caption's start; failing that, at such a hit of the instant 1 µs before `sourceEnd` (the end fell in the seam between two clips of the run); failing that, at the start hit's `runEnd`, or at its clip's end when the clip is in no run. Its duration is floored at 0.2 s. When `mediaId` is not in the bin the call SHALL fail with `NotFound` naming it, and when `sourceStart` of any entry has no hit, nor the instant 1 µs later, the call SHALL fail with `NotFound` naming the entry's index and that source time; in both cases nothing SHALL be applied. All entries SHALL then be added as before: one `edit.apply` of a `batch` of `addTextClip { trackId: null, above: true, start, duration: end - start, style, offsetY }` commands (one undo step), with `offsetY` defaulting to 0.35 and the style to Hanken Grotesk weight 600 size 0.04; a given style's `runs` (some words' own looks, which belong to one title's characters) SHALL NOT carry over to the captions.

Evidence: concat-mcp/src/captions.rs:86-346, concat-mcp/src/tools.rs:982-1027, concat-mcp/src/tools.rs:1203-1207, concat-mcp/src/tools.rs:1296-1314

#### Scenario: Invalid caption range

- **WHEN** `captions_add` receives an entry with `end <= start`
- **THEN** the call fails with "invalid arguments" naming the caption index and nothing is applied

#### Scenario: Captions from source times

- **WHEN** an agent sends `captions_add` with `mediaId` M and the entries `{sourceStart: 17, sourceEnd: 19}` and `{sourceStart: 18, sourceEnd: 22}` on the timeline with clips A and B
- **THEN** the first caption spans timeline 7 s to 9 s and the second 8 s to 10 s (A ends at 10 s), in one undo step

#### Scenario: A source time that was cut out

- **WHEN** one entry's `sourceStart` is 30 s of M
- **THEN** the call fails with `NotFound` naming that entry and 30 s, and no caption is added

#### Scenario: Unknown media item

- **WHEN** `mediaId` names no item in the bin and an entry uses source seconds
- **THEN** the call fails with `NotFound` naming the id, and no caption is added

#### Scenario: Both time pairs on one entry

- **WHEN** an entry carries both `start` and `sourceStart`
- **THEN** the call fails with "invalid arguments" naming the entry

#### Scenario: An unknown key in an entry

- **WHEN** an entry is `{start: 1, end: 2, sourceTime: 5, text: "Hi"}`
- **THEN** the call fails with "invalid arguments" naming `sourceTime` and the entry's index, and nothing is applied (such a key used to be ignored)

#### Scenario: Keys left null

- **WHEN** an entry is `{start: 1, end: 2, sourceStart: null, sourceEnd: null, text: "Hi"}` and the call carries `mediaId: null`
- **THEN** the caption is added from 1 s to 2 s, as if the null keys were absent

#### Scenario: Footage also on a hidden lane

- **WHEN** clip A's lane is hidden, clip B's is not, and an entry runs from source 17 s to 19 s of M
- **THEN** the caption spans timeline 32 s to 34 s, in B, although A's hit at 7 s comes first

#### Scenario: A sentence across a split

- **WHEN** a clip playing M from source 10 s to 20 s at timeline 0 s has been split at timeline 5 s, so its second half continues the same footage on the same lane, and an entry runs from source 13 s to 17 s
- **THEN** the caption spans timeline 3 s to 7 s: it carries on into the second half, which continues the first

#### Scenario: A sentence past the end of the run

- **WHEN** on that split timeline an entry runs from source 13 s to 25 s
- **THEN** the caption spans timeline 3 s to 10 s, the end of the second half

#### Scenario: A start in the seam

- **WHEN** an entry's `sourceStart` has no hit but the instant 1 µs later is the first instant of a clip
- **THEN** the caption starts at that clip's start instead of failing with `NotFound`

#### Scenario: An end in the seam

- **WHEN** a clip split off the microsecond grid leaves `sourceEnd` of an entry in neither half, and the instant 1 µs earlier is the last instant of the first half
- **THEN** the caption ends there, not at the end of the run

#### Scenario: A style's runs stay with one title

- **WHEN** `captions_add` carries `style: {color: "#ffff00", runs: [{start: 0, end: 2, color: "#ff0000"}]}` and the entries "Hi" and "there"
- **THEN** each caption's `addTextClip` style is `{color: "#ffff00", content: <its text>}`, without `runs`
