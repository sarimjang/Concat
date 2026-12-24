## Why

剪輯計畫或預覽正確，仍可能在輸出時漏掉一個操作、把提示壓在字幕上或讓聲音延遲。Q1 要用實際解碼資料核對已知期望，讓後續 S4b、E9 分辨故障、沒驗到和單純的節奏偏好。

## What Changes

- 新增唯讀 Rust 驗片介面。對同版 S1 證據與逐幀計畫，分開檢查預覽和成品，定位缺口、黑幀、字幕與操作錯位、剪點與轉場、色彩及預覽差異。
- 在指定播放尺寸量測框線、對比和完整展示時間；以解碼 PCM 對位和獨立量測的音量資料驗證音訊。隱私有缺口或外洩時阻擋，不產生交付授權。

## Owns

- `render-diagnostics`

## References

- `video-evidence`、`preview-rendering`、`export-pipeline`，不改其契約。

## Non-goals

不讀私片、不做通用 OCR、任意遮罩的語意隱私認證、偏好或理解評分。不另建解碼器、混音或渲染服務，不改幀格、時間軸、外部 API、MCP 或專案格式；自動修復留給 Q2。

## Capabilities

### New Capabilities

- `render-diagnostics`: 回報解碼後的技術差異、量測與未驗範圍。

### Modified Capabilities

無。

## Impact

只在 src/crates/concat-project/src/lib.rs 匯出 src/crates/concat-project/src/render_checks.rs，子模組和測試位於 src/crates/concat-project/src/render_checks/。重用現有影格、時鐘與 S1；不新增依賴。
