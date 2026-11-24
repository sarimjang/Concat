## 1. 視覺核心：ROI 平移追蹤與軌跡簡化（concat-vision）

- [x] 1.1 在 `src/crates/concat-vision/src/track_region.rs`（並於 `src/crates/concat-vision/src/lib.rs` 匯出，必要時在 `src/crates/concat-vision/src/stabilize/track.rs` 開放 crate 內低階輔助）實作「ROI 平移光流追蹤與明確遺失判定」（ROI translation tracking with explicit loss rejection）：重用 `Pyramid::of`、`Pyramid::flow` 與 ROI 範圍內的 `Pyramid::corners`，以正反向光流一致性與中位數／RANSAC 估計每步剛性平移 `(dx, dy)`，維持初始框寬高，遇到遮擋、低紋理、內點不足或離界時立即停止並回報 `lostAt` 與 `lostReason`，且不對外暴露 `stabilize-space`。驗證：`cargo test -p concat-vision --offline --locked -- track_region` 通過平移追蹤與遮擋／低紋理遺失單元測試。
- [x] 1.2 [after: 1.1] 在 `src/crates/concat-vision/src/track_region.rs` 實作「Douglas-Peucker 軌跡簡化與誤差上限」（Trajectory simplification into mask keyframes）：於 `media-source` 像素空間以 `tolerancePx` 簡化位移軌跡、必保留起終點、不放大遮罩寬高；補齊合成視窗拖動回歸測試（含折返路徑），驗證每一個可見影格空間覆蓋率 ≥ 98%、遮罩尺寸嚴格等於目標框（防止 oversizing）且關鍵影格數顯著小於原始幀數。驗證：`cargo test -p concat-vision --offline --locked -- track_region` 通過簡化、覆蓋率與非放大斷言測試。

## 2. 專案編輯指令：單步原子寫入與座標換算（concat-project）

- [x] 2.1 在 `src/crates/concat-project/src/commands/mask_track.rs` 實作並於 `src/crates/concat-project/src/commands/mod.rs` 僅以新增方式（BOUNDARIES e5，不重排不更名）加入 `Command::ApplyMaskTrack`（`applyMaskTrack`），落實「單步原子寫入與 v1 片段准入邊界」與「座標空間換算與禁止暴露內部座標」（Atomic applyMaskTrack edit command and v1 clip admission）：先完整預檢目標為 `Video` 或 `Layer`、常速 1× 無曲線無 freeze、起點／長度（及 `Video` 的 `source_start`）對齊輸出幀格、無 placement keyframe、未穩定化、`lostAt` 為空、完整涵蓋目標區間且 `Layer` 拒絕 `media-source`；全數通過後經 `concat-project::mask_rect` 與 `Clip::timeline_time_of`、`set_key_with_tolerance` 原子寫入 `Clip.mask` 與 `maskX`／`maskY` 關鍵影格並記錄單一 undo step。驗證：`cargo test -p concat-project --offline --locked -- mask_track` 通過所有准入、拒絕、座標換算與 undo/redo 逐欄還原測試。

## 3. 背景工作 RPC 與能力宣告（concat-api）

- [x] 3.1 [after: 1.2] 在 `src/crates/concat-api/src/mask_track.rs` 實作並於 `src/crates/concat-api/src/message.rs`、`src/crates/concat-api/src/contract.rs`、`src/crates/concat-api/src/lib.rs` 僅以新增方式（BOUNDARIES e5）接線「背景工作生命週期與唯讀追蹤階段」（Background mask-tracking job over media frames）：提供 `maskTrack.start`、`maskTrack.status`、`maskTrack.cancel`（依 `concat-host::frames::each` 解碼、不寫暫存幀檔、不改專案文件與復原歷史、不發網路請求、單一進行中工作與 `busy` 拒絕、參數錯誤具名拒絕），並於 `version` 能力清單新增 `"mask-tracking"`。驗證：`cargo test -p concat-api --offline --locked -- mask_track` 通過工作完成、取消、併發 `busy`、錯誤輸入拒絕與專案未變動斷言測試。

## 4. MCP 工具整合與大小預算（concat-mcp）

- [x] 4.1 [after: 3.1] 在 `src/crates/concat-mcp/src/tools.rs` 與 `src/crates/concat-mcp/src/backend.rs` 僅以新增方式（BOUNDARIES e5）實作「MCP mask_track tool and capability negotiation」：以單一 `mask_track` 工具支援 start／wait（`timeoutSeconds` 預設 60、上限 600）／cancel（`cancel: true`），於呼叫前檢查視窗 `version` 是否具備 `"mask-tracking"` 能力（缺少或舊版視窗回報更新提示且不送出啟動請求），並確認 `tools/list` 序列化總大小仍嚴格低於 150,000 bytes。驗證：`cargo test -p concat-mcp --offline --locked -- mask_track` 與 `tools/list` 大小預算測試通過。

## 5. 端到端整合與驗收驗證

- [x] 5.1 [after: 2.1, 3.1, 4.1] 補齊跨 crate 端到端測試：從合成視窗拖動影片經 `maskTrack.start`/`status` 取得簡化軌跡 → 透過 `applyMaskTrack` 套用到 1× 幀格對齊 `Video` 與 `Layer` 片段 → 驗證「可觀察介面與資料形狀」、「錯誤與失敗模式」、「範圍邊界」與「驗收條件」（每幀可見覆蓋率 ≥ 98%、無 oversizing、單步 undo 還原、遺失軌跡原子拒絕）。驗證：`cargo test -p concat-vision -p concat-project -p concat-api -p concat-mcp --offline --locked -- --test-threads=1` 全數通過且無新增警告。
