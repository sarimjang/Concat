# Masked pixelate (redaction)

A user hides part of the picture (a face, a licence plate) by laying a copy of the clip on a lane above, giving that copy the Pixelate effect, and masking it to a rectangle so only that region is pixelated.

## Sub-features

- `cover-lane` adds a lane above the picture and places the same media on it at the same time.
- `pixelate-effect` sets the cover clip's `videoEffects` to `concat.pixelate` (param `size`, 2–64 px).
- `shape-mask` restricts the cover clip to a rectangle (`x`/`y` centre offsets, `width`/`height` as fractions of the shorter side, `feather`).
- `redaction-proof` shows change inside the rectangle and none outside it.

## How to get to it (user POV)

- Window (not driven by this skill): `Duplicate` the clip onto a lane above, add the `Pixelate` effect (category Distort), then `Mask` → `Rectangle`.
- MCP: `track_add`, `clip_add`, `clip_update` (`patch.videoEffects`), `clip_mask`, `preview_frame`.

## Driving it with concat-verify

Preconditions:

- `DOCTOR OK`; fixture `a.mp4` exists (testsrc2 has fine detail, so pixelation is measurable).

- **Base.** Run `.claude/skills/verify-concat/scripts/concat-verify.py run .claude/skills/verify-concat/features/journeys/mask-pixelate.json`. Steps `01`–`03` create `Redact`, import `a.mp4`, place it on the bottom lane.
- **Before.** Step `04-preview_frame` writes `before.png` at 1 s, 320×180.
- **Cover.** Steps `05`/`06` add a lane and place `a.mp4` on it at 0 s; the timeline has 2 clips.
- **Pixelate.** Step `07-clip_update` sets `videoEffects: [{"id":"concat.pixelate","params":{"size":24}}]`; the cover clip's summary mentions `concat.pixelate`.
- **Mask.** Step `08-clip_mask` sets a centred `rectangle`, `width`/`height` 0.4, `feather` 0.
- **After.** Step `09-preview_frame` writes `after.png` at the same time and size.
- **Compare.** Step `10-diff` measures `before.png` vs `after.png` with box `[0.3875, 0.3, 0.225, 0.4]` (the rectangle: 72 px of the 180 px shorter side, centred); expects `insideMean > 3` and `outsideMean < 0.5`.
- **Persist.** Steps `11`/`12` save and assert `concat.json` contains `concat.pixelate` and `rectangle`.
- **Proof.** `before.png`, `after.png`, `10-diff.json`, `concat.json` in the evidence dir.

## Gotchas

- Mask `width`/`height` are fractions of the picture's shorter side, not of width and height separately; the diff box must be converted per axis.
- Default `feather` is non-zero; leave it at 0 for a crisp, measurable edge or the outside mean rises.
- A pixelate on the base clip itself (no mask, single lane) passes the inside check but fails `outsideMean`; that is the regression this journey exists to catch.
- `preview_frame` without `width`/`height` fits the frame within 1280 px; keep both frames the same explicit size for a pixel diff.
