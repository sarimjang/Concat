# time-mapping Specification

## Purpose

As-is baseline of how timeline time and source-media time map onto each other, and of how captions (subtitles) are modelled and placed: the engine's timeline-to-source map and its inverse, the source-to-timeline map; `timeline.mapSourceTime` and its MCP tool `timeline_map_source`, which find every place a media item's source instant plays on a timeline; the caption data model; MCP `captions_add` in timeline or source seconds; GUI transcription placement and the GUI's reads of the source under the playhead; and SRT import/export. Describes current code, not intended behaviour.

## Requirements

### Requirement: Timeline-to-source map is defined once in the engine

The engine and the renderer SHALL convert a timeline instant to a source instant through the engine's `Clip::source_time_at(time)`, which returns none when `time` is outside the clip's half-open span `[start, start + duration)`; for a held clip returns `source_start`; for a clip with a speed curve returns `source_start + consumed((time - start) / duration) * duration`, where `consumed` is the area under the curve up to that fraction and the curve's share is rounded to whole microseconds; and otherwise returns the affine `source_start + (time - start) * speed`. The renderer's frame plan SHALL use this map to pick source frames, and the GUI SHALL use it wherever it reads the source instant of a clip at the playhead (see "GUI reads the source time under the playhead through the engine map").

Evidence: concat-core/src/timeline.rs:313-332, concat-core/src/time.rs:456, concat-core/src/retime.rs:200, concat-render/src/plan.rs:851, concat/src/studio/keyframes.rs:1365-1370, concat/src/studio.rs:2856-2865

#### Scenario: Constant-rate clip

- **WHEN** a clip starts at 2 s with `source_start` 10 and speed 2, and the time asked is 4 s
- **THEN** the source time is 14 s

#### Scenario: Instant at the clip's end

- **WHEN** the time asked equals `start + duration`
- **THEN** the map returns none (the end is exclusive)

---
### Requirement: Source consumed by a clip

The system SHALL compute how much source a clip consumes as `duration * speed` for a constant rate, or `curve.mean() * duration` for a curved clip, where the curve mean is `consumed(1.0)` floored at the curve's minimum speed.

Evidence: concat-core/src/timeline.rs:397, concat-core/src/retime.rs:258

#### Scenario: Curved clip

- **WHEN** a clip has a speed curve
- **THEN** its source duration is the curve mean times its timeline duration

---
### Requirement: Project clips reach the engine map via export flattening

The system SHALL carry a project clip's `source_start`, `speed` and `speed_curve` (as `(at, speed)` pairs, plus slopes for a smooth curve) into the export clip that the engine maps. A project clip has no `hold` field; the engine's `hold` flag SHALL only be set by the export step that carries the clips on either side of a cut into a transition clip's span: on the outgoing clip's stand-in when its file has less footage past the clip's out-point than the span needs (its last frame held), and on the incoming clip's stand-in when its file has less before the clip's in-point (its first frame held). Where the file has the footage, the stand-in plays it at the clip's own speed and is not held.

Evidence: concat-export/src/flatten.rs:144, concat-export/src/flatten.rs:151, concat-export/src/flatten.rs:153, concat-export/src/lib.rs:223, concat-export/src/lib.rs:845-856, concat-export/src/lib.rs:861-872, concat-export/src/lib.rs:887

#### Scenario: Freeze of a transition pre-roll

- **WHEN** a transition clip lies over a cut and the outgoing clip's file ends at the clip's out-point
- **THEN** export adds a silent stand-in for the outgoing clip with `hold = true` that maps every instant of the span to its `source_start`, the clip's last frame

---
### Requirement: Captions are plain text clips

The system SHALL represent a caption as an ordinary `ClipKind::Text` clip whose only timing is `start` and `duration` on the timeline and whose words are `text.content`; a text clip SHALL have an empty `media_id` and no field linking it to a media item, a source time or another clip. Edits to video clips (trim, split, move, speed) SHALL NOT move or remove caption clips except through the ripple rules that apply to any clip: a ripple on the caption's own lane, and, while the timeline's `linkage` is on, a ripple on the main lane, which moves the captions after it, leaves those that run across it, and removes a caption wholly inside footage the edit takes out (clip-timing "Linked lanes follow the main lane").

