## 1. 輸出槽與登記

- [x] 1.1 佇列放在共用輸出槽上，以號碼牌排隊（One export slot at a time 的 host 端）：`concat-host` 的 `SingleFlight`／`Exporter` 新增：
  - `Ticket` guard：在呼叫端執行緒領取；丟棄時撤回號碼並 `notify_all`；
  - 「槽空且無人排隊就立即占槽」；
  - `Ticket::wait(flag)`：輪到最小號碼且槽空才占槽，以 job 旗標當槽旗標；旗標升起就放棄；Condvar 等候加 `wait_timeout` 保險；
  - `Job` 丟棄時 `notify_all`；
  - `begin()` 在槽被占用或有號碼牌時回忙碌；
  - 排隊數查詢，以及「持有者是否為某旗標」的判定（在 mutex 內）；
  - `wake()`，供取消路徑使用；
  - 鎖的順序：槽的 mutex 不與 `Book` 的 mutex 同時持有（寫在 `SingleFlight` 的文件註解）。

  驗證：`concat-host` 單元測試：三張號碼牌依序占槽；回覆前直接占槽；有號碼牌時 `begin()` 回忙碌；取消排隊者後在明顯短於逾時的時間內被喚醒並返回已取消；`Ticket` 丟棄後排隊數遞減、下一位被喚醒；持有者判定正確。`cargo test -p concat-host` 全綠。
- [x] 1.2 Book 支援排隊（Job identity and registry (Book)）：`concat-api` 的 `Book`：
  - 以 job 序號為 key；
  - 新增 `began(job)`，queued → running；
  - 只有 done／failed／cancelled 才歸檔；
  - 每筆記錄保存 path 與「是否有分析需求」，並提供查詢「某路徑上有無仍在排隊或執行、且有分析需求的 job」。

  驗證：`concat-api` 的 `job.rs` 測試：queued 狀態收到進度事件不被歸檔；12 個 job 依 j1…j12 排序；`began` 之後是 running；路徑查詢正確；既有 job 測試照樣通過。

## 2. 指定時間軸與快照

- [x] 2.1 時間軸以專案複本貫穿，並做到「未知 timelineId 在 API 層拒絕」（Export binds to the requested timeline、export.run request parameters、export.run defaults and validation order）：
  - `ExportSpec` 新增 `timelineId`（只新增，BOUNDARIES e5）；
  - `Api::export` 複製專案，並把複本的 active 設為目標時間軸，所有驗證都在複本上進行；未知 id 回 `NotFound` 並帶上該 id；
  - `concat-host` 新增以 `Project`（而非 `Session`）為輸入的 `export::request` 版本，原函式改為呼叫它；
  - `Cutouts::requests`／`Stabilizers::requests`／`Titles::clips` 不改。

  驗證：`concat-api` 測試：
  - 兩條尺寸與標題不同的時間軸，`timelineId` 指向非 active 時，輸出尺寸、長度、標題來自該時間軸，存檔後 `activeTimelineId` 不變；
  - 未知 id 回 `NotFound` 且不建 job；
  - 不帶 `timelineId` 時，既有測試不改斷言照樣通過。
- [x] 2.2 [after: 2.1] 快照是專案複本，輪到才建請求（Export request snapshot）：
  - job 的快照改為「專案複本＋spec＋資料夾」；
  - 占槽後，job 執行緒才畫標題、建 `ExportRequest`、算待做分析；
  - 標題繪製器的欄位改為 `Arc<Titles>`，與 job 執行緒共用，不加外層鎖（`Titles` 內部已有自己的 Mutex）。

  驗證：
  - `concat-api` 測試：送出後編輯並存檔，job 輸出仍是送出當時的內容；既有輸出測試照樣通過；
  - `Titles: Send + Sync` 的編譯期斷言。

## 3. API 佇列、取消與回報

