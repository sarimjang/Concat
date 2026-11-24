## Purpose

確立 D-12（`c-1`）雙域時間契約：專案編輯連動、音訊輸出與既有 API 維持微秒精度；影片輸出與面向影片畫格的 GUI 讀取路徑（播放頭讀幀、Freeze frame 等）共用單一幀格量化邏輯並依活動時間軸 `FrameRate` 對齊輸出幀格，消弭非幀格對齊 clip 的畫格落差。

## ADDED Requirements

### Requirement: Dual-domain timing contract: microsecond project and audio map versus video output frame grid

The system SHALL maintain a dual-domain timing contract between microsecond project/audio mapping and output frame-grid video evaluation. `concat_project::source_map::engine_clip`, `map_source_times`, `map_source_span`, `linked_retime`, audio piece generation (`audio_pieces`), GUI waveform rendering, and transcription placement SHALL continue evaluating clip `start`, `duration`, and `source_start` with microsecond/raw timing precision. In parallel, `concat_project::source_map` SHALL expose single-source video frame-grid helpers (`quantise_video_time`, `quantise_video_time_at`, `video_engine_clip`, and `video_source_at`) backed by `VideoSettings::frame_rate()`, which round `start`, `duration`, and `source_start` individually onto the active timeline's output `FrameRate` grid (and quantise the queried timeline instant to the nearest output frame boundary), matching `concat_export::resolve::build_timeline` and `preview_frame`. Export's `resolve::quantise` and `resolve::quantise_at` SHALL delegate directly to `concat_project::source_map` without duplicate arithmetic, and non-finite, negative, or out-of-range inputs SHALL clamp cleanly without panicking.

#### Scenario: Shared video frame-grid quantisation matches export and resists non-finite inputs

- **WHEN** `quantise_video_time` and `quantise_video_time_at` are queried for valid positive times alongside `NaN`, `-1.0`, `+inf`, and `1e300` at 30 fps and 30000/1001 NTSC rates
- **THEN** `concat_export::resolve::quantise` and `quantise_at` delegate identically to `concat_project::source_map`, and non-finite or out-of-range inputs return clamped non-panicking `Rational` values without overflow

#### Scenario: Off-grid clips match video export frames through video_engine_clip and video_source_at

- **WHEN** off-grid or speed-ramped video clips are queried through `video_source_at` at a 30 fps timeline frame instant and flattened/planned through `build_timeline` + `plan_frame` at `quantise(at, rate)`
- **THEN** `video_source_at` produces the exact same `sourceTime` as export/preview planning (including 0-frame tiny durations clamping cleanly to `source_start` and `ClipKind::Image` clips staying unsped)

##### Example: Empirical off-grid 30 fps cases from concat-egy.3.15

| Case | Clip parameters | Queried `timelineTime` | `video_source_at` (30 fps) | 300 fps source frame ID (`floor(src * 300)`) | Microsecond `engine_clip` ID |
| --- | --- | --- | --- | --- | --- |
| Constant 2× off-grid | `start=2.01`, `duration=1.01`, `source_start=0`, `speed=2` | `2.5` s | `1.0` s | `300` | `294` |
| Linear curve `1→3` off-grid | `start=0`, `duration=1.01`, `source_start=0`, curve `(0,1)→(1,3)` | `29/30` s | `1.901111` s | `570` | `567` |
| Linear curve `16→0.1` off-grid | `start=0`, `duration=1.01`, `source_start=0`, curve `(0,16)→(1,0.1)` | `29/30` s | `8.037833` s | `2411` | `2433` |
| In-point `0.01` off-grid | `start=0`, `duration=1.0`, `source_start=0.01`, `speed=1` | `0.5` s | `0.5` s | `150` | `153` |
| Aligned controls (`start=2`, `dur=1`) | aligned to 30 fps grid | `2.5` s / `29/30` s | matches both models | exact parity | identical |

#### Scenario: Audio, editing and source-to-timeline API paths stay on microsecond timing

- **WHEN** an off-grid split or speed-ramped clip is evaluated by `engine_clip`, `map_source_times`, `map_source_span`, `linked_retime`, and export `audio_pieces`
- **THEN** `audio_pieces` retains unquantised `f64` clip/piece timing and the microsecond map preserves exact cross-split `run` continuity and inverse mapping behavior

## MODIFIED Requirements

### Requirement: GUI reads the source time under the playhead through the engine map

The GUI SHALL read the source instant of a picture clip under the playhead for video-frame consumers — recording a `cutout-matte` brush correction, checking the `cutout-matte` empty-matte hint, inverse-warping a stabilized brush stroke, reading the original frame for Enhance preview, picking stage colours, and holding a Freeze frame (`freeze_still`) — through `concat_project::source_map::video_source_at(clip, playhead, timeline_frame_rate)` using the active timeline's `VideoSettings::frame_rate()`, so the sampled frame matches preview and video export frame-for-frame even when the clip's timing is off the output frame grid. The queried playhead instant is held to the clip: before the quantised clip start it reads the quantised `source_start`, and at or after its quantised end it reads `source_start + source_duration`. Meanwhile, GUI audio consumers (timeline waveform `wave_source_of` and GUI transcription window placement) SHALL continue using microsecond `engine_clip`.

#### Scenario: Curved clip under the playhead

- **WHEN** the playhead is at 1 s into a frame-aligned clip (`start=0`, `source_start=0`, `duration=2`, straight curve from speed 1 to 3) on a 30 fps timeline
- **THEN** the source instant read via `video_source_at` is 1.5 s (matching export and differing from constant-rate 2.0 s)

#### Scenario: Freezing an off-grid clip matches the video output frame

- **WHEN** Freeze frame (`freeze_still`) is triggered on off-grid 30 fps clips (`constant 2×` at `start=2.01, duration=1.01, t=2.5` and `curve 16→0.1` at `start=0, duration=1.01, t=29/30`)
- **THEN** Freeze frame selects the exact exported video source instant (`1.0 s` → cache key suffix `-1000.jpg` for constant 2×, and source frame 2411 for `16→0.1`) while `wave_source_of` on off-grid clips continues using microsecond `engine_clip`

#### Scenario: Playhead past the clip's end

- **WHEN** the playhead is before the clip's start or at or past a clip's end
- **THEN** the source instant read clamps to quantised `source_start` before start and `source_start + source_duration` at or after end
