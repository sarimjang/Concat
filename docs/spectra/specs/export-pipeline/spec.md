# export-pipeline Specification

## Purpose

As-is baseline of how an open project is rendered to a file through the API (`export.run` / `export.enqueue` / `export.status` / `export.list` / `export.cancel`) and its MCP wrappers (`export_start` / `export_queue` / `export_status` / `export_list` / `export_wait` / `export_cancel`): request parameters, which timeline is flattened, the one-at-a-time export slot, the per-API job registry, progress reporting, and the encoder/decoder threading and hardware switches the render inherits. Describes current code, not intended behaviour.

## Requirements

### Requirement: export.run request parameters

The system SHALL accept `export.run` with a project `path` plus a flattened `ExportSpec` whose fields are `output` (required), `crf`, `preset`, `width`, `height`, `rateNum`, `rateDen`, `codec`, `tenBit`, `colorRange`, `hdr`, `timelineId`, `queue` and `release` (all optional, camelCase). `timelineId` names the timeline to export; `queue` (default false) asks to wait for a busy export slot instead of failing; `release` (default false) asks to release the project's claim once the job is submitted (see project-ownership "Export release goes through OpenProjects::release"). A request without the three new fields behaves exactly as before them.

Evidence: concat-api/src/message.rs:474-531, concat-api/src/message.rs:216-223, concat-api/src/message.rs:661-678

#### Scenario: Minimal request

- **WHEN** a caller sends `export.run` with `path` and `output` only
- **THEN** the request is accepted as an `ExportRun` with every other `ExportSpec` field absent, the active timeline is exported, a busy slot fails with `ErrorCode::Busy`, and the project stays claimed

#### Scenario: Named timeline

- **WHEN** a caller sends `export.run` with `timelineId: "tl6"` for a project whose active timeline is `tl1`
- **THEN** timeline `tl6` is exported and the project's `activeTimelineId` is still `tl1` afterwards, in memory and in the saved `concat.json`

---

### Requirement: export.run defaults and validation order

The system SHALL validate an `export.run` in this order and fill defaults as follows: the `output` path must pass `writable` (when write roots are configured) else `Refused`; the project must be open else `NotOpen`; the exported timeline is the one named by `timelineId`, or the active timeline when `timelineId` is absent, and a `timelineId` naming no timeline of the project fails with `NotFound` naming the id (no fallback to another timeline); the exported timeline must have at least one clip else `Refused` "There is nothing on the timeline to export"; width/height default to the exported timeline's and pass `checked_size`; `crf` above 63 is `invalid`; rate defaults to the exported timeline's and passes `checked_rate`; `hdr` is true only when the exported timeline's colour space is HDR and `spec.hdr` is not false; codec defaults to H.264, or HEVC when `hdr`; an unknown codec name is `invalid` (the five names, and what `prores-4444` and `vp9-alpha` write, are under "Alpha codecs and the canvas"); H.264 with `hdr` is `invalid`; colour range defaults to limited; `crf` defaults to 20 and `preset` to "medium"; rate mode is always VBR with bitrate 0. All of this is checked when the call is accepted, before it replies. A request that fails validation, or that fails with `Busy`, creates no job, queues nothing and releases nothing.

Evidence: concat-api/src/lib.rs:841-860, concat-api/src/lib.rs:963-1041, concat-mcp/src/tools.rs:70-99

#### Scenario: Empty exported timeline

- **WHEN** `export.run` is sent for an open project and the timeline it names (or the active one) has no clips
- **THEN** the call fails with `ErrorCode::Refused` and no job is created

#### Scenario: Unknown timeline id

- **WHEN** `export.run` is sent with `timelineId: "nope"` and the project has no timeline with that id
- **THEN** the call fails with `ErrorCode::NotFound` whose message names "nope", no job is created, and the project's claim is kept

#### Scenario: HDR timeline with explicit H.264

- **WHEN** the exported timeline's colour space is HDR, `hdr` is absent and `codec` is "h264"
- **THEN** the call fails as invalid ("H.264 does not carry HDR")

#### Scenario: Defaults