- [x] 3.1 [after: 1.1, 1.2, 2.2] Queued exports run in submission order，並讓 Job phases and progress reporting 從占槽開始（含 One export slot at a time 的 API 端）：
  - `ExportSpec` 新增 `queue`，`JobState` 新增 `Queued`；
  - `queue: true`：在 API 執行緒領號碼牌；槽空且無人排隊就在回覆前占槽（running），否則回覆 queued；
  - job 執行緒等到輪到才占槽並呼叫 `began`，每個階段開始前檢查自己的旗標；
  - 不帶 `queue` 時，忙碌或有人排隊都回 `Busy`，且不建 job。

  驗證：`concat-api` 測試：
  - 連送三個 `queue: true`，回覆後的狀態為 running、queued、queued，依序 done，任一時刻最多一個 running；
  - 有人排隊時，`queue:false` 回 `Busy`；
  - 占槽後立刻取消，不跑任何分析。
- [x] 3.2 [after: 3.1] 取消改為逐 job（export.cancel cancels the named job、Queued jobs are independent、Stopping the API stops its queue）：
  - `Api::cancel` 只升起該 job 的旗標並 `wake()`；
  - 在 mutex 內確認持有者就是該 job 時，才取消本 API 的 `Cutouts`／`Stabilizers`；
  - `concat-host` 的 `Cutouts`／`Stabilizers` 新增「多帶一個取消旗標」的分析入口，job 的事前分析改用它，兩個旗標任一升起就停止；既有入口不變（vision-analysis 凍結）；
  - 不再呼叫 `Exporter::cancel()`；
  - 視窗輸出面板的取消按鈕改為只升起自己那個輸出的旗標（`Job::cancel_handle`）；
  - `Stopper` 多持有 `Exporter`，`cancel_all` 涵蓋排隊者並喚醒；
  - `concat-server` 停止時的 join 不會等待其他持有者；
  - NotFound 訊息改為 "no job … is queued or running"。

  驗證：`concat-api` 測試：
  - 取消排隊中的 j2 時，j2 在 j1 仍執行中就結束；
  - 共用槽被另一個持有者占著時，取消本 API 的排隊 job 不會升起持有者的旗標；
  - j2 失敗後 j3 照跑；
  - `cancel_all` 讓排隊者立即以 cancelled 結束。

  `concat-host` 測試：旗標在分析開始前就已升起時，帶旗標的分析入口立即停止。

  `concat-server` 測試：視窗持有者占槽時，停止伺服器不會卡住。

  `concat` 測試：輸出面板的取消只升起自己 job 的旗標，不影響槽上的其他持有者。
- [x] 3.3 [after: 3.1] 完成大小由檔案系統讀取，並處理 export_wait、export.list 與排隊中的回報的 API 端（export.status reply、Listing the jobs）：
  - export.status reply 對排隊中的 job 回 `stage: "queued"`；
  - `JobStatus` 與 `export.done` 新增 `bytes`，讀取失敗時缺省；
  - 新增 RPC `export.list`；
  - 更新 `Request::ExportRun`／`ExportCancel` 與 `Event::ExportProgress` 的文件，改寫過時的「second is refused as Busy」與 stage 名稱。

  驗證：`concat-api` 測試：done 的 `bytes` 等於輸出檔的實際大小；`export.list` 在 done／running／queued 混合時順序正確。

## 4. 釋放與批次送出

- [x] 4.1 [after: 3.1] 釋放判定的順序與 saved revision，做到 Export release goes through OpenProjects::release：
  - `Session` 新增 revision：每次成功的 apply（包含不進 undo 歷史的 `SelectTimeline`／`MoveTimeline`）、實際有動作的 undo／redo 時遞增；開啟與存檔成功時記錄 saved revision；
  - `ExportSpec` 新增 `release`，`Started` 新增 `released`、`reason`；
  - 送出後依序判定：
    1. 本次時間軸或同路徑上仍在排隊或執行的 job 有分析需求 → `analysis-cache`；
    2. 有未存編輯 → `unsaved`；
    3. 都沒有 → 走 `Api::close(save:false)` 的路徑。
  - 這也落實「RPC 維持相容預設，MCP 採新預設」的 RPC 端：缺值視同 false。

  驗證：
  - `concat-host` 測試：revision 的各種情況，包括失敗的 apply 不算、undo 回到存檔狀態仍算未存、存檔後移動時間軸分頁算未存；
  - `concat-api` 測試：spec 決策表的六列；釋放後，另一個持有者可以 claim 同專案，而 job 仍以 done 結束。
