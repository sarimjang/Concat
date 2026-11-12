# project-ownership Specification

## Purpose

As-is baseline of who may hold a project folder open: the in-process register (`OpenProjects`) shared by a window and the API it embeds, the cross-process `concat.lock` file, how the API (`project.open` / `project.close`) and the window (`Studio::open_project`) claim, refuse and release a folder, and which MCP backend shares which register. Describes current code, not intended behaviour.

## Requirements

### Requirement: Holders and refusals

The system SHALL identify an in-process holder as `Holder::Window` ("the window") or `Holder::Api` ("the API"). Every holder description SHALL include its role, an optional pid, and optional epoch-millisecond start time. A failed claim SHALL be `Refusal::Here(owner)` for the other side of this process, `Refusal::Elsewhere(owner)` for another process, or `Refusal::Unsafe(reason)` when an OS lock was obtained but its owner record could not be completed. Refusal display SHALL name the holder and include pid/start time when present; unsafe refusal SHALL display its actionable reason.

#### Scenario: Refusal text for another window

- **WHEN** another process's window with pid 4242 and start time 1730000000000 holds the folder
- **THEN** the refusal identifies a Concat window, pid 4242 and that start time

#### Scenario: Embedded API owner

- **WHEN** the embedded API has held a folder since 1730000000000
- **THEN** `Refusal::Here` carries role API and that start time for the window handoff UI

---
### Requirement: Claim keyed by canonical path

The system SHALL key every claim by the canonicalized folder path, falling back to the path as given when it cannot be canonicalized. `OpenProjects` is a cheaply cloned `Arc<Mutex<BTreeMap<..>>>`; every clone is the same register.

Evidence: concat-api/src/lib.rs:299-300, concat-api/src/lib.rs:1807-1811

#### Scenario: Same folder through a symlink

- **WHEN** the window holds `/a/Cut` and the API claims a symlink that resolves to `/a/Cut`
- **THEN** both resolve to the same key and the API is refused with `Refusal::Here(Window)`

---
### Requirement: OpenProjects::claim

The system SHALL key claims by canonical folder and record holder plus start time. Claiming again as the same holder SHALL succeed. The other in-process holder SHALL return `Refusal::Here` with its owner data. Otherwise the system SHALL acquire `concat.lock` and register the claim. A live/contended lock SHALL return `Refusal::Elsewhere`; a post-lock owner-write failure SHALL return `Refusal::Unsafe` and register no claim. Failure to create/open/lock a genuinely non-writable folder SHALL register a read-only claim without a cross-process lock; no post-lock failure SHALL do so.

#### Scenario: Unsafe owner record

- **WHEN** the OS lock is acquired but pid/role/start time cannot be written
- **THEN** the lock is released, the claim is refused as unsafe, and no in-process claim is registered

#### Scenario: Read-only folder

- **WHEN** the lock file cannot be created because the folder is read-only
- **THEN** the claim succeeds without a cross-process guard

---
### Requirement: Release and holder query

The system SHALL let `OpenProjects::release(path)` remove the claim for that folder whoever holds it, dropping its lock, and `OpenProjects::holder(path)` report the in-process holder or `None`.

Evidence: concat-api/src/lib.rs:347-363

#### Scenario: Release by either side

- **WHEN** `release` is called for a folder the window holds
- **THEN** the claim and its lock are removed regardless of the caller

---
### Requirement: Cross-process lock file

The system SHALL guard a folder with `concat.lock`, an exclusive OS lock and owner text `PID\nROLE\nSTARTED_MS\n`. Acquisition SHALL re-check file identity and retry identity races. A failure after taking the OS lock but before fully flushing owner text SHALL explicitly unlock and return an unsafe error. Dropping a successful lock SHALL remove the file and unlock. A crashed process SHALL release its OS lock so a later opener can take over its leftover file.

#### Scenario: Owner write fails after locking

