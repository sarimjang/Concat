## Purpose

`ocr-redaction` finds keywords on a media item's pictures with on-device OCR, turns each match into a region by caller-given rules, merges the matches into `sourceTime` spans that leave no gap between samples, writes the spans as effect layers with a rectangle `layer-mask`, and reports where a redaction could have been missed.

## ADDED Requirements

### Requirement: OCR job over a media item by source time

The API SHALL offer `ocr.start` taking `path` (an open project folder), `mediaId` (a video item of that project's bin), `rules` (one or more keyword rules), and optional `start` (default 0), `end` (default the media's length), `every` (default 0.5, at least 0.04), `iou` (default 0.3) and `bridge` (default 2), all times `sourceTime` seconds. It SHALL start one background job and reply `{job, mediaId, start, end, every, samples}`, where sample k is at `start + k × every` rounded to the microsecond, for every k whose time is before `end`, and each sample is the picture on screen at its time (as `media.frames` defines it). While a job runs, another `ocr.start` SHALL be refused as `busy`. `ocr.status {job?, from?}` SHALL report `state` as one of `fetching`, `running`, `finished`, `failed` or `cancelled`, with `done` of `samples` while running, and when finished the spans from index `from` (default 0), at most 200, with `next` when more remain, and the report. `ocr.cancel {job?}` SHALL stop the job, which then reports `cancelled`. The job SHALL NOT change the project document, its undo history or its unsaved state, and SHALL write no frame files. No frame, picture or text SHALL leave the machine.

#### Scenario: A job runs to the end

- **WHEN** a caller starts `ocr.start` with one rule on a 10-second video and polls `ocr.status`
- **THEN** the state goes from `running` to `finished`, `samples` is 20 for the default `every`, and the project document is unchanged

#### Scenario: Only one job at a time

- **WHEN** a caller starts a second job while one is running
- **THEN** the second start is refused with code `busy` and the first job continues

#### Scenario: Refusals

- **WHEN** a caller starts with no rules, a rule with no keywords, `every` below 0.04, `start` not before `end`, `end` past the media's length, or a `mediaId` not in the bin
- **THEN** the start is refused with a sentence naming the field, and no job is created

---
### Requirement: Recognition models are fetched once and checked

The OCR models SHALL be the PaddlePaddle PP-OCRv5 mobile detection and mobile recognition ONNX models and the recognition dictionary, each named with a fixed upstream URL, byte size and sha256, stored under `<data>/ocr-models/`. A job whose models are missing SHALL first fetch them, reporting `state: fetching` with bytes received; a file whose sha256 does not match SHALL be deleted and the job SHALL fail saying so. A dictionary whose entry count plus two differs from the recognition model's class count SHALL fail the job. Inference SHALL run in-process through ONNX Runtime on the CPU.

#### Scenario: A corrupted model is refused

- **WHEN** the recognition model file on disk has a different sha256 than its table entry
- **THEN** the fetch deletes it and the job ends `failed` with an error naming the file

---
### Requirement: Keyword rules are data

Each rule SHALL have an `id`, `keywords` (one or more spellings of one keyword, each at least two characters), optional `minScore` (default 0.05), optional `region`, optional `anchors` and optional `hold` (seconds, 0 to 600, default 30). Each anchor SHALL have `keywords` checked as the rule's, optional `minScore` and `region` as the rule's, and optional `opens` (default true). A detected text box SHALL match a rule's keyword or one of its anchors when the keyword's score in that box is at least `minScore`. The score SHALL be computed from the recognition model's per-step class probabilities: the best alignment of the keyword as a substring of the box's sequence, scored as the geometric mean of each keyword character's probability along it, with a step between two keyword characters that is neither blank nor the earlier character lowering the score. Spellings of equal length SHALL be merged position by position into sets of characters, so a box mixing them matches; spellings of different lengths SHALL be scored separately and the highest kept. A score is in 0..=1.

#### Scenario: Traditional keyword read as simplified

- **WHEN** a rule has `keywords: ["已釘選", "已钉选"]` and a box's recognition reads `已钉選`
- **THEN** the box matches the rule

#### Scenario: Unrelated text does not match

- **WHEN** a box reads `Pull Request`
- **THEN** its score for that rule is below 0.01

#### Scenario: Default hold

- **WHEN** a rule gives no `hold`
- **THEN** its `hold` is 30 seconds

---
### Requirement: Anchors keep a span while its keyword is gone

A rule's own keyword and region SHALL be its first anchor, and each entry of `anchors` a further one, its region taken from its own text box. On a sample, the regions of one rule's matches, through any of its anchors, that overlap by `iou` SHALL be one match whose region is their union, joining or opening a span as one match does. An anchor with `opens: false` SHALL join an open span of its rule and SHALL NOT open one. While a span goes on through matches without an anchor that matched it earlier, `review` SHALL carry an `anchorLost` entry from the first such match to the last (folded while they are at most `bridge` plus one and a half `every` apart) whose `missing` names those anchors by their first spelling.