Evidence: concat-project/src/model.rs:2273, concat-project/src/model.rs:2283, concat-project/src/model.rs:2286, concat-project/src/model.rs:2393, concat-project/src/model.rs:2413, concat-project/src/model.rs:2949-2956, concat-project/src/commands/clips.rs:909-964, concat-project/src/commands/properties.rs:527-537

#### Scenario: Video clip sped up after captions were placed

- **WHEN** a 10-second video clip at 0–10 s on the main lane has captions at 1–3, 4–6, 6–8 and 11–12 s on another lane, the timeline's `linkage` is on, and the clip receives `setClipSpeed { speed: 2, ripple: true }`
- **THEN** the clip ends at 5 s; the captions at 1–3 and 4–6 s keep their `start` and `duration` (they are not remapped to the faster picture), the caption at 6–8 s, wholly inside the 5–10 s the clip gave up, is removed (concat-egy.3.16), and the caption at 11–12 s moves back to 6–7 s; with `linkage` off every caption keeps its `start` and `duration`

---
### Requirement: Adding a text clip above the picture

The system SHALL apply `AddTextClip { track_id: None, above: true, start, duration, style, offset_y }` by choosing the first free lane above the highest lane occupied over `[start, start + duration)` (minting a new top lane when none is free), placing the clip at the nearest free start on that lane, defaulting `duration` to 4 s, flooring it at `MIN_CLIP_DURATION`, and clamping `offset_y` to ±`MAX_OFFSET`.

Evidence: concat-project/src/commands/mod.rs:368, concat-project/src/commands/mod.rs:43, concat-project/src/commands/clips.rs:122, concat-project/src/commands/clips.rs:140, concat-project/src/commands/clips.rs:145, concat-project/src/commands/clips.rs:1062

#### Scenario: Caption over a busy picture lane

- **WHEN** a caption is added with `above: true` where lanes 0 and 1 hold clips over its span
- **THEN** it lands on the first free lane above lane 1, or on a new lane at the top

---
### Requirement: SRT import and export use timeline seconds

The GUI SHALL import a SubRip file by parsing its cues (tolerating BOM, CRLF/CR, missing cue numbers and a dot before milliseconds) and adding one batch of caption text clips at each cue's `start` with `duration = end - start` as timeline seconds, skipping blank cues. It SHALL export SRT from the text clips of the lane of the sole selected text clip, or otherwise of the lane with the most titles, each cue spanning the clip's `start` to `start + duration`, sorted by start. SRT import/export SHALL be GUI-only.

Evidence: concat-project/src/srt.rs:37, concat-project/src/srt.rs:159, concat-project/src/srt.rs:185, concat/src/panes/captions.rs:302, concat/src/panes/captions.rs:384, concat/src/panes/captions.rs:713, concat/src/panes/captions.rs:740, concat/src/panes/captions.rs:866

#### Scenario: Importing an SRT after re-timing video

- **WHEN** an SRT authored against the original footage is imported after the video was trimmed or sped up
- **THEN** cues land at the SRT's own times on the timeline, not at the re-timed positions of the footage

---
### Requirement: MCP timeline summary exposes clip timing and speed curve

