# project-ownership Specification

## Purpose

As-is baseline of who may hold a project folder open: the in-process register (`OpenProjects`) shared by a window and the API it embeds, the cross-process `concat.lock` file, how the API (`project.open` / `project.close`) and the window (`Studio::open_project`) claim, refuse and release a folder, and which MCP backend shares which register. Describes current code, not intended behaviour.

## Requirements

### Requirement: Holders and refusals

The system SHALL identify an in-process holder as `Holder::Window` ("the window") or `Holder::Api` ("the API"), and SHALL express a failed claim as `Refusal::Here(holder)` (the other side of this process holds it) or `Refusal::Elsewhere(owner)` (another process holds it, `owner` read from its lock file). `Refusal` displays as "open in the window" / "open in the API", or "open in a Concat window" / "open in another Concat process" with "(process PID)" appended when the lock file names a pid.

Evidence: concat-api/src/lib.rs:115-163

#### Scenario: Refusal text for another window

- **WHEN** a claim is refused because another process whose lock role is "window" with pid 4242 holds the folder
- **THEN** the refusal reads "open in a Concat window (process 4242)"

---
### Requirement: Claim keyed by canonical path

The system SHALL key every claim by the canonicalized folder path, falling back to the path as given when it cannot be canonicalized. `OpenProjects` is a cheaply cloned `Arc<Mutex<BTreeMap<..>>>`; every clone is the same register.

Evidence: concat-api/src/lib.rs:180-182, concat-api/src/lib.rs:1230-1234

#### Scenario: Same folder through a symlink

- **WHEN** the window holds `/a/Cut` and the API claims a symlink that resolves to `/a/Cut`
- **THEN** both resolve to the same key and the API is refused with `Refusal::Here(Window)`

---
### Requirement: OpenProjects::claim

The system SHALL, when claiming a folder for a holder: return Ok if the same holder already holds it; return `Refusal::Here(other)` if the other in-process holder holds it; otherwise take `concat.lock` with role "window" or "api" and register the claim. A lock held by another process yields `Refusal::Elsewhere(owner)`; so does contention that outlasts the lock's retry attempts (another process kept taking and letting go of `concat.lock`), which `acquire` reports as `LockError::Held` with an unknown owner (no pid, empty role), and which registers no claim. Only a lock that fails with an I/O error (folder not writable, no locking support) still registers the claim, without a lock.

Evidence: concat-api/src/lib.rs:185-220, concat-host/src/lock.rs:135-143

#### Scenario: Claim the same folder twice as the same holder

- **WHEN** the API claims a folder it already holds
- **THEN** the claim succeeds and no new lock is taken

#### Scenario: Read-only folder

- **WHEN** a folder's `concat.lock` cannot be created
- **THEN** the claim succeeds with no cross-process guard

#### Scenario: Contention exhausts the lock's attempts

- **WHEN** another process closes and reopens the folder on every one of the claim's lock attempts, so each lock taken is on a file that is no longer at the path
- **THEN** the claim is refused with `Refusal::Elsewhere` and no claim is registered, rather than succeeding with no lock

---
### Requirement: Release and holder query

The system SHALL let `OpenProjects::release(path)` remove the claim for that folder whoever holds it, dropping its lock, and `OpenProjects::holder(path)` report the in-process holder or `None`.

Evidence: concat-api/src/lib.rs:221-239

#### Scenario: Release by either side

- **WHEN** `release` is called for a folder the window holds
- **THEN** the claim and its lock are removed regardless of the caller

---
### Requirement: Cross-process lock file

The system SHALL guard a folder across processes with `concat.lock` in that folder: opened read/write/create without truncation, locked exclusively without waiting (`flock` via `File::try_lock` on Unix, `LockFileEx` on one byte on Windows), re-checked to still be the file at the path, retried up to 4 times, then rewritten as `PID\nROLE\nSTARTED_MS\n`. Dropping the lock removes the file first and then unlocks. Because the lock is the OS's, a crashed process releases it and the next opener takes over the leftover file.

Evidence: concat-host/src/lock.rs:1-27, concat-host/src/lock.rs:34-40, concat-host/src/lock.rs:81-141, concat-host/src/lock.rs:160-170

#### Scenario: Stale lock file from a crashed process

- **WHEN** `concat.lock` exists but no live process holds the OS lock on it
- **THEN** `acquire` succeeds and overwrites the file with its own pid, role and start time

#### Scenario: Live holder

- **WHEN** another live process holds the OS lock
- **THEN** `acquire` returns `LockError::Held(owner)`

---
### Requirement: Lock owner parsing

The system SHALL read a held lock file's owner as only its first two lines: `pid` (parsed as u32, absent if unparsable) and `role` ("window", "api", or empty). The third line (start time) is written but not parsed. `ProjectLock::holder(folder)` probes with a shared lock and reports the owner unless nobody or this process holds it; it is called only from tests.

Evidence: concat-host/src/lock.rs:49-56, concat-host/src/lock.rs:143-158, concat-host/src/lock.rs:235-245, concat-host/src/lock.rs:265, concat-host/src/lock.rs:277

