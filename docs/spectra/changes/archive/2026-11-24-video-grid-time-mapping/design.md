## Context

依據 `docs/research/2026-11-18-time-grid/REPORT.md` 的實測結果與程式碼核對，Concat 內部同時存在兩套必要的時間精準度模型：

1. **專案／音訊微秒域**：`concat_project::source_map::engine_clip` 將 clip 的 `start`、`duration`、`source_start` 透過 `Rational::approximate` 轉為微秒精度；`concat_export::audio_pieces`、GUI 轉錄視窗（`panes/captions.rs`）、音訊波形（`studio/bin.rs`）、`linked_retime` 與 `timeline.mapSourceTime`（含 `Audio` clip 及 `with_runs` 跨剪點連續性 `SOURCE_SEAM`）皆依賴此精度。
2. **影片輸出幀格域**：`concat_export::resolve::build_timeline`（含 `preview_frame` 與 `timeline_extent`）透過 `quantise` / `quantise_at` 將 clip 的 `start`、`duration`、`source_start` 各自獨立取整至輸出 `FrameRate`，且預覽時亦透過 `quantise(seconds, rate)` 將播放頭對齊最近輸出幀起點。

目前面向影片畫面的 GUI 讀幀函式（`Studio::source_at_playhead` 與 `freeze_still`）仍使用微秒 `engine_clip`，造成非整格 clip（如 `start = 2.01`, `duration = 1.01`, `source_start = 0.01`）在 Freeze frame、cutout 筆刷、stabilize 筆刷、Enhance 預覽與螢幕吸色時讀到與輸出影片不一致的來源秒數。

## Goals / Non-Goals

**Goals:**
- 以單一共用實作統整影片輸出與 GUI 影片讀幀的幀格量化計算，消除重複算術與任何誤差機會。
- 讓 GUI 面向影片畫格的播放頭讀取（`source_at_playhead`、`freeze_still`）與 `concat_export` 預覽／匯出畫面在任意 clip（含非幀格對齊與曲線變速）上逐格一致。
- 完整保留 `engine_clip` 與 `audio_pieces` 的微秒／原始時間語意，不損及音訊輸出、轉錄字幕、波形、`linked_retime` 與 `timeline.mapSourceTime`。

**Non-Goals:**
- 沿用 `BOUNDARIES.md` §c #36 與 `proposal.md` 的 Non-goals：不改 `engine_clip` 微秒行為、不改音訊與編輯連續性路徑、不擴張 RPC/MCP 參數、不放寬 `mask-tracking` v1 準入限制。

## Decisions

### 1. Shared single-source frame-grid quantisers and `VideoSettings::frame_rate`

將原本私有於 `concat_export::resolve` 的 `quantise` 與 `quantise_at` 邏輯提昇至依賴層較底層的 `concat_project::source_map`（命名為 `quantise_video_time` 與 `quantise_video_time_at`），並在 `VideoSettings` 新增 `frame_rate(&self) -> FrameRate`（使用 `FrameRate::checked(self.rate_num, self.rate_den).unwrap_or(FrameRate::THIRTY)`，與 `PreviewPlan` 一致）。`concat_export::resolve::{quantise, quantise_at}` 則直接轉呼這兩個函式。

- **替代方案**：在 `concat` crate 內複製一份量化公式。予以拒絕，因一旦量化捨入或溢位夾限微調，GUI 與匯出就會再度分歧。
- **邊界防禦**：對 `NaN`、負數或超大 `f64` 時間（如 `1e300`），`quantise_video_time` 必須安全鉗位至 `0..=max_index` 而不溢位 `Rational`（`i64` 分子／分母範圍內）。

### 2. Dual-domain `video_engine_clip` and `video_source_at` in `concat_project::source_map`

在 `concat_project::source_map` 新增 `video_engine_clip(clip: &Clip, rate: FrameRate) -> concat_core::Clip` 與 `video_source_at(clip: &Clip, at: f64, rate: FrameRate) -> f64`，同時完整保留現有 `engine_clip(clip: &Clip)` 不變。

- `video_engine_clip` 嚴格比照 `concat_export::resolve::build_timeline`（`origin = 0`）對每個 clip 的 `start`、`duration`、`source_start` 各自呼叫 `quantise_video_time(..., rate)`；若非 `ClipKind::Image`，速度依 `MIN_SPEED..=MAX_SPEED`（`0.0625..=16.0`，非有限值退回 `1.0`）鉗位，並套用相同的 `curve_of` 速度曲線。
- `video_source_at(clip, at, rate)` 先將播放時間 `at` 透過 `quantise_video_time(at, rate)` 對齊輸出幀格（與 `concat_export::preview_frame` 一致；非有限或負值直接夾在 `engine.source_start`），再依 `concat_core::Clip::source_time_at` 求值，若落在片段起始前則回 `engine.source_start`、若量化後長度為零或位於／超過片段結尾則鉗位於 `engine.source_start + engine.source_duration()`。
- **替代方案**：僅對 `at` 取整而不對齊 clip 三個欄位。予以拒絕，因 `concat-egy.3.15` 實測已證明曲線上與常速偏移的主要來源正是 clip `start`、`duration`、`source_start` 獨立取整。

