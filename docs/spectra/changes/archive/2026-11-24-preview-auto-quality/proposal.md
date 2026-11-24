## Why

目前未選品質的時間軸預設 Half，暫停檢查細節時仍使用相同解析度，容易被誤認為輸出模糊。使用者已選擇待 Auto 完成後將它設為預設，讓播放流暢與暫停清晰兼顧。

## What Changes

- 新增 Auto 選項，未明確選擇品質時預設 Auto；原 Full/Half/Quarter 的索引、手動選擇及 per-timeline 記憶體語意保留。
- Auto 採使用者選擇的流暢優先：播放及互動中的尺寸上限為 Half，再依可用預覽區實體像素縮小，保持比例與既有偶數尺寸要求；暫停穩定 300ms 後要求完整輸出解析度。300ms 是重繪觸發點，不是渲染完成時限。
- 區分「已顯示畫面」品質與「待完成請求」品質，提供實際尺寸／狀態提示，避免先標清晰但仍顯示低解析圖。
- 既有120ms scrub exact-frame refine已存在；本變更沿用並整合，不重新建立互相競爭的繪製流程。
- 處理resize／Retina scale／play-pause／source viewer／切換時間軸時的過期請求，避免低品質舊結果覆蓋新畫面。

## Owns

preview-rendering：僅 GUI monitor Auto 品質、尺寸、refine 與顯示狀態。

## References

export-pipeline：既有預覽／輸出共用渲染路徑，輸出結果不得隨 GUI Auto 改變。

## Non-goals

不改 headless preview.frame 或 MCP preview_frame 尺寸規則；不改輸出解析度、codec、專案檔或proxy偏好預設；不自動改掉使用者明確選的Full/Half/Quarter；不改整體渲染器或增加模型下載。沿用本輪同步豁免，仍不commit／push。

## Capabilities

### New Capabilities

無。

### Modified Capabilities

- `preview-rendering`：新增Auto預設、實體像素感知播放尺寸、暫停full refine與可核實的品質顯示。

## Impact

- src/crates/concat/src/panes/monitor.rs：品質策略、尺寸與計時／請求狀態、回傳畫面的有效性。
- src/crates/concat/src/studio/monitor.rs、src/crates/concat/src/studio/keyframes.rs：播放／暫停／preview發布及品質狀態。
- src/crates/concat/src/lib.rs、src/crates/concat/ui/app.slint、src/crates/concat/ui/workspace/preview-pane.slint：畫布尺寸／scale通知、picker與狀態提示。
- src/crates/concat/src/source.rs、src/crates/concat/src/platform.rs 及 project/lifecycle 接線：來源播放暫停、有效縮放變更與舊請求失效通知，依既有事件路徑最小接線。
- 其他GUI FrameSpec呼叫點需核對是否維持既有語意，不將Auto直接套到snapshot/export/headless。
- 既有locale與測試：尺寸／時序／stale結果的單元測試，隔離視窗像素與播放cadence量測。
