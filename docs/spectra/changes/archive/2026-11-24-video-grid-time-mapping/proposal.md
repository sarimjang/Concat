## Why

2026-11-18 的實測報告（`docs/research/2026-11-18-time-grid/REPORT.md`，對應 Beads `concat-egy.3.15`）證實：影片輸出與預覽（`concat_export::resolve::build_timeline`）會將每個 clip 的 `start`、`duration` 與 `source_start` 各自對齊活動時間軸的輸出幀格，而 `concat_project::source_map::engine_clip` 與音訊輸出（`audio_pieces`）則保留微秒／原始時間。當 clip 不在輸出幀格上時，面向影片畫面的 GUI 讀取路徑（播放頭下的 cutout 筆刷、空遮罩提示、stabilize 筆刷、Enhance 預覽、吸色器與凍結畫格 `freeze_still`）仍使用微秒 `engine_clip`，導致讀到的來源時間與實際輸出畫格出現最高約 79 ms（30 fps 下約 2.4 格）的落差；同時直接把全域 `engine_clip` 改成取整又會破壞音訊輸出對齊、GUI 波形／轉錄字幕以及跨剪點 `run` 連續性。

使用者於 2026-11-23 拍板 **D-12（`c-1`）**：明確建立「專案／音訊微秒域」與「影片輸出幀格域」的雙域時間契約，抽出單一共用量化邏輯並只將 GUI 影片讀幀遷移到影片幀格域。

## What Changes

- **雙域時間契約與共用量化函式（`concat-project`）**：
  - 於 `VideoSettings` 新增 `frame_rate(&self) -> concat_core::FrameRate`，以安全預設回退（不合法幀率回退至 `FrameRate::THIRTY`）取得時間軸幀率。
  - 於 `concat_project::source_map` 新增單一事實來源的幀格量化工具 `quantise_video_time`、`quantise_video_time_at`，以及影片幀格映射 `video_engine_clip` 與 `video_source_at`。
  - 保留 `engine_clip`、`map_source_times` 與 `map_source_span` 既有微秒行為不變。
- **消除匯出端重複量化邏輯（`concat-export`）**：
  - `concat_export::resolve::{quantise, quantise_at}` 改為直接委派給 `concat_project::source_map::{quantise_video_time, quantise_video_time_at}`，確保與匯出／預覽一致且不再重複實作量化算術。
- **GUI 影片畫格讀取對齊輸出幀格（`concat`）**：
  - `Studio::source_at_playhead`（服務 cutout 筆刷、空遮罩提示、stabilize 筆刷、Enhance 預覽、螢幕取色）與 `freeze_still`（Freeze frame 擷取與快取鍵）改呼叫 `video_source_at`，依活動時間軸的輸出 `FrameRate` 取值。
  - GUI 波形（`wave_source_of`）與 GUI 轉錄字幕保留使用微秒 `engine_clip` 與 `source_held_to`。
- **正式規格與 Known Gap 更新（`time-mapping` spec）**：
  - 新增雙域時間契約 Requirement 與實測數值範例，更新「GUI reads the source time under the playhead through the engine map」需求。

## Owns

- `time-mapping`（僅限 `BOUNDARIES.md` §b ⑥ 授權範圍：D-12 `c-1` 雙域時間契約、共用量化與 GUI 影片讀幀對齊，並於歸檔後結案 `concat-egy.3.15` Known Gap）

## References

- `export-pipeline`（`concat_export::resolve::build_timeline` 與 `audio_pieces` 的輸出行為）
- `preview-rendering`（`preview_frame` 依輸出 `FrameRate` 量化播放頭秒數與 `PreviewPlan` 幀率處理）

## Non-goals

- 不修改 `engine_clip` 微秒行為與 `concat_export::audio_pieces` 的音訊原始時間處理。
- 不修改 `linked_retime`、MCP `captions_add`、GUI 轉錄視窗或時間軸波形（`wave_source_of`）。
- 不新增 `timeline.mapSourceTime` RPC 或 MCP `timeline_map_source` 的額外參數或權限旗標。
- 不放寬 `mask-tracking` v1 的 1× 常速／幀格對齊 clip 準入規則。

## Capabilities

### New Capabilities

（無）

### Modified Capabilities

- `time-mapping`: 明確確立微秒專案／音訊域與影片輸出幀格域之雙域時間契約，新增共用幀格量化與 `video_engine_clip`／`video_source_at` 行為規範，並更新 GUI 播放頭讀幀需求使其面向影片畫面時對齊輸出幀格。

## Impact

- Affected crates: `concat-project`（`model.rs`、`source_map.rs`）、`concat-export`（`resolve.rs`）、`concat`（`studio.rs`、`studio/keyframes.rs`、`studio/menus.rs`）。
- Affected specs: `docs/spectra/specs/time-mapping/spec.md`（透過本 change 的 delta spec 更新；歸檔時同步移除 `Known Gaps` 中過期的 `concat-egy.3.15` 條目）。
- Unchanged API / MCP contracts: `concat-api` 與 `concat-mcp` 維持零介面變動與零 schema 預算增量。