#### Scenario: Owner of a lock written by this build

- **WHEN** a refused process reads a lock file containing "4242\napi\n1730000000000\n"
- **THEN** the owner is pid 4242, role "api", and the start time is ignored

---
### Requirement: API project.open claims as the API

The system SHALL, on `project.open`, return the existing session's view when the canonical folder is already open in this API; otherwise read the project and claim it as `Holder::Api`. A refusal fails with `ErrorCode::Refused` "<path> is <refusal>", suffixed with how to go through the window (`concat --mcp window`, Settings > Automation) when the holder is another process with role "window", or ". Close it there first" for another non-window process. If the session then fails to open, the claim is released. On success the project is remembered in recents (failure ignored).

Evidence: concat-api/src/lib.rs:569-647

#### Scenario: Window in the same process holds the folder

- **WHEN** the embedded API's `project.open` targets the folder on screen
- **THEN** it fails with `Refused` "<path> is open in the window" and no hint suffix

#### Scenario: Another window process holds the folder

- **WHEN** a headless `concat --mcp` opens a folder held by a Concat window process
- **THEN** it fails with `Refused` naming that window's pid and telling the agent to use `concat --mcp window`

---
### Requirement: API project.close

The system SHALL, on `project.close{path, save}`, save first when `save` is true (a failed save aborts the close and keeps the claim), then drop the session and release the claim; a folder not open in this API fails with `ErrorCode::NotOpen` "<path> is not open - open it first". `save` defaults to false, dropping unsaved edits. The close does not consult running export jobs.

Evidence: concat-api/src/message.rs:78-88, concat-api/src/lib.rs:649-664, concat-api/src/lib.rs:1236-1241

#### Scenario: Close without saving

- **WHEN** `project.close{path}` is sent for an open project with unsaved edits
- **THEN** the edits are dropped, the session is removed and the folder's claim and lock are released

#### Scenario: Close while exporting

- **WHEN** `project.close` is sent while a job started from that project is running
- **THEN** the close proceeds without checking or cancelling the job

---
### Requirement: Window opens a project

The system SHALL, in `Studio::open_project`, return Ok without change if the requested folder is already the one on screen; otherwise first save and release the project on screen (a failed save returns "studio.couldNotSave" and keeps it open), then claim the new folder as `Holder::Window`. `Refusal::Here(_)` returns the localized `studio.projectOpenThroughRemote` text, discarding which holder it was; `Refusal::Elsewhere(owner)` logs a warning and returns `studio.projectOpenElsewhere` with the pid (or "?"). Callers show the error as a failure toast via `Studio::notify`.

Evidence: concat/src/studio/project_files.rs:12-51, concat/src/studio/project_files.rs:263-281, concat/src/studio/publish.rs:14-18, concat/src/panes/start.rs:337-340, concat/src/lib.rs:2669-2680, concat/locales/en.json:744-745

#### Scenario: Recent project held by the embedded API

- **WHEN** the user picks a recent project that the window's own API server has open
- **THEN** the project on screen (if any) has already been saved and released, and a failure toast "This project is open through the Remote API" is shown

---
### Requirement: Window release of a project

The system SHALL, when the window lets a project go, cancel the window's cutout, stabilize, enhance and reverse workers, stop autosave, and release the folder's claim in the shared register before dropping the session.

Evidence: concat/src/studio/project_files.rs:291-317

#### Scenario: Switching projects

- **WHEN** the window opens a different project
- **THEN** the previous folder's claim and `concat.lock` are released after a successful save

---
### Requirement: Register and slot sharing between window and embedded API

The system SHALL give the window's API server the window's own `OpenProjects` register and `Exporter` slot (`share_open_projects`, `share_exporter`) when the Automation server starts, so within one process a folder is held by at most one of window/API and one export runs at a time. A standalone `Api` (headless MCP, tests) starts with its own empty register and slot.

Evidence: concat/src/host.rs:56-61, concat/src/host.rs:89, concat/src/panes/settings.rs:828-873, concat-api/src/lib.rs:311-333, concat-api/src/lib.rs:378-390

#### Scenario: Embedded server

- **WHEN** Settings > Automation starts the server in a window process
- **THEN** the server's `Api` refuses folders the window holds with `Refusal::Here(Window)`

---
### Requirement: MCP backend selection determines ownership domain

The system SHALL choose the MCP backend by mode: `window` requires the window's server; `headless` uses an in-process `Api`; `auto` (default) uses the window's server when reachable and falls back to headless, logging why. A headless backend shares no register with any window and is excluded from a window's folders only by `concat.lock`.

Evidence: concat-mcp/src/backend.rs:1-22, concat-mcp/src/backend.rs:49-115, concat-mcp/src/backend.rs:203-226

#### Scenario: Auto with no window server

- **WHEN** `concat --mcp` starts in auto mode and no window server is discoverable
- **THEN** it runs headless, and opening a folder the window holds is refused via `Refusal::Elsewhere`

---
### Requirement: Export release goes through OpenProjects::release

