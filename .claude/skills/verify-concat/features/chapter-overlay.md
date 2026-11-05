# Chapter overlay

One `chapterOverlay` clip draws the timeline's chapter markers as a bar along the bottom of the frame, with each chapter's label, the played chapters filled, the current one filling from the left, and a `N / total` badge at the top right. It is worked out from the markers whenever the timeline is drawn, so the preview and the export show the same frames and a moved marker needs nothing regenerated.

## Sub-features

- Adding one with `edit_apply` `{"op": "addChapterOverlayClip"}`, over the whole edit by default.
- The bar and the badge in the preview (`preview_frame`) and in the export, frame for frame.
- A frame exactly on a marker is the chapter that marker starts.
- Chinese and English labels.
- A moved marker changes what the same time draws.

## How to get to it (user POV)

An agent adds chapter markers with `marker_add`, then lays the overlay with `edit_apply` and `addChapterOverlayClip`, optionally with `style` (for example `{"badgePrefix": "法則 "}`); `clip_update` with `patch.chapterOverlay` changes its look later.

## Driving it with concat-verify

```bash
.claude/skills/verify-concat/scripts/concat-verify.py run .claude/skills/verify-concat/features/journeys/chapter-overlay.json
```

Evidence: `plain-2.0.png`, `preview-{2.0,4.0,10.0}.png`, `export-{2.0,4.0,10.0}.png` (from `chapters.mp4`), `moved-2.0.png`, the `diff` steps, and `concat.json`.

## Gotchas

- The export is H.264 and lossy: the bar compares within 2 levels of the preview, the badge plate within 6 (white text edges on a coloured plate lose most to chroma subsampling). ProRes 4444 is no better here: the decoded frame is offset by about 7 levels everywhere.
- `preview_frame` defaults to a long side of 1280; the journey asks for 1280×720 explicitly so the bar is the bottom 5% of the frame.