##### Example: A heading covered while the footer stays

- **GIVEN** `every` 0.5, a rule whose keyword is a sidebar heading and whose anchor is its footer, both regions reaching the list, the heading seen from 0 to 4.5 s and the footer from 0 to 19.5 s
- **WHEN** the matches merge
- **THEN** there is one span, 0–20 s, and `review` has `anchorLost` from 5.0 to 19.5 s with `missing` the heading's spelling

#### Scenario: An anchor that does not open

- **WHEN** an anchor with `opens: false` is seen from 0 s and the rule's keyword first at 10 s
- **THEN** the span starts at 9.5 s

---
### Requirement: A match becomes a region by the rule's edges

A rule's `region` SHALL have `left`, `top`, `right` and `bottom`, each a number of `media-source` px added to the matched text box's same edge, or the string `"frame"` for the frame's edge on that side; an omitted edge SHALL be 0. The region SHALL be clamped to the frame. Without `region`, the region SHALL be the text box.

##### Example: Edges

| Text box | region | Result |
| --- | --- | --- |
| (596, 391)–(650, 421) | `{left: -150, top: -100, right: 300, bottom: 530}` | (446, 291)–(950, 951) |
| (534, 157)–(662, 185) | `{left: -33, top: "frame", right: 1314, bottom: 818}` on 1920×1080 | (501, 0)–(1920, 1003) |

#### Scenario: No region is the text box

- **WHEN** a rule has no `region` and matches a box (10, 20)–(110, 50)
- **THEN** the region is (10, 20)–(110, 50)

---
### Requirement: Matches merge into source-time spans that leave no gap

For each rule, matches SHALL be taken in sample order; a match SHALL join an open span of that rule when the intersection over union of its region and the span's last region is at least `iou` and its time is at most `bridge` seconds after the span's last match, and otherwise open a new span. A span's `rect` SHALL be the union of its regions. A span SHALL start at the sample before its first match (or `start`) and end at the sample after its last match (or `end`). Two spans of one rule whose matches are consecutive samples therefore overlap, and every sample of a match lies inside its span. Each span SHALL carry `id`, `rule`, `sourceStart`, `sourceEnd`, `rect`, `hits`, `samples`, `minScore`, `meanScore` and `bridged` (the unmatched stretches it was joined across).

##### Example: A moving box splits with overlap

- **GIVEN** `every` 0.5 and matches of one rule at 1.0, 1.5 and 2.0 s with region A, then at 2.5 and 3.0 s with region B whose IoU with A is 0.1
- **WHEN** the matches merge
- **THEN** span 1 is 0.5–2.5 s with rect A, span 2 is 2.0–3.5 s with rect B, and they overlap on 2.0–2.5 s

#### Scenario: A one-sample flicker is bridged

- **WHEN** a rule matches at every sample from 10 to 20 s except 15.0 s, with `bridge` 2
- **THEN** there is one span and its `bridged` lists 15.0 s

---
### Requirement: A span is kept without a match while its text stays

On a sample with no match for an open span, the span SHALL go on as `persisted` when at least three text boxes of its latest match (those whose centre is inside that match's region) have a box on this sample with intersection over union at least 0.5. Otherwise, when the rule's `hold` is above 0, it SHALL go on as `held` when at least one text box is inside the region of its latest match and the sample is at most `hold` seconds after that match. When a span opens, it SHALL begin at the earliest of the samples just before its first match that each have a text box inside the region and are at most `hold` seconds before it. Persisted and held samples SHALL be listed in the span's `persisted` and `held` and in `review` as `persisted` and `held` entries. After the last sample a span is kept for, and before the first, the samples that run on with text inside its last region, up to 600 s from the span, SHALL be reported as one `textRemains` entry from `at` to `to` with the box count on the sample next to the span.

##### Example: A heading scrolls away while its list stays

- **GIVEN** `every` 0.5, a rule with `hold` 10 whose heading matches only at 30.0 s, and a text box inside its region at every sample from 0 to 59.5 s
- **WHEN** the matches merge
- **THEN** the span is 19.5–40.5 s, its `held` lists 20.0–29.5 s and 30.5–40.0 s, and `review` has `textRemains` from 0 to 19.5 s and from 40.5 to 59.5 s

#### Scenario: No hold

- **WHEN** the same rule has `hold` 0
- **THEN** the span is 29.5–30.5 s and `review` has `textRemains` from 0 to 29.5 s and from 30.5 to 59.5 s

#### Scenario: Rows left standing

- **WHEN** a heading is covered while three rows of its list stay where they were, and the rows move 25 s later
- **THEN** the span is `persisted` over those 25 s and `textRemains` follows the moved rows

---
### Requirement: The coverage report names where to look

A finished job's `report` SHALL carry `every`, `samples`, `start`, `end`, `edgeUncertainty` (equal to `every`), the number of boxes `recognized` and `reused`, per rule its `hits` and `spans`, and `review`, ordered by time, of these kinds: `anchorLost`, `persisted`, `textRemains` (as above), `nearMiss` (a box scoring at least 0.01 and below the rule's `minScore`), `bridged`, `held`, `lowScore` (a match in a span scoring below twice `minScore`), `neverMatched` (a rule with no match) and `decodeFailed` (a sample that could not be decoded). `review` SHALL hold at most 1,000 entries and say `reviewTruncated` with the total when more were found.