The system SHALL, when `export.run` or `export.enqueue` is accepted with `release: true` (the MCP `export_start` and `export_queue` default), decide right after its jobs are started or queued whether to release the project, and report the decision in the reply as `released` (true or false) with a `reason` when false:

1. When the exported timeline of any job of this call, or of any queued or running job this API holds on the same project folder, has a non-empty cutout or stabilize request list (the same lists the job's pre-analysis works from: cutouts on picture clips, stabilization on video clips), the project is not released: `released: false`, `reason: "analysis-cache"`. The window's own analysis and a job's pre-analysis would otherwise write the same caches.
2. Otherwise, when the session has unsaved edits, the project is not released: `released: false`, `reason: "unsaved"`. Nothing is saved on the caller's behalf.
3. Otherwise the session is dropped and the claim is removed through `OpenProjects::release`, exactly as `project.close{save:false}` does, and the reply has `released: true`. The jobs keep running from their snapshots; another holder (the window, or another API session) can claim the folder while they run, and the caller has to `project.open` again to edit or to export that project again.

Whether a session has unsaved edits is decided by an edit revision kept per API session: it advances on every applied command - including view-state commands kept out of the undo history, such as selecting or moving a timeline tab, since they change the saved document - and on every undo or redo that did something; the session records the revision at which it was last opened or saved, and it has unsaved edits exactly when the two differ. Undoing back to the saved state still counts as unsaved, while a refused command or an undo with nothing to undo does not count.

A project that is not released stays open and claimed as before the call. Without `release`, or with `release: false`, nothing is released and the reply has `released: false` and no `reason`. A call that fails creates no job and releases nothing.

Evidence: concat-api/src/lib.rs:797-808, concat-api/src/job.rs:216-222, concat-host/src/session.rs:313-327, concat-api/src/lib.rs:226

#### Scenario: Released after submit

- **WHEN** an agent sends `export_start` for a saved project with no cutout or stabilization, and the job starts
- **THEN** the reply has `released: true`, and the window can open the folder while the job renders and the job still writes a complete file

#### Scenario: Unsaved edits keep the project

- **WHEN** the agent edited the project after its last `project.save` and sends `export_start`
- **THEN** the job starts, the reply has `released: false` and `reason: "unsaved"`, and the project is still open in the API with its edits

#### Scenario: Analysis keeps the project

- **WHEN** a clip on the exported timeline has a cutout switched on and the agent sends `export_start`
- **THEN** the job starts, the reply has `released: false` and `reason: "analysis-cache"`, and the project stays claimed

#### Scenario: An earlier job's analysis keeps the project

- **WHEN** j1 exports timeline A, which has a stabilized clip, and is still queued or running, and the agent sends `export_start` for timeline B of the same project, which has none
- **THEN** j2 is accepted, the reply has `released: false` and `reason: "analysis-cache"`, and the project stays claimed

#### Scenario: Save clears unsaved edits

- **WHEN** a session applies an edit, `project.save` succeeds, and the agent sends `export_start`
- **THEN** the reply has `released: true`

#### Scenario: A moved timeline tab counts as unsaved

- **WHEN** a session is saved, then a timeline tab is moved, and the agent sends `export_start`
- **THEN** the reply has `released: false` and `reason: "unsaved"`

#### Scenario: Undo after save still counts as unsaved

- **WHEN** a session is saved, then an edit is applied and undone, and the agent sends `export_start`
- **THEN** the reply has `released: false` and `reason: "unsaved"`

##### Example: release decision

| Analysis needed by this call's timelines | Analysis needed by another live job on the folder | Unsaved edits | `release` | Reply |
| --- | --- | --- | --- | --- |
| no | no | no | true | `released: true` |
| no | no | yes | true | `released: false`, `reason: "unsaved"` |
| yes | no | no | true | `released: false`, `reason: "analysis-cache"` |
| no | yes | no | true | `released: false`, `reason: "analysis-cache"` |
| yes | no | yes | true | `released: false`, `reason: "analysis-cache"` |
| no | no | no | false or absent | `released: false`, no `reason` |

## Known Gaps

- The window's refusal for `Refusal::Here` discards the holder and neither path shows since when the folder is held (`started` is written to `concat.lock` but not parsed); there is no take-over flow from the window — concat-egy.2.4. An export releases the API's claim on its own only when asked (`release`, the MCP default) and only for a saved project whose live jobs need no cutout or stabilize analysis; otherwise it keeps the claim until `project.close` (reply `reason` `unsaved` or `analysis-cache`), and the cache race of the gap below is avoided, not fixed (concat-egy.2.13).
- A running export survives `project.close{save:false}` and the folder can be reopened meanwhile (verified headless, one `Api`: docs/research/2026-10-24-ai-ops/spike-2.3/close-mid-render.json); window and API each own separate `Cutouts`/`Stabilizers` registries with nothing shared to dedup them, so a window that reopens the folder while the API's export is still in its cutout/stabilize pre-analysis writes the same mask and motion caches at once — plain overwrites, no completion marker, one shared `motion.part` — and frames can silently export uncut or unsteadied (read from code, not run: docs/research/2026-10-24-ai-ops/spike-2.3/cache-concurrency.md) — concat-egy.2.3.
