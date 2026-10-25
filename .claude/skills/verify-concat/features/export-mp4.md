# Export to MP4

A user renders the active timeline, titles and effects included, to an .mp4 file and gets a playable file of the expected length, size and streams that matches what the preview showed.

## Sub-features

- `export-start` starts a render job and returns its `job` id.
- `export-wait` follows the job with progress until `state` is `done`, `failed` or `cancelled`.
- `export-file` produces an H.264 .mp4 with video and audio streams at the timeline's size.
- `export-matches-preview` decoded export frame ≈ `preview_frame` at the same time.

## How to get to it (user POV)

- Window (not driven by this skill): `Export`.
- MCP: `export_start` (`output`, `preset`, `crf`, `codec`…), `export_wait` (`job`, `timeoutSeconds` ≤ 600), `export_status`, `export_cancel`.
- JSON-RPC: `export.run`, `export.status`.

## Driving it with concat-verify

Preconditions:

- `DOCTOR OK`; fixture `a.mp4` exists; `ffmpeg`/`ffprobe` on PATH.

- **Build the cut.** Run `.claude/skills/verify-concat/scripts/concat-verify.py run .claude/skills/verify-concat/features/journeys/export-mp4.json`. Steps `01`–`05` create `Export`, place `a.mp4`, add the title `VERIFY EXPORT`, save.
- **Render.** Step `06-export_start` with `output: ${WORK}/export.mp4`, `preset: "ultrafast"` returns `job`.
- **Wait.** Step `07-export_wait` (`timeoutSeconds: 600`, progress on) ends with `state == "done"`; progress notifications are in `transcript.jsonl`.
- **Inspect.** Step `08` copies the file into evidence; step `09-ffprobe` expects duration ≈ 4 s (±0.2), 320×180, an audio stream.
- **Compare.** Step `10` extracts the frame at 2 s to `export-2s.png`; step `11` renders `preview-2s.png`; step `12-diff` expects mean difference < 12 (encoder loss only).
- **Proof.** `export.mp4`, `09-ffprobe.json`, `export-2s.png`, `preview-2s.png`, `12-diff.json`.

## Gotchas

- One export runs at a time per engine; this is per process, so it never collides with the user's window export — but it does share the CPU/GPU, so keep fixtures small and niced.
- `export_wait` returns `state: "running"` with a `note` when its timeout passes; call it again rather than failing.
- `output` must be under `CONCAT_MCP_ROOTS` (`${WORK}` or `${EVIDENCE}`) or it is refused; an export in `${WORK}` must be copied into evidence before cleanup removes `work/`.
- x264 `ultrafast` changes pixels slightly; compare with a tolerance, never byte-equality.
