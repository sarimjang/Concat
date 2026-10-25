## Context

輸出由 `concat-api` 的 `Api::export` 送出：在 API 執行緒上建好完整快照（`ExportRequest`、畫好的標題、待做的去背與穩定化分析），再向共用的 `Exporter` 輸出槽（`concat-host` 的 `SingleFlight`）取得一個槽位，開一條執行緒跑 `ExportJob`。

現況限制（依 2026-10-25 讀碼，HEAD 760ddd2c；第一輪審查已逐項核對）：

- **時間軸**：時間軸固定是 active。共有七處讀 `active()`：
  - `Api::export` 的空時間軸檢查
  - `Session::settings`／`Session::video`
  - `Session::flattened_clips`（傳 `None`）
  - `Titles::clips`
  - `Cutouts::requests`
  - `Stabilizers::requests`

  `flatten_timeline_in` 能指定時間軸，但未知 id 會靜默退回第一條。vision-analysis（凍結中）的 spec 寫明，分析請求來自「active 時間軸的畫面片段」。
- **輸出槽**：`SingleFlight` 只有「有／無」兩種狀態，第二個取得直接失敗；沒有排隊，也不通知任何人。
  - 視窗的輸出面板與素材合併（`consolidate`）也用同一個槽。
  - `Job` 被丟棄時只清空槽，不喚醒任何人。
- **job 登記**：
  - `Book` 只要收到狀態不是 running 的事件，就把 job 移到「已結束」，所以無法表示 queued；
  - job 以字串 `"jN"` 當 `BTreeMap` 的 key，所以排序是字典序（`j10` 排在 `j2` 前面）。
- **取消**：`export.cancel{job}` 只用 job 名稱做門檻，實際取消的是整個槽。`Stopper` 只持有 `Book` 與 `Cutouts`。
- **專案占用**：job 不持有 session（spike 2.3 ①），但 API 會一直占著專案，直到有人呼叫 `project.close`。釋放後，同一專案再送輸出會得到 `NotOpen`。session 沒有「未存」的判定（只有 `can_undo`）。
- **標題**：畫好的標題是 `dirs.data` 裡的 PNG，超過 400 張時 `sweep` 會刪掉最舊的。
- **退出**：
  - 視窗自己的關閉路徑都呼叫 `close_window(close, leave)`，生產環境共有 4 個呼叫點（標題列關閉、系統關閉請求、close-window 選單、設定頁的版本切換 `quit_for_switch`）；
  - Mac 的 ⌘Q／Dock 結束走系統 terminate，繞過這些路徑；
  - 事件迴圈結束後，`stop_exports()` 直接取消輸出、最多等 10 秒，不詢問使用者。
- **MCP 視窗模式**：`backend` 在重新連線後會重送同一個請求；`concat-api` 的訊息沒有 `deny_unknown_fields`，所以舊版會靜默忽略新欄位。

利害關係人：

- 透過 MCP／RPC 輸出多集的 AI；
- 同時在 App 裡工作的使用者；
- 依賴 `export.run` 舊行為的既有腳本（如外部輪詢的 chain.py）。

## Goals / Non-Goals

**Goals:**

- 一次送出多集輸出，依序完成；逐 job 查詢、列出、取消。
- 輸出指定時間軸，不改 active，也不改凍結中的 vision-analysis。
- AI 送出輸出後，使用者立即可以在 App 開啟專案；遇到不安全的情況（快取同寫、未存編輯）時不釋放，並說明原因。
- 有輸出或合併在跑、在排隊時，以視窗自己的方式關閉前先詢問。
- RPC 的既有呼叫行為不變。

**Non-Goals:**

見 proposal 的 Non-Goals：

- 接手 UI；
- 章節輸出；
- 快取同寫修正（2.13）；
- 視窗輸出面板的排隊與顯示；
- 「失敗後停止」策略；
- Mac ⌘Q／Dock 結束（2.14）；
- OS 終止；
- MCP 主動推送。

## Decisions

### 佇列放在共用輸出槽上，以號碼牌排隊

