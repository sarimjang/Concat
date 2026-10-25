## Why

AI 透過 MCP／RPC 操作 Concat 輸出長片（on-and-above 三集，共約 4 小時）時，碰到四個問題：

- 只能輸出 active 時間軸，要先改動專案狀態才能輸出其他時間軸。
- 一次只能一個輸出，排下一集要靠外部腳本每 60 秒輪詢。
- 輸出期間 API 一直占著專案，使用者在 App 裡打不開。
- 使用者關掉 App 時，輸出會被無聲中斷。

輸出 job 其實不依賴專案 session（spike 2.3 ① 已實證），W0 的前置修正（1.2、1.3、2.5、2.3）也都完成並同步 spec 了，所以現在可以把這四件事一次寫進程式碼，不再靠 AI 記得操作慣例。

## What Changes

- **指定時間軸**：`export.run`／MCP `export_start` 新增 `timelineId`，輸出指定的時間軸，不改 `activeTimelineId`。
  - 做法是把專案複製一份，並讓複本的 active 指向目標時間軸。
  - 有效範圍涵蓋該時間軸的片段、尺寸、幀率、色彩空間、標題、去背與穩定化需求。
  - 未知的 id 在 API 層拒絕（`NotFound`），不再靜默退回第一條（DD-1）。
- **輸出佇列**（新 capability `export-queue`）：
  - `export.run` 新增 `queue`。為 true 時，輸出槽忙碌就排隊等候，不回 `Busy`；依送出順序執行，job 狀態新增 `queued`。
  - 新增 RPC `export.enqueue`／MCP `export_queue`：一次送出同一個專案的多個輸出（例如三集三條時間軸）。全部驗證通過才一起排隊，有任何一個不通過就整批拒絕。
  - 有人在排隊時，不等候的取得方式一律回 Busy，包括視窗的輸出與素材合併（consolidate），所以執行順序是確定的。
  - 每個 job 各自獨立：一個失敗或取消，不影響後面的 job。
  - 新增 RPC `export.list`／MCP `export_list`，列出這個 API 的 job。
- **取消改為逐 job**：`export.cancel` 只取消指定的 job。
  - 排隊中的 job 會被立即喚醒並結束；
  - 執行中的 job 只升起它自己的旗標。
  - **BREAKING**（行為）：過去 `export.cancel` 會取消任何占著槽的輸出，包括視窗自己啟動的。
- **完成通知帶檔案大小**：`export.done` 事件和 `export.status` 回覆新增 `bytes`。
- **送出後自動釋放專案**（2.7）：`export.run`／`export.enqueue` 新增 `release`，送出後走 `OpenProjects::release`。以下情況不釋放，並在回覆說明原因：
  - 這次或這個 API 在同一專案上任何排隊中、執行中的 job，時間軸上有去背或穩定化需求 → `reason: "analysis-cache"`（DD-7）；
  - session 有未存編輯 → `reason: "unsaved"`（DD-8：新增 saved revision，不自動存檔）。
- **預設值**：
  - MCP `export_start`／`export_queue` 的 `queue` 與 `release` 預設為 true；
  - RPC `export.run` 兩者預設 false，維持既有腳本的相容性。
- **版本辨識**：`version` 的 `capabilities` 新增 `export-queue`。
  - MCP 連到視窗時，若視窗版本較舊，用到新功能就明確拒絕，避免舊版靜默忽略 `timelineId` 而輸出錯的時間軸。
  - 視窗連線重試時，不重送輸出請求，避免重複排隊。
- **退出確認**（2.8）：視窗以自己的方式關閉時（標題列、系統關閉請求、選單、版本切換），若共用輸出槽有 job 執行中或排隊中，先顯示確認，說明會中斷幾個（DD-9）。這裡的 job 包括輸出與素材合併，不論由視窗或 API 啟動。
- **順手修正**：`Event::ExportProgress` 與 `export.run`／`export.cancel` 文件中過時的說明。

## Owns

- `export-pipeline`
- `export-queue`（新）
- `project-ownership`：只限 BOUNDARIES b 表 ② 的範圍，也就是 ADDED「`export.run` 的 release 經 `OpenProjects::release` 釋放 claim」，以及改寫 Known Gap「export keeps the API's claim」。

## References

- `vision-analysis`（凍結中）：讀它的 cutout／stabilize 請求，用來判定 DD-7，也用在 job 的事前分析階段。指定時間軸是靠「active 指向目標的專案複本」做到的，`Cutouts::requests`／`Stabilizers::requests` 的行為與 spec（以 active 時間軸產生請求）都不變。只讀，不改。
- `time-mapping`：輸出以 `timelineTime` 為準，指定時間軸後長度由該時間軸自己的片段決定。只讀，不改。

