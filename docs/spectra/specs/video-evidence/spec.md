# video-evidence Specification

## Purpose

The video-evidence capability indexes what a viewer could see and hear in one version of a video, so later diagnostics point back to a concrete position instead of guessing from a transcript. It keeps sampling gaps, visibility, and independent editorial signals separate, and it delegates every time and geometry conversion to the existing engine maps.

## Requirements

### Requirement: The evidence index is bound to one version and an explicit tick range

The index SHALL be created for one version and an expected tick count, and it SHALL describe the half-open tick range `0..expected`. A tick that was not sampled SHALL stay outside every span and SHALL NOT be reported as static, waiting, or invalid content. Spans SHALL be stored in ascending order without overlap; simultaneous signals belong to the same observation window. Each occurrence SHALL have a nonblank identifier and match the index version. Invalid observations, inconsistent channel counts, and incompatible merge extents SHALL be rejected atomically.

#### Scenario: Consecutive sampled spans complete the index

- **WHEN** spans cover `[0,3)` and `[3,5)` for version 7 with `expected = 5`, and every span carries a known speech value
- **THEN** `is_complete()` returns true and `coverage_gaps()` returns an empty list

#### Scenario: A gap stays unknown

- **WHEN** spans cover only `[0,2)` and `[4,6)` with `expected = 6`
- **THEN** `is_complete()` returns false and `coverage_gaps()` returns `[[2,4)]`

##### Example: gap boundaries

| expected | sampled spans | gaps | complete |
| --- | --- | --- | --- |
| 6 | [0,2), [4,6) | [2,4) | false |
| 4 | [0,4) | none | true |
| 4 | [0,4) with one unknown speech span | none | false |

#### Scenario: Overlapping or out-of-range spans are refused

- **WHEN** a span `[3,6)` is pushed after `[0,4)`, or a span `[2,5)` is pushed for `expected = 4`
- **THEN** the push returns `Overlap` or `OutOfRange` and the index keeps its earlier spans

#### Scenario: A different version is never merged

- **WHEN** an index for version 7 is merged into an index for version 8
- **THEN** the merge returns `VersionMismatch { expected: 8, found: 7 }` and both indexes keep their spans

#### Scenario: Invalid observation does not poison coverage

- **WHEN** a caller supplies a foreign version, a blank occurrence, nonfinite or reversed time bounds, inconsistent channel counts or a different merge extent
- **THEN** the index refuses the operation without changing coverage or existing observations


<!-- @trace
source: video-evidence-index
updated: 2026-12-17
code:
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/video_evidence.rs
-->

---
### Requirement: Signal flags are kept independently

Each span SHALL carry its own speech activity, running, action, reading, consent, first result, and sensitive flags. The summary SHALL keep a flag when any span sets it, even when coverage is incomplete or a later span clears it. The summary's running flag SHALL be true only when the index is complete and every span is running. A span with an unknown speech value SHALL be stored, SHALL make the index incomplete, and SHALL NOT count as silence or as speech.

The index SHALL retain per-channel speech, weak transients, deliberate pauses, visual updates, transcript references and visible UI regions with their version and occurrence, without platform counters. Missing channels or any unknown channel SHALL prevent complete coverage without erasing positive observations.

#### Scenario: A late result coexists with a channel gap

- **WHEN** an update and a deliberate pause coincide with repeated UI references, transcript references, a weak transient and channel values true and unknown
- **THEN** the original references, positions and all positive signals survive, speech activity is true and coverage is incomplete
- **AND** a weak transient alone with known silent channels does not imply speech

#### Scenario: A temporary consent survives withdrawal

- **WHEN** only the first span sets consent and a later span clears consent
- **THEN** the summary reports consent true

#### Scenario: A first result survives a later normal screen

- **WHEN** one span sets first result and the following spans do not
- **THEN** the summary reports first result true

#### Scenario: A silent action is kept without speech

- **WHEN** a span has speech `Some(false)` and action true
- **THEN** the summary reports action true and speech activity false

#### Scenario: Running needs complete coverage

- **WHEN** every span is running but a gap exists
- **THEN** the summary reports running false and complete false

#### Scenario: Missing speech is unknown, not silence

- **WHEN** one span has speech `None` and the rest have `Some(false)`
- **THEN** the index is incomplete and speech activity is false

#### Scenario: A sensitive position is marked and kept

- **WHEN** one span marks sensitive and a later span does not
- **THEN** the summary reports sensitive true


<!-- @trace
source: video-evidence-index
updated: 2026-12-17
code:
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/video_evidence.rs
-->

---
### Requirement: Visibility is classified through the existing maps

The index SHALL classify each span as visible, occluded, cropped, or unknown from the existing source map and mask rectangle results. It SHALL NOT compute time or geometry itself. When the source has no timeline answer, the span SHALL be unknown. When the mask rectangle conversion returns no rectangle, the span SHALL be cropped. An occluded or cropped span SHALL keep its signal flags. Retiming SHALL be recorded independently of visibility. A speed curve SHALL NOT change the mapping path and SHALL NOT be judged as faster or slower.

#### Scenario: Occlusion keeps the flags

- **WHEN** an upper layer covers the span and the span sets action
- **THEN** visibility is occluded and the summary still reports action true

#### Scenario: Explicit crop removes a target on 4:3 media

- **WHEN** a 1440x1080 source in a 1920x1080 output loses the left quarter to a crop and the target is [0,0,100,100] in media-source pixels
- **THEN** the visibility classifier returns cropped, while that target is visible without the crop or occlusion, even under retiming

#### Scenario: A curved speed change maps both ways

- **WHEN** a clip has a non-constant speed curve and a source time is mapped to timeline time and back
- **THEN** the round trip returns the original source time within the engine's microsecond rounding

#### Scenario: A held clip has no source-to-timeline answer

- **WHEN** the source-to-timeline map returns no answer for a held clip
- **THEN** visibility is unknown


<!-- @trace
source: video-evidence-index
updated: 2026-12-17
code:
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/video_evidence.rs
-->

---
### Requirement: One source reports every position

When the same media plays at several timeline positions, the index SHALL keep one entry per position and SHALL NOT merge them into a single range. The position query SHALL return every stored timeline position in ascending order.

#### Scenario: Reused source reports each position

- **WHEN** media `a.mp4` appears at `[2.0,4.0)` and `[10.0,11.5)`
- **THEN** the position query for `a.mp4` returns both ranges in that order


<!-- @trace
source: video-evidence-index
updated: 2026-12-17
code:
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/video_evidence.rs
-->

---
### Requirement: The index only consumes observations

The index SHALL accept already-observed spans. It SHALL NOT run OCR, voice activity detection, a model, or a speed decision. Summary flags SHALL equal the union of the input flags, except for running, which also depends on completeness.

#### Scenario: Flags are not inferred from each other

- **WHEN** a span sets action and leaves reading clear
- **THEN** the summary reports action true and reading false

<!-- @trace
source: video-evidence-index
updated: 2026-12-17
code:
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/video_evidence.rs
-->