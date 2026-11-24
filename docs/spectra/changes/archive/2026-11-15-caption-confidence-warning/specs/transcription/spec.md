## ADDED Requirements

### Requirement: GUI captions retain recognition confidence for review

A text clip created by GUI speech transcription SHALL retain optional captionConfidence metadata containing the trimmed original text, minTokenP and noSpeechP. Both probabilities SHALL be finite and within 0 through 1. Invalid confidence metadata SHALL be discarded without discarding an otherwise valid clip. Metadata SHALL survive document round trips and undo. Existing captions without metadata, SRT imports, scripts and ordinary titles SHALL remain without metadata. Public TranscriptSegment and AddTextClip JSON contracts SHALL remain unchanged; the new window-only creation command SHALL NOT be deserializable from JSON or exposed in the public command schema.

#### Scenario: Creating and reopening a speech caption

- **WHEN** the GUI places a speech segment with text " Hello ", minTokenP 0.2 and noSpeechP 0.1 and saves and reopens the project
- **THEN** the caption retains text "Hello" and both confidence values with its existing placement and style

#### Scenario: Existing and invalid data

- **WHEN** a valid clip has no metadata or metadata with an out-of-range or nonfinite probability
- **THEN** it remains a valid clip without a recognition review warning; invalid metadata is removed

#### Scenario: Internal creation is not a public API

- **WHEN** an API caller submits the window-only caption creation command as JSON
- **THEN** it is rejected as an unknown command and public command schema excludes it

### Requirement: Caption review hints are consistent and nonblocking

The timeline and text inspector SHALL derive the same review state from one predicate: the clip is Text, its metadata is valid, its current text exactly matches the stored original text, and minTokenP is strictly below 0.4. The threshold SHALL be described as provisional, not calibrated accuracy. noSpeechP SHALL NOT alter this predicate. Eligible captions SHALL show a subdued warning icon with a manual-review explanation in the timeline and inspector; the inspector SHALL also provide readable explanatory text. The hint SHALL NOT change exported pictures, subtitles, selection, dragging or trimming. A narrow timeline clip SHALL keep its editing handles usable even when its icon cannot fit. Missing metadata SHALL NOT be described as confirmed accuracy.

#### Scenario: Threshold boundary

- **WHEN** unchanged speech captions have valid confidence metadata
- **THEN** both surfaces use the same strict threshold

##### Example: Provisional cutoff

| minTokenP | noSpeechP | Review |
| --- | --- | --- |
| 0 | 0.1 | true |
| 0.3999 | 0.1 | true |
| 0.4 | 0.1 | false |
| 1 | 0.1 | false |

#### Scenario: Text edit and undo

- **WHEN** a low-confidence caption's text is edited and then undone back to its original text
- **THEN** its warning disappears after the edit and returns after undo; style-only or placement edits do not change the predicate

#### Scenario: Copying clips versus pasting appearance

- **WHEN** a speech caption is duplicated through MatchClip or split
- **THEN** its original recognition metadata is retained and each resulting clip evaluates its current text independently

- **WHEN** only appearance is applied without copying the whole clip
- **THEN** the target retains its own recognition metadata rather than adopting the source clip's metadata

#### Scenario: Narrow clips and export

- **WHEN** a warned caption is selected, dragged, trimmed to a narrow display width or exported
- **THEN** editing handles remain usable, its inspector explanation remains available, and the warning is absent from rendered output
