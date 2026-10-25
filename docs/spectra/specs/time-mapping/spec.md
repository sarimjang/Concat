# time-mapping Specification

## Purpose

As-is baseline of how timeline time and source-media time map onto each other, and of how captions (subtitles) are modelled and placed: the engine's timeline-to-source map and its inverse, the source-to-timeline map; `timeline.mapSourceTime` and its MCP tool `timeline_map_source`, which find every place a media item's source instant plays on a timeline; the caption data model; MCP `captions_add` in timeline or source seconds; GUI transcription placement and the GUI's reads of the source under the playhead; and SRT import/export. Describes current code, not intended behaviour.

## Requirements

### Requirement: Timeline-to-source map is defined once in the engine

The engine and the renderer SHALL convert a timeline instant to a source instant through the engine's `Clip::source_time_at(time)` (the GUI playhead helper is the one known bypass; see "GUI playhead-to-source helper uses the constant rate"), which returns none when `time` is outside the clip's half-open span `[start, start + duration)`; for a held clip returns `source_start`; for a clip with a speed curve returns `source_start + consumed((time - start) / duration) * duration`, where `consumed` is the area under the curve up to that fraction; and otherwise returns the affine `source_start + (time - start) * speed`. The renderer's frame plan SHALL use this map to pick source frames.

Evidence: concat-core/src/timeline.rs:306, concat-core/src/timeline.rs:307, concat-core/src/timeline.rs:310, concat-core/src/timeline.rs:319, concat-core/src/timeline.rs:322, concat-core/src/time.rs:456, concat-core/src/retime.rs:200, concat-render/src/plan.rs:805

#### Scenario: Constant-rate clip

- **WHEN** a clip starts at 2 s with `source_start` 10 and speed 2, and the time asked is 4 s
- **THEN** the source time is 14 s

#### Scenario: Instant at the clip's end

- **WHEN** the time asked equals `start + duration`
- **THEN** the map returns none (the end is exclusive)

### Requirement: Source consumed by a clip

The system SHALL compute how much source a clip consumes as `duration * speed` for a constant rate, or `curve.mean() * duration` for a curved clip, where the curve mean is `consumed(1.0)` floored at the curve's minimum speed.

Evidence: concat-core/src/timeline.rs:329, concat-core/src/retime.rs:222

#### Scenario: Curved clip

- **WHEN** a clip has a speed curve
- **THEN** its source duration is the curve mean times its timeline duration

### Requirement: Project clips reach the engine map via export flattening

The system SHALL carry a project clip's `source_start`, `speed` and `speed_curve` (as `(at, speed)` pairs, plus slopes for a smooth curve) into the export clip that the engine maps. A project clip has no `hold` field; the engine's `hold` flag SHALL only be set by the export step that builds a held last frame for a transition pre-roll.

Evidence: concat-export/src/flatten.rs:113, concat-export/src/flatten.rs:120, concat-export/src/flatten.rs:122, concat-export/src/lib.rs:200, concat-export/src/lib.rs:945, concat-export/src/lib.rs:1011

#### Scenario: Freeze of a transition pre-roll

- **WHEN** a transition needs footage before an outgoing clip's end that the project does not have
- **THEN** export adds a clip with `hold = true` that maps every instant to its `source_start`

### Requirement: GUI playhead-to-source helper uses the constant rate

The GUI SHALL compute the source instant of a clip under the playhead as `source_start + clamp(playhead - start, 0, duration) * speed`, using the clip's `speed` (the curve mean for a curved clip) rather than the engine map.

Evidence: concat/src/studio.rs:11055, concat/src/studio.rs:11057

#### Scenario: Playhead past the clip's end

- **WHEN** the playhead is after a clip's end
- **THEN** the helper returns `source_start + duration * speed` (held to the clip)

### Requirement: Captions are plain text clips

The system SHALL represent a caption as an ordinary `ClipKind::Text` clip whose only timing is `start` and `duration` on the timeline and whose words are `text.content`; a text clip SHALL have an empty `media_id` and no field linking it to a media item, a source time or another clip. Edits to video clips (trim, split, move, speed, ripple on another lane) SHALL NOT move caption clips except through the same-lane ripple rules that apply to any clip.

