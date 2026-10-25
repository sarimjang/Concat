# Full-resolution preview frame

A user (or agent) asks for the composited frame at a time — video, titles, effects, transforms — either fitted for a quick look or at the timeline's exact resolution for inspection.

## Sub-features

- `preview-fitted` without `width`/`height` returns an inline PNG fitted within 1280 px.
- `preview-exact` with `width`/`height` (≤ 8192) renders at that size.
- `preview-file` with `output` writes the PNG to a path instead of returning it inline.

## How to get to it (user POV)

- Window (not driven by this skill): the viewer while scrubbing.
- MCP: `preview_frame` (`path`, `time`, optional `width`, `height`, `output`).
- JSON-RPC: `preview.frame`.

## Driving it with concat-verify

Preconditions:

- `DOCTOR OK`; fixture `a.mp4` exists.

- **Make a 1080p cut.** Run `.claude/skills/verify-concat/scripts/concat-verify.py run .claude/skills/verify-concat/features/journeys/preview-full-res.json`. Steps `01`–`04` create a 1920×1080 project, place the 320×180 fixture, add the title `FULL RES`.
- **Fitted.** Step `05-preview_frame` with only `time: 1.0` returns an inline image (saved as `05-preview_frame.png`) and `width == 1280`.
- **Exact.** Step `06-preview_frame` with `width: 1920, height: 1080, output: ${EVIDENCE}/full-1080p.png` writes the file.
- **Measure.** Step `07-image` asserts `full-1080p.png` is 1920×1080.
- **Proof.** `05-preview_frame.png`, `full-1080p.png`, `07-image.json`.

## Gotchas

- Without both `width` and `height` the fitted size wins, even if one of them is given.
- A 320×180 source in a 1080p frame is shown at fit-to-frame scale by default; the title is the sharp element to inspect.
- Large frames are base64 in the MCP reply when no `output` is given; use `output` above ~2K to keep the transcript small.
