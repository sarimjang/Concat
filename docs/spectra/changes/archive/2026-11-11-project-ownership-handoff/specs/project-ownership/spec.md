## ADDED Requirements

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

## MODIFIED Requirements

### Requirement: Holders and refusals

The system SHALL identify an in-process holder as `Holder::Window` ("the window") or `Holder::Api` ("the API"). Every holder description SHALL include its role, an optional pid, and optional epoch-millisecond start time. A failed claim SHALL be `Refusal::Here(owner)` for the other side of this process, `Refusal::Elsewhere(owner)` for another process, or `Refusal::Unsafe(reason)` when an OS lock was obtained but its owner record could not be completed. Refusal display SHALL name the holder and include pid/start time when present; unsafe refusal SHALL display its actionable reason.

#### Scenario: Refusal text for another window

- **WHEN** another process's window with pid 4242 and start time 1730000000000 holds the folder
- **THEN** the refusal identifies a Concat window, pid 4242 and that start time

#### Scenario: Embedded API owner

- **WHEN** the embedded API has held a folder since 1730000000000
- **THEN** `Refusal::Here` carries role API and that start time for the window handoff UI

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
### Requirement: Window opens a project

The window SHALL leave the current project open until the target has been claimed or a takeover has released its embedded API holder. Same-process API refusal SHALL display owner and takeover UI; another process SHALL display owner details without forced takeover. After target claim, the window SHALL save/release the current project and open the target. Every asynchronous takeover completion SHALL verify it still belongs to the requested target before mutating UI/session state.

#### Scenario: Recent project held by embedded API

- **WHEN** the user chooses a recent project held by the embedded API
- **THEN** the current project remains open while a dialog shows the API holder and offers takeover

#### Scenario: Stale takeover callback

- **WHEN** the user starts takeover for B and changes navigation before the worker responds
- **THEN** the stale response does not open B or alter the newer UI state