- **WHEN** only `path` and `output` are given on an SDR timeline
- **THEN** the job renders H.264, crf 20, preset "medium", limited range, eight bits, at the exported timeline's size and rate

---

### Requirement: Flattening can target a named timeline at engine level

The system SHALL expose `concat_export::flatten::flatten_timeline_in(project, timeline_id, project_dir)`, which flattens the timeline named by `timeline_id`, or the active one when `None`, falling back to the first timeline when the named one does not exist; text and shape clips are excluded (titles rejoin as stills), and clips whose track or media is missing are skipped. Only `project_dir: Some(..)` lets cutout masks and stabilization data render.

Evidence: concat-export/src/flatten.rs:25-63, concat-export/src/flatten.rs:125, concat-export/src/flatten.rs:251-259

#### Scenario: Unknown timeline id at engine level

- **WHEN** `flatten_timeline_in` is called with a `timeline_id` that matches no timeline
- **THEN** it silently flattens the first timeline instead of failing

---

### Requirement: Export request snapshot

The system SHALL, when `export.run` (or `export.enqueue`) is accepted, take a copy of the session's project whose active timeline is the exported timeline, together with the spec and the project folder, and hand only that to the job; the job holds no reference to the `Session` or `Api`. The render input - the `ExportRequest` with the spec's width/height/rate written over the timeline's and the exported timeline's canvas colour, the painted title and shape stills, and the outstanding cutout analyses and stabilize measurements - is built from that copy when the job takes the export slot. Editing, saving, closing or releasing the project after the call returned does not change what the job renders; media files are read when they are rendered.

Evidence: concat-api/src/lib.rs:1319-1337, concat-api/src/lib.rs:1389-1429, concat-host/src/export.rs:75-103

#### Scenario: Edit after start

- **WHEN** the project is edited after `export.run` returned
- **THEN** the running job keeps rendering the project as it was when the call was accepted (it has no handle on the session)

#### Scenario: Edit while queued

- **WHEN** a job is queued behind another export and the project is edited and saved before the queued job starts
- **THEN** the queued job renders the timeline as it was when its `export.run` was accepted

---

### Requirement: One export slot at a time

The system SHALL run at most one job per `Exporter` slot, where a job is an export or a media consolidation. A claim that does not wait - `Exporter::begin`, used by the window's export, by consolidation and by `export.run` without `queue` - is refused while a job holds the slot or any queued job is waiting for it, with "a export is already running - wait for it or cancel it first", which `export.run` without `queue` returns as `ErrorCode::Busy` with no job id minted. An `export.run` with `queue: true` never fails for a busy slot: when the slot is free and nothing is queued it holds the slot before replying, and otherwise its job is queued and claims the slot when it is its turn (see export-queue). The slot is freed when the job holding it ends, and waiting jobs are woken. In a window process the API's slot is replaced by the window's own via `share_exporter`, so window exports, consolidations and API exports exclude each other.

Evidence: concat-host/src/jobs.rs:26-160, concat-host/src/jobs.rs:165-245, concat-host/src/export.rs:161-201, concat/src/studio/consolidate.rs:40-44

#### Scenario: Second export while one runs

- **WHEN** an export is running (from the window or the API) and `export.run` without `queue` is sent
- **THEN** the call fails with `ErrorCode::Busy` and no job id is minted

#### Scenario: Second export queued

- **WHEN** an export is running and `export.run` with `queue: true` is sent
- **THEN** the call returns a job id at once, and that job's state is `queued` until the running export ends

#### Scenario: Window export while API jobs wait

- **WHEN** an API job is queued and the window's export is started
- **THEN** the window's export is refused with the "already running" message, and the queued job keeps its turn

---

### Requirement: Job identity and registry (Book)

