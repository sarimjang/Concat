## Why

AI 透過 MCP／RPC 操作 Concat 輸出長片（on-and-above 三集，共約 4 小時）時，碰到四個問題：

- 只能輸出 active 時間軸，要先改動專案狀態才能輸出其他時間軸。
- 一次只能一個輸出，排下一集要靠外部腳本每 60 秒輪詢。
- 輸出期間 API 一直占著專案，使用者在 App 裡打不開。
- 使用者關掉 App 時，輸出會被無聲中斷。

輸出 job 其實不依賴專案 session（spike 2.3 ① 已實證），W0 的前置修正（1.2、1.3、2.5、2.3）也都完成並同步 spec 了，所以現在可以把這四件事一次寫進程式碼，不再靠 AI 記得操作慣例。

## What Changes

- `export.run`／MCP `export_start` 新增 `timelineId`：輸出指定的時間軸，不改 `activeTimelineId`。有效範圍涵蓋該時間軸的片段、尺寸、幀率、色彩空間、標題、去背與穩定化需求。未知的 id 在 API 層拒絕（`NotFound`），不再靜默退回第一條（DD-1）。
- 新增輸出佇列（新 capability `export-queue`）：
  - `export.run` 新增 `queue`。為 true 時，輸出槽忙碌就排隊等候，不回 `Busy`；依送出順序執行，job 狀態新增 `queued`。
  - 每個 job 各自獨立：一個失敗或取消，不影響後面的 job。
  - 新增 RPC `export.list`／MCP `export_list`，列出這個 API 的 job（排隊中、執行中、最近完成）。
- `export.cancel` 改成只取消指定的 job：
  - 排隊中的 job 直接移出佇列；
  - 執行中的 job 只升起它自己的取消旗標，不再取消共用輸出槽上的其他輸出。
  - **BREAKING**（行為）：過去 `export.cancel` 會取消任何占著槽的輸出，包括視窗自己啟動的。
- 完成通知帶檔案大小：`export.done` 事件和 `export.status` 回覆新增 `bytes`。MCP `export_wait` 在 job 結束時立即返回，這點不變。
- 送出後自動釋放專案（2.7）：`export.run` 新增 `release`。
  - job 送出（開始或排隊）後，走 `OpenProjects::release` 釋放占用，回覆 `released: true`。
  - 時間軸上有任何片段啟用 cutout 或 stabilize 時，不釋放，回 `released: false`、`reason: "analysis-cache"`（DD-7）。
  - session 有未存編輯時，不釋放，回 `reason: "unsaved"`（DD-8：新增 saved revision，不自動存檔）。
- 預設值：
  - MCP `export_start` 的 `queue` 與 `release` 預設為 true；
  - RPC `export.run` 兩者預設 false，維持既有腳本的相容性。
- 退出確認（2.8）：關閉視窗時，若共用 `Exporter` 有輸出執行中或排隊中（不論由視窗或 API 啟動），先顯示確認，說明退出會中斷幾個輸出（DD-9）。取消就什麼都不做；確認則照原本的關閉流程進行。
- 順手修正：`Event::ExportProgress` 文件裡過時的 stage 名稱（文件寫 video/audio/mux，實際是 rendering／rendering in software／mixing audio／muxing）。

## Owns

- `export-pipeline`
- `export-queue`（新）
- `project-ownership`：只限 BOUNDARIES b 表 ② 的範圍，也就是 ADDED「`export.run` 的 release 經 `OpenProjects::release` 釋放 claim」，以及改寫 Known Gap「export keeps the API's claim」。

## References

- `vision-analysis`：判定時間軸上是否有片段啟用 cutout／stabilize（DD-7），以及 job 的事前分析階段。只讀，不改。
- `time-mapping`：輸出以 `timelineTime` 為準，指定時間軸後長度由該時間軸自己的片段決定。只讀，不改。

## Non-Goals

- 接手 UI、占用者顯示（→ project-ownership-handoff，concat-egy.2.4）。
- 章節文字輸出（→ timeline-markers-chapters）。
- 硬體解碼與編碼執行緒（W0 已完成）。
- 去背／穩定化快取同寫的修正（→ concat-egy.2.13）。本 change 只用 DD-7 避開：有分析需求時不釋放。
- 視窗的輸出面板排隊，或在 App 顯示佇列。視窗的輸出仍是「槽忙碌就失敗」，而且可以插在 API 佇列之前。
- 「失敗後停止後續 job」的可設定策略：每個 job 本來就各自獨立，想停下後續的呼叫端可以逐一 `export.cancel`。
- 作業系統直接終止 App（關機、強制結束）時的確認：這條路徑無法顯示對話框，維持現況（`stop_exports`）。
- MCP 的伺服器主動推送：`export_wait` 已在 job 結束後 250 ms 內返回，不另做 MCP 通知。

## Capabilities

### New Capabilities

- `export-queue`：輸出排隊、依序執行、逐 job 取消與列出，以及有輸出執行或排隊時的退出確認。

### Modified Capabilities

- `export-pipeline`：`export.run` 參數（`timelineId`、`queue`、`release`）、時間軸繫結改為指定的時間軸、未知 id 拒絕、輸出槽與 job 狀態（`queued`、`bytes`）、`export.cancel` 改為逐 job 取消、MCP 輸出工具的預設值與 `export_list`。
- `project-ownership`：ADDED「`export.run` 的 release 經 `OpenProjects::release` 釋放 claim」，含 DD-7／DD-8 的不釋放條件，以及 saved revision。

## Impact

- 程式碼：
  - `src/crates/concat-api/src/lib.rs`（`Api::export`、`Api::cancel`、`Api::close`、新 `export.list`）
  - `src/crates/concat-api/src/message.rs`（`ExportSpec`、`Started`、`JobState`、`JobStatus`、`Event`，只新增欄位與 variant，依 BOUNDARIES e5）
  - `src/crates/concat-api/src/job.rs`（`Book`）
  - `src/crates/concat-host/src/jobs.rs`（`SingleFlight` 等待與排隊）
  - `src/crates/concat-host/src/export.rs`（`Exporter`、`export::request` 指定時間軸）
  - `src/crates/concat-host/src/session.rs`（指定時間軸的 settings／video／flattened clips，以及 saved revision）
  - `src/crates/concat-host/src/titles.rs`、`src/crates/concat-host/src/cutout.rs`、`src/crates/concat-host/src/stabilize.rs`（指定時間軸的 requests）
  - `src/crates/concat-mcp/src/tools.rs`（`export_start` 參數與說明、`export_list`）
  - `src/crates/concat/src/studio.rs` 與 `src/crates/concat/src/lib.rs`（退出確認）
  - `src/crates/concat/locales/*.json`（26 個語系的新字串）
- API：RPC 與 MCP 都只做新增。唯一的行為改變是 `export.cancel` 不再取消別人的輸出。
- 測試：`concat-api` 的 job 與 export 測試、`concat-mcp/tests/e2e.rs`、`concat-host` 的 SingleFlight 測試、i18n 全語系 key 測試、verify-concat 的新 journey（基於 spike-2.3）。
- 文件：`docs/MCP.md` 的輸出段落。
