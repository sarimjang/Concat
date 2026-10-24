# export-pipeline Specification

## Purpose

As-is baseline of how an open project is rendered to a file through the API (`export.run` / `export.status` / `export.cancel`) and its MCP wrappers (`export_start` / `export_status` / `export_wait` / `export_cancel`): request parameters, which timeline is flattened, the one-at-a-time export slot, the per-API job registry, progress reporting, and the encoder/decoder threading and hardware switches the render inherits. Describes current code, not intended behaviour.

## Requirements

### Requirement: export.run request parameters

The system SHALL accept `export.run` with a project `path` plus a flattened `ExportSpec` whose only fields are `output` (required), `crf`, `preset`, `width`, `height`, `rateNum`, `rateDen`, `codec`, `tenBit`, `colorRange` and `hdr` (all optional, camelCase). The request carries no timeline selector.

Evidence: concat-api/src/message.rs:205-212, concat-api/src/message.rs:262-309

#### Scenario: Minimal request

- **WHEN** a caller sends `export.run` with `path` and `output` only
- **THEN** the request is accepted as an `ExportRun` with every other `ExportSpec` field absent

#### Scenario: No timeline field exists

- **WHEN** a caller wants to export a timeline other than the active one
- **THEN** there is no `ExportSpec` field to name it; the export uses the active timeline (see "Export binds to the active timeline")

### Requirement: export.run defaults and validation order

The system SHALL validate an `export.run` in this order and fill defaults as follows: the `output` path must pass `writable` (when write roots are configured) else `Refused`; the project must be open else `NotOpen`; the active timeline must have at least one clip else `Refused` "There is nothing on the timeline to export"; width/height default to the active timeline's and pass `checked_size`; `crf` above 63 is `invalid`; rate defaults to the active timeline's and passes `checked_rate`; `hdr` is true only when the active timeline's colour space is HDR and `spec.hdr` is not false; codec defaults to H.264, or HEVC when `hdr`; H.264 with `hdr` is `invalid`; colour range defaults to limited; `crf` defaults to 20 and `preset` to "medium"; rate mode is always VBR with bitrate 0.

Evidence: concat-api/src/lib.rs:62-64, concat-api/src/lib.rs:91-94, concat-api/src/lib.rs:664-718, concat-api/src/lib.rs:379-404

#### Scenario: Empty active timeline

- **WHEN** `export.run` is sent for an open project whose active timeline has no clips
- **THEN** the call fails with `ErrorCode::Refused` and no job is created

#### Scenario: HDR timeline with explicit H.264

- **WHEN** the active timeline's colour space is HDR, `hdr` is absent and `codec` is "h264"
- **THEN** the call fails as invalid ("H.264 does not carry HDR")

#### Scenario: Defaults

- **WHEN** only `path` and `output` are given on an SDR timeline
- **THEN** the job renders H.264, crf 20, preset "medium", limited range, eight bits, at the active timeline's size and rate

### Requirement: Export binds to the active timeline

The system SHALL derive every timeline-dependent part of an export from the project's active timeline: the empty-timeline check, frame size and rate (`Session::settings`), colour space (`Session::video`), the flattened clip list (`Session::flattened_clips` passes `None` as the timeline id), titles, cutout requests and stabilize requests. The active timeline is the one whose id equals `active_timeline_id`, falling back to the first timeline when none matches.

Evidence: concat-api/src/lib.rs:666, concat-host/src/session.rs:177-191, concat-host/src/session.rs:306-311, concat-host/src/titles.rs:228, concat-host/src/cutout.rs:163, concat-host/src/stabilize.rs:93, concat-project/src/model.rs:2679-2684, concat-export/src/flatten.rs:220-228

#### Scenario: Multi-timeline project

- **WHEN** a project has timelines A (active) and B and `export.run` is sent
- **THEN** only timeline A's clips, titles, size, rate and colour space are rendered

#### Scenario: Stale active id

- **WHEN** `active_timeline_id` names no existing timeline
- **THEN** the first timeline is flattened and exported

### Requirement: Flattening can target a named timeline at engine level

The system SHALL expose `concat_export::flatten::flatten_timeline_in(project, timeline_id, project_dir)`, which flattens the timeline named by `timeline_id`, or the active one when `None`, falling back to the first timeline when the named one does not exist; text and shape clips are excluded (titles rejoin as stills), and clips whose track or media is missing are skipped. Only `project_dir: Some(..)` lets cutout masks and stabilization data render.

