## MODIFIED Requirements

### Requirement: export.run request parameters

The system SHALL accept `export.run` with a project `path` plus a flattened `ExportSpec` whose fields are `output` (required), `crf`, `preset`, `width`, `height`, `rateNum`, `rateDen`, `codec`, `tenBit`, `colorRange`, `hdr`, `timelineId`, `queue` and `release` (all optional, camelCase). `timelineId` names the timeline to export; `queue` (default false) asks to wait for a busy export slot instead of failing; `release` (default false) asks to release the project's claim once the job is submitted (see project-ownership "Export release goes through OpenProjects::release"). A request without the three new fields behaves exactly as before them.

Evidence: concat-api/src/message.rs:289-372, concat-api/src/message.rs:233-250, concat-api/src/message.rs:443-490

#### Scenario: Minimal request

- **WHEN** a caller sends `export.run` with `path` and `output` only
- **THEN** the request is accepted as an `ExportRun` with every other `ExportSpec` field absent, the active timeline is exported, a busy slot fails with `ErrorCode::Busy`, and the project stays claimed

#### Scenario: Named timeline

- **WHEN** a caller sends `export.run` with `timelineId: "tl6"` for a project whose active timeline is `tl1`
- **THEN** timeline `tl6` is exported and the project's `activeTimelineId` is still `tl1` afterwards, in memory and in the saved `concat.json`

### Requirement: export.run defaults and validation order

The system SHALL validate an `export.run` in this order and fill defaults as follows: the `output` path must pass `writable` (when write roots are configured) else `Refused`; the project must be open else `NotOpen`; the exported timeline is the one named by `timelineId`, or the active timeline when `timelineId` is absent, and a `timelineId` naming no timeline of the project fails with `NotFound` naming the id (no fallback to another timeline); the exported timeline must have at least one clip else `Refused` "There is nothing on the timeline to export"; width/height default to the exported timeline's and pass `checked_size`; `crf` above 63 is `invalid`; rate defaults to the exported timeline's and passes `checked_rate`; `hdr` is true only when the exported timeline's colour space is HDR and `spec.hdr` is not false; codec defaults to H.264, or HEVC when `hdr`; H.264 with `hdr` is `invalid`; colour range defaults to limited; `crf` defaults to 20 and `preset` to "medium"; rate mode is always VBR with bitrate 0. All of this is checked when the call is accepted, before it replies. A request that fails validation, or that fails with `Busy`, creates no job, queues nothing and releases nothing.

Evidence: concat-api/src/lib.rs:704-723, concat-api/src/lib.rs:814-890, concat-mcp/src/tools.rs:69-98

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

### Requirement: Export request snapshot

The system SHALL, when `export.run` (or `export.enqueue`) is accepted, take a copy of the session's project whose active timeline is the exported timeline, together with the spec and the project folder, and hand only that to the job; the job holds no reference to the `Session` or `Api`. The render input - the `ExportRequest` with the spec's width/height/rate written over the timeline's, the painted title and shape stills, and the outstanding cutout analyses and stabilize measurements - is built from that copy when the job takes the export slot. Editing, saving, closing or releasing the project after the call returned does not change what the job renders; media files are read when they are rendered.

Evidence: concat-api/src/lib.rs:1132-1187, concat-api/src/lib.rs:1203-1232, concat-host/src/export.rs:75-88

#### Scenario: Edit after start

- **WHEN** the project is edited after `export.run` returned
- **THEN** the running job keeps rendering the project as it was when the call was accepted (it has no handle on the session)

#### Scenario: Edit while queued

- **WHEN** a job is queued behind another export and the project is edited and saved before the queued job starts
- **THEN** the queued job renders the timeline as it was when its `export.run` was accepted

### Requirement: One export slot at a time

The system SHALL run at most one job per `Exporter` slot, where a job is an export or a media consolidation. A claim that does not wait - `Exporter::begin`, used by the window's export, by consolidation and by `export.run` without `queue` - is refused while a job holds the slot or any queued job is waiting for it, with "a export is already running - wait for it or cancel it first", which `export.run` without `queue` returns as `ErrorCode::Busy` with no job id minted. An `export.run` with `queue: true` never fails for a busy slot: when the slot is free and nothing is queued it holds the slot before replying, and otherwise its job is queued and claims the slot when it is its turn (see export-queue). The slot is freed when the job holding it ends, and waiting jobs are woken. In a window process the API's slot is replaced by the window's own via `share_exporter`, so window exports, consolidations and API exports exclude each other.