`SingleFlight` 新增號碼牌機制（Mutex 保護狀態，Condvar 用來喚醒）：

- **領號碼牌**：在 API 執行緒上、開 job 執行緒**之前**領取，回傳一個 `Ticket` guard。guard 被丟棄時（job 結束、取消、執行緒開不起來）會撤回號碼並 `notify_all`。
- **槽空、沒人排隊時**：`queue: true` 的 job 在 `export.run` 回覆前就在 API 執行緒上直接占槽，所以回覆當下狀態就是 running，三集範例的狀態表是確定的。
- **輪到才占槽**：`Ticket::wait(flag)` 等到「自己是最小號碼而且槽空」才占槽，並以 job 自己的旗標作為槽的旗標。
  - 旗標升起就放棄等候。
  - 等候用 `wait_timeout` 加上明確的 `notify_all`，雙重保險，不忙等。
- **喚醒**：`Job` 被丟棄（釋放槽）、`Ticket` 被丟棄、任何取消路徑，都會 `notify_all`。
- **不等候的取得**：既有的 `begin()` 在槽被占用，**或還有號碼牌未處理**時，都回傳忙碌。視窗輸出、素材合併、`queue:false` 的 API 輸出都不會插隊，順序因此是確定的。
- **查詢**：提供「排隊數」與「持有者是否為某旗標」，後者在 mutex 內判定。

替代方案：

- **每個 `Api` 自己一條佇列**：視窗看不到排隊數，退出確認會漏算（DD-9），而且視窗輸出可以插隊。
- **單一 dispatcher 執行緒**：多一個長駐狀態機，取消排隊中的 job 要跨執行緒移除項目。
- **讓視窗 `begin()` 可以插隊**：排隊的 job 之間會出現空檔，順序不確定（第一輪審查第 6 點），也會讓退出確認與 spec 的狀態表變得不可測。

以上都不採用。

### 批次送出解決「釋放後無法再送」

釋放專案後，同一專案的下一個 `export.run` 會因為 `NotOpen` 失敗。因此新增 `export.enqueue{path, release?, jobs:[ExportSpec…]}`：

- 在同一次呼叫裡，對每個 spec 驗證並建好快照。任何一個驗證不通過就整批拒絕，什麼都不建立；錯誤訊息寫明是 `jobs[i]`（`ApiError` 只有 code 與 message）。
- `jobs` 為空，或批次內有兩個相同的 `output` 路徑，都回 `Invalid`。
- 驗證全部通過後，才逐一建立 job、領號碼牌、開執行緒。若在這之後才失敗（例如執行緒開不起來），已建立的同批 job 全部升起旗標並以 cancelled 結束（可能已經開始渲染的第一個也一樣），整個呼叫回 `Failed` 並寫明 `jobs[i]`，不釋放。
- 釋放只在最後判定一次。
- 回覆 `Enqueued{jobs:[{job, output}], released, reason?}`。每一項只有 job 與輸出路徑，是否釋放只看整批的那一個值。
- MCP 對應的工具是 `export_queue`。

`export_start` 仍可以一次送一個；它的說明寫明「釋放後，同一專案要再送輸出需先 `project_open`；要連送多集請用 `export_queue`」。

替代方案：

- **釋放延到最後一個 job 開始**：使用者要等好幾個小時才能開專案，違背 2.7 的目的。
- **對已釋放的專案自動重新開啟**：如果視窗已經拿走專案就會失敗，而且隱含開檔的副作用。

以上都不採用。

### 時間軸以專案複本貫穿

`Api` 在送出時複製 `Project`，把複本的 `active_timeline_id` 設成要輸出的時間軸，之後所有「讀 active」的既有函式都在複本上執行：`flatten_timeline_in(複本, None, dir)`、`Titles::clips`、`Cutouts::requests`、`Stabilizers::requests`、尺寸、幀率、色彩空間。