Evidence: concat-export/src/flatten.rs:25-60, concat-export/src/flatten.rs:96, concat-export/src/flatten.rs:220-228

#### Scenario: Unknown timeline id at engine level

- **WHEN** `flatten_timeline_in` is called with a `timeline_id` that matches no timeline
- **THEN** it silently flattens the first timeline instead of failing

### Requirement: Export request snapshot

The system SHALL build the complete render input on the API thread before the job starts: the `ExportRequest` (from `export::request`, with the spec's width/height/rate written over the timeline's), the painted title stills, and the lists of outstanding cutout analyses and stabilize measurements. The spawned `ExportJob` owns only this snapshot plus shared `Arc<Cutouts>`, `Arc<Stabilizers>` and the event sink; it holds no reference to the `Session` or `Api`.

Evidence: concat-api/src/lib.rs:720-737, concat-api/src/lib.rs:752-761, concat-api/src/lib.rs:917-927, concat-host/src/export.rs:66-88

#### Scenario: Edit after start

- **WHEN** the project is edited after `export.run` returned
- **THEN** the running job keeps rendering the request built at start (it has no handle on the session)

### Requirement: One export slot at a time

The system SHALL allow at most one export per `Exporter` slot: `Exporter::begin` claims a `SingleFlight` slot and refuses a second claim with "a export is already running - wait for it or cancel it first", which `export.run` returns as `ErrorCode::Busy`; the slot is freed when the job's claim is dropped at the end of the job thread. In a window process the API's slot is replaced by the window's own via `share_exporter`, so window exports and API exports exclude each other.

Evidence: concat-host/src/jobs.rs:38-57, concat-host/src/jobs.rs:98-110, concat-host/src/export.rs:132-159, concat-api/src/lib.rs:739-742, concat-api/src/lib.rs:347-351, concat/src/panes/settings.rs:657-663

#### Scenario: Second export while one runs

- **WHEN** an export is running (from the window or the API) and `export.run` is sent
- **THEN** the call fails with `ErrorCode::Busy` and no job id is minted

### Requirement: Job identity and registry (Book)

The system SHALL name each started job `j1`, `j2`, … from a counter owned by one `Api` instance and return `Started{job, path, output}`. Each `Api` owns one `Book` that records running jobs' stop flags and states and keeps the last 32 finished job statuses; the Book is fed by wrapping the event sink at construction, so it updates even when the caller's sink discards events. A job thread that ends without a terminal event is recorded as failed ("the job ended without a result") on the next reap.

Evidence: concat-api/src/lib.rs:282-305, concat-api/src/lib.rs:884-913, concat-api/src/job.rs:24-56, concat-api/src/job.rs:58-131, concat-api/src/message.rs:392-402

#### Scenario: Finished job falls out of the registry

- **WHEN** more than 32 jobs have finished since a given job ended
- **THEN** `export.status` for that job fails with `ErrorCode::NotFound`

#### Scenario: Two API instances

- **WHEN** a headless `concat --mcp` and a window's server each start an export
- **THEN** both may be named `j1`, and each one's `export.status` only knows its own

### Requirement: export.status reply

The system SHALL answer `export.status{job}` by reaping ended threads and returning the Book's `JobStatus` (`job`, `path`, `output`, `state` running|done|cancelled|failed, optional `stage`, `frame`, `total`, `fraction` 0..1, `width`/`height` once done, `error` once failed or cancelled), or `ErrorCode::NotFound` when the Book has no such job.

Evidence: concat-api/src/lib.rs:331-341, concat-api/src/message.rs:404-448, concat-api/src/job.rs:133-145

#### Scenario: Unknown job

- **WHEN** `export.status` names a job this API never started
- **THEN** it fails with `ErrorCode::NotFound` "no job … : it never ran, or ended long ago"

### Requirement: Output length is the timeline's own frame count

The system SHALL render `total_frames = rate.frames_in(end)`, where `end` is the maximum over all flattened clips (audio and hidden ones included) of the clip's frame-grid-quantised start plus its quantised duration, not the f64 seconds' sum rounded. An export whose count is not positive fails with "the timeline is empty". The audio mix uses the same `end`, so the video and audio tracks have equal length.

Evidence: concat-export/src/lib.rs:1205-1208, concat-export/src/lib.rs:1253, concat-export/src/lib.rs:1281-1288; test `the_exported_frame_count_is_the_timelines_own`

#### Scenario: Last frame drawn

- **WHEN** a timeline ends between two frame-grid points
- **THEN** the export draws the timeline's own last frame and no black frame follows it

