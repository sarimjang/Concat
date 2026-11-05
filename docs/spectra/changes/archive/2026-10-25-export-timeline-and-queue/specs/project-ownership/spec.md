## ADDED Requirements

### Requirement: Export release goes through OpenProjects::release

The system SHALL, when `export.run` or `export.enqueue` is accepted with `release: true` (the MCP `export_start` and `export_queue` default), decide right after its jobs are started or queued whether to release the project, and report the decision in the reply as `released` (true or false) with a `reason` when false:

1. When the exported timeline of any job of this call, or of any queued or running job this API holds on the same project folder, has a non-empty cutout or stabilize request list (the same lists the job's pre-analysis works from: cutouts on picture clips, stabilization on video clips), the project is not released: `released: false`, `reason: "analysis-cache"`. The window's own analysis and a job's pre-analysis would otherwise write the same caches.
2. Otherwise, when the session has unsaved edits, the project is not released: `released: false`, `reason: "unsaved"`. Nothing is saved on the caller's behalf.
3. Otherwise the session is dropped and the claim is removed through `OpenProjects::release`, exactly as `project.close{save:false}` does, and the reply has `released: true`. The jobs keep running from their snapshots; another holder (the window, or another API session) can claim the folder while they run, and the caller has to `project.open` again to edit or to export that project again.

Whether a session has unsaved edits is decided by an edit revision kept per API session: it advances on every applied command - including view-state commands kept out of the undo history, such as selecting or moving a timeline tab, since they change the saved document - and on every undo or redo that did something; the session records the revision at which it was last opened or saved, and it has unsaved edits exactly when the two differ. Undoing back to the saved state still counts as unsaved, while a refused command or an undo with nothing to undo does not count.

A project that is not released stays open and claimed as before the call. Without `release`, or with `release: false`, nothing is released and the reply has `released: false` and no `reason`. A call that fails creates no job and releases nothing.

Evidence: concat-api/src/lib.rs:728-739, concat-api/src/job.rs:216-222, concat-host/src/session.rs:307-321, concat-api/src/lib.rs:207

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