## Non-Goals

- 接手 UI、占用者顯示（→ project-ownership-handoff，concat-egy.2.4）。
- 章節文字輸出（→ timeline-markers-chapters）。
- 硬體解碼與編碼執行緒（W0 已完成）。
- 去背／穩定化快取同寫的修正（→ concat-egy.2.13）。本 change 只用 DD-7 避開：有分析需求時不釋放。
- 視窗輸出面板的排隊，或在 App 顯示佇列。有 API job 在排隊時，視窗的輸出與合併會得到「已有工作進行中」。
- 「失敗後停止後續 job」的可設定策略：每個 job 本來就各自獨立，想停下後續的呼叫端可以逐一 `export.cancel`。
- **Mac 上的 ⌘Q 與 Dock「結束」的確認**：這兩條路徑走系統的 terminate，會繞過所有視窗關閉流程（`concat/src/lib.rs` 的 loop-ending 註解，issue #437）。要攔截，需要接 AppKit 的 should-terminate hook，目前沒有這個機制，可行性未知。另開 concat-egy.2.14 做 spike；本 change 只涵蓋視窗自己的關閉路徑。
- 作業系統直接終止 App（關機、強制結束）時的確認：這條路徑無法顯示對話框，維持現況（`stop_exports`）。
- MCP 的伺服器主動推送：`export_wait` 已在 job 結束後 250 ms 內返回，不另做 MCP 通知。

## Capabilities

### New Capabilities

- `export-queue`：輸出排隊、批次送出、依序執行、逐 job 取消與列出、版本辨識，以及有輸出執行或排隊時的退出確認。

### Modified Capabilities

- `export-pipeline`：export.run 參數（timelineId、queue、release）；時間軸繫結改為指定的時間軸，未知 id 拒絕；快照改為專案複本，輪到才建請求；輸出槽在有人排隊時拒絕不等候的取得；job 狀態新增 queued 與 bytes；export.cancel 改為逐 job；MCP 輸出工具的預設值，以及 export_list 與 export_queue。
- `project-ownership`：ADDED「`export.run` 的 release 經 `OpenProjects::release` 釋放 claim」，含 DD-7（擴及同專案的其他 job）、DD-8 的不釋放條件，以及 saved revision。

## Impact

- 程式碼：
  - `src/crates/concat-api/src/lib.rs`（`Api::export`、新 `Api::enqueue`、`Api::cancel`、`Stopper`、新 `export.list`）
  - `src/crates/concat-api/src/message.rs`（`ExportSpec`、`Started`、`JobState`、`JobStatus`、`Event`、新 request／reply，只新增，依 BOUNDARIES e5）
  - `src/crates/concat-api/src/job.rs`（`Book`：序號、`began`、只在終局事件歸檔）
  - `src/crates/concat-host/src/jobs.rs`（`SingleFlight` 號碼牌、喚醒、持有者查詢）
  - `src/crates/concat-host/src/export.rs`（`Exporter`、從專案複本建請求）
  - `src/crates/concat-host/src/session.rs`（saved revision）
  - `src/crates/concat-host/src/titles.rs`（讓 job 執行緒能共用標題繪製器）
  - `src/crates/concat-mcp/src/tools.rs`（`export_start` 預設、`export_queue`、`export_list`、說明文字、samples）
  - `src/crates/concat-mcp/src/backend.rs`（視窗版本辨識、輸出請求不重送）
  - `src/crates/concat-server/src/lib.rs`（停止時喚醒排隊中的 job）
  - `src/crates/concat/src/studio.rs`、`src/crates/concat/src/lib.rs`、`src/crates/concat/src/panes/settings.rs`（退出確認與所有 `close_window` 呼叫點）
  - `src/crates/concat/src/studio/consolidate.rs`（排隊時回 Busy 的訊息）
  - `src/crates/concat/locales/*.json`（26 個語系的新字串）
- API：RPC 與 MCP 都只做新增。行為改變有四個：
  - `export.cancel` 不再取消別人的輸出；視窗輸出面板的取消也只取消視窗自己的輸出；
  - 有 API job 在排隊時，視窗的輸出與合併會回「已有工作進行中」；
  - MCP `export_start` 預設釋放專案，送出後要繼續編輯需重新 `project_open`；
  - session 的「未存」判定包含切換、移動時間軸分頁這類檢視狀態。
- 測試：
  - `concat-api` 的 job 與 export 測試；
  - `concat-host` 的 SingleFlight 測試；
  - `concat-mcp` 的單元測試與 `tests/e2e.rs`；
  - i18n 全語系 key 測試；
  - verify-concat 的新 journey（基於 spike-2.3）。
- 文件：`docs/MCP.md` 的輸出段落。