- [x] 4.2 [after: 4.1] 批次送出解決「釋放後無法再送」（Submitting several exports at once）：
  - 新增 RPC `export.enqueue{path, release?, jobs}`，回覆 `Enqueued{jobs:[{job, output}], released, reason?}`；
  - `jobs` 為空或 `output` 重複 → `Invalid`；
  - 逐一驗證並建快照，任一驗證失敗就回該錯誤，訊息寫明 `jobs[i]`，什麼都不建立；
  - 全部通過後才依序建立 job、領號碼牌、開執行緒；之後若失敗，已建立的同批 job 全部取消，回 `Failed` 並寫明 `jobs[i]`，不釋放；
  - 釋放只在最後判定一次。

  驗證：`concat-api` 測試：
  - 三條時間軸一次送出後依序 done、`released: true`；
  - 第二個 spec 的時間軸不存在時整批拒絕，訊息含 `jobs[1]`，沒有 job，專案仍占用；
  - 空清單與重複 `output` 回 `Invalid`；
  - 以測試注入讓第二個 job 建立失敗時，第一個 job 以 cancelled 結束，且沒有釋放。

## 5. MCP 工具、版本辨識與文件

- [x] 5.1 [after: 3.2, 3.3, 4.2] MCP export tools，並落實「RPC 維持相容預設，MCP 採新預設」的 MCP 端：
  - `export_start` 改為新的 action 種類，`queue`／`release` 缺值時填 true，明確給 false 時照傳；
  - 新增 `export_queue`（包 `export.enqueue`，`release` 預設 true）與 `export_list`；
  - 覆寫 schema 裡「缺值為 false」的說明；
  - `export_status`／`export_cancel` 的說明加上 queued；
  - `export_wait` 把 queued 視為未結束，逾時 note 分成 queued 與 running 兩種；
  - `samples()` 加上新工具的範例；
  - `tools.rs` 不重排、不改名既有項目（BOUNDARIES e5）。

  驗證：
  - `concat-mcp` 單元測試：預設填入、明確給 false 時保留、queued 進度不推進、每個工具都有範例的測試通過；
  - `concat-mcp/tests/e2e.rs`：headless 以 `export_queue` 送出兩條時間軸，兩個依序 done，`export_list` 列出兩者，回覆 `released: true`。
- [x] 5.2 [after: 5.1] 版本辨識與不重送（Version advertises the queue）：
  - `version` 的 `capabilities` 加入 `"export-queue"`；
  - MCP 視窗模式在連線時讀取視窗的能力並存在 `Window` 上，重新連線時重讀；
  - 視窗缺少 `export-queue` 時：呼叫端明確給了 `timelineId`／`queue`／`release`，或使用 `export_queue`／`export_list` → `Invalid`，不送出；只有 MCP 預設值 → 拿掉 `queue`／`release` 照舊送出，回覆附 note；
  - backend 重新連線後，不重送 `export.run`／`export.enqueue`。

  驗證：
  - `version_names_what_the_build_serves` 更新後通過；
  - `concat-mcp` 測試：以假的舊版能力清單，明確使用新功能時拒絕且沒有送出任何請求；只有預設值時送出的請求不含 `queue`／`release`，回覆帶 note；
  - 重新連線的重送路徑對輸出請求回錯誤，而不是重送。
- [x] 5.3 [after: 5.2] `docs/MCP.md` 的輸出段落寫明：
  - `timelineId`、排隊、`export_queue`、釋放與 `reason`、`export_list`；
  - `export-queue` 能力檢查；
  - `export.cancel` 不再取消視窗輸出，視窗的取消按鈕也不再取消 API 的輸出；
  - MCP 預設釋放專案：送出後要繼續編輯，需重新 `project_open`；
  - 舊版視窗上只有預設值時不排隊、不釋放；
  - 有 API job 排隊時，視窗的輸出與合併會回忙碌；
  - Mac ⌘Q 不會詢問。

  驗證：內容審閱，並確認文件中的工具名、欄位名與 `tools.rs` 一致。

