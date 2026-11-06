# OCR redaction against the hand-made redactions of one episode

Footage: one 2.8-hour screen recording (1920×1080, 30 fps, AV1, 10,230.6 s). Ground truth: the
19 pixelate clips (12 "Codex 專案列表", 7 LINE) already in that episode's project, made by hand
with external scripts. The project was only read: its `concat.json` was copied into a scratch
project folder and the footage read in place; no frame left the machine.

Scripts here:

- `synth.py` draws the synthetic footage the journey and the ignored model test use.
- `gt_run.py` runs `ocr_redaction` through `concat --mcp headless` on the copy (scratch HOME,
  models copied in), writing `result.json` and `timing.json`.
- `gt_compare.py` measures each ground-truth clip's coverage (share of its sampled moments whose
  box is wholly inside the OCR spans active then, on a 4 px grid) and the OCR spans' area-time
  outside every ground-truth box. `--hold-cap` estimates shorter holds from one run.

Rules (`gt_run.py`): `codex-pinned` = `已釘選`/`已钉选`, region −140, −100, +330, +640;
`line-search` = `搜尋聊天`/`搜寻聊天`, region −100, −100, +1190, +800. `every` 0.5, `bridge` 2.

## Coverage, whole episode (20,462 samples)

| hold | Codex GT seconds fully covered | LINE GT seconds fully covered | OCR area-time outside GT |
| --- | --- | --- | --- |
| 0 (none) | 86.4% | 28.7% | 60.5% |
| 10 s | 92.1% | 38.7% | 62.7% |
| 30 s | 94.3% | 38.7% | 65.6% |
| 60 s | 96.1% | 38.7% | 69.7% |
| unbounded | 100% | 38.7% | 86.4% |

The run used unbounded hold; the capped rows are `gt_compare.py --hold-cap` estimates from it.

With hold 30 s, 17 of the 19 clips are fully covered at every sampled moment. Where the rest leak:

| GT clip | Source s | Covered | Why |
| --- | --- | --- | --- |
| c2516 Codex | 5312–6192 | 75.5% (hole 5835–6050.5) | A Finder window covers the sidebar's `已釘選` heading for 215 s while the lower list stays visible; longer than the hold. |
| c2527 Codex | 9156–9232 | 88.8% (hole 9223.5–9231.5) | The list scrolled the heading off screen; the hold ran out 30 s after the last match. |
| c2507–c2511 LINE/日曆/… | 2121–2259 | 0% fully, 73–82% of the box | These are not the LINE window: the hand redaction covers the whole right panel (435–1920 × 0–1080) over a browser. The `line-search` box is the window's (y 57–985), so the top and bottom bands stay out. A rule anchored on what is private there would be needed. |

All 7 LINE-window clips and the other 10 Codex clips are fully covered.

Over-redaction: with no hold, 0.4% of the OCR area-time falls where no ground truth is active at
all; the 60% is spatial, the regions chosen wider than the hand boxes (Codex region x 456–982 against
586–885). With hold 30 s, 16.6% of it is at moments with no ground truth. One detection with no ground truth is
right but needless: at 2060 s a slide shows a Codex screenshot whose list is already blurred.

## Time

| Run | Samples | Wall | Per sample |
| --- | --- | --- | --- |
| 6500–6800 s, lines padded to 320 px | 600 | 291 s | 0.485 s |
| 6500–6800 s, lines padded to 64 px | 600 | 148.9 s | 0.248 s |
| whole episode, 64 px | 20,462 | 5,796.6 s (96.6 min) | 0.283 s |

Apple M5 Pro, CPU for both models, `nice -n 19`, with other work on the machine (load average 12–30).
Decoding alone (VideoToolbox, the same 600 samples) takes 7.96 s, 13 ms a sample. Recognition is the
limit: a frame read fresh takes 0.5–2 s, a frame whose boxes are reused 60–90 ms; over the episode
417,684 boxes were recognized and 1,413,488 reused (77%). No frame is written: `cache/` was never
created in the project copy, and the whole run folder is 22 MB.

`full-episode-excerpt.json` is the finished status (spans with their first two `held` stretches,
the report, its first eight review entries).
