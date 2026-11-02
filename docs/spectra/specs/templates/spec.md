# templates Specification

## Purpose

Describes Concat's template system as-is: a template is a saved project snapshot bundled on disk whose placeholder media are slots, instantiated by swapping user files into those slots through `Command::FillSlot`; it also records the boundary of `title_add`, the only per-call text placement an agent has, which templates do not parameterise.

## Requirements

### Requirement: Template bundle layout

The system SHALL store each template as a folder under the config directory's `templates/` holding `template.json` (an ordinary project document), an `assets/` folder of bundled files, and an optional `poster.jpg`.

Evidence: concat-host/src/templates.rs:4-19, concat-host/src/templates.rs:28-30, concat-host/src/templates.rs:78-81

#### Scenario: Library location

- **WHEN** the template library is read for config directory `C`
- **THEN** the system reads folders under `C/templates`

### Requirement: Saving a template

The system SHALL pack an open project into a new bundle named after the requested name, SHALL refuse a name whose bundle already exists, SHALL blank the path of every placeholder media, SHALL copy every other media file and every font into `assets/` with a bundle-relative path, SHALL refuse a non-placeholder media item with an empty path, and SHALL write a poster on a best-effort basis. This SHALL be reachable through RPC `template.save`.

Evidence: concat-host/src/templates.rs:89-140, concat-host/src/templates.rs:145-162, concat-api/src/message.rs:193-200, concat-api/src/lib.rs:499-501, concat-api/src/lib.rs:704-719

#### Scenario: Duplicate name

- **WHEN** `template.save` is called with a name whose bundle already has a `template.json`
- **THEN** the save is refused with "a template named … already exists" and nothing is overwritten

#### Scenario: Placeholder media path is not bundled

- **WHEN** a project with a placeholder media item is saved as a template
- **THEN** that item's path is written empty and no file is copied for it

### Requirement: Listing templates and slots

The system SHALL list every parseable bundle in name order, skipping folders that do not parse, and SHALL describe each with path, name, output width/height, frame rate fraction, poster presence, and its slots; slots SHALL be the placeholder media, each with `mediaId`, `name`, `kind` and `seconds` (the sum of timeline durations of its clips on the active timeline, or the first timeline), ordered by the earliest clip start on that timeline. This SHALL be exposed as RPC `template.list` and MCP `template_list`.

Evidence: concat-host/src/templates.rs:33-65, concat-host/src/templates.rs:168-178, concat-host/src/templates.rs:181-222, concat-host/src/templates.rs:228-265, concat-api/src/lib.rs:492, concat-mcp/src/tools.rs:428-441

#### Scenario: Broken bundle

- **WHEN** one folder under `templates/` has an unreadable `template.json`
- **THEN** it is omitted and the other templates are still listed

#### Scenario: Slot duration

- **WHEN** a placeholder media is used by two clips of 2 s and 3 s on the active timeline
- **THEN** its slot reports `seconds` 5

### Requirement: Instantiating a template

The system SHALL instantiate a template into a new project folder only when every slot has a fill, SHALL probe every fill file before creating anything (RPC/MCP path), SHALL copy the bundle's assets into the project and rewrite `assets/` paths to project-local absolute paths, SHALL upgrade retired effect links and mask effects, SHALL apply all fills as one `Command::Batch` of `Command::FillSlot`, SHALL save the document, and SHALL then open the project and return its summary. Fills SHALL take only `{mediaId, file}` pairs.

Evidence: concat-host/src/templates.rs:272-363, concat-api/src/message.rs:179-192, concat-api/src/message.rs:255-265, concat-api/src/lib.rs:677-701, concat-mcp/src/tools.rs:442-448

#### Scenario: Missing fill

- **WHEN** `template_instantiate` is called with fills for 2 of 3 slots
- **THEN** it fails with "1 slot(s) still need a clip"

#### Scenario: Unprobeable fill file

- **WHEN** one fill names a file the probe cannot read
- **THEN** the request fails before any project folder is created

### Requirement: FillSlot semantics

The system SHALL, for `Command::FillSlot`, fail with `SlotGone` when the media id is unknown and `NotASlot` when the media is not a placeholder; otherwise it SHALL replace the media's identity (path, name, duration, kind, dimensions, rates, codecs, audio, color space) under the same id, clear `placeholder`, and on every timeline that uses the id reset each clip's `source_start` to 0, set its kind and name from the new file, and clear its `audio_stream`, while keeping each clip's timeline `start`, `duration` and speed.

Evidence: concat-project/src/commands/mod.rs:285-294, concat-project/src/commands/mod.rs:939-944, concat-project/src/commands/media.rs:86-146

#### Scenario: Filling a slot keeps template timing

- **WHEN** a slot clip at start 4 s, duration 2 s, source_start 1.5 s is filled with a new video
- **THEN** the clip stays at 4 s for 2 s with source_start 0 and the new file's name

#### Scenario: Filling ordinary media

- **WHEN** `FillSlot` targets a media item whose `placeholder` is false
- **THEN** the command fails with "That media is not a template slot."

### Requirement: title_add places one text clip

The system SHALL map MCP `title_add` to `Command::AddTextClip`, which places one Text clip at `start` timeline seconds (floored at 0) for `duration` seconds (4 s when absent, floored at the minimum clip duration) with a `TextStyle` (default when absent) and `offset_y` as a frame-height fraction clamped like a transform offset; with no `trackId` and `above: true` it SHALL land on the first free lane above the occupied ones, minting a new top lane when none is free; the start SHALL be moved to the nearest free start on the chosen lane; the new clip id SHALL be returned as `createdId`.

Evidence: concat-mcp/src/tools.rs:374-379, concat-project/src/commands/mod.rs:36, concat-project/src/commands/mod.rs:350-376, concat-project/src/commands/clips.rs:122-163, concat-project/src/placement.rs:42-49

#### Scenario: Title without duration

- **WHEN** an agent calls `title_add` with `start` 10 and a style `content` "Intro" and no duration
- **THEN** a Text clip named "Intro" is created covering 10-14 s on a free lane and its id is returned

#### Scenario: Occupied position

- **WHEN** `trackId` names a lane that already has a clip at the requested start
- **THEN** the title is placed at the nearest free start on that lane rather than overlapping

### Requirement: Timeline data model carries no markers

The system SHALL represent a timeline with `id`, `name`, `video`, `background`, `tracks`, `clips`, `linkage` (a boolean, on unless turned off and left out of the document while on; see clip-timing "Linked lanes follow the main lane") and a flattened `extra` map of unknown fields only; it SHALL have no marker, chapter or bookmark field, and no RPC request or MCP tool for markers.

Evidence: concat-project/src/model.rs:2555-2599

#### Scenario: Unknown timeline field round-trips

- **WHEN** a document's timeline carries a field this build does not model (for example `markers`)
- **THEN** the field is kept in `extra` and written back on save, with no editing behaviour

## Known Gaps

- Templates take only media files as parameters: no text, count or time parameters, no repetition or binding, and slot durations are fixed by the template, so templates cannot generate N chapter panels or a progress bar from chapters (concat-egy.5.4).
- The timeline has no markers/chapters data model, MCP/RPC operations, or YouTube chapter-text output (concat-egy.5.2); the marker anchoring choice (absolute time vs. clip-anchored) and its ripple behaviour are undecided (concat-egy.5.1).
- The timeline ruler draws keyframe diamonds only; there is no UI to show or edit marker flags (concat-egy.5.3; ruler callbacks at concat/ui/timeline/lanes.slint:1157-1160).
