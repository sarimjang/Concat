## ADDED Requirements

### Requirement: Timeline marker flags share document state

The window SHALL show chapter and note markers from the active timeline as flags distinguishable from clip-keyframe diamonds. Marker labels, kinds and timelineTime positions SHALL reflect the document after edits, undo, redo and project/timeline changes. Overlapping flags SHALL provide an individually selectable chooser ordered by time and then insertion order, showing label, kind and time. Markers beyond clip content SHALL remain reachable through UI scrolling without changing document duration or export length. Selecting a marker SHALL pause and seek to its time, clear clip/transition selection, and never change the marker itself.

#### Scenario: Two markers at the same time

- **WHEN** chapter mk1 labelled Intro and note mk2 labelled Check both occur at 4 seconds
- **THEN** both are individually selectable in that insertion order and choosing mk2 seeks to 4 seconds without changing either marker

#### Scenario: Document and timeline updates

- **WHEN** the active timeline changes or the selected marker disappears through an edit or undo
- **THEN** stale marker selection and editing state are cleared and displayed markers reflect the active document

### Requirement: Marker creation preserves existing shortcuts

The window SHALL offer an Add chapter control and a configurable add-marker action defaulting to Shift+M. They SHALL create a chapter at the playhead using AddMarker and select the new id. M SHALL retain mute. Existing custom bindings SHALL take precedence over the new default without preference migration; displayed shortcut labels SHALL reflect actual dispatch. The global add-marker action SHALL NOT edit the document while no project is open, while a text input has focus, or while a modal sheet is open.

#### Scenario: Chapter at the playhead

- **WHEN** an editing window with playhead 12.5 seconds invokes Add chapter or an available Shift+M
- **THEN** one chapter marker is added at 12.5 seconds and one undo removes it

#### Scenario: Existing custom binding wins

- **WHEN** split was customized to Shift+M before this feature is introduced
- **THEN** Shift+M still invokes split, preferences remain unchanged, and add-marker is not advertised as owning that chord

#### Scenario: Typing is not marker editing

- **WHEN** a text field has focus or a modal sheet is open and Shift+M, M or Delete is pressed
- **THEN** no global marker creation, mute or clip/marker deletion is dispatched

### Requirement: Marker gestures are single undoable edits

Dragging a marker SHALL preview its original time plus pointer delta, floored at zero, preserving pointer grab offset. Release SHALL apply one UpdateMarker if the time changed; a click without movement SHALL record no edit. Escape, pointer cancellation, timeline/project changes, marker disappearance or an authoritative document revision change SHALL cancel the preview with no history entry and SHALL NOT overwrite newer document data. Other timeline gestures SHALL not inherit marker preview state.

#### Scenario: Drag and undo

- **WHEN** a marker at 3 seconds is dragged by 2.25 seconds and released
- **THEN** it is stored at 5.25 seconds and one undo restores 3 seconds

##### Example: Gesture outcomes

| Initial time | Delta | Ending | Stored time | New history steps |
| --- | --- | --- | --- | --- |
| 3 | 2.25 | release | 5.25 | 1 |
| 3 | -5 | release | 0 | 1 |
| 3 | 0 | release | 3 | 0 |
| 3 | 2.25 | Escape | 3 | 0 |

#### Scenario: Revision changes during preview

- **WHEN** a drag preview exists and the authoritative document revision or active timeline changes before release
- **THEN** the preview is discarded and release does not change the newer document

### Requirement: Marker rename and deletion do not affect clips

Double-click or Rename SHALL allow marker label editing. Enter or blur SHALL commit the trimmed nonempty changed label exactly once using UpdateMarker. Escape or a blank draft SHALL retain the original label; blank input SHALL receive a visible explanation. Delete/Backspace when marker selection owns editing focus SHALL remove only that marker using RemoveMarkers; stale marker deletion attempts SHALL be consumed without falling through to clip deletion. Ripple-delete in that state SHALL NOT delete clips. Selecting a clip, keyframe or empty timeline SHALL clear marker ownership. Marker edits SHALL retain existing save, reopen, API and undo behavior.

#### Scenario: Rename once and cancel

- **WHEN** mk1 labelled Start receives draft " Intro " and Enter followed by blur
- **THEN** its label becomes Intro with one history entry; an Escape or whitespace-only draft leaves the prior label unchanged

#### Scenario: Delete only the selected marker

- **WHEN** a marker owns editing focus and Delete is pressed, including after that marker id has become stale
- **THEN** no clip is deleted and only an existing selected marker is removed

#### Scenario: Save and cross-surface reopening

- **WHEN** marker changes made in the window are saved and the project is closed, then reopened through the API
- **THEN** the API reads the same ids, times, labels and kinds without changing the project ownership rules
