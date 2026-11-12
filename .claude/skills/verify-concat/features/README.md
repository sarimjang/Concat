# Concat verification map

This directory is the maintained source for verifying Concat's user-facing editing behavior. Read this index before driving the engine, then use the matching feature file as the recipe. Every recipe runs through `scripts/concat-verify.py` (see `../SKILL.md`) against an isolated `concat --mcp headless` process.

## Baseline preconditions

- Build this checkout: `cd "<repo>/src" && nice -n 19 cargo build --profile quick -j 4 -p concat`.
- Set `CONCAT_VERIFY_ROOT` to a scratch folder you own (your session's scratchpad `verify-evidence/`); there is no default.
- Make the test media once: `.claude/skills/verify-concat/scripts/concat-verify.py fixtures` (`a.mp4` 4 s testsrc2, `b.mp4` 3 s SMPTE bars, 320×180 @ 30 fps, with audio).
- Run `.claude/skills/verify-concat/scripts/concat-verify.py doctor` and require `DOCTOR OK`.
- Never drive an instance this run did not start; never use the session's `mcp__concat__*` tools (they drive the user's window).

## Driving conventions

- One journey = one MCP session = one process. Edits live in memory until `project_save`; a later process cannot see unsaved edits.
- Every journey creates its own project under `${WORK}`, so recipes do not depend on each other.
- Address things by the ids the engine returns (`createdId`, `timeline.tracks[].id`, `timeline.clips[id=…]`), never by list position after an edit that can reorder clips.
- Treat tool names, argument names and journey paths as literal.
- Keep long renders small (320×180 fixtures, `preset: "ultrafast"`) and niced.

## Proof and skip reporting

- A feature is proven only when its journey prints `PASS <evidence dir>` and the evidence dir holds the files its recipe names.
- Capture the action (step JSON + `transcript.jsonl`) and the resulting state (returned timeline, PNG, file on disk).
- Mutation proof includes a second, read-only view: `concat.json` after `project_save`, a re-`project_open`, an ffprobe of the export, or a before/after frame diff.
- Report the feature file and journey used with every evidence path.
- Report an unreachable path with the failing step's JSON and the unmet precondition; do not report it as verified through a different path.

## Feature entry contract

Each feature file starts with an H1 title and one paragraph describing the user-visible behavior, then exactly four H2 sections in this order: `Sub-features`, `How to get to it (user POV)`, `Driving it with concat-verify`, `Gotchas`.

## Features

- [Create a project and place clips](./project-clip.md) — new project, media import, clip placement, save, reopen. Journey `journeys/project-clip.json`.
- [Masked pixelate (redaction)](./mask-pixelate.md) — pixelate one region with a shape mask. Journey `journeys/mask-pixelate.json`.
- [Clip speed with and without ripple](./speed-ripple.md) — retime a clip, magnetic vs gap behavior, undo. Journey `journeys/speed-ripple.json`.
- [Export to MP4](./export-mp4.md) — render, wait, inspect the file. Journey `journeys/export-mp4.json`.
- [Full-resolution preview frame](./preview-full-res.md) — fitted vs exact-size composited frames. Journey `journeys/preview-full-res.json`.
- [Captions by the footage's own seconds](./source-time-captions.md) — find source seconds on a cut, reused and ramped timeline, and caption them there. Journey `journeys/source-time-captions.json`.
- [Transcribing speech into captions](./transcription.md) — whisper tiny on Chinese and English speech, a time window, paging, captions placed where the footage plays, and a close on a running job. Journey `journeys/transcription-tiny.json`.
- [Jev status without a key](./jev-status.md) — `jev_status` says Jev is off for want of a key, never shows one, and leaves no keys file or usage folder. Journey `journeys/jev-status.json`.
- [Chapter overlay](./chapter-overlay.md) — the chapter bar and badge drawn from markers, preview against export frame for frame, a moved marker redrawn. Journey `journeys/chapter-overlay.json`.
- [One pixelate layer redacts a box](./journeys/layer-mask.json) — an effect layer pixelates only the box its mask names, and an empty mask redacts nothing. Journey `journeys/layer-mask.json`.
- [Frames of a media item for detection](./journeys/media-frames.json) — `media_frames` gives source frames in `media-source` px, a box measured on one masks that place through `setClipMaskRect` to 1 px, and the same request again decodes nothing. Journey `journeys/media-frames.json`.
- [OCR finds text and redacts it](./journeys/ocr-redaction.json) — `ocr_redaction` finds a drawn keyword on synthetic footage at its seconds and box, a keyword that is not there gives no span and `addRedactionLayers` refuses to add a layer, the written layer pixelates the text through a cropped, flipped, scaled and offset clip (all four edges of the rendered ink) and nothing outside it or before the span, and one undo puts the picture back. Journey `journeys/ocr-redaction.json`.