The system SHALL name each accepted job `j1`, `j2`, … from a counter owned by one `Api` instance and return `Started{job, path, output, released, reason}` (`released` and `reason` per project-ownership's release requirement; `reason` absent when `released` is true or release was not asked). Each `Api` owns one `Book` that records each queued and running job's stop flag, project path, whether its timeline needs cutout or stabilize analysis, and status, ordered by the job's number (so `j10` follows `j9`), and keeps the last 32 finished job statuses; a job moves from queued to running when its thread takes the slot, and to finished only on a done, failed or cancelled outcome. The Book is fed by wrapping the event sink at construction, so it updates even when the caller's sink discards events. A job thread that ends without a terminal event is recorded as failed ("the job ended without a result") on the next reap. `export.list` returns this Book's statuses: queued and running jobs in job-number order, then finished ones, newest first.

Evidence: concat-api/src/job.rs:39-235, concat-api/src/lib.rs:1155-1215

#### Scenario: Finished job falls out of the registry

- **WHEN** more than 32 jobs have finished since a given job ended
- **THEN** `export.status` for that job fails with `ErrorCode::NotFound`

#### Scenario: Two API instances

- **WHEN** a headless `concat --mcp` and a window's server each start an export
- **THEN** both can be named `j1`, and each one's `export.status` and `export.list` only know its own

#### Scenario: Ten or more jobs

- **WHEN** twelve jobs are queued
- **THEN** `export.list` lists them j1, j2, …, j9, j10, j11, j12

---

### Requirement: export.status reply

The system SHALL answer `export.status{job}` by reaping ended threads and returning the Book's `JobStatus` (`job`, `path`, `output`, `state` queued|running|done|cancelled|failed, optional `stage` - "queued" while queued, `frame`, `total`, `fraction` 0..1, `width`/`height` and `bytes` (the written file's size, absent when it could not be read) once done, `error` once failed or cancelled), or `ErrorCode::NotFound` when the Book has no such job.

Evidence: concat-api/src/message.rs:678-772, concat-api/src/lib.rs:509-517

#### Scenario: Unknown job

- **WHEN** `export.status` names a job this API never started
- **THEN** it fails with `ErrorCode::NotFound` "no job … : it never ran, or ended long ago"

#### Scenario: Done job reports its size

- **WHEN** a job has finished writing `out.mp4` of 1 234 567 bytes
- **THEN** its status has `state: "done"` and `bytes: 1234567`

#### Scenario: Queued job

- **WHEN** a job waits for the slot
- **THEN** its status has `state: "queued"` and `stage: "queued"`

---

### Requirement: Output length is the timeline's own frame count

The system SHALL render `total_frames = rate.frames_in(end)`, where `end` is the maximum over all flattened clips (audio and hidden ones included) of the clip's frame-grid-quantised start plus its quantised duration, not the f64 seconds' sum rounded. An export whose count is not positive fails with "the timeline is empty". The audio mix uses the same `end`, so the video and audio tracks have equal length.

Evidence: concat-export/src/lib.rs:1149-1151, concat-export/src/lib.rs:1149, concat-export/src/lib.rs:1232-1239, concat-export/src/lib.rs:1201-1204; test `the_exported_frame_count_is_the_timelines_own`

#### Scenario: Last frame drawn

- **WHEN** a timeline ends between two frame-grid points
- **THEN** the export draws the timeline's own last frame and no black frame follows it

---

### Requirement: Job phases and progress reporting

The system SHALL run a job's phases in order on its own thread, starting once the job holds the export slot and checking the job's own cancel flag before each phase: outstanding cutout analyses (events `cutout.progress`, Book stage "cutout"), outstanding stabilize measurements (`stabilize.progress`, stage "stabilize"), then the render, which reports `export.progress` with stage "rendering" at frame index multiples of 15 or after at least 1 s since the last report. If the hardware encoder stops taking frames (an `Error::Stalled` with `hardware: true`, no frame accepted for 10 s) during the render or at its finish, the render starts again once from frame 0 with `EncodeOptions.software_only = true`, first emitting progress `(0, total)` with stage "rendering in software" and then reporting under that stage; any other encode failure, or a second stall, ends the job. Then "mixing audio" and "muxing" when the timeline has sound. The job ends with exactly one `export.done{job,path,output,width,height,bytes}` or `export.failed{job,path,error}` event, the error being `ErrorCode::Cancelled` when the job's own cancel flag was raised. A queued job that is cancelled before it holds the slot ends with `export.failed` carrying `ErrorCode::Cancelled` and runs no phase.

