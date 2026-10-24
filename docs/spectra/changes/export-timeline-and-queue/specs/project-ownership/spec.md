## ADDED Requirements

### Requirement: Export release goes through OpenProjects::release

The system SHALL, when `export.run` is accepted with `release: true` (the MCP `export_start` default), decide right after the job is started or queued whether to release the project, and report the decision in the reply as `released` (true or false) with a `reason` when false:

1. When any clip of the exported timeline has a cutout or stabilization switched on, the project is not released: `released: false`, `reason: "analysis-cache"`. The window's own analysis and the job's pre-analysis would otherwise write the same caches.
2. Otherwise, when the session has edits made since it was last saved or opened, the project is not released: `released: false`, `reason: "unsaved"`. Nothing is saved on the caller's behalf.
3. Otherwise the session is dropped and the claim is removed through `OpenProjects::release`, exactly as `project.close{save:false}` does, and the reply has `released: true`. The job keeps running from its snapshot; another holder (the window, or another API session) can claim the folder while it runs, and the caller has to `project.open` again to keep editing.

Whether a session has unsaved edits is decided by an edit revision kept per API session: every applied edit, undo and redo advances it, and the session records the revision at which it was last opened or saved; it has unsaved edits exactly when the two differ, so undoing back to the saved state still counts as unsaved.

A project that is not released stays open and claimed as before the call. Without `release`, or with `release: false`, nothing is released and the reply has `released: false` and no `reason`.

#### Scenario: Released after submit

- **WHEN** an agent sends `export_start` for a saved project with no cutout or stabilization, and the job starts
- **THEN** the reply has `released: true`, and the window can open the folder while the job renders and the job still writes a complete file

#### Scenario: Unsaved edits keep the project

- **WHEN** the agent edited the project after its last `project.save` and sends `export_start`
- **THEN** the job starts, the reply has `released: false` and `reason: "unsaved"`, and the project is still open in the API with its edits

#### Scenario: Analysis keeps the project

- **WHEN** a clip on the exported timeline has a cutout switched on and the agent sends `export_start`
- **THEN** the job starts, the reply has `released: false` and `reason: "analysis-cache"`, and the project stays claimed

#### Scenario: Save clears unsaved edits

- **WHEN** a session applies an edit, `project.save` succeeds, and the agent sends `export_start`
- **THEN** the reply has `released: true`

#### Scenario: Undo after save still counts as unsaved

- **WHEN** a session is saved, then an edit is applied and undone, and the agent sends `export_start`
- **THEN** the reply has `released: false` and `reason: "unsaved"`

##### Example: release decision

| Cutout or stabilize on the exported timeline | Unsaved edits | `release` | Reply |
| --- | --- | --- | --- |
| no | no | true | `released: true` |
| no | yes | true | `released: false`, `reason: "unsaved"` |
| yes | no | true | `released: false`, `reason: "analysis-cache"` |
| yes | yes | true | `released: false`, `reason: "analysis-cache"` |
| no | no | false or absent | `released: false`, no `reason` |