- 唯一新增的函式是 `export::request` 的「以專案而非 session 為輸入」版本，原函式改為呼叫它。
- 原專案的 active 不變。
- vision-analysis 的 spec（以 active 時間軸產生請求）在複本上依然成立，不需要修改凍結中的 capability。

替代方案：為七個函式各加一個 `_in(timeline_id)` 版本。這會讓 vision-analysis 的請求行為改變，觸及凍結 spec（第一輪審查第 4 點），新函式也比較多。不採用。

### 快照是專案複本，輪到才建請求

job 的快照是「專案複本＋spec＋專案資料夾」。輪到占槽時，job 執行緒才畫標題、建 `ExportRequest`、算待做的分析。

- 這樣排隊數小時期間，`sweep` 刪掉舊標題圖也不影響。
- 這不改變 job「輸出送出當時的專案內容」的語意：送出後的編輯、存檔、關閉都不影響它。素材檔則是渲染當下才讀。
- 標題繪製器 `Titles` 本身已經是執行緒安全的（內部狀態都在自己的 Mutex 裡，方法都取 `&self`），所以只把欄位改成 `Arc<Titles>` 共用，**不加外層鎖**；外層鎖會在 job 畫完全部標題前，卡住 API 執行緒上的 `export.cancel`、`export.status`。以編譯期斷言確認 `Titles: Send + Sync`。
- 驗證（空時間軸、尺寸、幀率、HDR、編碼器）仍在 API 執行緒上、送出當下完成，所以錯誤會在回覆中立即出現。

### RPC 維持相容預設，MCP 採新預設

`ExportSpec` 新增 `timelineId`、`queue`、`release`，三者都是 `Option`：

- RPC `export.run` 缺值時視同 false，舊腳本照舊：忙碌時回 `Busy`、不釋放。
- MCP `export_start` 與 `export_queue` 在呼叫端沒給時填入 true；明確給 false 時照傳。

`export_start` 因此需要新的 action 種類（不再是純粹的轉送），schema 裡由 `message.rs` 文件產生的「缺值為 false」說明，要以 MCP 的說明覆寫。

MCP 預設 `release: true` 是一個行為改變：今天先 `export_start` 再繼續編輯的 agent，下一個編輯會得到 `NotOpen`。這點寫進 proposal 的 Impact 與 `docs/MCP.md`，工具說明也寫明「之後要繼續編輯需重新 `project_open`」。

BOUNDARIES e5 的解讀：`message.rs` 與 `tools.rs` 只新增 variant、欄位與工具，不重排、不改名既有項目。本 change 擁有 export-pipeline，所以修改它自己既有工具（`export_start`、`export_status`、`export_cancel`）的 action 種類與說明文字，屬於 owner 的原地修改，不算違反 e5。

### 版本辨識與不重送

- `version` 的 `capabilities` 加入 `export-queue`。
- MCP 視窗模式下，視窗伺服器的能力清單在第一次需要時取一次，存在 `Window` 結構上；重新連線時清掉，下次需要時重取，因為版本切換會換掉視窗。
- 視窗缺少 `export-queue` 時：
  - 呼叫端**明確給了** `timelineId`、`queue` 或 `release`，或使用 `export_queue`、`export_list` → 回 `Invalid`，說明「Concat 視窗版本較舊，不支援…，請更新」，不送出任何請求；
  - 只是 MCP 自己**預設填入**的 `queue`／`release` → 拿掉這兩個欄位，照舊送出 `export.run`，並在回覆加上 note「這個 Concat 視窗版本較舊：沒有排隊，也不會釋放專案」。這樣舊版視窗上，最普通的輸出仍能照常運作。
- `backend` 重新連線後的自動重送，排除 `export.run` 與 `export.enqueue`。改回傳錯誤，請呼叫端用 `export_list` 查明後再決定，避免重複排隊。

### 取消改為逐 job

每個 job 在送出時就建立自己的取消旗標，`export.cancel{job}` 只升起這個旗標，並 `notify_all` 喚醒等候者：