Evidence: concat-host/src/jobs.rs:26-160, concat-host/src/jobs.rs:165-245, concat-host/src/export.rs:160-200, concat/src/studio/consolidate.rs:40-44

#### Scenario: Second export while one runs

- **WHEN** an export is running (from the window or the API) and `export.run` without `queue` is sent
- **THEN** the call fails with `ErrorCode::Busy` and no job id is minted

#### Scenario: Second export queued

- **WHEN** an export is running and `export.run` with `queue: true` is sent
- **THEN** the call returns a job id at once, and that job's state is `queued` until the running export ends

#### Scenario: Window export while API jobs wait

- **WHEN** an API job is queued and the window's export is started
- **THEN** the window's export is refused with the "already running" message, and the queued job keeps its turn

### Requirement: Job identity and registry (Book)

The system SHALL name each accepted job `j1`, `j2`, … from a counter owned by one `Api` instance and return `Started{job, path, output, released, reason}` (`released` and `reason` per project-ownership's release requirement; `reason` absent when `released` is true or release was not asked). Each `Api` owns one `Book` that records each queued and running job's stop flag, project path, whether its timeline needs cutout or stabilize analysis, and status, ordered by the job's number (so `j10` follows `j9`), and keeps the last 32 finished job statuses; a job moves from queued to running when its thread takes the slot, and to finished only on a done, failed or cancelled outcome. The Book is fed by wrapping the event sink at construction, so it updates even when the caller's sink discards events. A job thread that ends without a terminal event is recorded as failed ("the job ended without a result") on the next reap. `export.list` returns this Book's statuses: queued and running jobs in job-number order, then finished ones, newest first.

Evidence: concat-api/src/job.rs:39-235, concat-api/src/lib.rs:894-954

#### Scenario: Finished job falls out of the registry

- **WHEN** more than 32 jobs have finished since a given job ended
- **THEN** `export.status` for that job fails with `ErrorCode::NotFound`

#### Scenario: Two API instances

- **WHEN** a headless `concat --mcp` and a window's server each start an export
- **THEN** both can be named `j1`, and each one's `export.status` and `export.list` only know its own

#### Scenario: Ten or more jobs

- **WHEN** twelve jobs are queued
- **THEN** `export.list` lists them j1, j2, …, j9, j10, j11, j12

### Requirement: export.status reply

The system SHALL answer `export.status{job}` by reaping ended threads and returning the Book's `JobStatus` (`job`, `path`, `output`, `state` queued|running|done|cancelled|failed, optional `stage` - "queued" while queued, `frame`, `total`, `fraction` 0..1, `width`/`height` and `bytes` (the written file's size, absent when it could not be read) once done, `error` once failed or cancelled), or `ErrorCode::NotFound` when the Book has no such job.

Evidence: concat-api/src/message.rs:490-580, concat-api/src/lib.rs:1248

#### Scenario: Unknown job

- **WHEN** `export.status` names a job this API never started
- **THEN** it fails with `ErrorCode::NotFound` "no job … : it never ran, or ended long ago"

#### Scenario: Done job reports its size

- **WHEN** a job has finished writing `out.mp4` of 1 234 567 bytes
- **THEN** its status has `state: "done"` and `bytes: 1234567`

#### Scenario: Queued job

- **WHEN** a job waits for the slot
- **THEN** its status has `state: "queued"` and `stage: "queued"`

### Requirement: Job phases and progress reporting

The system SHALL run a job's phases in order on its own thread, starting once the job holds the export slot and checking the job's own cancel flag before each phase: outstanding cutout analyses (events `cutout.progress`, Book stage "cutout"), outstanding stabilize measurements (`stabilize.progress`, stage "stabilize"), then the render, which reports `export.progress` with stage "rendering" at frame index multiples of 15 or after at least 1 s since the last report. If the hardware encoder stops taking frames (an `Error::Stalled` with `hardware: true`, no frame accepted for 10 s) during the render or at its finish, the render starts again once from frame 0 with `EncodeOptions.software_only = true`, first emitting progress `(0, total)` with stage "rendering in software" and then reporting under that stage; any other encode failure, or a second stall, ends the job. Then "mixing audio" and "muxing" when the timeline has sound. The job ends with exactly one `export.done{job,path,output,width,height,bytes}` or `export.failed{job,path,error}` event, the error being `ErrorCode::Cancelled` when the job's own cancel flag was raised. A queued job that is cancelled before it holds the slot ends with `export.failed` carrying `ErrorCode::Cancelled` and runs no phase.