## 6. 退出確認

- [x] 6.1 [after: 1.1] 退出確認插在關閉動作之前（Window asks before quitting while exports run）：
  - 新增 `Confirm::QuitWhileExporting { count, exit }` 與只含資料的 `PendingExit`：`Close`，或 `Switch { relaunch: bool }`；
  - `close_window` 的 4 個生產呼叫點（標題列關閉、系統關閉請求、close-window 選單、`quit_for_switch`）逐一接上：先查共用 `Exporter`，數量大於 0 就顯示確認並返回，系統關閉請求回 `KeepWindowShown`；
  - 確認後不重走原路徑（studio 已被借用），改經 `host::on_ui` 排入：`close_project`（存檔失敗仍走 `QuitWithoutSaving`）→ 隱藏視窗 → `quit_event_loop` → `Switch{relaunch:true}` 時 `relaunch`；
  - 取消版本切換時 App 繼續執行，並依 `relaunch` 顯示「重新啟動以完成更新」或「結束以完成安裝」的提示；
  - 素材合併在槽忙碌或有人排隊時，沿用既有的忙碌訊息；
  - 文字先只加英文 key（`en.json`），其他語系在 6.2 補齊；
  - ⌘Q／Dock 與 OS 終止路徑不動。

  驗證：`concat` 單元測試：判斷邏輯在「無」「僅執行中」「執行中＋排隊」三種情況下的數量與是否詢問；`Close`、`Switch{relaunch:true}`、`Switch{relaunch:false}` 確認後各自排入正確的動作；取消切換時顯示對應提示。
- [x] 6.2 [after: 6.1] 退出確認的 i18n：沿用單複數分開的 key 慣例（如 `timeline.deleteTrackOneClip`／`deleteTrackClips`），把 6.1 新增的 key（標題、單數訊息、複數訊息、確認按鈕、兩句取消切換提示）補齊到 26 個語系，用詞參考各語系既有的 `close.*`。驗證：`every_shipped_locale_parses_names_itself_and_keys_off_the_inventory` 通過。
- [x] 6.3 [after: 6.2, 4.1] checkpoint human-verify：人工 GUI 驗證退出確認。
  - 操作：透過 API 啟動一個輸出 → 按視窗的關閉 → 出現確認並寫明 1 個 → 取消後視窗與輸出都繼續 → 再按關閉並確認後 App 結束。
  - 驗證：由 user 操作（或在 user 同意下由 agent 以 GUI 自動化操作），在 bd notes 記錄步驟、結果與截圖路徑。

## 7. 驗收與 spec 同步

- [x] 7.1 [after: 5.1] verify-concat 新 journey（基於 spike-2.3）：
  - headless 以預設參數 `export_start`，回覆 `released: true` → 第二個 session `project_open` 同一專案成功 → `export_wait` 到 done → `ffprobe` 確認長度與音軌完整；
  - 另一個 journey 用 `export_queue` 一次送出兩條時間軸，兩者依序 done，`export_list` 的狀態變化符合 spec。

  驗證：兩個 journey 都 PASS，證據放在 scratchpad。
- [x] 7.2 [after: 7.1, 6.3, 5.3] spec 同步收尾：
  - 為本 change 的 delta requirement 補上 Evidence 行，使用實作後的位置；
  - archive 前：
    - 移除 export-pipeline Known Gaps 中屬 concat-egy.2.1、2.2 的條目；
    - 把 export-pipeline 的 Purpose 補上 `export.enqueue`／`export.list`；
    - 把 project-ownership 的 Known Gap「export keeps the API's claim」改寫為現況。
  - BOUNDARIES 中本 change 的狀態更新屬 checkpoint human-verify：先列出差異，由 user 核准後才寫入。

  驗證：`spectra validate export-timeline-and-queue` 與 `spectra validate --specs` 通過；`spectra analyze export-timeline-and-queue` 沒有 Critical。