- **排隊中**：在等候迴圈中看到旗標就放棄，以 `Cancelled` 結束，並發出 `export.failed`。
- **執行中**：在槽的 mutex 內判定「持有者就是這個 job 的旗標」時，才另外取消本 API 的 `Cutouts`／`Stabilizers`。job 執行緒占槽後、每個階段開始前，也會檢查自己的旗標。
- **分析階段的空隙**：在「job 檢查旗標」與「`analyse` 開始」之間取消時，`Cutouts` 的閘門還是閒置的，`cancel()` 不會生效（第二輪審查第 7 點）。所以 job 呼叫分析時，會把自己的旗標一起傳進去：在 `concat-host` 的 `Cutouts`／`Stabilizers` 新增「多帶一個取消旗標」的分析入口，兩個旗標任一升起就停止。既有入口的行為不變，所以凍結的 vision-analysis spec 不受影響。
- **不再呼叫** `Exporter::cancel()`。
- **視窗的取消按鈕**改為只升起視窗自己那個輸出的旗標（`Job::cancel_handle`），不再取消槽上的任何持有者。有了佇列之後，API 的 job 可能在面板狀態更新前就占到槽，晚按的取消會誤殺 AI 的輸出（第二輪審查第 9 點）。
- **鎖的順序**：`Book` 的 mutex 與槽的 mutex 永遠不同時持有。取消、`began`、`cancel_all` 都是先放開一個，才拿另一個。
- **`Stopper`** 多持有一個 `Exporter`，`cancel_all` 升起所有排隊與執行中 job 的旗標後喚醒等候者，伺服器停止時的 join 不會卡住。

### Book 支援排隊

- job 以遞增序號為 key，排序依序號，不用字串（避免 `j10` 排在 `j2` 前面）。
- 新增 `began(job)`：job 執行緒占到槽後呼叫，狀態從 queued 變成 running。
- 只有 done／failed／cancelled 的終局事件會把 job 移到已結束。
- 每筆記錄保存 `path` 與「是否有分析需求」，供釋放判定使用。

### 未知 timelineId 在 API 層拒絕

這是 DD-1 的定案：送出時先查 `timelineId` 是否存在，不存在就回 `NotFound`，訊息帶上該 id。`flatten_timeline_in` 引擎層的退回行為保留，因為視窗與既有呼叫都依賴它。

### 釋放判定的順序與 saved revision

`release: true` 時，job（或整批）送出之後才判定：

1. **DD-7**：只要有以下任一情況，就回 `analysis-cache`。「有分析需求」的定義與 `Cutouts::requests`／`Stabilizers::requests` 的篩選相同：去背看畫面片段，穩定化看影片片段。
   - 這次輸出的時間軸，在專案複本上算出的去背或穩定化請求不是空的；
   - 這個 API 在同一專案路徑上，還有任何排隊中或執行中、有分析需求的 job（第一輪審查第 2 點）。
2. **DD-8**：有未存編輯 → `unsaved`。
3. 都沒有 → 走 `Api::close(save:false)` 的同一條路徑，經 `OpenProjects::release` 釋放。

DD-7 排在前面，因為它是正確性風險（靜默未去背），比較嚴重。

`Session` 新增 `revision` 與 `saved_revision`：

- `revision` 在每次成功的 apply 時遞增，**包含不進 undo 歷史的檢視狀態指令**（`SelectTimeline`、`MoveTimeline`）。這兩個指令會改變存檔內容（分頁順序、`activeTimelineId`），若不算，「存檔 → 移動分頁 → 輸出並釋放」就會默默丟掉那次移動（第二輪審查第 2 點）。實際有動作的 undo／redo 也遞增；失敗的 apply 與沒有可 undo 的 undo 不遞增。
- `saved_revision` 在開啟與存檔成功時記錄。

不採「先自動存檔再釋放」（DD-8），因為那會替呼叫端做出他沒要求的寫入。

### 完成大小由檔案系統讀取

job 寫完、改名到輸出路徑後，讀 `fs::metadata(output).len()` 填入 `export.done` 與 `JobStatus` 的 `bytes`。讀取失敗時欄位缺省，不讓 job 失敗。