Evidence: concat-api/src/lib.rs:1233-1300, concat-api/src/message.rs:803-812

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

### Requirement: MCP export tools

The system SHALL expose `export_start` (wrapping `export.run`), `export_queue` (wrapping `export.enqueue`), `export_status` (wrapping `export.status`), `export_list` (wrapping `export.list`), `export_cancel` (wrapping `export.cancel`) and `export_wait`. `export_start` is described as rendering the timeline named by `timelineId` or else the active one, and as queueing behind a running export and releasing the project by default, after which exporting the same project again needs `project_open` first and several timelines are better sent together with `export_queue`. `export_start` and `export_queue` fill `queue` and `release` with true when the caller leaves them out and pass an explicit false on, and their schema descriptions say so. `export_status` and `export_cancel` are described as covering queued jobs. In window mode the MCP server reads the window's `version` capabilities when it connects and again after each reconnect. When they lack `export-queue`: a call that sets `timelineId`, `queue` or `release` explicitly, and any `export_queue` or `export_list`, fails with `Invalid` saying the Concat window is too old, and nothing is sent; an `export_start` whose `queue` and `release` were only filled in by the MCP defaults is sent without them as a plain `export.run`, and its reply carries a note that the window neither queues nor releases. The MCP server never re-sends `export.run` or `export.enqueue` after reconnecting; it returns the error instead. `export_wait` polls `export.status` every 250 ms for up to `timeoutSeconds` (default 60, capped at 600, must be a finite non-negative number), treats `queued` as not finished and reports it as stage "queued" with no progress, emits monotonically rising MCP progress over five weighted stages (cutout, stabilize, rendering, mixing audio, muxing - also accepting video/audio/mux, and counting "rendering in software" as rendering), returns the status once neither queued nor running, returns the current status with a `note` when the time is up ("still queued: …" or "still running: call export_wait again, or export_status"), and returns `Cancelled` "stopped waiting; the export goes on" when the MCP call is cancelled.

Evidence: concat-mcp/src/tools.rs:69-98, concat-mcp/src/tools.rs:484-504, concat-mcp/src/tools.rs:684-700, concat-mcp/src/tools.rs:783, concat-mcp/src/tools.rs:958, concat-mcp/src/backend.rs:51-70, concat-mcp/src/backend.rs:199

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

## REMOVED Requirements

### Requirement: Export binds to the active timeline

**Reason**: An export now binds to the timeline named by `timelineId`, the active one only when none is named.

**Migration**: See "Export binds to the requested timeline". Callers that sent no `timelineId` see no difference.

### Requirement: export.cancel cancels the slot, not the named job

**Reason**: Cancelling raised whichever job held the shared slot, including an export the window started, and could not reach a queued job.

**Migration**: See "export.cancel cancels the named job". A caller that wants to stop the window's export uses the window.

## ADDED Requirements

### Requirement: Export binds to the requested timeline

The system SHALL derive every timeline-dependent part of an export from the exported timeline (named by `timelineId`, else the active one) by working on a copy of the project whose active timeline is the exported one: the empty-timeline check, frame size and rate defaults, colour space and HDR decision, the flattened clip list and its background, the painted titles and shapes, the cutout requests and the stabilize requests. The session's own project, and its `active_timeline_id`, are not changed. With no `timelineId`, the exported timeline is the one whose id equals `active_timeline_id`, falling back to the first timeline when none matches.

Evidence: concat-api/src/lib.rs:1076-1122, concat-api/src/lib.rs:814-890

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

### Requirement: export.cancel cancels the named job

The system SHALL accept `export.cancel{job}` only for a job this API still tracks as queued or running (else `NotFound` "no job … is queued or running"). Cancelling raises that job's own flag and wakes the jobs waiting for the slot. A queued job then leaves the queue at once: it never claims the slot and ends as `cancelled`. A running job ends at its next check; its cutout analysis and stabilize measurement watch the job's own flag as well as their own, so an analysis that starts in the instant the flag is raised stops at once. The window's own Cancel button raises only the window's own export's flag, never an API job's. It SHALL NOT raise the flag of another job holding the shared slot, such as an export or consolidation the window started. `Stopper::cancel_all`, used at server shutdown, raises the flags of all this API's queued and running jobs and wakes the waiting ones.

Evidence: concat-api/src/lib.rs:960-987, concat-host/src/jobs.rs:135-150, concat/src/panes/export.rs:97-110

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
