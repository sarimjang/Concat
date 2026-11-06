# media-frames Specification

## Purpose

`media-frames` takes pictures out of a project's source footage at given `sourceTime` seconds and writes them as files, so an agent can run OCR or object detection over a whole episode without its own ffmpeg. The pictures are in `media-source` px, so a box measured on one goes straight into `setClipMaskRect` with `space: "media-source"`, `unit: "px"`.

## Requirements

### Requirement: Frames of a media item by source time

The API SHALL offer the method `media.frames` taking `path` (an open project folder), `mediaId` (a video item of that project's bin) and exactly one of `every` (seconds between frames, with optional `start`, default 0, and `end`, default the media's length, both `sourceTime` seconds) or `times` (a list of `sourceTime` seconds). With `every`, frame k SHALL be at `start + k × every` for every integer k ≥ 0 whose time is before `end`. Every time SHALL be rounded to the microsecond before it is used. Each frame SHALL be the picture on screen at its time: the last decoded picture whose timestamp is at or before it, the same picture `Decoder::seek` lands on. The reply SHALL list the frames in the order the times were asked, each with its `sourceTime`, the `frameTime` (the picture's own timestamp, rounded to the microsecond) and the `path` of its file, and SHALL carry `format`, `mediaId`, `media` and `frame` sizes and `scale`. `format` SHALL be `jpeg` (the default, quality 2) or `png` (8-bit RGBA, the decoded pixels exactly). The method SHALL NOT change the project document, its undo history or its unsaved state.

Evidence: concat-api/src/message.rs:378-410, concat-api/src/lib.rs:619-643, concat-api/src/frames.rs:102-249, concat-host/src/frames.rs:71-161, concat-host/src/frames.rs:318-459, concat-host/src/frames.rs:500-533

#### Scenario: Every two seconds

- **WHEN** a caller asks `media.frames` with `every: 2` on a 10-second video
- **THEN** the reply lists five frames at `sourceTime` 0, 2, 4, 6 and 8, each with a file that exists and a `frameTime` at or before its `sourceTime`

#### Scenario: A list of times in its own order

- **WHEN** a caller asks with `times: [3.5, 1.0, 3.5]`
- **THEN** the reply lists three frames in that order, the first and third naming the same picture

#### Scenario: A PNG frame is the decoded picture

- **WHEN** a caller asks with `format: "png"` at a time
- **THEN** the file's pixels equal, byte for byte, the picture a `Decoder` opened with the same options gives after a seek to that frame's `frameTime`

---
### Requirement: Frame pixels are media-source pixels

Without `size`, a frame SHALL be decoded at the media's displayed size, which is the bin item's `width × height`, and `scale` SHALL be 1, so a pixel box measured on it is a `media-source` px box. With `size`, the frame's longer side SHALL be `size` px and the shorter side its proportional share rounded to the nearest pixel (at least 1); the reply SHALL state `media` (the bin item's width and height), `frame` (the file's width and height) and `scale` (`frame.width / media.width`). Frames SHALL never be larger than the media.

Evidence: concat-host/src/frames.rs:203-224, concat-host/src/frames.rs:386-397, concat-api/src/frames.rs:172-218

#### Scenario: Native size

- **WHEN** a caller asks without `size` for frames of a 1920×1080 video
- **THEN** each file is 1920×1080, `media` and `frame` are both 1920×1080 and `scale` is 1

#### Scenario: A smaller size

- **WHEN** a caller asks with `size: 640` for frames of a 1920×1080 video
- **THEN** each file is 640×360, `frame` is 640×360, `media` is 1920×1080 and `scale` is 1/3

#### Scenario: A box measured on a frame masks the same place

- **WHEN** a box measured in px on a native-size frame is given to `setClipMaskRect` with `space: "media-source"` and `unit: "px"` on a clip of that media
- **THEN** the masked picture in `preview_frame` lies within 1 px of where that box's content is drawn

---
### Requirement: Paging covers a series without gaps or repeats

One call SHALL return at most `MAX_FRAMES_PER_CALL` frames. A call SHALL return the frames with index `from` (default 0) up to `from + limit` (default and largest `limit` is `MAX_FRAMES_PER_CALL`) of the whole series, with `total` (frames in the whole series), `from`, and, when frames remain after this page, `next` (the `from` of the next page) and `nextTime` (the `sourceTime` of frame `next`). A page from `total` or beyond SHALL be empty and carry no `next`. The pages SHALL be the same each time the same request is sent.

Evidence: concat-host/src/frames.rs:164-175, concat-api/src/frames.rs:27, concat-api/src/frames.rs:129-137, concat-api/src/frames.rs:211-247

#### Scenario: Walking the pages

- **WHEN** a caller asks `every: 1` over a 7-second video with `limit: 1`, then again with `from` set to each reply's `next` until a reply has none
- **THEN** the pages hold seven frames in all, at 0, 1, 2, 3, 4, 5 and 6 seconds, none twice, and the last reply has no `next`

#### Scenario: A whole episode

- **WHEN** a caller asks `every: 2` over a 10,080-second media item
- **THEN** `total` is 5,040 and the first reply's `next` is its number of frames

---
### Requirement: Frames are cached in the project and a repeated request decodes nothing

Frame files SHALL be written under `<project>/cache/frames/<media-key>/<width>x<height>-<format>[-<range>]/`, where `media-key` names the media file by its path, size and modification time, `-<range>` (`-full` or `-limited`) is there when the bin item's color range is set over the file's tag, and each file is named by its `sourceTime` and `frameTime` in microseconds. A frame whose file is already there SHALL be returned without decoding, so a bin setting that changes the decoded pixels SHALL change the folder; the reply SHALL count `decoded` and `reused` frames. A file SHALL be written under a temporary name and renamed into place only when complete. Each call SHALL first remove the folders under `cache/frames/` whose `media-key` matches no item now in the bin. Only real folders inside the project's own `cache/frames/` SHALL be removed: a link inside it SHALL be left with what it points at, and nothing SHALL be removed when `cache` or `cache/frames` is itself a link. Nothing SHALL be removed either nothing SHALL be removed while any bin item's file cannot be read (a drive that is offline), since that item has no key to keep its frames by. Writes SHALL be refused when the project folder is outside where the API writes, and refused with code `refused`, before anything is removed or written, when the frames' folder resolves through a link to anywhere outside the project's own `cache/frames/`, whether or not the API has write roots.

Evidence: concat-host/src/frames.rs:229-266, concat-host/src/frames.rs:328-372, concat-host/src/frames.rs:464-562, concat-api/src/frames.rs:175-209

#### Scenario: Sending the same request twice

- **WHEN** a caller sends the same `media.frames` request twice
- **THEN** the second reply lists the same paths, its `decoded` is 0 and its `reused` equals the number of frames, and the files' modification times are unchanged

#### Scenario: A changed file gets new frames

- **WHEN** the media file is replaced by another of a different size and the same request is sent
- **THEN** the frames are decoded again into another `media-key` folder and the old folder is removed

#### Scenario: Media that is only offline keeps its frames

- **WHEN** another bin item's file cannot be read when a call is made
- **THEN** no frame folder is removed, that item's included

#### Scenario: A color range set over the tag decodes again

- **WHEN** a caller asks for frames, sets the item's color range with `setMediaColorRange`, and sends the same request
- **THEN** the second reply's `decoded` equals its number of frames, its paths are in another folder, and the pixels are those a cleared cache decodes at the new range

#### Scenario: A linked frames folder

- **WHEN** `cache/frames` is a link to another folder, inside or outside the API's write roots or with no roots, and a caller asks for frames
- **THEN** the call is refused with code `refused`, the message names where the link leads, and nothing in the folder it points at is removed or written

##### Example: An unplugged drive

- **GIVEN** a bin with `m1` (`/work/a.mp4`) and `m2` (`/Volumes/Ext/b.mp4`), and frames of `m2` already in `cache/frames/`
- **WHEN** `/Volumes/Ext` is unplugged and a caller asks `media.frames` for `m1`
- **THEN** the frames of `m2` are still in `cache/frames/`

---
### Requirement: Media frames refusals

`media.frames` SHALL refuse, with code `invalid` unless named otherwise and a message saying what is wrong and what is allowed, and write nothing when: the project is not open (as every project method refuses); `mediaId` names no bin item (`not_found`); the item is audio or a still image; both or neither of `every` and `times` are given; `every` is not a positive number; `times` is empty or holds more than 10,000 values; the `every` series holds more than 1,000,000 frames; a time is negative, not finite, or at or past the media's length; `start` is not before `end` or `end` is past the media's length; the media's length is unknown; `size` is 0 or larger than the media's longer side; `format` is neither `jpeg` nor `png`; `limit` is 0 or over `MAX_FRAMES_PER_CALL`. A file that cannot be read or decoded SHALL be reported with code `failed`, a message that starts with the `mediaId` and FFmpeg's reason.

Evidence: concat-api/src/frames.rs:108-174, concat-api/src/frames.rs:146, concat-host/src/frames.rs:71-145, concat-host/src/frames.rs:203-224

#### Scenario: Audio media

- **WHEN** a caller asks for frames of an audio item
- **THEN** the call is refused with code `invalid` and a message saying the item is audio and has no pictures

#### Scenario: A time past the end

- **WHEN** a caller asks for `times: [75]` of a 60-second video
- **THEN** the call is refused with code `invalid`, the message names the time and the media's length, and no file is written

#### Scenario: Upscaling

- **WHEN** a caller asks with `size: 4000` for a 1920×1080 video
- **THEN** the call is refused with code `invalid` and the message says frames are never larger than the media's 1920 px

#### Scenario: A file gone from the disk

- **WHEN** the file of bin item `m1` is deleted and a caller asks for its frames
- **THEN** the call is refused with code `failed` and the message names `m1` and the file

---
### Requirement: MCP media_frames tool

The MCP server SHALL offer the tool `media_frames` whose arguments are `media.frames`'s params, annotated read-only, not destructive and idempotent, since it writes only into the project's own cache under names it chooses. The system SHALL list the capability `media-frames` in the `version` reply (MCP `concat_version`) of every build that answers `media.frames`. When the server goes through a Concat window whose `version` lacks `media-frames`, the tool SHALL be refused with code `invalid` and a message that names `media-frames` and tells the agent to update Concat, and no request SHALL be sent to the window; a window that refuses `media.frames` as an unknown variant SHALL be answered the same way.

Evidence: concat-mcp/src/tools.rs:669-676, concat-mcp/src/tools.rs:680-698, concat-mcp/src/tools.rs:1054-1056, concat-mcp/src/backend.rs:76-78, concat-api/src/lib.rs:86-94

#### Scenario: Listing the tool

- **WHEN** an agent lists the tools
- **THEN** `media_frames` is there with `readOnlyHint: true`, `destructiveHint: false` and `idempotentHint: true`, and the whole list stays within 150,000 bytes

#### Scenario: The version lists media-frames

- **WHEN** a caller asks for `version`
- **THEN** `capabilities` contains `"media-frames"`

#### Scenario: An older window

- **WHEN** an agent calls `media_frames` through a window whose `version` lacks `media-frames`
- **THEN** the call is refused with code `invalid` and a message that names `media-frames` and says to update Concat, and nothing is sent to the window

#### Scenario: A window that does not know the method

- **WHEN** an agent calls `media_frames` through a window that refuses `media.frames` as an unknown variant
- **THEN** the call is refused with code `invalid` and a message that says to update Concat
