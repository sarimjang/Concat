## 1. 共用影片幀格量化與雙域映射（`concat-project`）

- [x] 1.1 實作 Dual-domain timing contract: microsecond project and audio map versus video output frame grid 的核心邏輯：於 `concat-project` 新增 `VideoSettings::frame_rate()` 與 `source_map::{quantise_video_time, quantise_video_time_at, video_engine_clip, video_source_at}`（Shared single-source frame-grid quantisers / Dual-domain `video_engine_clip` and `video_source_at`），保留微秒 `engine_clip` 不變並針對 `REPORT.md` 實測案例、30000/1001、非有限／極端值與零長度片段撰寫單元測試（附 `// spectra-scenario:` 標註）；驗證方式：`cargo test --manifest-path src/Cargo.toml -p concat-project --offline --locked` 全數通過且程式碼內容檢視確認無溢位與無重複算術。

## 2. 匯出端委派至單一量化實作（`concat-export`）

- [x] 2.1 [after: 1.1] 將 `concat-export` 的 `resolve::{quantise, quantise_at}` 改為直接轉呼 `concat_project::source_map::{quantise_video_time, quantise_video_time_at}` 以符合 Dual-domain timing contract: microsecond project and audio map versus video output frame grid，保留 `audio_pieces` 原始秒數，並於 `concat-export` 補上 `build_timeline`＋`plan_frame` 與 `video_source_at` 一致性及音訊不對齊幀格的測試（附 `// spectra-scenario:` 標註）；驗證方式：`cargo test --manifest-path src/Cargo.toml -p concat-export --offline --locked` 全數通過。

## 3. GUI 影片畫格讀幀遷移與音訊路徑保留（`concat`）

- [x] 3.1 [after: 1.1] 落實 GUI reads the source time under the playhead through the engine map：將 GUI 面向影片畫面的播放頭讀幀路徑（`Studio::source_at_playhead`、`freeze_still` 與 `studio/menus.rs` 呼叫端）改為呼叫 `video_source_at` 並傳入活動時間軸 `VideoSettings::frame_rate()`（Picture-frame GUI reader migration and audio/editing preservation），同時維持 `wave_source_of` 與 GUI 轉錄使用微秒 `engine_clip`，並更新／新增曲線、非整格 Freeze 與越界鉗位測試（附 `// spectra-scenario:` 標註）；驗證方式：`cargo test --manifest-path src/Cargo.toml -p concat --offline --locked` 全數通過且經檢視確認波形與轉錄路徑未被誤改。

## 4. 跨 Crate 回歸測試與 Spectra 一致性閘門

- [x] 4.1 [after: 2.1, 3.1] 執行 `concat-project`、`concat-export`、`concat`、`concat-api` 與 `concat-mcp` 離線回歸測試，確認 `spectra coverage video-grid-time-mapping --json` 為 `0 missing`、`spectra analyze video-grid-time-mapping --json` 與 `spectra validate video-grid-time-mapping` 全數通過，完成 `$spectra-verify` 與 `$spectra-review` 報告後等待使用者確認歸檔。