### Requirement: Job phases and progress reporting

The system SHALL run a job's phases in order on its own thread: outstanding cutout analyses (events `cutout.progress`, Book stage "cutout"), outstanding stabilize measurements (`stabilize.progress`, stage "stabilize"), then the render, which reports `export.progress` with stage "rendering" at frame index multiples of 15 or after at least 1 s since the last report. If the hardware encoder stops taking frames (an `Error::Stalled` with `hardware: true`, no frame accepted for 10 s) during the render or at its finish, the render starts again once from frame 0 with `EncodeOptions.software_only = true`, first emitting progress `(0, total)` with stage "rendering in software" and then reporting under that stage; any other encode failure, or a second stall, ends the job. Then "mixing audio" and "muxing" when the timeline has sound. The job ends with exactly one `export.done{output,width,height}` or `export.failed{error}` event, the error being `ErrorCode::Cancelled` when the slot's cancel flag was raised.

Evidence: concat-api/src/lib.rs:929-1000, concat-api/src/job.rs:65-91, concat-export/src/lib.rs:1243-1258, concat-export/src/lib.rs:1761-1766, concat-export/src/lib.rs:1966-1993, concat-export/src/lib.rs:2000-2023, concat-export/src/lib.rs:2038-2050, concat-media/src/encode.rs:1589

#### Scenario: Progress cadence on a slow render

- **WHEN** each frame takes longer than one second
- **THEN** a "rendering" progress event is emitted for every frame

#### Scenario: Hardware encoder stalls mid-render

- **WHEN** the hardware encoder accepts no frame for 10 s during the render
- **THEN** progress drops to frame 0 with stage "rendering in software" and the whole file is rendered again on a software encoder, once

#### Scenario: Cancelled render

- **WHEN** the slot's cancel flag is raised mid-render
- **THEN** the job ends with `export.failed` carrying `ErrorCode::Cancelled` and the Book records state `cancelled`

### Requirement: export.cancel cancels the slot, not the named job

The system SHALL accept `export.cancel{job}` only for a job whose thread this API still tracks (else `NotFound` "no job … is running"), and then cancel the API's cutout analysis, its stabilize measurement and the whole export slot via `Exporter::cancel`, which raises whichever job currently holds the (possibly window-shared) slot. By contrast `Stopper::cancel_all`, used at server shutdown, raises only this API's own jobs' per-job flags.

Evidence: concat-api/src/lib.rs:775-791, concat-host/src/jobs.rs:63-70, concat-api/src/lib.rs:248-270, concat-api/src/job.rs:147-155

#### Scenario: Cancel by job id

- **WHEN** `export.cancel{job:"j1"}` is sent while j1 runs
- **THEN** the slot's flag is raised and j1 ends as cancelled

### Requirement: Event delivery per transport

The system SHALL forward every job event to every JSON-RPC connection subscribed to the server's hub as a notification whose `method` is the event tag (`cutout.progress`, `stabilize.progress`, `export.progress`, `export.done`, `export.failed`) and whose params are the event's fields. The blocking `concat_server::client::Client` (used by the MCP window backend) reads past and drops these notifications, and the headless MCP backend constructs its `Api` with a sink that discards events.

Evidence: concat-api/src/message.rs:645-715, concat-api/src/rpc.rs:121-130, concat-server/src/json.rs:324-330, concat-server/src/client.rs:1-10, concat-mcp/src/backend.rs:177-180

#### Scenario: MCP client

- **WHEN** an export runs on behalf of `concat --mcp`
- **THEN** the MCP server learns of progress only by calling `export.status`

### Requirement: MCP export tools

The system SHALL expose `export_start` (wrapping `export.run`, described as rendering the active timeline), `export_status` (wrapping `export.status`), `export_cancel` (wrapping `export.cancel`) and `export_wait`. `export_wait` polls `export.status` every 250 ms for up to `timeoutSeconds` (default 60, capped at 600, must be a finite non-negative number), emits monotonically rising MCP progress over five weighted stages (cutout, stabilize, rendering, mixing audio, muxing — also accepting video/audio/mux, and counting "rendering in software" as rendering), returns the status once not running, returns the current status with a `note` when the time is up, and returns `Cancelled` "stopped waiting; the export goes on" when the MCP call is cancelled.

Evidence: concat-mcp/src/tools.rs:30-52, concat-mcp/src/tools.rs:47, concat-mcp/src/tools.rs:429-461, concat-mcp/src/tools.rs:825-884

#### Scenario: Wait timeout