- **WHEN** lock acquisition succeeds and writing or flushing owner text fails
- **THEN** acquisition returns unsafe, releases the OS lock, and does not return a `ProjectLock`

---
### Requirement: Lock owner parsing

The system SHALL parse a held lock file's first three lines as optional u32 pid, role string, and optional u64 epoch-millisecond start time. `ProjectLock::holder` SHALL report that owner unless nobody or this process holds it. Malformed fields SHALL be absent rather than making the lock unreadable.

#### Scenario: Owner of a lock written by this build

- **WHEN** a held lock contains `4242\napi\n1730000000000\n`
- **THEN** its owner has pid 4242, role `api`, and start time 1730000000000

---
### Requirement: API project.open claims as the API

The system SHALL, on `project.open`, return the existing session's view when the canonical folder is already open in this API; otherwise read the project and claim it as `Holder::Api`. A refusal fails with `ErrorCode::Refused` "<path> is <refusal>", suffixed with how to go through the window (`concat --mcp window`, Settings > Automation) when the holder is another process with role "window", or ". Close it there first" for another non-window process. If the session then fails to open, the claim is released. On success the project is remembered in recents (failure ignored).

Evidence: concat-api/src/lib.rs:834-875

#### Scenario: Window in the same process holds the folder

- **WHEN** the embedded API's `project.open` targets the folder on screen
- **THEN** it fails with `Refused` "<path> is open in the window" and no hint suffix

#### Scenario: Another window process holds the folder

- **WHEN** a headless `concat --mcp` opens a folder held by a Concat window process
- **THEN** it fails with `Refused` naming that window's pid and telling the agent to use `concat --mcp window`

---
### Requirement: API project.close

The system SHALL, on `project.close{path, save}`, save first when `save` is true (a failed save aborts the close and keeps the claim), then drop the session and release the claim; a folder not open in this API fails with `ErrorCode::NotOpen` "<path> is not open - open it first". `save` defaults to false, dropping unsaved edits. The close does not consult running export jobs.

Evidence: concat-api/src/message.rs:86-93, concat-api/src/lib.rs:878-891, concat-api/src/lib.rs:1813-1818

#### Scenario: Close without saving

- **WHEN** `project.close{path}` is sent for an open project with unsaved edits
- **THEN** the edits are dropped, the session is removed and the folder's claim and lock are released

#### Scenario: Close while exporting

- **WHEN** `project.close` is sent while a job started from that project is running
- **THEN** the close proceeds without checking or cancelling the job

---
### Requirement: Window opens a project

The window SHALL leave the current project open until the target has been claimed or a takeover has released its embedded API holder. Same-process API refusal SHALL display owner and takeover UI; another process SHALL display owner details without forced takeover. After target claim, the window SHALL save/release the current project and open the target. Every asynchronous takeover completion SHALL verify it still belongs to the requested target before mutating UI/session state.

#### Scenario: Recent project held by embedded API

- **WHEN** the user chooses a recent project held by the embedded API
- **THEN** the current project remains open while a dialog shows the API holder and offers takeover

#### Scenario: Stale takeover callback

- **WHEN** the user starts takeover for B and changes navigation before the worker responds
- **THEN** the stale response does not open B or alter the newer UI state

---
### Requirement: Window release of a project

The system SHALL, when the window lets a project go, cancel the window's cutout, stabilize, enhance and reverse workers, stop autosave, and release the folder's claim in the shared register before dropping the session.

Evidence: concat/src/studio/project_files.rs:400-463

#### Scenario: Switching projects

- **WHEN** the window opens a different project
- **THEN** the previous folder's claim and `concat.lock` are released after a successful save

---
### Requirement: Register and slot sharing between window and embedded API

The system SHALL give the window's API server the window's own `OpenProjects` register and `Exporter` slot (`share_open_projects`, `share_exporter`) when the Automation server starts, so within one process a folder is held by at most one of window/API and one export runs at a time. A standalone `Api` (headless MCP, tests) starts with its own empty register and slot.