### 3. Picture-frame GUI reader migration and audio/editing preservation

只遷移面向**影片畫格**的 GUI 讀取端：
- `Studio::source_at_playhead`（用於 cutout 筆刷時間、cutout 空遮罩提示、stabilize 筆刷反算、Enhance 預覽、舞台吸色 `pick_colour_at`）改呼叫 `concat_project::source_map::video_source_at(clip, f64::from(self.playhead), self.timeline().video.frame_rate())`。
- `freeze_still`（與其在 `studio/menus.rs` 的呼叫端）改接收 `FrameRate` 並呼叫 `video_source_at`，維持 `freeze-<clipId>-<millis>.jpg` 快取鍵格式不變（基於量化後的來源毫秒數）；圖片剪輯（`ClipKind::Image`）維持原路徑不讀取來源偏移。
- 保留 `source_held_to` 供 `studio/bin.rs` 的 `wave_source_of`（音訊波形）使用；GUI 轉錄視窗（`panes/captions.rs`）、`linked_retime`、`map_source_times`、`map_source_span` 維持使用微秒 `engine_clip`，嚴格落實「影音分離」雙域原則。
- **Enhance 預覽偏移處理**：`studio/vision.rs` 計算原始檔秒數時仍為 `self.source_at_playhead(&clip) + Self::original_start(&clip) - clip.source_start`。當 `clip.source_start` 經輸出幀格量化產生微幅偏移時，`original_start - clip.source_start` 代表增強複本在原始檔中的常數段起始偏移（`enhanced.offset`），兩者相消邏輯與 `export` 將增強複本替換原片後以量化 `source_start` 解碼的行為相容；不額外修改 `enhanced.offset` 語意。

## Implementation Contract

- **公開與共用介面（`concat-project`）**：
  - `VideoSettings::frame_rate(&self) -> FrameRate`：讀取有效正整數分子分母，否則回退 `FrameRate::THIRTY`。
  - `source_map::quantise_video_time(seconds: f64, rate: FrameRate) -> Rational` 與 `quantise_video_time_at(seconds: f64, rate: FrameRate, origin: f64) -> Rational`：非有限或 `<= 0.0` 時回 `Rational::ZERO`；正常時間依最近輸出格捨入並鉗位至可安全表示的幀號上限。
  - `source_map::video_engine_clip(clip: &Clip, rate: FrameRate) -> concat_core::Clip`：將 `start`、`duration`、`source_start` 量化至輸出格，非 `Image` clip 鉗位速度並掛載速度曲線。
  - `source_map::video_source_at(clip: &Clip, at: f64, rate: FrameRate) -> f64`：量化 `at` 至最近輸出格後以 `video_engine_clip` 求值並夾限於 `[source_start, source_start + source_duration]`（針對 `NaN`、負數、貼邊與越界皆不回傳異常值）。
- **匯出委派（`concat-export`）**：
  - `resolve::{quantise, quantise_at}` 直接轉呼 `concat_project::source_map::{quantise_video_time, quantise_video_time_at}`；`audio_pieces` 不對齊影片幀格。
- **GUI 播放頭讀取（`concat`）**：
  - `Studio::source_at_playhead` 與 `freeze_still` 使用活動時間軸的 `VideoSettings::frame_rate()` 與 `video_source_at`；`wave_source_of` 與轉錄視窗保持 `engine_clip`。
- **驗收與邊界條件**：
  - `REPORT.md` 中四組 30 fps 非整格實測案例（常速 2× 落在 300 格、`1→3` 曲線落在 570 格、`16→0.1` 曲線落在 2411 格、入點 `0.01` 落在 150 格）在 `concat-project`、`concat-export` 與 `concat` GUI 測試皆必須精確吻合；對齊幀格對照組同時符合雙模型；音訊輸出與微秒 API 測試維持不變；`NaN`／負數／超大數／極短零幀長片段皆可安全求值無 panic。
- **Scope boundaries**：不涉及檔案格式版本變更、不修改 `timeline.mapSourceTime` RPC／MCP 契約、不修改音訊混合或轉錄行為。

## Risks / Trade-offs

- [Enhancement 或非對齊 clip 在舊專案下的 Freeze 快取檔名變更] → 屬於預期行為修正（過去讀錯格、現在對齊輸出格）；僅在未來實際重新觸發 Freeze 時寫入正確毫秒檔名，不影響已存在專案文件內的靜態圖片引用。
- [極短 clip 長度（小於半格）量化後 duration 為 0] → 與匯出略過零長度 clip 的邏輯一致，`video_source_at` 會平滑鉗位回 `engine.source_start` 而不 panic 或除零。
- [上游 `resolve.rs` 若未來改變量化方式可能產生合併衝突] → 透過集中至單一函式且維持函式簽章與行內簡潔委派，把合併面降到最小。