- **WHEN** `export_wait` is called with `timeoutSeconds: 5` and the job is still running after 5 s
- **THEN** it returns the running status with `note` "still running: call export_wait again, or export_status"

### Requirement: Encoder threading

The system SHALL encode exports with `EncodeOptions{hardware: true, threads: 0}`, and SHALL always write `EncodeOptions.threads` into the codec context's `thread_count` before opening the encoder, so `threads == 0` lets the encoder count the cores instead of keeping libavcodec's per-encoder default (libx264's defaults already start at 0; libx265's and SVT-AV1's start at 1). For H.264 the encoder order is libx264 first on every desktop platform regardless of `hardware`; `hardware` only moves hardware HEVC/AV1 encoders ahead of software ones. On the one software retry after a hardware stall, `software_only` is set, which keeps only CPU encoders.

Evidence: concat-export/src/lib.rs:1731-1742, concat-media/src/encode.rs:284-288, concat-media/src/encode.rs:727-736, concat-media/src/encode.rs:104-141, concat-media/src/encode.rs:648-662, concat-media/src/encode.rs (test `zero_threads_opens_every_software_encoder_unpinned`)

#### Scenario: Default export encode

- **WHEN** an H.264 export runs on macOS
- **THEN** libx264 is tried first and Concat writes `thread_count = 0` before opening, so x264 picks its own thread count (the output's x264 SEI reads `threads=22` on a 15-core M5 Pro)

#### Scenario: Software encoder with default threads

- **WHEN** any linked software video encoder (libx264, libx265, libsvtav1, libaom-av1) is opened with `threads: 0`
- **THEN** the opened context's `thread_count` is not 1

### Requirement: Decoder threading

The system SHALL open every decoder with frame and slice threading and set `thread_count` to `DecodeOptions.threads` unconditionally, so 0 lets libavcodec count cores.

Evidence: concat-media/src/decode.rs:893-906

#### Scenario: Default decode

- **WHEN** a decoder is opened with default options (`threads: 0`)
- **THEN** `thread_count` is written as 0 and libavcodec picks the thread count

### Requirement: Hardware decode is a process-wide switch set by the window and the API

The system SHALL keep hardware decode as a process-wide atomic preference that starts as software (0) and is read by every reader that follows the preference. Production turns it on in two places: `set_hardware_decode(true)` in the window's Settings pane restore, and in `Api::new` (the API over the machine's directories), which every headless entry point - `concat --mcp` headless, the CLI, the server - goes through; `Api::with_dirs` (tests, embedders) leaves it as it is. `version` lists the capability `hardware-decode` while it is on. When on, the platform default device is VideoToolbox (macOS/iOS), D3D11VA (Windows), MediaCodec (Android) and none on Linux; a stream uses the device only when `hardware_wins` (not 8-bit H.264), and any failure falls back to software.

Evidence: concat-media/src/hardware.rs:20-26, concat-media/src/hardware.rs:94-105, concat-media/src/hardware.rs:208-218, concat-media/src/hardware.rs:436-451, concat/src/panes/settings.rs:233-236, concat-api/src/lib.rs:282

#### Scenario: Headless export

- **WHEN** an export runs in a headless `concat --mcp` process on macOS, Windows or Android
- **THEN** decoders that follow the preference use the platform device where `hardware_wins`, as in the window, and `concat_version` lists `hardware-decode`

#### Scenario: 8-bit H.264 in the window

- **WHEN** hardware decode is on and the source is 8-bit H.264
- **THEN** the stream is decoded in software

## Known Gaps

- No way to export a non-active timeline: `ExportSpec` has no `timelineId`, `Session::flattened_clips` hard-codes `None`, and six other paths read `active()`; switching via `selectTimeline` changes the saved `activeTimelineId` (concat-project/src/doc.rs:359) — concat-egy.2.1.
- No export queue (second export is `Busy`), `export.cancel` cancels the shared slot rather than the named job, and MCP receives no completion push (Client drops events; only `export_wait` polling, max 600 s) — concat-egy.2.2.
- An export keeps running after `project.close{save:false}` and the folder can be reopened meanwhile (verified headless, one `Api`: docs/research/2026-10-24-ai-ops/spike-2.3/close-mid-render.json); the window-plus-API case is not run, and closing during the export's cutout/stabilize pre-analysis lets the window's own analysis write the same caches at once, with frames silently exported uncut or unsteadied (read from code: docs/research/2026-10-24-ai-ops/spike-2.3/cache-concurrency.md) — concat-egy.2.3.