Evidence: concat-api/src/lib.rs:1562-1577, concat-api/src/lib.rs:1592-1628, concat-api/src/lib.rs:1632-1686, concat-api/src/message.rs:1005-1014

#### Scenario: Progress cadence on a slow render

- **WHEN** each frame takes longer than one second
- **THEN** a "rendering" progress event is emitted for every frame

#### Scenario: Hardware encoder stalls mid-render

- **WHEN** the hardware encoder accepts no frame for 10 s during the render
- **THEN** progress drops to frame 0 with stage "rendering in software" and the whole file is rendered again on a software encoder, once

#### Scenario: Cancelled render

- **WHEN** the job's cancel flag is raised mid-render
- **THEN** the job ends with `export.failed` carrying `ErrorCode::Cancelled` and the Book records state `cancelled`

#### Scenario: Cancelled just after taking the slot

- **WHEN** a job's flag is raised in the instant after it took the slot and before its cutout analysis begins
- **THEN** no analysis runs and the job ends as cancelled

---

### Requirement: Event delivery per transport

The system SHALL forward every job event to every JSON-RPC connection subscribed to the server's hub as a notification whose `method` is the event tag (`cutout.progress`, `stabilize.progress`, `export.progress`, `export.done`, `export.failed`) and whose params are the event's fields. The blocking `concat_server::client::Client` (used by the MCP window backend) reads past and drops these notifications, and the headless MCP backend constructs its `Api` with a sink that discards events.

Evidence: concat-api/src/message.rs:1032-1103, concat-api/src/rpc.rs:121-130, concat-server/src/json.rs:324-330, concat-server/src/client.rs:1-10, concat-mcp/src/backend.rs:224-227

#### Scenario: MCP client

- **WHEN** an export runs on behalf of `concat --mcp`
- **THEN** the MCP server learns of progress only by calling `export.status`

---

### Requirement: MCP export tools

The system SHALL expose `export_start` (wrapping `export.run`), `export_queue` (wrapping `export.enqueue`), `export_status` (wrapping `export.status`), `export_list` (wrapping `export.list`), `export_cancel` (wrapping `export.cancel`) and `export_wait`. `export_start` is described as rendering the timeline named by `timelineId` or else the active one, and as queueing behind a running export and releasing the project by default, after which exporting the same project again needs `project_open` first and several timelines are better sent together with `export_queue`. `export_start` and `export_queue` fill `queue` and `release` with true when the caller leaves them out and pass an explicit false on, and their schema descriptions say so. `export_status` and `export_cancel` are described as covering queued jobs. In window mode the MCP server reads the window's `version` capabilities when it connects and again after each reconnect. When they lack `export-queue`: a call that sets `timelineId`, `queue` or `release` explicitly, and any `export_queue` or `export_list`, fails with `Invalid` saying the Concat window is too old, and nothing is sent; an `export_start` whose `queue` and `release` were only filled in by the MCP defaults is sent without them as a plain `export.run`, and its reply carries a note that the window neither queues nor releases. The MCP server never re-sends `export.run` or `export.enqueue` after reconnecting; it returns the error instead. `export_wait` polls `export.status` every 250 ms for up to `timeoutSeconds` (default 60, capped at 600, must be a finite non-negative number), treats `queued` as not finished and reports it as stage "queued" with no progress, emits monotonically rising MCP progress over five weighted stages (cutout, stabilize, rendering, mixing audio, muxing - also accepting video/audio/mux, and counting "rendering in software" as rendering), returns the status once neither queued nor running, returns the current status with a `note` when the time is up ("still queued: …" or "still running: call export_wait again, or export_status"), and returns `Cancelled` "stopped waiting; the export goes on" when the MCP call is cancelled.

Evidence: concat-mcp/src/tools.rs:70-99, concat-mcp/src/tools.rs:537-587, concat-mcp/src/tools.rs:918-938, concat-mcp/src/tools.rs:1021, concat-mcp/src/tools.rs:1341, concat-mcp/src/backend.rs:51-90, concat-mcp/src/backend.rs:247

