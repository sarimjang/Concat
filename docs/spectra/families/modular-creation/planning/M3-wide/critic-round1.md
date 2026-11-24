## Verdict: C — two contract gaps need resolution

Planning-only review. I read the current M3 artifacts and all six deltas, the family contract/boundaries/amendments, normative M0/M1/M2-wide material, and relevant production paths. No excluded reviews, execution, edits, network, or provider calls were used. Missing runtime results are **not** themselves planning blockers.

### C1 — `RemoveClips` promises placement-only preservation but already has a duration-changing postprocessor

**Conflict:** `feature-integration-v1.md:44` says surviving retained clips only receive placement updates. Production `commands/clips.rs` also calls `chapter_overlay::cap_after_main_removal` after qualifying ripple deletion. That helper:

- shortens surviving ChapterOverlay durations;
- rewindows keys;
- removes overlays below `MIN_CLIP_DURATION`;
- removes all overlays when the original main lane has no remaining Video/Image.

A ChapterOverlay can acquire retained timing through successful module-main carry. Consequently, “only update survivor placement” cannot preserve this existing behavior. Merely detecting the full diff does not decide whether canonical duration changes, the projection is restored, or the operation refuses.

**Minimal fix / owner need:**

- Add this named indirect writer to H2 and task 1.5.
- Specify canonical duration update and checked key rewindowing for surviving retained overlays.
- Preserve the existing deletion trigger/threshold unless an explicit exception is approved.
- Explicitly decide whether Module participates in this helper’s **Video/Image-specific** trigger and remaining-picture endpoint; becoming `background_lane`-eligible does not automatically answer that.
- Coordinate with the `chapter-overlays` owner and register the reference/exception if needed.

Required future fixture: carry overlay → remove main-lane picture → cap/remove → Undo/save/reopen. No need to run it before approving the corrected plan.

### C2 — the audio-tail refusal covers Audio clips, but retained Video also contributes audio

**Gap:** H3–H5 and the export delta explicitly require `AudioExtentUnsupported` for retained **Audio** tails outside the frozen common target. Production `concat-export/src/lib.rs:1125–1133` also sends unmuted **Video** clips into the same audio mix.

Concrete case at 30 fps, zero origin:

- An ordinary clip contributes one frame, so `T=1/30`.
- A retained, unmuted Video occupies `[0.04, 0.05)`.
- That interval contains no video-lattice sample and contributes zero additional frames.
- Its embedded audio nevertheless contains samples after `T`.

The explicit Audio-kind check misses this path; the shared mixer endpoint can discard the entire embedded-audio interval. Preserving the Video’s kind/media identity does not prevent that.

**Minimal fix / owner need:** M3 export/audio owners should apply the same located refusal to every required retained audio contribution, including embedded Video sound, or explicitly reject that configuration as unsupported. Honor mute/no-audio state. **Do not extend N, truncate silently, or amend M2’s lattice rule.** Add paired Audio/Video scenarios with the same interval.

## W — tighten these execution contracts

### W1 — explicitly exclude feature entries from the legacy extent calculation

`feature-integration-v1.md:84` says:

> `N=max(original legacy timeline_extent count, feature contributions)`

The export delta correctly limits legacy contributions to **unfeatured entries**. Production `timeline_extent` currently processes every supplied entry.

If implementers pass the complete flattened list to that original function, a feature interval between sample instants can acquire a legacy-rounded contribution despite having zero canonical membership.

**Minimal fix:** spell the partition directly:

`N = max(legacy_extent(unfeatured_entries), feature_contributions)`

Preserve that partition through generated entries as well. This is an ambiguity in the integration supplement, not a request to revise the frozen rule.

### W2 — “branch before quantization” needs explicit ownership across generated render entries

The current acceptance text names Video/Audio adapters, but retained ordinary kinds also travel through different producers:

- `flatten.rs` excludes Text, Shape and ChapterOverlay.
- `host/titles.rs:339` recreates Text/Shape as Image `ExportClip`s using f64 start/duration.
- ChapterOverlay produces multiple timed Image pieces.
- Layer and SoundLayer become treatment/bus entries; Transition has its own resolution path.

A resolver branch cannot recognize a retained feature whose producer already discarded its typed timing or replaced its interval with unmarked pieces.

**Minimal fix:** add a small producer→consumer table covering these paths. Identify who carries the canonical window, feature classification and source identity; distinguish temporary render expansion from the explicitly unsupported persistent derivation commands. Add named short-Text/Shape, chapter-piece, Layer/SoundLayer and Transition acceptance cases—or declare specific unsupported paths rather than implying blanket preservation.

The module native-Picture rule itself is clear and need not be changed.

### W3 — preservation evidence must distinguish sample placement from total output length

The planned checked adapters and logical/engine/decoded distinction are appropriate. However, existing audio conversion includes:

- integer-millisecond placement delay (`audio.rs:366–368`);
- finite decimal formatting of source trims, tempo and fades;
- rounded f64 sample counts (`audio.rs:710`, `961`).

Therefore, an exact shared endpoint and correct total decoded sample count alone cannot prove retained audio placement or source coverage. Similarly, `source_map::engine_clip` approximates timing to microseconds and is correctly unsuitable as the wide execution proof.

**Owner deliverables before implementation completion:**

- Versioned retained source-field conversion rules, including `sourceStart`, curve normalization and checked failure boundaries.
- Fixtures measuring first/last audible sample and source correspondence—not just file length—at nonzero origins and sub-millisecond placements.
- Separate logical timing, engine conversion and decoded observations for carry, direct speed, trim and split.
- Codec-specific decoded endpoint/priming/padding evidence.

These are future implementation acceptance data, **not tests demanded now for planning approval**.

## Areas without a new blocker

The closed module neutral-field table and mirror normalization, sticky schema2/requiredFeatures lifetime, 62-command inventory, unsupported derivation policy, deterministic `setContentSpan`, explicit consumption of both M2 transport policies, native Picture/Auto distinction, and template wrapper/hash-scope/slot/workspace/create-versus-open separation are coherent at planning level.

The explicit retained-Audio tail refusal is the correct bounded policy; C2 asks that its production audio contributors be covered consistently, not that M2 change.
