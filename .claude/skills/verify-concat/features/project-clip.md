# Create a project and place clips

A user makes a new project folder with a chosen frame size, brings video files into its media bin, lays them on the timeline, saves, and finds the same cut when reopening the folder.

## Sub-features

- `project-create` makes `location/name` with a 320×180 @ 30 fps timeline and one empty lane.
- `media-import` adds a file to the bin and returns its media id.
- `clip-add` places a media item on a lane at a time; length comes from the media.
- `project-save` writes `concat.json` into the project folder.
- `project-reopen` closes and reopens the folder with the cut intact.

## How to get to it (user POV)

- Window (not driven by this skill): start screen `New project`; drag files into the bin; drag bin cards onto the timeline; `Save`.
- MCP: `project_create`, `media_import`, `clip_add`, `project_save`, `project_close`, `project_open`.
- JSON-RPC: `project.create`, `media.import`, `edit.apply` with `{"op":"addClip",…}`, `project.save`.

## Driving it with concat-verify

Preconditions:

- `DOCTOR OK`; fixtures `a.mp4` (4 s) and `b.mp4` (3 s) exist.

- **Create.** Run `.claude/skills/verify-concat/scripts/concat-verify.py run .claude/skills/verify-concat/features/journeys/project-clip.json`. Step `02-project_create` returns `project.name == "Verify Cut"` and zero clips.
- **Import.** Steps `03`/`04` call `media_import` with `${FIXTURES}/a.mp4` and `b.mp4`; the returned `media` lists both paths.
- **Place.** Steps `05`/`06` call `clip_add` on `timeline.tracks[0].id` at 0 s and 4 s; the timeline has 2 clips and `duration ≈ 7.0`.
- **Look.** Step `08-preview_frame` at 5 s writes `08-preview_frame.png` (SMPTE bars from `b.mp4`).
- **Persist.** Step `09` saves; step `10` copies `concat.json` into evidence and asserts it names `a.mp4`, `b.mp4` and the second clip's id.
- **Reopen.** Steps `11`/`12` close and reopen the folder; the reopened timeline still has 2 clips and `duration ≈ 7.0`.
- **Proof.** `PASS <root>/project-clip-<ts>/evidence` with `concat.json`, `08-preview_frame.png`, `12-project_open.json`.

## Gotchas

- `project_create` refuses a folder that already holds a project; reuse a run id only after `cleanup --run-id`.
- Files outside `CONCAT_MCP_ROOTS` can be imported (reads are not restricted); only writes are confined to `${WORK}` and `${EVIDENCE}`.
- `project_close` without `save: true` drops unsaved edits — save first or the reopen proof is meaningless.
- `clip_add` without `ripple` overlaps whatever is already on the lane at that time.