### 退出確認插在關閉動作之前

- **新 variant**：`Confirm::QuitWhileExporting { count, exit }`。
  - `count` = 槽被占用時的 1 加上號碼牌數。占槽的可能是輸出，也可能是合併；文案說「輸出或合併」。
  - `exit` 是一個只含資料的列舉 `PendingExit`：`Close`（一般關閉），或 `Switch { relaunch: bool }`（版本切換）。`quit_for_switch` 有兩個呼叫者：安裝程式已在執行時什麼都不做；檔案已替換時呼叫不帶參數的 `updates::relaunch()`。所以要記的只是「之後要不要重啟」，不是目標版本。`Confirm` 仍然可以 `Clone`／`PartialEq`。
- **攔截點**：`close_window` 的 4 個生產呼叫點，在呼叫前先查共用 `Exporter`，數量大於 0 就顯示確認並返回。系統關閉請求同步回 `KeepWindowShown`。
- **確認之後**：不重走原本的關閉路徑。原因是確認的回應在 `on_window!` 裡執行，studio 已經被借用，重走會因 `borrow_mut` 而 panic；系統關閉那條路徑也要靠回傳 `HideWindow` 才會隱藏視窗，已經回了 `KeepWindowShown` 就沒有人會再隱藏它（第二輪審查第 5 點）。改為由確認框自己的回應完成這次離開：`Studio::confirm_accepted` 依序 `close_project`（存檔並釋放；存檔失敗仍走既有的 `QuitWithoutSaving`）、`Switch { relaunch: true }` 時 `relaunch`、`quit_event_loop`，並回傳「正在離開」；`on_confirm_accepted` 的回呼拿得到 `&App`，收到後隱藏視窗（不用 `on_window!` 巨集，巨集的本體拿不到 `App`）。隱藏發生在事件迴圈結束、`stop_exports` 開始等待之前，跟其他離開路徑一樣。`QuitWithoutSaving` 確認後也走同一個隱藏。
- **取消版本切換時**：安裝程式可能已經在執行，或新版本已經放到磁碟上。App 繼續執行，並顯示提示：
  - 已替換：「更新已安裝，輸出結束後請重新啟動 Concat」；
  - 安裝程式執行中：「安裝程式正在等待，輸出結束後請結束 Concat」。

  這兩句沿用既有的 settings 字串風格，屬於新增的 i18n key。
- **判斷來源**：共用槽，不是 API 的 `Book`（DD-9）。
- **i18n**：沿用既有的單複數分開做法（例如 `timeline.deleteTrackOneClip`／`deleteTrackClips`），新增的 key 有：標題、單數訊息、複數訊息（含數量）、確認按鈕，以及兩句取消切換的提示。26 個語系都要補上。
- Mac ⌘Q／Dock 結束不在範圍內（2.14）。

### export_wait、export.list 與排隊中的回報

- `export.status` 對排隊中的 job 回 `state: "queued"`、`stage: "queued"`。
- `export_wait` 把 `queued` 視為未結束、不推進進度；逾時的 `note` 依狀態寫成 "still queued…" 或 "still running…"。
- `export.list` 回傳 `JobStatus[]`：排隊中與執行中依序號，接著是已結束的，新的在前。
- `export_status`／`export_cancel` 的說明加上 queued。
- `samples()` 加上 `export_queue` 與 `export_list` 的範例，因為每個工具都要有範例的測試會檢查。

## Implementation Contract

**行為**

- `export.run{path, output, timelineId?, queue?, release?, …}` 回覆 `Started{job, path, output, released, reason?}`，其中 `released` 一律存在。
- `export.enqueue{path, release?, jobs:[ExportSpec]}` 回覆 `Enqueued{jobs:[{job, output}], released, reason?}`：驗證失敗時什麼都不建立；驗證後才失敗時，同批已建立的 job 全部取消。
- `queue: true` 永遠不回 `Busy`。
  - 槽空而且沒人排隊時，回覆當下就是 running；
  - 否則是 queued，依序號輪替。
  - 狀態依序為 `queued` → `running` → `done`／`failed`／`cancelled`；排隊中被取消時，直接從 `queued` 變成 `cancelled`。