Evidence: concat/src/host.rs:56-61, concat/src/host.rs:89, concat/src/panes/settings.rs:828-873, concat-api/src/lib.rs:451-481, concat-api/src/lib.rs:532-541

#### Scenario: Embedded server

- **WHEN** Settings > Automation starts the server in a window process
- **THEN** the server's `Api` refuses folders the window holds with `Refusal::Here(Window)`

---
### Requirement: MCP backend selection determines ownership domain

The system SHALL choose the MCP backend by mode: `window` requires the window's server; `headless` uses an in-process `Api`; `auto` (default) uses the window's server when reachable and falls back to headless, logging why. A headless backend shares no register with any window and is excluded from a window's folders only by `concat.lock`.

Evidence: concat-mcp/src/backend.rs:1-22, concat-mcp/src/backend.rs:116-162, concat-mcp/src/backend.rs:277-312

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

Evidence: concat-api/src/lib.rs:963-995, concat-api/src/job.rs:216-222, concat-host/src/session.rs:313-327, concat-api/src/lib.rs:346-353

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

---
### Requirement: Window takeover of an embedded API session

When the embedded API holds a project the window is asked to open, the system SHALL offer a user-confirmed takeover. The takeover SHALL run off the UI thread and SHALL send the existing API `project.close` operation with `save: true`. Only after that operation succeeds and releases the API claim SHALL the window claim and open the project. A save, close, Hub, claim, or session-open failure SHALL be shown to the user and SHALL NOT create two holders; failure before release SHALL leave the API session and its claim intact.

#### Scenario: Take over unsaved API edits

- **WHEN** the embedded API has unsaved edits in project P and the user confirms takeover from the window
- **THEN** the API saves P, closes its session and releases its claim before the window claims P, and the window document contains the API edits

#### Scenario: API save fails during takeover

- **WHEN** the user confirms takeover but the API cannot save P
- **THEN** the window reports the failure, does not claim or open P, and the API remains P's holder with its session intact

#### Scenario: Another process holds the project

- **WHEN** a different process holds P
- **THEN** the window shows its owner information and instructions to close it there, and does not offer or perform forced takeover

---
### Requirement: Opening a target does not discard the current project on failure

The window SHALL claim a target project before saving and releasing the project currently on screen. If the target claim fails, the current project SHALL remain open and unchanged. If saving the current project fails after the target claim succeeds, the target claim SHALL be released and the current project SHALL remain open. If opening the target session fails, its claim SHALL be released.

#### Scenario: Target is occupied

- **WHEN** project A is on screen and the user tries to open occupied project B
- **THEN** A remains on screen and held by the window while the refusal for B is shown

#### Scenario: Current save fails

- **WHEN** B is successfully claimed but saving A fails
- **THEN** B's claim is released and A remains on screen

## Known Gaps

- The window's refusal for `Refusal::Here` discards the holder and neither path shows since when the folder is held (`started` is written to `concat.lock` but not parsed); there is no take-over flow from the window — concat-egy.2.4. An export releases the API's claim on its own only when asked (`release`, the MCP default) and only for a saved project whose live jobs need no cutout or stabilize analysis; otherwise it keeps the claim until `project.close` (reply `reason` `unsaved` or `analysis-cache`), and the cache race of the gap below is avoided, not fixed (concat-egy.2.13).
- A running export survives `project.close{save:false}` and the folder can be reopened meanwhile (verified headless, one `Api`: docs/research/2026-10-24-ai-ops/spike-2.3/close-mid-render.json); window and API each own separate `Cutouts`/`Stabilizers` registries with nothing shared to dedup them, so a window that reopens the folder while the API's export is still in its cutout/stabilize pre-analysis writes the same mask and motion caches at once — plain overwrites, no completion marker, one shared `motion.part` — and frames can silently export uncut or unsteadied (read from code, not run: docs/research/2026-10-24-ai-ops/spike-2.3/cache-concurrency.md) — concat-egy.2.3.
