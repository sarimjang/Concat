## Purpose

Lets a caller submit several exports at once and have them run one after another on the shared export slot, cancel or list them one by one, and keeps a person from quitting the window unknowingly while exports are running or waiting. It exists so an agent can render a series of episodes without an outside polling script and without blocking the person who uses the window.

## ADDED Requirements

### Requirement: Queued exports run in submission order

The system SHALL run the jobs queued on one `Exporter` slot one at a time, in the order their `export.run` calls were accepted, each claiming the slot when the job before it in the queue has ended and the slot is free. A job with `queue: true` that finds the slot free and no job ahead of it starts at once. A window export that finds the slot free takes it, even ahead of queued API jobs; the queued jobs then wait for it to end.

#### Scenario: Three episodes queued

- **WHEN** an agent sends three `export.run` calls with `queue: true` in a row (j1, j2, j3) on an idle slot
- **THEN** j1 runs while j2 and j3 are `queued`; j2 starts only after j1 ended, and j3 only after j2 ended

##### Example: states over time

| Moment | j1 | j2 | j3 |
| ------ | -- | -- | -- |
| after the three calls | running | queued | queued |
| j1 done | done | running | queued |
| j2 done | done | done | running |
| j3 done | done | done | done |

#### Scenario: Window export in between

- **WHEN** j1 has ended, j2 is queued, and the window starts its own export in the instant the slot is free
- **THEN** the window's export runs and j2 starts after it ends

### Requirement: Queued jobs are independent

The system SHALL start the next queued job whether the job before it ended done, failed or cancelled. A job's failure or cancellation changes no other job's state.

#### Scenario: Failure in the middle

- **WHEN** j1, j2 and j3 are queued and j2 fails (for example its output folder cannot be written)
- **THEN** j2 ends as `failed` and j3 still runs and can end `done`

### Requirement: Listing the jobs

The system SHALL answer `export.list` with this API's job statuses (the same `JobStatus` shape as `export.status`): queued and running jobs in submission order first, then finished jobs newest first, at most the 32 finished ones the Book keeps. The MCP tool `export_list` returns the same list.

#### Scenario: Mixed states

- **WHEN** j1 is done, j2 is running and j3 is queued
- **THEN** `export.list` returns j2, j3, j1 in that order with states running, queued, done

### Requirement: Version advertises the queue

The system SHALL list the capability `export-queue` in the `version` reply (MCP `concat_version`) of every build that accepts `timelineId`, `queue` and `release` on `export.run` and answers `export.list`, so a caller can tell such a build from an older one, which ignores the unknown fields.

#### Scenario: Checking before using the queue

- **WHEN** a caller asks `version` of a build with this change
- **THEN** `capabilities` contains `"export-queue"`

### Requirement: Stopping the API stops its queue

The system SHALL, when an API's jobs are stopped as a whole (`Stopper::cancel_all` at server shutdown, or the headless MCP server finishing), end every queued job of that API as `cancelled` without rendering it, and cancel its running job.

#### Scenario: Headless MCP exits with a queue

- **WHEN** a headless `concat --mcp` has j1 running and j2 queued and its standard input closes
- **THEN** j2 never starts rendering and j1 is cancelled

### Requirement: Window asks before quitting while exports run

The system SHALL, when the person closes the window by any of the window's own ways out (the title bar's close, the system's close request, the close-window menu item, the version switch), first check the window's shared `Exporter` slot: if an export holds it or jobs are queued on it, whether the window or an API started them, the window shows a confirmation that names how many exports would stop, and does nothing else until it is answered. Cancelling the confirmation leaves the window, the project and every export as they were. Confirming continues the close exactly as it runs without exports (save, release, quit), which then stops the exports. With no export holding the slot and none queued, closing behaves as before with no extra confirmation. When the operating system terminates the app, no confirmation is shown.

#### Scenario: AI export running

- **WHEN** an export started through the API is rendering and the person clicks the window's close button
- **THEN** a confirmation says that one export would stop, and the window stays open with the export running until it is answered

#### Scenario: Keep exporting

- **WHEN** the confirmation is shown and the person cancels it
- **THEN** the window stays open, the project stays open, and the export goes on

#### Scenario: Quit anyway

- **WHEN** the confirmation is shown for one running and two queued exports and the person confirms
- **THEN** the close goes on as without exports, and all three exports end

#### Scenario: Nothing exporting

- **WHEN** no export holds the slot and none is queued and the person closes the window
- **THEN** no export confirmation is shown