- 有號碼牌未處理時，`begin()`（視窗輸出、合併、`queue:false`）回忙碌。
- `export.status` 的 `state` 多了 `"queued"`；完成時多了 `bytes`。
- `export.done` 事件多了 `bytes`。
- `export.list` 回傳 `JobStatus[]`。
- `export.cancel{job}` 只影響該 job，並立即喚醒排隊中的它。
- MCP：
  - `export_start`／`export_queue` 的 `queue` 與 `release` 預設為 true；
  - 新工具 `export_queue`、`export_list`；
  - 視窗模式下，對舊版視窗明確使用新功能會回 `Invalid`；只有預設值時，拿掉預設欄位照舊輸出並附 note；
  - `export.run`／`export.enqueue` 不自動重送。
- `version` 的 `capabilities` 含 `"export-queue"`。
- 視窗：
  - 以自己的方式關閉時，若有 job 占槽或排隊，先顯示 `QuitWhileExporting`；確認後經 `host::on_ui` 完成關閉，版本切換依 `relaunch` 決定是否重啟；
  - 輸出面板的取消只影響視窗自己的輸出。

**錯誤模式**

| 情況 | 結果 |
| --- | --- |
| 未知 `timelineId` | `NotFound`，訊息含該 id，不建 job、不排隊、不釋放（批次則整批不建） |
| `queue` 為 false，且槽忙碌或有人排隊 | `Busy`，不建 job、不釋放 |
| 取消不存在或已結束的 job | `NotFound` "no job … is queued or running" |
| 不釋放 | 不算錯誤，以 `released:false` 加 `reason` 表達 |
| `bytes` 讀取失敗 | 欄位缺省，不算錯誤 |
| `jobs` 為空，或批次內 `output` 重複 | `Invalid`，什麼都不建立 |
| 批次驗證後才失敗（例如執行緒開不起來） | `Failed`，寫明 `jobs[i]`；同批已建立的 job 以 cancelled 結束；不釋放 |
| 視窗模式、視窗版本較舊、呼叫端明確使用新功能 | MCP 回 `Invalid`，說明需要更新 Concat，不送出 |
| 視窗模式、視窗版本較舊、只有預設值 | 照舊輸出，回覆附 note：沒有排隊、不會釋放 |

**驗收**

- `concat-host`：`SingleFlight` 的
  - 號碼牌依序；
  - 回覆前直接占槽；
  - 排隊數；
  - 等候中取消會被立即喚醒（不靠逾時：測試以短於逾時的時間斷言）；
  - `Ticket` 丟棄時撤回號碼並喚醒；
  - 有號碼牌時 `begin()` 回忙碌；
  - 持有者判定。
- `concat-host`：
  - session 的 saved revision（開啟、編輯、存檔、存檔後編輯再 undo、失敗的 apply 不算、`MoveTimeline`／`SelectTimeline` 算）；
  - 帶額外取消旗標的分析入口：旗標在分析開始前就已升起時，分析立即停止；
  - `Titles: Send + Sync` 的編譯期斷言。
- `concat-api` 單元測試：
  - 三個 queued job 依序完成；
  - 12 個 job 依序號正確排序（`j10` 排在 `j9` 之後）；
  - 中間一個失敗，後續照跑；
  - 取消排隊中的 job 立即結束；
  - 取消不影響其他持有者；
  - `cancel_all` 喚醒並結束排隊者；
  - `timelineId` 輸出指定時間軸、active 不變；
  - 未知 id 回 `NotFound`；
  - 批次全有或全無；
  - 釋放決策表的全部列（含「同專案另一個 job 有分析需求」）；
  - `export.list` 的排序；
  - `bytes`；
  - 排隊期間編輯並存檔不影響 job。