Evidence: concat-project/src/model.rs:1771, concat-project/src/model.rs:1781, concat-project/src/model.rs:1784, concat-project/src/model.rs:1891, concat-project/src/model.rs:1907

#### Scenario: Video clip sped up after captions were placed

- **WHEN** captions were placed over a video clip and that clip later receives `setClipSpeed { speed: 2, ripple: true }`
- **THEN** the caption clips keep their timeline `start` and `duration`

### Requirement: Adding a text clip above the picture

The system SHALL apply `AddTextClip { track_id: None, above: true, start, duration, style, offset_y }` by choosing the first free lane above the highest lane occupied over `[start, start + duration)` (minting a new top lane when none is free), placing the clip at the nearest free start on that lane, defaulting `duration` to 4 s, flooring it at `MIN_CLIP_DURATION`, and clamping `offset_y` to ±`MAX_OFFSET`.

Evidence: concat-project/src/commands/mod.rs:349, concat-project/src/commands/mod.rs:35, concat-project/src/commands/clips.rs:122, concat-project/src/commands/clips.rs:140, concat-project/src/commands/clips.rs:145, concat-project/src/commands/clips.rs:893

#### Scenario: Caption over a busy picture lane

- **WHEN** a caption is added with `above: true` where lanes 0 and 1 hold clips over its span
- **THEN** it lands on the first free lane above lane 1, or on a new lane at the top

### Requirement: MCP captions_add places captions in timeline seconds

The system SHALL expose MCP `captions_add { path, captions: [{start, end, text}], style?, offsetY? }` that validates each entry has numeric `start`, `end` and a string `text` with `start >= 0` and `end > start`, rejects unknown top-level fields, defaults `offsetY` to 0.35 and the style to Hanken Grotesk weight 600 size 0.04, and sends one `edit.apply` of a `batch` of `addTextClip { trackId: null, above: true, start, duration: end - start, style, offsetY }` commands (one undo step). `start` and `end` SHALL be interpreted as timeline seconds.

Note: unknown top-level fields are rejected, but extra fields inside a caption entry are ignored (each entry reads only `start`, `end` and `text`; there is no per-entry key check and the item schema has no `additionalProperties: false`), so e.g. a `sourceTime` field has no effect and the caption is placed at `start` (concat-mcp/src/tools.rs:785, concat-mcp/src/tools.rs:790, concat-mcp/src/tools.rs:649).

Evidence: concat-mcp/src/tools.rs:367, concat-mcp/src/tools.rs:758, concat-mcp/src/tools.rs:771, concat-mcp/src/tools.rs:800, concat-mcp/src/tools.rs:808, concat-mcp/src/tools.rs:818

#### Scenario: Invalid caption range

- **WHEN** `captions_add` receives an entry with `end <= start`
- **THEN** the call fails with "invalid arguments" naming the caption index and nothing is applied

### Requirement: GUI transcription places captions with the clip's constant speed

The GUI SHALL transcribe a clip's sound over the source window starting at `source_start` and lasting `duration * speed`, receive segments timed in seconds from the window start, and add one batch of caption text clips at timeline `start = clip.start + segment.start / clip.speed` with `duration = max((segment.end - segment.start) / clip.speed, 0.2)`, skipping empty segments. The segments arrive already drawn in to the speech the Silero VAD detects, falling back to whisper's own times when the VAD model is unavailable. It SHALL use the clip's `speed` (the curve mean for a curved clip), not the speed curve. Transcription SHALL be available only in the GUI; no API, MCP or server method exposes it.

Evidence: concat/src/panes/captions.rs:82, concat/src/panes/captions.rs:492, concat/src/panes/captions.rs:496, concat/src/panes/captions.rs:521, concat/src/panes/captions.rs:211, concat/src/panes/captions.rs:212, concat-speech/src/transcribe.rs:334, concat-speech/src/transcribe.rs:346, concat-speech/src/transcribe.rs:273, concat-speech/src/transcribe.rs:605, concat-speech/src/transcribe.rs:627

#### Scenario: Transcribing a speed-2 clip

- **WHEN** a clip at timeline 10 s with speed 2 yields a segment from 4 s to 6 s of its source window
- **THEN** the caption is placed at timeline 12 s for 1 s

### Requirement: SRT import and export use timeline seconds

