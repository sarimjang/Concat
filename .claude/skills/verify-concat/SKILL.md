---
name: verify-concat
description: Drive this checkout's real Concat video-editor engine the way a user or agent does and prove a feature works with saved evidence (PNG frames, exported .mp4 + ffprobe, saved concat.json, MCP transcript). Primary surface is MCP stdio (`concat --mcp headless`) run fully isolated under a scratch HOME; JSON-RPC over TCP (`concat-cli serve`) is secondary; the GUI window is last resort. Use whenever you must confirm an editing/preview/export change works "in the real app", reproduce a timeline bug, or verify a feature from features/ — instead of only running cargo tests, and never through the session's `mcp__concat__*` tools.
---

# Verify Concat

Concat is a Rust + Slint desktop video editor. Its whole editing engine (`concat_api::Api`) is reachable without a window through the MCP server built into the app binary. This skill runs that engine in a throwaway sandbox, drives it with real tool calls, and keeps the evidence. For build/test commands see the `run-concat` skill (its claim that there is "no headless way to drive" the app predates `--mcp headless`).

## Hard rules

- **Never verify through the session's `mcp__concat__*` tools.** They are wired to `/Applications/Concat.app/Contents/MacOS/concat --mcp window`, which drives the user's open Concat window and its projects.
- **Never touch the user's instance.** Do not kill a `concat` process you did not start, do not open/modify `~/Desktop/Concat/` or any user project, do not call anything (not even `export.status`) on the address in `~/Library/Application Support/app.concat.editor/automation.json` or, for a `main` build from 2026-10-26 to 2026-11-04, `~/Library/Application Support/org.standalones.concat/automation.json`, and do not cause either file to be rewritten. The helper records both mtimes before and after every run and fails the run if one changed.
- **Never start a build from 2026-10-26 on with the real `HOME`.** A build from 2026-10-26 to 2026-11-04 moves `~/Library/Application Support/app.concat.editor` (the user's settings, recents, models and sounds) to `org.standalones.concat` and leaves a link behind; a build from upstream 3116de29 on moves an `org.standalones.concat` folder back to `app.concat.editor` when no link is there. The installed app the user runs may expect either folder. Under the scratch `HOME` there is nothing to move.
- **Never run `concat-cli serve` without `--json 127.0.0.1:0`.** Its default `127.0.0.1:7420` is the port the user's window serves on.
- Run engines and builds niced (`nice -n 19`, `cargo -j 4`): the user may be exporting long video on the same machine.

## Isolate (why it is safe)

| Fact | Code |
| --- | --- |
| macOS app dirs come only from `$HOME` (or a `portable/` folder beside the exe); there is no `--data-dir` flag | `src/crates/concat-host/src/dirs.rs:48-57`, `:252-261`, `:268-279` |
| The folder is `app.concat.editor` again (upstream 3116de29); an `org.standalones.concat` folder beside it with no `app.concat.editor` is moved back once, under the same `$HOME`, and the old name linked to it | `src/crates/concat-host/src/dirs.rs:27-33`, `:167-189` |
| `--mcp` returns before any window, GPU surface or file log is opened | `src/crates/concat/src/main.rs:38-55` |
| `headless` never connects to or starts a server; writes are restricted to `CONCAT_MCP_ROOTS` | `src/crates/concat-mcp/src/backend.rs:77-81`, `:177-193` |
| `automation.json` is written only by the window's Automation page | `src/crates/concat/src/panes/settings.rs:738`, `src/crates/concat-server/src/discovery.rs` |
| `concat-cli serve` writes no discovery file, but defaults to `127.0.0.1:7420` | `src/crates/concat-cli/src/main.rs:207-215`, `:260` |

The helper therefore launches `nice -n 19 <bin> --mcp headless` with `HOME=<run>/home`, `XDG_CONFIG_HOME`/`XDG_DATA_HOME` under it, `CONCAT_MCP_ROOTS=<run>/work:<run>/evidence`, and `CONCAT_API_ADDRESS`, `CONCAT_API_TOKEN`, `CONCAT_MCP_MODE`, `CONCAT_JEV_API_KEY` removed (the same env block as `src/crates/concat-mcp/tests/e2e.rs:28-49`). It refuses a binary that has a `portable/` folder beside it.

## Locations

- Helper: `.claude/skills/verify-concat/scripts/concat-verify.py` (run from anywhere; paths below are relative to the repo root). It needs Python ≥ 3.11 (`tomllib`, `hashlib.file_digest`).
- Journeys (one per feature): `.claude/skills/verify-concat/features/journeys/*.json`.
- Evidence + scratch root: `$CONCAT_VERIFY_ROOT` or `--root DIR` (before the subcommand: `concat-verify.py --root DIR run ...`). There is no default - a scratch folder belongs to one session - so point it at your own scratchpad first: `export CONCAT_VERIFY_ROOT="<your scratchpad>/verify-evidence"`. Without either, every command but `diff` stops and says so.
- Per run: `<root>/<run-id>/home` (fake HOME), `<root>/<run-id>/work` (projects, exports), `<root>/<run-id>/evidence` (kept), `<root>/<run-id>/server.pid`. Shared test media: `<root>/fixtures/a.mp4` (4 s testsrc2 + 440 Hz), `<root>/fixtures/b.mp4` (3 s SMPTE bars + 660 Hz), both 320×180 @ 30 fps.
- Speech fixtures, only when asked for (see Speech fixtures and `--place`): `<root>/fixtures/models/ggml-tiny.bin`, `<root>/fixtures/speech-zh.mp4`, `<root>/fixtures/speech-en.mp4`, `<root>/fixtures/speech.json`.

## Launch

```bash
cd "<repo>/src" && nice -n 19 cargo build --profile quick -j 4 -p concat   # -> src/target/quick/concat
.claude/skills/verify-concat/scripts/concat-verify.py fixtures             # once per root; ffmpeg, niced
.claude/skills/verify-concat/scripts/concat-verify.py fixtures --whisper tiny --speech   # optional, once per root: speech model + spoken clips
```

There is no long-lived server: every `run` starts its own `concat --mcp headless` process, performs the MCP `initialize` handshake, runs the journey's tool calls in that one session (edits live in process memory until `project_save`), then closes stdin and waits for exit. Ready means the `initialize` reply arrived and `concat_version` answers with `mcp.mode == "headless"`. Teardown is automatic (stdin closed → exit 0; SIGTERM then SIGKILL of its own PID after 20 s).

To test the installed build instead of the checkout, pass `--bin /Applications/Concat.app/Contents/MacOS/concat` (a second process with its own HOME; it never talks to the running window). The helper warns that this is not the checkout's code.

## Speech fixtures and `--place`

Every `run` starts from a new scratch HOME, so a model the engine needs is copied into it, never downloaded per run.

- `fixtures --whisper tiny` — downloads `ggml-tiny.bin` once to `<root>/fixtures/models/`. File name, bytes, SHA-256 and the `upstream` URL are read from `id = "whisper-tiny"` in `models/manifest.toml`; the download goes to `ggml-tiny.bin.part` and is renamed only after bytes and SHA-256 match (on a mismatch the `.part` is deleted and the command fails). A file that already matches is kept (`nothing downloaded`), also with `--force`. Only names in `WHISPER_DOWNLOADABLE` (today `tiny`) can be fetched, and this is the helper's only network access.
- `fixtures --speech` — speaks short sentences with macOS `say` (`Meijia` zh_TW with Traditional Chinese, `Samantha` en_US) and writes `<root>/fixtures/speech-zh.mp4` and `speech-en.mp4`: a 320×180 @ 30 fps testsrc2 picture with mono AAC audio, three sentences each, one `say` run per sentence, 1.0 s of silence first, 0.8 s between sentences, 1.0 s at the end. Sentence lengths are measured with ffprobe and written to `<root>/fixtures/speech.json`, a list with one record per language: `{file, voice, language ("zh" | "en"), duration, sentences: [{text, start, end}]}`, times in seconds of the file (journeys read it as `${SPEECH...}`, see Drive). The two clips and `speech.json` are one set: skipped when all three exist, otherwise made again together (`--force` also remakes them). `start` is where a sentence's audio begins and `end` where it ends, but the voice pads its own audio: measured on the clips, the audible onset is 0.01–0.06 s after `start` and the sound stops about 0.2 s before `end`, so compare transcript times with a tolerance of at least 0.5 s.
- `run --place SRC=DEST` — before the engine starts, copies the file SRC to DEST under the run's `home` (the value is split at the first `=`; DEST is relative to `<root>/<run-id>/home`, parent folders are created, repeatable). It is a real copy, never a link. The run is refused, with a non-zero exit, before anything of it is created and without starting the engine, when DEST is absolute, resolves outside `home` (a `..`, or a parent folder that is a symlink elsewhere), is `home` itself or an existing folder, or when SRC is not an existing file. Each copy is recorded as `{src, dest, bytes}` under `placed` in the run's `summary.json`. The whisper models folder is `Library/Application Support/app.concat.editor/whisper-models/` with files named `ggml-<id>.bin` (`src/crates/concat-host/src/dirs.rs:27`, `:124`):

```bash
H=.claude/skills/verify-concat/scripts/concat-verify.py
$H run --place "<root>/fixtures/models/ggml-tiny.bin=Library/Application Support/app.concat.editor/whisper-models/ggml-tiny.bin" <journey.json>
```

Helper tests (standard library, no network): `python3 -m unittest discover -s .claude/skills/verify-concat/scripts/tests -v`.

## Doctor

```bash
.claude/skills/verify-concat/scripts/concat-verify.py doctor
```

Read-only for the user's state. It starts an isolated instance and prints `DOCTOR OK` only if: `concat --version` equals the workspace version in `src/Cargo.toml`; `concat_version` reports `mcp.mode: "headless"` and `writesUnder` equals exactly the run's `work/` and `evidence/`, and `dirs.config` lies under the scratch HOME; `lsof` shows the process listens on no TCP port (stdio has no port or token — this replaces the "port is ours / auth is valid" check); a `project_create` outside the roots is refused; the real `automation.json` mtimes, under both folder names, are unchanged. It also reports `headCommit` and `binaryOlderThanHead` and warns when the binary predates HEAD: many builds all report `0.2.8`, and an older one can lack features the checkout has (the installed Oct 19 build ignores `clip_speed`'s `ripple`). Report: `<root>/doctor-<timestamp>/evidence/doctor.json`. Run it first, and again whenever a run behaves oddly.

## Drive

```bash
H=.claude/skills/verify-concat/scripts/concat-verify.py
$H run .claude/skills/verify-concat/features/journeys/project-clip.json
$H run .claude/skills/verify-concat/features/journeys/mask-pixelate.json
$H run .claude/skills/verify-concat/features/journeys/speed-ripple.json
$H run .claude/skills/verify-concat/features/journeys/export-mp4.json
$H run .claude/skills/verify-concat/features/journeys/preview-full-res.json
$H run .claude/skills/verify-concat/features/journeys/export-release.json
$H run .claude/skills/verify-concat/features/journeys/export-queue-series.json
$H run .claude/skills/verify-concat/features/journeys/source-time-captions.json
$H run .claude/skills/verify-concat/features/journeys/jev-status.json
$H run .claude/skills/verify-concat/features/journeys/layer-mask.json
$H run .claude/skills/verify-concat/features/journeys/media-frames.json
# transcription-tiny needs `fixtures --whisper tiny --speech` and a build whose concat_version lists `transcription`.
# FIRST is the state its first transcription_start must return: `fetching` when the run's home holds no model
# (the engine then downloads tiny, about 78 MB, the one download a run may cause), `running` when --place put it there.
$H run --run-id transcription-fetch --var FIRST=fetching .claude/skills/verify-concat/features/journeys/transcription-tiny.json
$H run --run-id transcription-tiny --var FIRST=running --place "<root>/fixtures/models/ggml-tiny.bin=Library/Application Support/app.concat.editor/whisper-models/ggml-tiny.bin" .claude/skills/verify-concat/features/journeys/transcription-tiny.json
# ocr-redaction needs a build whose concat_version lists `ocr-redaction`, `<root>/fixtures/ocr/synth.mp4` from
# docs/research/2026-11-06-ocr-redaction/synth.py, and the three PP-OCRv5 files (design.md lists their sha256) placed:
$H run --run-id ocr-redaction --place "<models>/PP-OCRv5_mobile_det.onnx=Library/Application Support/app.concat.editor/ocr-models/PP-OCRv5_mobile_det.onnx" --place "<models>/PP-OCRv5_mobile_rec.onnx=Library/Application Support/app.concat.editor/ocr-models/PP-OCRv5_mobile_rec.onnx" --place "<models>/PP-OCRv5_mobile_rec.yml=Library/Application Support/app.concat.editor/ocr-models/PP-OCRv5_mobile_rec.yml" .claude/skills/verify-concat/features/journeys/ocr-redaction.json
```

A journey is `{"name", "engine"?, "usesJev"?, "steps": [...]}`. Step kinds:

- `{"tool": "<mcp tool>", "args": {...}, "as": "<name>", "expect": [...], "timeout": s, "progress": true, "allowError": true}` — one MCP `tools/call`. Real tool names: `concat_version`, `project_create`, `project_open`, `project_save`, `project_close`, `project_get`, `timeline_read`, `timeline_linkage` (on by default: a ripple on the main lane moves the other lanes), `timeline_map_source`, `media_import`, `media_probe`, `clip_add`, `clips_add_sequence`, `clip_trim`, `clips_split`, `clips_move`, `clips_remove`, `clip_update`, `clip_mask`, `clip_speed`, `clip_transform`, `clip_frame`, `title_add`, `captions_add`, `keyframe_set`, `effect_layer_add`, `track_add`, `effects_list`, `edit_apply` (`command` = any `op`, or `{"op":"batch","commands":[...]}`), `edit_undo`, `edit_redo`, `preview_frame`, `export_start`, `export_queue`, `export_wait`, `export_status`, `export_list`, `export_cancel`. `export_start` and `export_queue` release the project by default (`release: false` keeps it open for steps after the export, as `export-mp4.json` does); a list reply (`export_list`) has no `structuredContent`, so check `content.0.text`. Schemas: `src/crates/concat-mcp/src/tools.rs` (`catalogue()`).
- `{"copy": "<file>", "to": "<name in evidence>"}` — keep a side effect (`concat.json`, the `.mp4`); `.json` files are parsed into `json`.
- `{"ffprobe": "<mp4>"}` → `{duration, size, width, height, codec, streams}`.
- `{"extract": "<mp4>", "time": s, "to": "<png>"}` — one decoded frame of an export.
- `{"diff": ["<a.png>", "<b.png>"], "box": [x, y, w, h]}` → `{insideMean, outsideMean, bbox}` (box in frame fractions; `bbox` is `[left, top, right, bottom]` in pixels, right/bottom exclusive, or null when nothing differs - read a side as `bbox.0`).
- `{"image": "<png>"}` → `{size, mode}`.

Values may use `${WORK}`, `${EVIDENCE}`, `${FIXTURES}`, `${HOME}`, `${RUN}`, `--var KEY=VALUE` (always a string), `${SPEECH...}`, and `${steps.<as>.<path>}` into an earlier step's `structuredContent`. Paths are dotted, with `#len`, list indexes (`-1` is the last), and `clips[id=c3]` selectors that pick the first match (a path may begin with one; a selector value cannot hold a `.`). A placeholder that is the whole string keeps the JSON type of what it names (a list, a number); inside a longer string it becomes text. `expect` items: `{"path", "eq" | "approx"(+"tol") | "gt" | "lt" | "contains"}`.

`SPEECH` is `<root>/fixtures/speech.json` parsed, and exists only when that file does: `${SPEECH.[language=en].sentences.1.start}` is where the second English sentence starts in `speech-en.mp4`, so a journey never hard-codes when a fixture speaks.

The optional top-level `"engine": {"exit": 0, "logLacks": ["GGML_ASSERT", "Assertion failed", "panicked"]}` is judged once the session is closed; a mismatch is a failed run (`FAIL`, listed in `summary.json`'s `failures`). `exit` is the exit code the engine must end with, `logLacks` the strings its log must not contain (only what this run wrote to `engine.log`, also when a `--run-id` is reused). Either key may be left out, an unknown key fails, and a journey without the field has neither exit code nor log checked. `transcription-tiny.json` uses it to prove that closing the session on a running transcription cancels it and still exits 0.

A run FAILs when the scratch home's app folder holds `secrets.json` or `jev-usage` (Jev's stored key and usage files): a process that does not use Jev leaves no trace of it. A journey that uses Jev on purpose says `"usesJev": true`.

Ids to know: `project_create` returns the new project's `timeline.tracks[].id` (lanes in stored order, the bottom lane first; the last is drawn on top); `media_import`, `clip_add`, `track_add`, `title_add` return `createdId` (`clips_add_sequence` returns the first placed clip); every edit returns the full timeline summary (`timeline.clips[]` with `id, kind, track, start, duration, end, media`, plus non-default `speed`, `opacity`, effects, mask `shape`). A project's `path` is `location/name`.

Ad-hoc checks without a journey:

```bash
$H diff <root>/<run>/evidence/before.png <root>/<run>/evidence/after.png --box 0.3875,0.3,0.225,0.4
```

Secondary surface — JSON-RPC over TCP, same `Api`, same method names as the MCP tools' backing methods (`project.create`, `project.open`, `media.import`, `edit.apply` with `{"command":{"op":"setClipSpeed",...}}`, `preview.frame`, `export.run`, `export.status`). Build `concat-cli` (`nice -n 19 cargo build --profile quick -j 4 -p concat-cli`) and start it with `HOME=<run>/home nice -n 19 src/target/quick/concat-cli serve --json 127.0.0.1:0 --root <run>/work`; it prints the bound address and a minted token. Each connection sends `{"jsonrpc":"2.0","id":0,"method":"auth","params":{"token":"<printed token>"}}` first, then newline-delimited requests. Kill only the PID you started. This surface is documented, not exercised by the helper.

GUI (last resort): `HOME=<run>/home src/target/quick/concat` opens a window on scratch settings; only a human or a computer-use tool can drive it. Never launch it without the HOME override. Add `--project <dir>` to open a project straight away (a bare path is refused with the usage line). Single-key shortcuts (`F`, `Q`, `W`, …) are dropped while a text field has focus (`typing()` in `concat/src/lib.rs`), so after touching the inspector the next `F` does nothing: check the window's log for `shortcut: <action>`. Read the time code before a playhead-dependent action; the playhead does not always stay where `Home`/`Shift+→` put it. An edit the GUI makes splits or records at the playhead (`FreezeFrame`'s cut point), so the saved project tells where it was.

## Window mode (when a feature needs the window and its API at once)

Use it only when the check needs the real window: a feature that both the window and the API touch, where the user must look at the screen (a `human-verify` checkpoint). Everything else stays headless.

```bash
V=.claude/skills/verify-concat/scripts/concat-verify.py
$V window start --run-id <id>                                   # prints {"run","pid","address"}
$V run features/journeys/window-smoke.json --window --run-id <id>   # same id: drives that window
$V window stop --run-id <id>                                    # then: $V cleanup --run-id <id>
```

- `window start` writes a scratch `settings.json` (both folder names) that serves the API on `127.0.0.1:0`, so the window never takes the user's 7420. It starts the binary under the scratch HOME without the `CONCAT_*` variables, in its own session, records `<run>/window.json` (pid and binary), and returns once the scratch `automation.json` lists that pid. It fails if the window exits first, does not list itself within 90 s, or the user's `automation.json` changed.
- `run --window` speaks `concat --mcp window` with the same scratch HOME, so it finds that window's listing. The window's API writes only under its HOME, so a window run's `${WORK}` is `<run>/home/work`.
- The window keeps every project the API opened (PITFALLS P-85). Before the user opens the same project in the window, the journey ends with `project_close`; the next API step opens it again with `project_open`.
- To hand the screen to the user: leave the window running after `run --window`, write a `## checkpoint human-verify:` with what to look at, and call `window stop` after they answer.
- `window stop` and `cleanup` end only the pid in `window.json`, and only while its command line still contains the recorded binary path and no `--mcp`. Never `pkill concat`.
- Tests: `scripts/tests/test_window.py` (a fake window; no real window opens).

## Evidence

Standards: drive the same tools an agent user calls (no test-only setters); for every claim capture the action (the step's request in `NN-<tool>.json` and `transcript.jsonl`) and the resulting state (the returned timeline, a frame, a file); prove side effects on disk (`concat.json` after `project_save`, the `.mp4` after export, re-`project_open` for persistence); compare before/after frames rather than eyeballing one; no mocks — the engine decodes, renders and encodes for real. `preview_frame` renders the true composited frame (on the GPU when one is available).

Each run's `evidence/` holds: `journey.json`, one `NN-<step>.json` per step (arguments, result, expectation failures), `NN-preview_frame.png` for inline images, files named by `output`/`to`, `transcript.jsonl` (all MCP traffic, images elided), `engine.log` (engine stderr), and `summary.json` (pass/fail, exit code, the real `automation.json` mtimes before/after, under both folder names, the files `--place` copied into the home as `placed`, and the scratch app-support listing, per folder name, that proves HOME redirection). The helper prints `PASS <evidence dir>` or `FAIL <evidence dir>`.

## Cleanup

```bash
.claude/skills/verify-concat/scripts/concat-verify.py cleanup                  # every run under the root
.claude/skills/verify-concat/scripts/concat-verify.py cleanup --run-id <run-id>
```

Stops only a PID from a `server.pid` this helper wrote, and only if its command line still contains `--mcp headless`; removes `home/` (a `--place`d model included) and `work/`; keeps `evidence/` and `fixtures/`. Run it after every failed attempt too, with `--run-id` when other runs may be in use. Never `pkill concat`.

## Golden reference (export output must not change)

Before and after any render/export optimisation, prove the output is unchanged with `scripts/golden.py`:

```bash
G=.claude/skills/verify-concat/scripts/golden.py
$G capture --bin <known-good concat> --out <scratch>/golden/v0     # once, from the code you trust (--codec prores-4444 across 32945bca)
$G compare --bin <candidate concat> --golden <scratch>/golden/v0   # every candidate; exit 0 = PASS
$G compare ... --only S2,S6 --scenarios <dir>                      # subset / mutated scenario copies
```

- The current golden lives outside `/tmp`, where it survives a reboot: `~/concat-golden/sync-20261105` (captured at 84a4eb8b with `--codec prores-4444`, after the 2026-11-05 upstream sync), with its fixtures in `~/concat-golden/verify-root/fixtures`. Compare against it with `$G --root ~/concat-golden/verify-root compare --bin <candidate> --golden ~/concat-golden/sync-20261105 --out <scratch>/golden-cmp`; pass `--out`, or the report lands beside the golden. Keep only `a.mp4`, `b.mp4` and `long1080.mp4` in that fixtures folder: `compare` hashes every `*.mp4` there against the manifest, so a speech clip from `fixtures --speech` makes it refuse. A new golden after the next sync goes in `~/concat-golden/` as well; delete the one it replaces.

- Scenarios: `features/golden/S*.json` — journey `steps` that build a project at `project` (S2 shapes + keys, S3 titles + fades + plate/stroke + word-by-word reveal as successive titles, S4 effects spreading past the block + effect layer, S5 video–shape–video + masked pixelate, S6 10+ stacked shapes, S7 overlays on cut/off-grid/1-frame boundaries), or a `slice` of a real project doc (S1: read-only, sliced into scratch at run time). `privacy: {"effect": "concat.pixelate"}` adds the redaction check. S2–S7 are generated: edit `scripts/golden-scenarios.py` and rerun it, then recapture (a changed scenario invalidates its golden). Ids come from `${steps.<as>.createdId}`. Not reachable through MCP in this build: a per-word reveal (no shipped effect reads `reveal_order()`). A mask on a title is drawn since concat-egy.3.10 (journey `title-mask.json`); S3 predates it and has none.
- Method: each scenario is exported with `crf: 0, preset: "ultrafast"` — libx264 qp 0 ("High 4:4:4 Predictive", yuv420p), so the decoded planes are exactly what the compositor produced and no encoder noise enters. A build from upstream 32945bca on has no x264 (H.264 is VideoToolbox, lossy), so capture with `--codec prores-4444` instead: ProRes 4444 in a `.mov`, intra-only and deterministic (a build compared with its own golden is identical frame for frame), and `compare` reads the codec from the golden's manifest. Both builds must take the same `--codec`, and audio is AAC either way (FFmpeg's native `aac` before upstream 536a416d, AudioToolbox's `aac_at` after), so its md5 changes across that switch. Every frame is compared on decoded YUV (ffmpeg `psnr` + `blend=difference,signalstats,bbox`): PASS needs PSNR ≥ 50 dB and max |diff| ≤ 2 per plane. Also: frame count + every video pts (ffprobe packets), decoded-PCM md5 of the audio, format fields + x264-lossless SEI, privacy (inside the region where golden differs from the same doc rendered without pixelate clips, the candidate must stay ≥ 90 % as far from that raw render, ≤ 2 % pixels leaked), and a WARN if the saved project doc differs (edit tools changed, not the renderer).
- Output: `<golden>/manifest.json` (binary sha256, version, HEAD, fixtures sha256, thresholds) and per scenario `export.mp4` (lossless), `project.json`, `timing.json`, `audio.f32le`, `frames/golden-NNNNN.png` (event frames: overlay in/out ±1, fade/key midpoints, every second), `raw/` + `privacy/` for redaction scenarios. `compare` writes `report.json` + `summary.txt`; failing frames get `fail/candidate-*.png` and amplified `fail/diff-*.png` with time and bbox.
- Golden dirs hold the user's footage (S1) and unredacted raw renders: scratch only, never the repo (`capture` refuses a path inside it). Fixtures must be byte-identical to capture time (checked); a different machine/GPU/FFmpeg needs its own golden.

## Helpers

- `scripts/concat-verify.py fixtures [--force] [--whisper tiny] [--speech]` — test media; `--whisper` and `--speech` add the speech model and the spoken clips.
- `scripts/concat-verify.py doctor` — health check above.
- `scripts/concat-verify.py run <journey.json> [--run-id ID] [--var K=V] [--place SRC=DEST] [--keep-going]` — drive + evidence; `--place` copies files into the run's home first.
- `scripts/concat-verify.py diff <a.png> <b.png> [--box x,y,w,h]` — frame comparison.
- `scripts/concat-verify.py cleanup [--run-id ID]` — teardown.
- Global flags (before the subcommand): `--root DIR`, `--bin PATH`, `--nice N`.

Feature recipes and their gotchas: `features/README.md`.
