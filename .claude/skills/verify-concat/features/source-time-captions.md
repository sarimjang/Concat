# Captions by the footage's own seconds

A transcript or an SRT times what was said in seconds of the media file, but the footage on the timeline has been cut, reused and retimed. Concat finds where each of those moments plays now - through the engine's own time map, speed curves included - and places captions there. The map takes each clip's timing to the microsecond, while the export puts a clip's start, length and in-point on the frame grid, so for a clip off that grid the frame the export shows can differ (concat-egy.3.15).

## Sub-features

- `map-source`: `timeline_map_source` lists every clip that plays a source second, earliest first; footage used twice has two hits, a moment no clip plays has none.
- `map-curve`: on a clip with a speed curve the hit follows the curve, not the curve's mean speed.
- `captions-source`: `captions_add` with `mediaId` and `sourceStart`/`sourceEnd` starts each caption at its start's first hit on a lane that is not hidden.
- `captions-cut`: a caption whose end lies past the cut ends at the cut, the end of the clip its start is in.

## How to get to it (user POV)

- Window (not driven by this skill): the Captions sheet's "Use Sample Voice" transcribes a clip and places its segments through the same map (`caption_span` in `panes/captions.rs`).
- MCP: `timeline_map_source`, `captions_add` (`mediaId`, `sourceStart`, `sourceEnd`), `timeline_read`.
- JSON-RPC: `timeline.mapSourceTime {path, mediaId, sourceTimes, timelineId?}`; `version.capabilities` lists `source-time`.

## Driving it with concat-verify

Preconditions:

- `DOCTOR OK`; fixture `a.mp4` (4 s) exists; a build of this checkout. A build from before the change fails the journey: it lacks `source-time`, has no `timeline_map_source`, and refuses `mediaId`.

- **Lay out.** Run `.claude/skills/verify-concat/scripts/concat-verify.py run .claude/skills/verify-concat/features/journeys/source-time-captions.json`. `a.mp4` is placed at 0 s on one lane and again at 6 s on another; the first copy is split at 2 s, and its second part ramped from speed 1 to 3, so it plays source 2-4 s in 1 s (2-3 s on the timeline).
- **Map.** Step `08-timeline_map_source` asks for source 1 s, 2.75 s and 5 s: 1 s plays at 1 s and at 7 s; 2.75 s at 2.5 s on the ramp (the mean speed would have said 2.375 s) and at 8.75 s; 5 s, past the file, nowhere.
- **Caption.** Step `09-captions_add` adds source 2.24-2.75 s and 1.5-2.5 s; step `10-timeline_read` finds them at 2.2 s for 0.3 s and at 1.5 s for 0.5 s, the second ending at the split (2 s).
- **Look and persist.** Steps `11` and `12` write `on-the-ramp.png` and `up-to-the-cut.png`; steps `13` and `14` save and assert `concat.json` holds both captions.
- **Proof.** `08-timeline_map_source.json`, `10-timeline_read.json`, the two PNGs, `concat.json`.

## Gotchas

- `clips_split` returns the new tail's id as `createdId`; the head keeps the original id.
- A path is split at `.`, so a selector value cannot hold a decimal point: `clips[start=2.0]` does not match. Select by `id`, or by `text` for a caption.
- The expected times lie on the 30 fps frame grid (2.2 s, 1.5 s, 0.3 s), so the check does not depend on snapping; the summary rounds to 4 decimals, hence `tol: 0.0005`.
- `timeline_map_source` replies `{times: [...]}`, not a timeline summary.
- `timeline.tracks` lists lanes in stored order, the bottom lane first.