The GUI SHALL import a SubRip file by parsing its cues (tolerating BOM, CRLF/CR, missing cue numbers and a dot before milliseconds) and adding one batch of caption text clips at each cue's `start` with `duration = end - start` as timeline seconds, skipping blank cues. It SHALL export SRT from the text clips of the lane of the sole selected text clip, or otherwise of the lane with the most titles, each cue spanning the clip's `start` to `start + duration`, sorted by start. SRT import/export SHALL be GUI-only.

Evidence: concat-project/src/srt.rs:37, concat-project/src/srt.rs:159, concat-project/src/srt.rs:185, concat/src/panes/captions.rs:260, concat/src/panes/captions.rs:342, concat/src/panes/captions.rs:587, concat/src/panes/captions.rs:614, concat/src/panes/captions.rs:740

#### Scenario: Importing an SRT after re-timing video

- **WHEN** an SRT authored against the original footage is imported after the video was trimmed or sped up
- **THEN** cues land at the SRT's own times on the timeline, not at the re-timed positions of the footage

### Requirement: MCP timeline summary exposes clip timing and speed curve

The MCP `timeline_read` summary SHALL report per clip `start`, `duration`, `end`, `sourceStart` (media clips only), `speed` when it differs from 1, and `speedCurve` (the clip's curve points as the document holds them) when the clip has a curve (alongside non-timing fields such as volume, opacity, transform and mask).

Evidence: concat-mcp/src/summary.rs:96, concat-mcp/src/summary.rs:103, concat-mcp/src/summary.rs:112, concat-mcp/src/summary.rs:123, concat-mcp/src/summary.rs:169

#### Scenario: Curved clip in the summary

- **WHEN** an agent reads the timeline summary of a clip with a speed curve
- **THEN** it sees `speedCurve` with every point, `speed` as the curve mean, plus `start`, `duration`, `end` and `sourceStart`

#### Scenario: Constant-rate clip in the summary

- **WHEN** an agent reads the timeline summary of a clip without a speed curve
- **THEN** the clip has no `speedCurve` field

## Known Gaps

- concat-egy.3.11 — `captions_add` in source seconds ends a caption at the end of the clip its `sourceStart` is in, even when the next clip on the lane continues the same footage with no visible cut, so a sentence across a plain split stops at the split. Because the project rounds each clip's `start`, `duration` and `source_start` to whole microseconds on their own, a split at an instant off the microsecond grid, at a speed other than 1, can also leave a 1 µs gap between the two source spans (a `sourceStart` there has no hit and the call fails with `NotFound`) or a 1 µs overlap (both clips hit) (concat-mcp/src/captions.rs:276, concat-project/src/source_map.rs:31-40).
- concat-egy.3.12 — While a head trim is dragged in the GUI, the live echo computes the new source start as `source_start + delta * speed` and the leftward limit as `start - source_start / speed`, with `speed` the curve mean on a curved clip, so the dragged picture differs slightly from the result once released, which the command computes on the curve (concat/src/studio.rs:5230, concat/src/studio.rs:5239).
- concat-egy.3.13 — The GUI timeline's waveform adds the timeline seconds within the clip straight to `source_start`, without the speed, so it draws the wrong stretch of sound at any speed but 1; the filmstrip picks its frames over a linear `duration * speed` window, the curve mean on a curved clip (concat/src/studio.rs:3824, concat/src/studio.rs:3843, concat/src/studio.rs:3897, concat/src/studio.rs:3939).
- concat-egy.3.14 — For a transition's held pre-roll, `last_frame_held` rebuilds the clip's curve with `SpeedCurve::new` from its points alone, dropping a smooth curve's slopes, so the held frame can differ from the frame the clip ends on (concat-export/src/lib.rs:1009, concat-export/src/lib.rs:1015).
- concat-egy.3.15 — The source-to-timeline map, and every read through it (`timeline.mapSourceTime`, `captions_add` in source seconds, GUI transcription placement, the GUI's source under the playhead), takes a clip's `start`, `duration` and `source_start` to the microsecond, while the export rounds each of the three to the frame grid on its own; a speed curve spans the clip's duration, so a rounded duration moves the whole curve. For a clip off the frame grid the time these give can therefore differ from the frame the export shows, and the map can answer for the last stretch of a clip's source that the export does not play (concat-project/src/source_map.rs:31-40, concat-export/src/resolve.rs:290-316).