#### Scenario: Wait timeout

- **WHEN** `export_wait` is called with `timeoutSeconds: 5` and the job is still running after 5 s
- **THEN** it returns the running status with `note` "still running: call export_wait again, or export_status"

#### Scenario: MCP defaults

- **WHEN** an agent calls `export_start` with `path` and `output` only while another project's export is running
- **THEN** the job is queued rather than refused, and the reply carries `released`

#### Scenario: Older window

- **WHEN** the MCP server runs in window mode against a window whose `version` lacks `export-queue` and an agent calls `export_queue`
- **THEN** the call fails with `Invalid` naming the window as too old, and nothing is sent to the window

#### Scenario: Plain export on an older window

- **WHEN** the same older window is in use and an agent calls `export_start` with `path` and `output` only
- **THEN** a plain `export.run` without `queue` or `release` is sent, the export runs as it does today, and the reply carries a note that nothing was queued or released

---

### Requirement: Encoder threading

The system SHALL encode exports with `EncodeOptions{hardware: true, threads: 0}`, and SHALL always write `EncodeOptions.threads` into the codec context's `thread_count` before opening the encoder, so `threads == 0` lets the encoder count the cores instead of keeping libavcodec's per-encoder default (SVT-AV1's starts at 1). H.264 and HEVC SHALL be the platform's encoders, with no x264 or x265 linked: on macOS `h264_videotoolbox` and `hevc_videotoolbox` alone; on Windows NVENC, Quick Sync and AMF (H.264 only with `hardware`), then Media Foundation, then `libopenh264` for H.264 or `libkvazaar` for HEVC; on Linux the GPU encoders (H.264 only with `hardware`), then `libopenh264` or `libkvazaar`. AV1 SHALL be SVT-AV1 then libaom on the CPU, with `hardware` moving the GPUs' AV1 encoders ahead of them except on macOS. The encoder SHALL run on a thread of its own behind a two-frame queue. On the one software retry after a hardware stall, `software_only` is set, which keeps only CPU encoders and asks VideoToolbox for Apple's software encoder (`require_sw`).

Evidence: concat-export/src/lib.rs:1702-1713, concat-media/src/encode.rs:404-408, concat-media/src/encode.rs:939-948, concat-media/src/encode.rs:184-244, concat-media/src/encode.rs:857-871, concat-media/src/encode.rs:1239-1241, concat-export/src/lib.rs:2062, concat-export/src/lib.rs:2107-2111, concat-media/src/encode.rs (test `zero_threads_opens_every_software_encoder_unpinned`)

#### Scenario: Default export encode

- **WHEN** an H.264 export runs on macOS
- **THEN** `h264_videotoolbox` encodes it, and Concat writes `thread_count = 0` before opening

#### Scenario: Software encoder with default threads

- **WHEN** any linked software video encoder (libsvtav1, libaom-av1, libopenh264, libkvazaar) is opened with `threads: 0`
- **THEN** the opened context's `thread_count` is not 1

---

### Requirement: Decoder threading

The system SHALL open every decoder with frame and slice threading, except a reader that decodes keyframes only, which SHALL use slice threading alone, and set `thread_count` to `DecodeOptions.threads` unconditionally, so 0 lets libavcodec count cores. A `ReaderPool` reader SHALL decode on 8 threads.

Evidence: concat-media/src/decode.rs:895-917, concat-media/src/pool.rs:62, concat-media/src/pool.rs:431

#### Scenario: Default decode

- **WHEN** a decoder is opened with default options (`threads: 0`)
- **THEN** `thread_count` is written as 0 and libavcodec picks the thread count

---

### Requirement: Hardware decode is a process-wide switch set by the window and the API

The system SHALL keep hardware decode as a process-wide atomic preference that starts as software (0) and is read by every reader that follows the preference. Production turns it on in two places: `set_hardware_decode(true)` in the window's Settings pane restore, and in `Api::new` (the API over the machine's directories), which every headless entry point - `concat --mcp` headless, the CLI, the server - goes through; `Api::with_dirs` (tests, embedders) leaves it as it is. `version` lists the capability `hardware-decode` while it is on. When on, the platform default device is VideoToolbox (macOS/iOS), D3D11VA (Windows), MediaCodec (Android) and none on Linux; a stream uses the device only when `hardware_wins` (not 8-bit H.264), or when its reader decodes keyframes only and the device is not MediaCodec, and any failure falls back to software.

