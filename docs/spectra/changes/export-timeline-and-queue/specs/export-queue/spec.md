## Purpose

Lets a caller submit several exports at once and have them run one after another on the shared export slot, cancel or list them one by one, and keeps a person from quitting the window unknowingly while exports are running or waiting. It exists so an agent can render a series of episodes without an outside polling script and without blocking the person who uses the window.

## ADDED Requirements

### Requirement: Queued exports run in submission order

The system SHALL run the jobs queued on one `Exporter` slot one at a time, in the order they were accepted, each claiming the slot when every job accepted before it has claimed it and ended. A job with `queue: true` accepted while the slot is free and nothing is queued holds the slot before its call replies. While any job is queued, a claim that does not wait (the window's export, a consolidation, `export.run` without `queue`) is refused, so no job runs ahead of a queued one.

#### Scenario: Three episodes queued

- **WHEN** an agent sends three `export.run` calls with `queue: true` in a row (j1, j2, j3) on an idle slot
- **THEN** j1 runs while j2 and j3 are `queued`; j2 starts only after j1 ended, and j3 only after j2 ended

##### Example: states over time

| Moment | j1 | j2 | j3 |
| ------ | -- | -- | -- |
| after the three calls replied | running | queued | queued |
| j1 done | done | running | queued |
| j2 done | done | done | running |
| j3 done | done | done | done |

#### Scenario: Window export between two queued jobs

- **WHEN** j1 has just ended, j2 is queued, and the window starts its own export before j2 has taken the slot
- **THEN** the window's export is refused with the "already running" message and j2 runs next

### Requirement: Submitting several exports at once

The system SHALL accept `export.enqueue{path, release, jobs}`, where `jobs` is a non-empty list of `ExportSpec`s (their own `queue` and `release` are ignored), by validating every spec as `export.run` would, and only if all pass, accepting them all as queued jobs in list order and replying `Enqueued{jobs, released, reason}` with one `Started` per spec. If any spec fails, the call fails with that spec's error and its index, and no job is created, queued or released. The release decision is taken once, after all the jobs are accepted. The MCP tool `export_queue` wraps it, with `release` true when left out.

#### Scenario: Three timelines in one call

- **WHEN** an agent sends `export.enqueue` for one project with three specs naming timelines `ep1`, `ep2` and `ep3` and `release: true`, on a saved project with no cutout or stabilization
- **THEN** jobs j1, j2, j3 are accepted in that order, they render one after another, and the reply has `released: true`

#### Scenario: One bad spec

- **WHEN** the second of three specs names a timeline that does not exist
- **THEN** the call fails with `NotFound` naming that timeline and index 1, no job exists afterwards, and the project is still claimed

### Requirement: Queued jobs are independent

The system SHALL start the next queued job whether the job before it ended done, failed or cancelled. A job's failure or cancellation changes no other job's state.

#### Scenario: Failure in the middle

- **WHEN** j1, j2 and j3 are queued and j2 fails (for example its output folder cannot be written)
- **THEN** j2 ends as `failed` and j3 still runs and can end `done`

### Requirement: Listing the jobs

The system SHALL answer `export.list` with this API's job statuses (the same `JobStatus` shape as `export.status`): queued and running jobs in job-number order first, then finished jobs newest first, at most the 32 finished ones the Book keeps. The MCP tool `export_list` returns the same list.

#### Scenario: Mixed states

- **WHEN** j1 is done, j2 is running and j3 is queued
- **THEN** `export.list` returns j2, j3, j1 in that order with states running, queued, done

### Requirement: Version advertises the queue

The system SHALL list the capability `export-queue` in the `version` reply (MCP `concat_version`) of every build that accepts `timelineId`, `queue` and `release` on `export.run` and answers `export.enqueue` and `export.list`, so a caller can tell such a build from an older one, which ignores the unknown fields.

#### Scenario: Checking before using the queue

- **WHEN** a caller asks `version` of a build with this change
- **THEN** `capabilities` contains `"export-queue"`

### Requirement: Stopping the API stops its queue

The system SHALL, when an API's jobs are stopped as a whole (`Stopper::cancel_all` at server shutdown, or the headless MCP server finishing), raise the flags of all its queued and running jobs and wake the queued ones, so every queued job ends as `cancelled` without rendering and the running one ends at its next check; joining the job threads does not wait for another holder of the shared slot to end.

#### Scenario: Headless MCP exits with a queue

- **WHEN** a headless `concat --mcp` has j1 running and j2 queued and its standard input closes
- **THEN** j2 never starts rendering and j1 is cancelled

#### Scenario: Server stops while the window exports

- **WHEN** the window's own export holds the slot, the window's server has j2 queued, and the server is stopped
- **THEN** j2 ends as cancelled at once and the server's stop does not wait for the window's export

### Requirement: Window asks before quitting while exports run

The system SHALL, when the person closes the window by one of the window's own ways out (the title bar's close, the system's close request, the close-window menu item, the version switch), first check the window's shared `Exporter` slot: if a job (an export or a consolidation, started by the window or by an API) holds it or jobs are queued on it, the window shows a confirmation that names how many would stop, keeps the window shown, and does nothing else until it is answered. Cancelling the confirmation leaves the window, the project and every job as they were. Confirming resumes the same way out that was interrupted - a plain close, or the version switch with its relaunch - exactly as it runs without jobs (save, release, quit), skipping this check once; a save that fails still leads to the existing quit-without-saving confirmation. With nothing holding the slot and nothing queued, closing behaves as before with no extra confirmation. Quitting through the system's terminate (on a Mac, ⌘Q and the Dock's Quit) and the operating system ending the app show no confirmation.

#### Scenario: AI export running

- **WHEN** an export started through the API is rendering and the person clicks the window's close button
- **THEN** a confirmation says that one export would stop, and the window stays open with the export running until it is answered

#### Scenario: Keep exporting

- **WHEN** the confirmation is shown and the person cancels it
- **THEN** the window stays open, the project stays open, and the export goes on

#### Scenario: Quit anyway

- **WHEN** the confirmation is shown for one running and two queued exports and the person confirms
- **THEN** the close goes on as without exports, and all three exports end

#### Scenario: Version switch resumes after confirming

- **WHEN** the person switches Concat version from Settings while an export runs, and confirms the export confirmation
- **THEN** the switch goes on and relaunches as it does without exports

#### Scenario: Nothing exporting

- **WHEN** no job holds the slot and none is queued and the person closes the window
- **THEN** no export confirmation is shown
