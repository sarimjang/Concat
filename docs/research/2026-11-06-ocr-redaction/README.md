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

## Round 2: anchors, `persisted`, a shared-screen rule (whole episode)

Code at 316e5c0f (the binary rebuilt at 1bb524de is byte-identical, sha1 `92cb3ade…`), rules as in
`gt_run.py` at 75ef5af2, default `hold` 30 s, `every` 0.5, `bridge` 2. Coverage is every sampled
moment of every ground-truth clip (21 clips: 11 LINE / browser, 10 Codex).

| Run | Codex GT fully covered | LINE GT fully covered | Area-time outside GT | of it, no GT active | beside GT | Time any span is on | of it, no GT |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Round 1, hold 0 (estimate) | 86.4% | 28.7% | 60.5% | 0.4% | 60.1% | 3,514.5 s | 16.5 s |
| Round 1, hold 30 (estimate) | 94.3% | 38.7% | 65.6% | 16.6% | 49.0% | 4,556.5 s | 614.5 s |
| Round 2, share bar opens the shared-screen rule | 100% | 100% | 89.8% | 57.4% | 32.4% | 10,231 s | 6,054.5 s |
| Round 2, final rules | 100% | 100% | 85.0% | 41.1% | 43.9% | 7,663 s | 3,486.5 s |

All 21 clips are fully covered at every sampled moment in both round-2 runs; no hole remains.
`flags.py` against round 1's holes: hold 0, 53 holes, 1,398 moments, all flagged; hold 30, 7 holes,
728 moments, all flagged (`reviewTotal` 432, not truncated).

The first round-2 rule opened the shared-screen span on Chrome's `停止分享` bar. That bar is on screen
for the whole session, so the span ran 0–5,336 s over the full frame and something was blurred at
every moment of the episode. The final rule opens on `改為共用` (Chrome's "share this tab instead",
shown only while the presenter is on a tab other than the shared one; CTC 1.68 at 2124–2139 s, no
score at all on the 34 other sampled frames) or Meet's `還有另外 N 位使用者` tile (`位使用者` 1.00 when the
participant grid is open, at most 0.06 elsewhere, so `minScore` 0.2). A 300–900 s control slice gives
0 spans; c2507–c2512 stay fully covered.

What is left of the over-redaction is mostly `persisted` on static screens: shared-tab 2,091.5–3,474 s
(444 hits, 1,124 s persisted), 9,202–10,230.6 s (1 hit, 998 s persisted); line-search 5,173.5–6,188.5 s
(49 hits, 956 s persisted). Time with no GT by rule: shared-tab 2,671 s, codex-pinned 1,671.5 s,
line-search 520 s. Capping `persisted` was simulated on the first round-2 result: 60 s leaves 6 GT
samples uncovered, 120 s leaves 4 (c2524, c2526, c2527 openings), 300 s none, with no-GT time only
from 6,054.5 to 5,356.5 s. It stays uncapped; the long stretches are listed as `persisted`.

### Time

| Run | Wall | Asleep (pmset) | Awake per sample |
| --- | --- | --- | --- |
| Round 1, whole episode | 5,796.6 s | 0 | 0.283 s |
| Round 2, share-bar rule, 15:37–18:33 | 10,577.4 s | 3,076 s | 0.367 s |
| Round 2, final rules, 20:03–21:56 | 6,776.0 s | 1,458 s | 0.260 s |
| 6500–6800 s, round-1 binary, round-1 rules | 160.3 s | 0 | 0.267 s |
| 6500–6800 s, round-2 binary, round-2 rules | 150.6 s | 0 | 0.251 s |

The round-2 run's 0.52 s a sample was wall time: the laptop went into clamshell and thermal-emergency
sleep at 17:40 and stayed asleep, with dark wakes, until after the run ended at 18:33 (`pmset -g log`),
and a workspace test and the golden run shared the machine at 15:37–16:15. Both rounds recognized
417,684 boxes and reused 1,413,488, so the OCR work is identical; on the same slice back to back the
new merger is not slower. While the machine sleeps, the status wait (monotonic clock) does not
return, which is why progress lines stop.