Evidence: concat-media/src/hardware.rs:20-26, concat-media/src/hardware.rs:94-105, concat-media/src/hardware.rs:183-201, concat-media/src/hardware.rs:220-230, concat-media/src/hardware.rs:448-463, concat/src/panes/settings.rs:351-354, concat-api/src/lib.rs:444-447

#### Scenario: Headless export

- **WHEN** an export runs in a headless `concat --mcp` process on macOS, Windows or Android
- **THEN** decoders that follow the preference use the platform device where `hardware_wins`, as in the window, and `concat_version` lists `hardware-decode`

#### Scenario: 8-bit H.264 in the window

- **WHEN** hardware decode is on and a reader that decodes every frame reads an 8-bit H.264 source
- **THEN** the stream is decoded in software

---

### Requirement: Export binds to the requested timeline

The system SHALL derive every timeline-dependent part of an export from the exported timeline (named by `timelineId`, else the active one) by working on a copy of the project whose active timeline is the exported one: the empty-timeline check, frame size and rate defaults, colour space, canvas colour and HDR decision, the flattened clip list and its background, the painted titles and shapes, the cutout requests and the stabilize requests. The session's own project, and its `active_timeline_id`, are not changed. With no `timelineId`, the exported timeline is the one whose id equals `active_timeline_id`, falling back to the first timeline when none matches.

Evidence: concat-api/src/lib.rs:1319-1337, concat-api/src/lib.rs:963-1041

#### Scenario: Multi-timeline project

- **WHEN** a project has timelines A (active) and B and `export.run` names B
- **THEN** only timeline B's clips, titles, size, rate and colour space are rendered, and A is still active

##### Example: per-timeline settings

| Exported | Timeline size | Output size | Active afterwards |
| -------- | ------------- | ----------- | ----------------- |
| A (none named) | A 1920×1080 | 1920×1080 | A |
| B (`timelineId: "B"`) | B 1080×1920 | 1080×1920 | A |

#### Scenario: Stale active id

- **WHEN** no `timelineId` is sent and `active_timeline_id` names no existing timeline
- **THEN** the first timeline is flattened and exported

---

### Requirement: export.cancel cancels the named job

The system SHALL accept `export.cancel{job}` only for a job this API still tracks as queued or running (else `NotFound` "no job … is queued or running"). Cancelling raises that job's own flag and wakes the jobs waiting for the slot. A queued job then leaves the queue at once: it never claims the slot and ends as `cancelled`. A running job ends at its next check; its cutout analysis and stabilize measurement watch the job's own flag as well as their own, so an analysis that starts in the instant the flag is raised stops at once. The window's own Cancel button raises only the window's own export's flag, never an API job's. It SHALL NOT raise the flag of another job holding the shared slot, such as an export or consolidation the window started. `Stopper::cancel_all`, used at server shutdown, raises the flags of all this API's queued and running jobs and wakes the waiting ones.

Evidence: concat-api/src/lib.rs:1221-1238, concat-host/src/jobs.rs:135-150, concat/src/panes/export.rs:97-110

#### Scenario: Cancel by job id

- **WHEN** `export.cancel{job:"j1"}` is sent while j1 runs
- **THEN** j1's flag is raised and j1 ends as cancelled

#### Scenario: Cancel a queued job

- **WHEN** j1 runs, j2 is queued, and `export.cancel{job:"j2"}` is sent
- **THEN** j2 ends as cancelled without rendering while j1 is still running, and j1 keeps running

#### Scenario: The window's export is not touched

- **WHEN** the window's own export holds the shared slot and the API cancels its queued job j3
- **THEN** the window's export keeps running and j3 ends as cancelled

#### Scenario: The window's Cancel button