#### Scenario: Keyword gone, text remains

- **WHEN** a keyword's span ends because the keyword left the screen but other text stays inside its last region at the next sample
- **THEN** `review` has a `textRemains` entry from that sample's time naming the span

#### Scenario: No match at all

- **WHEN** no box matches any rule
- **THEN** `spans` is empty and `review` has a `neverMatched` entry for every rule

---
### Requirement: Redaction spans become masked layers through the engine's maps

The edit command `addRedactionLayers {mediaId, spans[{sourceStart, sourceEnd, rect}], effectId?, params?, name?}` SHALL, for every span and every `Video` clip on the active timeline that plays `mediaId` (the same clips `timeline.mapSourceTime` answers with) on a visible lane, intersect the span with the source range the clip plays, map the intersection's ends to `timelineTime` through the engine's `Clip::timeline_time_of` (the clip's own start or end where the intersection reaches it), map `rect` (`media-source` px) through the clip's crop, flips, fitted picture and placement to an `output-frame` px box (the bounding box when the clip is turned) clamped to the frame, and add one `Layer` clip over that time with `effectId` (default `concat.pixelate`) and `params`, whose `layer-mask` is that box as `setClipMaskRect` lays an `output-frame` px box on a layer. The layers SHALL go on new lanes above every existing lane, none overlapping another on its lane. A span with no playing clip, a clip on a hidden lane, and a box wholly cropped away or off the frame SHALL add nothing for that pair. The whole command SHALL be one undo step. Every layer it adds SHALL carry a mask that is not empty.

#### Scenario: Footage cut in two

- **WHEN** a span covers source 10–30 s of a media item and the timeline plays source 5–15 s at timeline 0 and source 25–40 s at timeline 20
- **THEN** two layers are added, at timeline 5–10 s and at timeline 20–25 s

#### Scenario: Footage played at double speed

- **WHEN** a span covers source 10–20 s and the one clip plays source 0–60 s from timeline 100 at speed 2
- **THEN** the layer is at timeline 105–110 s

#### Scenario: Scaled, moved, cropped and flipped footage

- **WHEN** the clip has a crop, a horizontal flip, scale 0.5 and an offset
- **THEN** the layer's mask, rendered, covers the box's pixels of the footage where they land on the output frame and leaves the rest of the frame unchanged

#### Scenario: Undo returns the project

- **WHEN** `addRedactionLayers` adds layers and the caller undoes once
- **THEN** the project document equals the one before the command, field for field

---
### Requirement: addRedactionLayers refusals

`addRedactionLayers` SHALL be refused, changing nothing, when `spans` is empty, `mediaId` is not in the bin, a span has `sourceStart` not before `sourceEnd` or a negative time, a `rect` does not have `x0 < x1` and `y0 < y1`, `effectId` is empty, or a clip a span reaches has keys on its placement, is stabilized, or is stretched and turned off a right angle. Each refusal SHALL be a sentence naming what to change.

#### Scenario: Nothing found writes nothing

- **WHEN** a caller sends `addRedactionLayers` with an empty `spans`
- **THEN** the command is refused, no layer is added and the undo history is unchanged

#### Scenario: Keyed placement is refused

- **WHEN** a span reaches a clip whose scale has keys
- **THEN** the command is refused naming that clip, and no layer is added

##### Example: Which clips refuse

| Clip the span reaches | Result |
| --- | --- |
| `scale` keyed at two times | refused, naming the clip; no layer |
| stabilized | refused, naming the clip; no layer |
| stretched and turned 30° | refused, naming the clip; no layer |
| scaled 0.5, moved, cropped and flipped, no keys | one layer over the box where it lands |
| on a hidden lane | nothing added for that clip |

---
### Requirement: MCP ocr_redaction tool

The MCP server SHALL offer a tool `ocr_redaction` that starts a job when given `path`, `mediaId` and `rules` (with the optional `start`, `end`, `every`, `iou`, `bridge`), keeps waiting on a job when given `job`, and cancels it when given `job` and `cancel: true`, each call waiting up to `timeoutSeconds` (default 60, at most 600) and answering the job's current status. `version` SHALL list the capability `ocr-redaction`. Through a window whose `version` lacks it, or which answers ``unknown variant `ocr.start` ``, the tool SHALL say the window is an older build and to update Concat, before sending anything else. The MCP `tools/list` SHALL stay under 150,000 bytes in total.

#### Scenario: An older window

- **WHEN** the tool is called through a window whose `version` capabilities lack `ocr-redaction`
- **THEN** it answers that the window is an older build and to update Concat, without starting a job