The MCP `timeline_read` summary SHALL report per clip `start`, `duration`, `end`, `sourceStart` (media clips only), `speed` when it differs from 1, and `speedCurve` (the clip's curve points as the document holds them) when the clip has a curve (alongside non-timing fields such as volume, opacity, transform and mask). At the timeline level it SHALL report `linkage`: the active timeline's linkage, `true` when the document leaves it out (its default) and `false` once `setTimelineLinkage` turned it off, so a caller can tell before an edit to the main lane whether the other lanes will follow it.

Evidence: concat-mcp/src/summary.rs:62, concat-mcp/src/summary.rs:110, concat-mcp/src/summary.rs:117, concat-mcp/src/summary.rs:126, concat-mcp/src/summary.rs:145, concat-mcp/src/summary.rs:191

#### Scenario: Curved clip in the summary

- **WHEN** an agent reads the timeline summary of a clip with a speed curve
- **THEN** it sees `speedCurve` with every point, `speed` as the curve mean, plus `start`, `duration`, `end` and `sourceStart`

#### Scenario: Constant-rate clip in the summary

- **WHEN** an agent reads the timeline summary of a clip without a speed curve
- **THEN** the clip has no `speedCurve` field

#### Scenario: Linkage in the summary

- **WHEN** an agent reads the timeline summary of a timeline whose document has no `linkage` field, then sends `setTimelineLinkage` with `on: false` and reads it again
- **THEN** the first summary has `timeline.linkage` `true` and the second has `timeline.linkage` `false`

---
### Requirement: Source-to-timeline map is defined once in the engine

The engine SHALL provide the inverse of `Clip::source_time_at` as one function on the engine's `Clip`. Given a source instant `s`, it SHALL return none when the clip is held or when `s` is outside the clip's half-open source span `[source_start, source_start + source_duration)` (the `source_duration` the engine already computes). Otherwise it SHALL return a timeline instant `t` in `[start, start + duration)`. For a constant rate `t` SHALL be exactly `start + (s - source_start) / speed`, so that `source_time_at(t)` returns `s`; only when that exact fraction does not fit the engine's `i64` rational (an answer past about 160 hours at a speed with a large numerator, such as 15.999999) SHALL `t` instead be that instant rounded to whole microseconds and kept inside the clip as below, within 1 µs of it, rather than the arithmetic overflowing. For a curved clip `t` SHALL be `start + o`, where `x` solves `consumed(x) * duration = s - source_start` and `o` is `x * duration` rounded to whole microseconds, moved back to the largest whole microsecond below `duration` when the rounding reaches or passes it (`duration` need not be a whole number of microseconds); `t` is then within 1 µs of the exact instant, and `source_time_at(t)` is within `(v + 0.5)` µs of `s`, where `v` is the fastest speed on the curve.

The solution `x` is unique because `consumed` strictly increases: the speed at each point of a curve is held to at least 0.0625, a straight segment interpolates between its end speeds, and a smooth segment is limited (Fritsch–Carlson) so that it stays between them.

`timeline.mapSourceTime`, MCP `captions_add` and GUI transcription SHALL convert source instants to timeline instants through this function.

Evidence: concat-core/src/timeline.rs:334-381, concat-core/src/timeline.rs:404-417, concat-core/src/retime.rs:230-254

#### Scenario: Constant-rate clip

- **WHEN** a clip starts at 2 s with `source_start` 10, speed 2 and duration 3, and the source instant asked is 14 s
- **THEN** the timeline instant is 4 s

#### Scenario: Curved clip round trip

- **WHEN** a source instant inside a curved clip's source span is mapped to the timeline and back with `source_time_at`
- **THEN** the timeline instant lies in `[start, start + duration)`, and the source instant returned is within `(v + 0.5)` µs of the one asked, `v` being the fastest speed on the clip's curve

#### Scenario: Last microsecond of a curved clip's source span

- **WHEN** a clip with start 0, `source_start` 0, duration 2 and a straight curve from speed 1 to speed 3 is asked source 3.999999 s, whose exact instant is about 1.9999997 s
- **THEN** the timeline instant is 1.999999 s, because rounding to 2 s would reach the clip's end

#### Scenario: Clip length off the microsecond grid

- **WHEN** a clip with start 0, `source_start` 0, duration 62/30 s (a frame-grid length) and a straight curve from speed 1 to speed 16 is asked source 17.566666 s, whose exact offset 2.066666625 s rounds to 2.066667 s, past the clip's end at 2.0666667 s
- **THEN** the timeline instant is 2.066666 s, inside the clip

#### Scenario: Held clip

- **WHEN** a held clip with start 4, `source_start` 10 and duration 1, which shows source 10 s throughout, is asked source 10 s
- **THEN** the map returns none, since every instant of the clip shows that frame

#### Scenario: Source outside the clip

- **WHEN** the source instant is before `source_start`, or equals or passes `source_start + source_duration`
- **THEN** the map returns none

##### Example: inverse map

| Clip | Source instant | Timeline instant |
| ---- | -------------- | ---------------- |
| start 2, `source_start` 10, speed 2, duration 3 | 10 | 2 |
| same | 14 | 4 |
| same | 15.9 | 4.95 |
| same | 16 | none (end of the source span) |
| same | 9.9 | none |
| start 0, `source_start` 0, duration 2, curve (0, 1) to (1, 3) straight | 1.5 | 1.0 |
| same | 0.5 | 0.414214 |
| same | 3.999999 | 1.999999 (rounding would reach the end, 2) |
| same | 4 | none (source span is `consumed(1) * 2` = 4) |
| start 0, `source_start` 0, duration 62/30, curve (0, 1) to (1, 16) straight | 17.566666 | 2.066666 (rounding gives 2.066667, past the end) |

---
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

---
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

---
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

---
### Requirement: GUI transcription places captions through the source-to-timeline map

The GUI SHALL transcribe a clip's sound over the source window starting at `source_start` and lasting the clip's source duration as the engine computes it, receive segments timed in seconds from the window start, and add one batch of caption text clips, skipping empty segments, where a segment from `a` to `b` is placed with the engine's source-to-timeline map of the transcribed clip: it starts at the map of `source_start + a`, and ends at the map of `source_start + b`, or at the clip's end when that instant is at or past the end of the clip's source span; its duration is floored at 0.2 s. A segment whose start is outside the clip's source span SHALL be skipped. Whisper hears only the speech the Silero VAD detects, so the segments arrive already drawn in to it, and a window with no speech yields no captions; when the VAD model is unavailable whisper hears the whole window and its own times are used. API and MCP callers SHALL transcribe a media item through the transcription capability, which returns segments in `sourceTime` seconds and adds no captions; they place the segments with MCP `captions_add` (captions in source seconds) or `timeline.mapSourceTime`, and no API, MCP or server method both transcribes and adds captions in one step.

Evidence: concat/src/panes/captions.rs:250-261, concat/src/panes/captions.rs:558-570, concat/src/panes/captions.rs:878-887, concat-api/src/transcription.rs:574-591, concat-mcp/src/tools.rs:600-639

#### Scenario: Transcribing a speed-2 clip

- **WHEN** a clip at timeline 10 s with `source_start` 0, duration 5 and speed 2 yields a segment from 4 s to 6 s of its source window
- **THEN** the caption is placed at timeline 12 s for 1 s

#### Scenario: Transcribing a curved clip

- **WHEN** a clip at timeline 10 s with `source_start` 0, duration 2 and a straight curve from speed 1 to speed 3 yields a segment starting 1.5 s into its source window
- **THEN** the caption starts at timeline 11.0 s, within one frame, where dividing by the curve mean 2 would have put it at 10.75 s

---
### Requirement: GUI reads the source time under the playhead through the engine map

The GUI SHALL read the source instant of a picture clip under the playhead for video-frame consumers — recording a `cutout-matte` brush correction, checking the `cutout-matte` empty-matte hint, inverse-warping a stabilized brush stroke, reading the original frame for Enhance preview, picking stage colours, and holding a Freeze frame (`freeze_still`) — through `concat_project::source_map::video_source_at(clip, playhead, timeline_frame_rate)` using the active timeline's `VideoSettings::frame_rate()`, so the sampled frame matches preview and video export frame-for-frame even when the clip's timing is off the output frame grid. The queried playhead instant is held to the clip: before the quantised clip start it reads the quantised `source_start`, and at or after its quantised end it reads `source_start + source_duration`. Meanwhile, GUI audio consumers (timeline waveform `wave_source_of` and GUI transcription window placement) SHALL continue using microsecond `engine_clip`.

#### Scenario: Curved clip under the playhead

- **WHEN** the playhead is at 1 s into a frame-aligned clip (`start=0`, `source_start=0`, `duration=2`, straight curve from speed 1 to 3) on a 30 fps timeline
- **THEN** the source instant read via `video_source_at` is 1.5 s (matching export and differing from constant-rate 2.0 s)

#### Scenario: Freezing an off-grid clip matches the video output frame

- **WHEN** Freeze frame (`freeze_still`) is triggered on off-grid 30 fps clips (`constant 2×` at `start=2.01, duration=1.01, t=2.5` and `curve 16→0.1` at `start=0, duration=1.01, t=29/30`)
- **THEN** Freeze frame selects the exact exported video source instant (`1.0 s` → cache key suffix `-1000.jpg` for constant 2×, and source frame 2411 for `16→0.1`) while `wave_source_of` on off-grid clips continues using microsecond `engine_clip`

#### Scenario: Playhead past the clip's end

- **WHEN** the playhead is before the clip's start or at or past a clip's end
- **THEN** the source instant read clamps to quantised `source_start` before start and `source_start + source_duration` at or after end


<!-- @trace
source: video-grid-time-mapping
updated: 2026-11-24
code:
  - src/crates/concat-export/src/resolve.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat/src/studio.rs
  - src/crates/concat/src/studio/keyframes.rs
  - src/crates/concat/src/studio/menus.rs
-->

---
### Requirement: Version advertises source time mapping

The system SHALL list the capability `source-time` in the `version` reply (MCP `concat_version`) of every build that answers `timeline.mapSourceTime`. When the MCP server goes through a Concat window whose `version` lacks `source-time`, `timeline_map_source` and a `captions_add` call with any source-timed entry SHALL fail with `Invalid`, whose message says the window is an older build without `source-time` and suggests updating Concat (and, for `captions_add`, giving timeline seconds instead), and no mapping or edit request SHALL be sent to the window; a `captions_add` call with timeline-timed entries only SHALL work as before.

Evidence: concat-api/src/lib.rs:90-97, concat-mcp/src/backend.rs:62-64, concat-mcp/src/tools.rs:103-112, concat-mcp/src/tools.rs:1178-1180, concat-mcp/src/tools.rs:1300-1302

#### Scenario: Checking before mapping

- **WHEN** a caller asks `version` of a build with this change
- **THEN** `capabilities` contains `"source-time"`

#### Scenario: Older window

- **WHEN** the MCP server goes through a window without `source-time` and an agent sends `captions_add` with a `sourceStart` entry
- **THEN** the call fails with `Invalid` naming `source-time` and saying the window is older, and no caption is added

---
### Requirement: Dual-domain timing contract: microsecond project and audio map versus video output frame grid

The system SHALL maintain a dual-domain timing contract between microsecond project/audio mapping and output frame-grid video evaluation. `concat_project::source_map::engine_clip`, `map_source_times`, `map_source_span`, `linked_retime`, audio piece generation (`audio_pieces`), GUI waveform rendering, and transcription placement SHALL continue evaluating clip `start`, `duration`, and `source_start` with microsecond/raw timing precision. In parallel, `concat_project::source_map` SHALL expose single-source video frame-grid helpers (`quantise_video_time`, `quantise_video_time_at`, `video_engine_clip`, and `video_source_at`) backed by `VideoSettings::frame_rate()`, which round `start`, `duration`, and `source_start` individually onto the active timeline's output `FrameRate` grid (and quantise the queried timeline instant to the nearest output frame boundary), matching `concat_export::resolve::build_timeline` and `preview_frame`. Export's `resolve::quantise` and `resolve::quantise_at` SHALL delegate directly to `concat_project::source_map` without duplicate arithmetic, and non-finite, negative, or out-of-range inputs SHALL clamp cleanly without panicking.

#### Scenario: Shared video frame-grid quantisation matches export and resists non-finite inputs

- **WHEN** `quantise_video_time` and `quantise_video_time_at` are queried for valid positive times alongside `NaN`, `-1.0`, `+inf`, and `1e300` at 30 fps and 30000/1001 NTSC rates
- **THEN** `concat_export::resolve::quantise` and `quantise_at` delegate identically to `concat_project::source_map`, and non-finite or out-of-range inputs return clamped non-panicking `Rational` values without overflow

#### Scenario: Off-grid clips match video export frames through video_engine_clip and video_source_at

- **WHEN** off-grid or speed-ramped video clips are queried through `video_source_at` at a 30 fps timeline frame instant and flattened/planned through `build_timeline` + `plan_frame` at `quantise(at, rate)`
- **THEN** `video_source_at` produces the exact same `sourceTime` as export/preview planning (including 0-frame tiny durations clamping cleanly to `source_start` and `ClipKind::Image` clips staying unsped)

##### Example: Empirical off-grid 30 fps cases from concat-egy.3.15

| Case | Clip parameters | Queried `timelineTime` | `video_source_at` (30 fps) | 300 fps source frame ID (`floor(src * 300)`) | Microsecond `engine_clip` ID |
| --- | --- | --- | --- | --- | --- |
| Constant 2× off-grid | `start=2.01`, `duration=1.01`, `source_start=0`, `speed=2` | `2.5` s | `1.0` s | `300` | `294` |
| Linear curve `1→3` off-grid | `start=0`, `duration=1.01`, `source_start=0`, curve `(0,1)→(1,3)` | `29/30` s | `1.901111` s | `570` | `567` |
| Linear curve `16→0.1` off-grid | `start=0`, `duration=1.01`, `source_start=0`, curve `(0,16)→(1,0.1)` | `29/30` s | `8.037833` s | `2411` | `2433` |
| In-point `0.01` off-grid | `start=0`, `duration=1.0`, `source_start=0.01`, `speed=1` | `0.5` s | `0.5` s | `150` | `153` |
| Aligned controls (`start=2`, `dur=1`) | aligned to 30 fps grid | `2.5` s / `29/30` s | matches both models | exact parity | identical |

#### Scenario: Audio, editing and source-to-timeline API paths stay on microsecond timing

- **WHEN** an off-grid split or speed-ramped clip is evaluated by `engine_clip`, `map_source_times`, `map_source_span`, `linked_retime`, and export `audio_pieces`
- **THEN** `audio_pieces` retains unquantised `f64` clip/piece timing and the microsecond map preserves exact cross-split `run` continuity and inverse mapping behavior

## Known Gaps

- concat-egy.3.11 — `captions_add` in source seconds ends a caption at the end of the clip its `sourceStart` is in, even when the next clip on the lane continues the same footage with no visible cut, so a sentence across a plain split stops at the split. Because the project rounds each clip's `start`, `duration` and `source_start` to whole microseconds on their own, a split at an instant off the microsecond grid, at a speed other than 1, can also leave a 1 µs gap between the two source spans (a `sourceStart` there has no hit and the call fails with `NotFound`) or a 1 µs overlap (both clips hit) (concat-mcp/src/captions.rs:282, concat-project/src/source_map.rs:31-40).
- concat-egy.3.12 — While a head trim is dragged in the GUI, the live echo computes the new source start as `source_start + delta * speed` and the leftward limit as `start - source_start / speed`, with `speed` the curve mean on a curved clip, so the dragged picture differs slightly from the result once released, which the command computes on the curve (concat/src/studio/gestures.rs:196, concat/src/studio/gestures.rs:205).
- concat-egy.3.13 — The GUI timeline's waveform adds the timeline seconds within the clip straight to `source_start`, without the speed, so it draws the wrong stretch of sound at any speed but 1; the filmstrip picks its frames over a linear `duration * speed` window, the curve mean on a curved clip (concat/src/studio/bin.rs:363, concat/src/studio/bin.rs:382, concat/src/studio/bin.rs:436, concat/src/studio/bin.rs:478).
- concat-egy.3.14 — For the held outgoing stand-in of a transition clip whose file has no footage past the cut, `last_frame_held` rebuilds the clip's curve with `SpeedCurve::new` from its points alone, dropping a smooth curve's slopes, so the held frame can differ from the frame the clip ends on (concat-export/src/lib.rs:885, concat-export/src/lib.rs:889).

<!-- @trace
source: video-grid-time-mapping
updated: 2026-11-24
code:
  - src/crates/concat-export/src/resolve.rs
  - src/crates/concat-project/src/model.rs
  - src/crates/concat-project/src/source_map.rs
  - src/crates/concat/src/studio.rs
  - src/crates/concat/src/studio/keyframes.rs
  - src/crates/concat/src/studio/menus.rs
-->