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

## Round 3: the user's frame-by-frame verdicts (whole episode)

The user judged 169 frames of the round-2 review (`user-verdicts-20261110.txt`): 105 不行 (nothing
private there, the mask should not be on), 49 該遮但框太大 (private, mask too big), 15 可以. They are
the regression set now:

- `verdicts.py` scores any result against them. 不行 passes when the masks at that moment cover at
  most 1% of the review row's red box (outside what another verdict allows at the same moment).
  該遮 passes when the private content hand-marked on the frame (`must`, in `verdict-targets.json`)
  is ≥ 98% covered and at most 15% of the mask lies outside where a mask may reach (`allow`: the
  sidebar column, the tile strip, minus windows laid over them); 15% is a 265 × 700 sidebar with
  15 px of slack on every side. It also runs the ground-truth check by rectangle arithmetic
  (0.2 s for the episode) and, with `--private`, checks only the private part of each clip.
- `gt-private.json`: the hand-made clips start 1.5–3 s before their window (c2507 14 s), end
  0.5–1 s after it, and reach past it (Codex boxes to x 885 against a sidebar ending at 853; the
  browser clips cover the whole right panel). Per clip, when and where something private is on
  screen, checked on frames; 342 of the 8,357 sampled moments show nothing private.
- `concat-api/tests/ocr_replay.rs` (ignored) records OCR's boxes and anchor scores for every sample
  once (20,462 samples, 4,901.6 s) and merges the recording again under any rules in seconds; round
  2's code and rules replayed give round 2's spans exactly.

Final run: code at e3d4e1fa (the binary was built from a tree with the same Rust sources, sha1
`d559661a…`), rules as in `gt_run.py` at 5bec7a57, defaults `hold` 0, `persist` 0, `bridge` 4,
`every` 0.5. Scored by `verdicts.py --private gt-private.json`; round 1 is its run with unbounded hold.

| | Round 1 | Round 2 | Round 3 |
| --- | --- | --- | --- |
| 不行 with no mask left | 0/105 | 0/105 | 93/105 |
| 該遮 passing (private ≥ 98% covered, ≤ 15% outside) | 0/49 | 0/49 | 45/49 |
| GT samples whose whole hand-made box is not masked | 279 | 0 | 7,959 of 8,357 |
| GT samples whose private part is not masked | 0 | 0 | 2 |
| Time any mask is on | 8,291.5 s | 7,664 s | 4,218.5 s |
| of it, no GT active | 4,115 s | 3,487.5 s | 151 s |
| Mask area-time outside GT | 90.5% | 89.3% | 12.0% |

`gt_compare.py` on the same result (comparable with the tables above): area-time outside GT 11.4%
(no GT active 5.1%, beside GT 6.3%); time any span is on 4,200.5 s, of it no GT 143.5 s; Codex GT
seconds fully covered 3.3%, LINE 31.1%, because the hand-made boxes reach past the windows.

The 7,959 are by design: masks keep to the sidebar, the LINE window and Meet's tiles, and start at
the sample before the first match. The two exposed samples are c2515 4,293.0–4,293.5 s: Meet
re-lays out while the presenter shares their own screen, and a half-size mirror of the tile strip
inside the shared screen shows for a second beyond the mirror region of `meet-grid`.

Of the 16 verdicts not met, 12 are the sample before a span's first match or after its last: the
window is not yet (or no longer) there at that frame, and the one-sample margin is kept for the
half second between samples. The others: #13 (a slide's screenshot of another app, no rule),
#54 (footer only under Finder: the region reaches 48 px past the footer's text, 23% outside), #67
(Finder over Codex leaves only the top menu, 3% of the box), #9 (the sidebar box a few px wider than
the marked column, 1%).