- **WHEN** an API job holds the slot and the person clicks Cancel in the window's export pane
- **THEN** the API job keeps running

---

### Requirement: Alpha codecs and the canvas

The system SHALL accept `codec` as `h264`, `hevc`, `av1`, `prores-4444` or `vp9-alpha`, case-insensitive and with the other spellings `VideoCodec::parse` takes (such as `avc`, `h265`, `prores` and `vp9_alpha`; plain `vp9` is not one), and SHALL refuse any other name as `invalid` naming the five. `h264`, `hevc` and `av1` SHALL write an MP4 under whatever output name they are given; `prores-4444` SHALL be written to a `.mov` and `vp9-alpha` to a `.webm`, and an output whose extension is not the codec's container SHALL fail the job with `export.failed` when it runs, the call itself being accepted. `prores-4444` SHALL be ten-bit and limited-range whatever is asked, its quality set by the profile and not by `crf`; `vp9-alpha` SHALL be eight-bit, keep the asked range, and encode at constant quality `crf` + 12 (at most 63). Each SHALL be written by one CPU encoder (`prores_ks`, `libvpx-vp9`), with AAC sound in the `.mov` and Opus sound in the `.webm`. An HDR timeline SHALL be accepted with either, unlike H.264, and written SDR, tone-mapped by the compositor. Wherever no picture covers the frame the file SHALL show the exported timeline's `canvas` colour: `prores-4444` and `vp9-alpha` keep the frame's alpha, and for `h264`, `hevc` and `av1` a canvas with alpha below 255 SHALL be laid over black before the frame is drawn, so a soft edge or a glow is composited against black rather than left as a solid halo.

Evidence: concat-media/src/encode.rs:35-144, concat-media/src/encode.rs:184-190, concat-media/src/encode.rs:1091-1133, concat-media/src/encode.rs:1259-1276, concat-api/src/lib.rs:987-1001, concat-api/src/lib.rs:1507-1515, concat-export/src/lib.rs:1086-1104, concat-export/src/lib.rs:1168-1176, concat-media/src/audio.rs:607-639, concat-export/src/lib.rs:1712-1719, concat-export/src/lib.rs:1039-1057, concat-export/src/lib.rs:2699-2710, concat-host/src/export.rs:75-103, concat-render/src/gpu.rs:3998-4011

#### Scenario: ProRes to an .mp4 name

- **WHEN** a caller sends `export.run` with `codec: "prores-4444"` and an `output` ending in `.mp4`
- **THEN** the call is accepted with a job id, and the job ends with `export.failed` whose error says ProRes 4444 is written to a .mov file

#### Scenario: Clear canvas to H.264

- **WHEN** the exported timeline's canvas is `[0, 0, 0, 0]` and it is exported with the default codec
- **THEN** every pixel no picture covers is opaque black in the file, and a half-transparent edge is blended over black

#### Scenario: Clear canvas to VP9 alpha

- **WHEN** the same timeline is exported with `codec: "vp9-alpha"` to a `.webm`
- **THEN** the file's frames carry an alpha plane that is zero where no picture covers the frame

#### Scenario: HDR timeline to an alpha codec

- **WHEN** an HDR timeline is exported with `codec: "prores-4444"` to a `.mov` and no `hdr` field
- **THEN** the call is accepted and the file is SDR

## Known Gaps

- An export keeps running after `project.close{save:false}` and the folder can be reopened meanwhile (verified headless, one `Api`: docs/research/2026-10-24-ai-ops/spike-2.3/close-mid-render.json); the window-plus-API case is not run, and closing during the export's cutout/stabilize pre-analysis lets the window's own analysis write the same caches at once, with frames silently exported uncut or unsteadied (read from code: docs/research/2026-10-24-ai-ops/spike-2.3/cache-concurrency.md) — concat-egy.2.3.
- `export.run` with `codec: h264` and `tenBit: true` passes validation, but since x264 left the builds (upstream 32945bca) no linked H.264 encoder takes ten-bit pictures, so the export finds no encoder to write it (concat-api/src/lib.rs:1016, concat-media/src/encode.rs:248-256, concat-media/src/encode.rs:766-781).