- `concat-mcp`：
  - `export_start`／`export_queue` 的預設填入；
  - 明確給 false 時保留；
  - `export_wait` 遇到 queued 的回報；
  - 舊版視窗能力缺少時：明確使用新功能就拒絕；只有預設值時拿掉預設欄位並附 note；重新連線後重取能力；
  - 輸出請求不重送；
  - e2e headless：`export_queue` 送出兩條時間軸，兩個依序 done，`export_list` 列出兩者，回覆 `released: true`。
- `concat` 視窗：
  - 退出確認的判斷邏輯單元測試（無、僅執行、執行＋排隊；`Close`、`Switch{relaunch:true}`、`Switch{relaunch:false}`；取消切換時顯示的提示）；
  - 輸出面板的取消只升起自己 job 的旗標；
  - i18n 全語系測試通過；
  - GUI 人工驗證一次。
- verify-concat 新 journey（基於 spike-2.3）：預設釋放，另一個 session 開啟同專案成功，輸出完成且 `ffprobe` 完整；另一個 journey 連送兩集。

**範圍**

- 範圍內：
  - `concat-api`；
  - `concat-host` 的輸出槽、session revision、從專案建請求、標題繪製器共用；
  - `concat-mcp` 的輸出工具與 backend；
  - `concat-server` 停止時的喚醒；
  - 視窗關閉流程、合併的忙碌訊息與語系檔；
  - `docs/MCP.md`。
- 範圍外：
  - 視窗輸出面板的佇列；
  - 去背／穩定化的快取寫入方式；
  - 接手 UI；
  - Mac ⌘Q。

## Risks / Trade-offs

- [有 API job 排隊時，視窗的輸出與合併會得到忙碌，而視窗沒有取消 API job 的按鈕] → 換來確定的順序與可測的行為。視窗訊息沿用既有的「已有工作進行中」。使用者要先做自己的事，可以請 AI 取消（`export_cancel`）。這是接受的 UX 取捨；視窗顯示與管理佇列屬於後續需求（proposal 的 Non-Goals）。
- [每個排隊的 job 各占一條等候執行緒] → 預期的佇列很短（估計個位數；實際用量可從 `export.list` 觀察）。若之後有大量排隊的需求，再換成 dispatcher。
- [標題在輪到時才畫，送出到開始之間若字型被移除，畫出來會不同] → 機率低。語意上的「送出當時的專案內容」不變；素材檔本來就是渲染當下才讀。
- [釋放後硬體編碼卡住，從頭以 CPU 重跑，時間最多約 2 倍] → 釋放的時間窗變長，但 job 不依賴 session。快取同寫已由 DD-7（含同專案的其他 job）擋下。
- [`export.cancel` 不再取消視窗的輸出（BREAKING 行為）] → 過去這是副作用而非設計。已寫進 proposal 與 `docs/MCP.md`。
- [Mac ⌘Q 不會詢問] → 已寫進 Non-Goals，另開 2.14；`docs/MCP.md` 也註明。
- [26 語系的新字串由 AI 翻譯] → 每個語系只有三句短文。英文為基準；其他語系參考既有的 `close.*` 用詞，保持一致。
- [saved revision 在 undo 回到存檔狀態時仍算未存] → 保守方向：最多是少釋放一次。檢視狀態指令也算進 revision，所以釋放不會丟掉任何會被存檔的變更。

## Migration Plan

- 只有新增：RPC 與 MCP 的欄位、variant、方法、工具，沒有資料格式或專案檔的變更，所以不需要遷移。
- 回滾：revert 本 change 的 commits 即可，舊呼叫端不受影響。
- 已查證（2026-10-25）：`concat-api/src/message.rs` 沒有 `deny_unknown_fields`，所以 RPC 的舊版 Concat 收到新欄位會**靜默忽略**。對策：
  - 呼叫端先查 `capabilities` 是否有 `export-queue`；
  - MCP 視窗模式由 backend 代為檢查；
  - MCP headless 與自身同版，不受影響。

## Open Questions

- （無）DD-1、DD-7、DD-8、DD-9 都已在上面定案。Mac ⌘Q 交給 2.14。