Rules (`gt_run.py`): `codex-sidebar` intersects the regions of its top menu (`新對話`, and `已排程`,
`外掛程式` that do not open), heading (`已釘選`) and footer (`語音`, `minScore` 0.5: it scores 0.05–0.18
on long Meet captions), then `fit` `{pad 24, rowsAt 13, gap 40}`; `line-search` unchanged; Meet's
tile by layout with `inside`: `meet-tiles` (strip), `meet-grid` (grid beside a shared screen, and
its mirror), `meet-pip` (picture-in-picture, also from the first line `還有另外 N 位` when the text
wraps), `meet-picker` (Chrome's share picker over the strip). The shared-screen rule is gone.

The replay harness was checked on HEAD's engine with round 2's rules over 0–3,490 s; the final
rules were replayed over the whole episode without the two anchors the recording lacks (`還有另外`,
`分享的內容`), which were probe-recorded on 2,120–2,160 and 4,270–4,300 s, and the run above is the
real OCR.

### Time

| Run | Wall | Asleep (pmset) | Awake per sample |
| --- | --- | --- | --- |
| Round 3, final, 10:09–11:30 | 4,837.4 s | 0 | 0.236 s |

The workspace tests, the golden comparison and a journey ran on the machine during the first
40 minutes. Recognized 417,684 boxes and reused 1,413,488, as in rounds 1 and 2.

## Round 4: Finder boundary and Meet relayout

The final run uses code `feac8552` and the rules in `gt_run.py`. `line-search` has `leadBelow: 0.5`: a clear first hit starts at that sample instead of half a second earlier, while low-score crossfades keep the safety margin. A one-position `meet-relayout` rule covers the self-share layout at 4,293.0–4,293.5 s. `meet-pip` uses the same threshold so the user-accepted unredacted intro ends at 34.0 s instead of being covered from 33.5 s.

| | Round 3 | Round 4 |
| --- | --- | --- |
| 不行 with no mask left | 93/105 | 93/105 |
| 該遮 passing | 45/49 | 45/49 |
| GT private samples exposed | 2 | 0 |
| Time any mask is on | 4,218.5 s | 4,216.5 s |
| Of it, no GT active | 151.0 s | 150.5 s |
| Mask area-time outside GT | 12.0% | 11.9% |

At 5,203.5 s the LINE-sized mask is gone. The remaining Codex mask reaches about 40 px into the empty left edge of the main pane, so the old verdict scorer still reports 19.9% outside its marked allowance (down from 96.4%). Reducing the footer envelope from 48 to 32 px still scores 15.5% there and, in real OCR slices, exposes 214 private samples around 7,950–8,100 s and 7 around 9,189–9,192 s. The 48 px envelope is retained for privacy.

The replay recording lacks the `還有另外` and `分享的內容` anchors. Replay was used for the other rules; real OCR slices verified 0–40, 2,100–2,160, 4,170–4,420, 5,080–5,325 and 5,180–5,230 s. The whole episode ran in 4,341.1 s for 20,462 samples (0.2122 s/sample), under `caffeinate`; `pmset` recorded no sleep in the run window.

### Round 4 follow-up: sampled edges

The fourth review found eight Codex samples at the outside edge of a span that should not be masked. `codex-sidebar` now uses both `leadBelow: 0.5` and `trailBelow: 0.5`. A clear isolated first/last match excludes the sampled picture outside the window, while adjacent spans of the same rule keep their overlap so a region-shape change does not expose the list. Real OCR slices covering 4,265–4,350, 6,575–6,700, 7,715–8,050, 8,510–9,000 and 9,145–9,250 s had zero private samples exposed. The focused review contained only those eight changed moments; all eight were accepted by the user.

### Independent verification fixes

Independent runtime verification found that the real installed-model branch only checked file sizes, bypassing the digest check in `fetch_into`. `Paddle::installed` now verifies all three pinned SHA-256 values; a mismatch names and deletes the file before a job is created. It also found that the scorer treated `sourceEnd` as active although redaction Layers use half-open intervals. `verdicts.py` now uses `[sourceStart, sourceEnd)`. The one-sample `meet-relayout` rule uses `hold: 0.5`, producing 4,293.0–4,294.0 s so the rendered 4,293.5 s picture is covered; a real OCR slice reports zero private samples exposed.

A further independent pass found three boundary contracts beyond the episode-specific rules. An installed digest failure now creates a queryable `failed` job after deleting and naming the file. Span retention now waits for the largest of `bridge`, `hold` and `persist`, so `bridge: 0` cannot disable an explicit hold. `addRedactionLayers` refuses a mapped interval shorter than the engine's minimum clip duration rather than silently extending it. The 4,302.0 s private GT was also corrected: the fixed feature menu above the pinned thread list is not private; the thread-list rectangle begins near y=403 on that layout sample.

The retention fix keeps a span open only while hold/persist is genuinely carrying visible text. Once an unmatched sample enters the empty/text-remains state, a later hit cannot rejoin beyond `bridge`; with `bridge: 0`, a completely blank gap therefore creates two spans instead of one mask across the gap.
