# Clip speed with and without ripple

A user speeds a clip up or slows it down; the same stretch of source plays, so the clip's length on the timeline changes. With the magnetic timeline (ripple) the following clips close up behind it; without, a gap is left.

## Sub-features

- `speed-set` sets `speed` (0.0625–16) and stretches the timeline duration to `source / speed`.
- `speed-ripple` moves later clips on the lane by the change in end time.
- `speed-gap` leaves later clips where they were.
- `speed-undo` restores the previous timing in one step.

## How to get to it (user POV)

- Window (not driven by this skill): select a clip → `Speed`; the `Magnetic timeline` setting decides ripple.
- MCP: `clips_add_sequence`, `clip_speed` (`speed`, `ripple`), `edit_undo`.
- JSON-RPC: `edit.apply` with `{"op":"setClipSpeed","clipId":…,"speed":2,"ripple":true}`.

## Driving it with concat-verify

Preconditions:

- `DOCTOR OK`; fixtures `a.mp4` (4 s) and `b.mp4` (3 s) exist.

- **Lay out.** Run `.claude/skills/verify-concat/scripts/concat-verify.py run .claude/skills/verify-concat/features/journeys/speed-ripple.json`. Step `04-clips_add_sequence` lays `a` then `b`: second clip starts at 4 s, timeline 7 s.
- **Ripple.** Step `05-clip_speed` sets the first clip to `speed: 2, ripple: true`: its duration ≈ 2 s, `speed` 2, the second clip starts ≈ 2 s, timeline ≈ 5 s.
- **Undo.** Step `06-edit_undo` puts the second clip back at 4 s.
- **Gap.** Step `07-clip_speed` with `ripple: false`: first clip ≈ 2 s long, second clip still at 4 s.
- **Look and persist.** Step `08` writes `sped-1s.png`; steps `09`/`10` save and assert `concat.json` stores a `speed`.
- **Proof.** `05-clip_speed.json`, `06-edit_undo.json`, `07-clip_speed.json` (timelines), `concat.json`, `sped-1s.png`.

## Gotchas

- Address clips by id (`timeline.clips[id=…]`); positions in `timeline.clips` are time-ordered and can change after an edit. Take both ids from step `04`'s timeline, where order is known.
- `clips_add_sequence` returns the FIRST placed clip as `createdId` (observed: `c3` for clips `c3`,`c4`), although its tool description says the last. Do not use it to find the following clip.
- The installed `/Applications/Concat.app` (built Oct 19, also `concat 0.2.8`) ignores `ripple` on `clip_speed` (timeline stays 7 s); the checkout build honours it. Run against the checkout build and heed doctor's `binaryOlderThanHead`.
- Speed is clamped to 0.0625–16 silently; assert the returned `speed`, not the requested one.
- `clip_speed` with a string speed is a tool error (`isError: true`), not a protocol error.
- Audio follows the speed; a pitch problem needs an export and listening, not a timeline check.
