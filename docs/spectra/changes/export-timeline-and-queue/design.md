## Context

輸出由 `concat-api` 的 `Api::export` 送出：在 API 執行緒上建好完整快照（`ExportRequest`、畫好的標題、待做的去背與穩定化分析），再向共用的 `Exporter` 輸出槽（`concat-host` 的 `SingleFlight`）取得一個槽位，開一條執行緒跑 `ExportJob`。

現況限制（依 2026-10-25 讀碼，HEAD 5170fbe2）：

- **時間軸**：時間軸固定是 active。共有七處讀 `active()`：
  - `Api::export` 的空時間軸檢查
  - `Session::settings`／`Session::video`
  - `Session::flattened_clips`（傳 `None`）
  - `Titles::clips`
  - `Cutouts::requests`
  - `Stabilizers::requests`

  `flatten_timeline_in` 早就能指定時間軸，但未知 id 會靜默退回第一條。
- **輸出槽**：只有「有／無」兩種狀態，第二個輸出直接得到 `Busy`；沒有排隊，也沒有數量可查。
- **取消**：`export.cancel{job}` 只用 job 名稱做門檻，實際取消的是整個槽，連視窗自己的輸出也會被取消。
- **專案占用**：job 不持有 session（spike 2.3 ①），但 API 會一直占著專案，直到有人呼叫 `project.close`。session 沒有「未存」的判定（只有 `can_undo`）。
- **退出**：視窗的所有關閉路徑都經過 `close_window`；事件迴圈結束後，`stop_exports()` 直接取消輸出、最多等 10 秒，不詢問使用者。

利害關係人：

- 透過 MCP／RPC 輸出多集的 AI；
- 同時在 App 裡工作的使用者；
- 依賴 `export.run` 舊行為的既有腳本（如外部輪詢的 chain.py）。

## Goals / Non-Goals

**Goals:**

- 一次送出多集輸出，依序完成；逐 job 查詢、列出、取消。
- 輸出指定時間軸，不改 active。
- AI 送出輸出後，使用者立即可以在 App 開啟專案，但遇到不安全的情況（快取同寫、未存編輯）時不釋放，並說明原因。
- 有輸出在跑或在排隊時，關閉 App 前先詢問。
- RPC 的既有呼叫行為不變。

**Non-Goals:**

見 proposal 的 Non-Goals：

- 接手 UI；
- 章節輸出；
- 快取同寫修正（concat-egy.2.13）；
- 視窗輸出面板的排隊與佇列顯示；
- 「失敗後停止」策略；
- OS 終止時的確認；
- MCP 主動推送。

## Decisions

### 佇列放在共用輸出槽上，以號碼牌排隊

`SingleFlight` 新增「等候輪到自己」的取得方式。每個 `queue: true` 的 job 在送出時領一張遞增號碼牌，job 執行緒在槽上等候（Mutex＋Condvar）。槽空出來而且輪到最小號碼時，就以 job 自己的取消旗標占住槽。槽另外提供「目前排隊數」查詢。

- 視窗用的是不等候的 `begin()`：槽空就直接拿，因此視窗可能插在 API 佇列之前；排隊的 job 接著等它結束。
- 每個排隊的 job 各占一條等候中的執行緒。這次預期的佇列長度是個位數（三集），屬估計值；`export.list` 的實際用量可以佐證。

替代方案：

- **每個 `Api` 自己一條佇列與排程執行緒**：視窗看不到 API 的排隊數，退出確認會漏算（違反 DD-9 的精神）。
- **單一 dispatcher 執行緒**：多一個長駐狀態機，取消排隊中的 job 要跨執行緒移除項目，比較複雜。

不採用以上兩者。

### RPC 維持相容預設，MCP 採新預設

`ExportSpec` 新增 `timelineId`、`queue`、`release`，三者都是 `Option`：

- RPC `export.run` 缺值時視同 false，舊腳本照舊：忙碌時回 `Busy`、不釋放。
- MCP `export_start` 在呼叫端沒給時填入 true（這正是 AI 的預期用法）；明確給 false 時照傳。

BOUNDARIES e5 規定熱點檔只能新增，所以 `message.rs` 只加欄位與 variant。

### 取消改為逐 job

每個 job 在送出時就建立自己的取消旗標，占槽時把這個旗標當作槽的旗標，`export.cancel{job}` 只升起這個 job 的旗標。

- 排隊中的 job 在等候迴圈裡看到旗標，就放棄等候、以 `Cancelled` 結束，並發出 `export.failed`。
- 執行中且還在去背或穩定化分析階段的 job，另外取消本 API 的 `Cutouts`／`Stabilizers`。只有占著槽的 job 會進行分析，所以不會誤傷其他 job。
- 不再呼叫 `Exporter::cancel()`；視窗的取消按鈕維持原樣。

### 未知 timelineId 在 API 層拒絕

這是 DD-1 的定案：`Api::export` 先查 `timelineId` 是否存在，不存在就回 `NotFound`，訊息帶上該 id。`flatten_timeline_in` 引擎層的退回行為保留，因為視窗與既有呼叫都依賴它。

### 指定時間軸以「新增 _in 版本」貫穿

採用 expand → migrate → contract 的前半段：

- 為以下函式新增接受時間軸 id 的版本：`Session` 的 settings、video、flattened clips；`Titles::clips`；`Cutouts::requests`；`Stabilizers::requests`；`export::request`。
- 原本的函式改為「以 active id 呼叫新版本」，視窗端的呼叫者完全不動。
- 只有 `Api::export` 改用新版本。
- 舊函式不移除：視窗仍在使用，不在本 change 範圍。

### 釋放判定的順序與 saved revision

`release: true` 時，job 送出（開始或排隊）之後才判定：

1. 先看 DD-7：輸出的時間軸上有任何 clip 啟用 cutout 或 stabilize → `analysis-cache`。
2. 再看 DD-8：有未存編輯 → `unsaved`。
3. 都沒有 → 走 `Api::close` 的同一條路徑（`save:false`，經 `OpenProjects::release`）。

DD-7 排在前面，因為它是正確性風險（靜默未去背），比較嚴重。

`Session` 新增 `revision`（apply、undo、redo 時遞增）與 `saved_revision`（開啟與存檔成功時記錄）。不採「先自動存檔再釋放」（DD-8），因為那會替呼叫端做出他沒要求的寫入。

### 完成大小由檔案系統讀取

job 寫完、改名到輸出路徑後，讀 `fs::metadata(output).len()` 填入 `export.done` 與 `JobStatus` 的 `bytes`。讀取失敗時欄位缺省，不讓 job 失敗。

### 退出確認插在關閉動作之前

新增 `Confirm::QuitWhileExporting { count }`，`count` = 槽被占用時的 1 加上排隊數。

- 視窗所有自己的關閉路徑在呼叫 `close_window` 的 close 動作之前，先查共用 `Exporter`：數量大於 0 就顯示確認並返回，什麼都不做。
- 使用者確認後，走原本的關閉流程（存檔、釋放、離開）；事件迴圈結束後，`stop_exports()` 照舊取消。
- 判斷來源是共用槽，不是 API 的 `Book`（DD-9）。
- 新增三個 i18n key：標題、訊息（含數量）、確認按鈕，26 個語系都要補上，因為 i18n 測試要求每個語系都有全部的 key。

### export_wait 與 export.list

- `export_wait` 把 `queued` 視為未結束，進度顯示 stage "queued" 且不推進進度。
- 新增 RPC `export.list` 與 MCP `export_list`，回傳 `JobStatus` 陣列：排隊中與執行中依送出順序，接著是已結束的，新的在前。

## Implementation Contract

**行為**

- `export.run{path, output, timelineId?, queue?, release?, …}` 回覆 `Started{job, path, output, released, reason?}`，其中 `released` 一律存在。
- `queue: true` 永遠不回 `Busy`。job 狀態依序為 `queued` → `running` → `done`／`failed`／`cancelled`；排隊中被取消時，直接從 `queued` 變成 `cancelled`。
- `export.status` 的 `state` 多了 `"queued"`；完成時多了 `bytes`。
- `export.done` 事件多了 `bytes`。
- `export.list` 回傳 `JobStatus[]`。
- `export.cancel{job}` 只影響該 job。
- MCP `export_start` 的 `queue` 與 `release` 預設為 true，說明文字寫明「預設會排隊並釋放專案，之後要繼續編輯需重新 `project_open`」。
- 新工具 `export_list`。
- `version` 的 `capabilities` 含 `"export-queue"`。

**錯誤模式**

| 情況 | 結果 |
| --- | --- |
| 未知 `timelineId` | `NotFound`，訊息含該 id，不建 job、不釋放 |
| `queue` 為 false 且槽忙碌 | `Busy`（不變） |
| 取消不存在或已結束的 job | `NotFound`（不變） |
| 不釋放 | 不算錯誤，以 `released:false` 加 `reason` 表達 |
| `bytes` 讀取失敗 | 欄位缺省，不算錯誤 |

**驗收**

- `concat-api` 單元測試：
  - 三個 queued job 依序完成；
  - 中間一個失敗，後續照跑；
  - 取消排隊中的 job；
  - 取消不影響其他 job（含共用槽被另一個持有者占用的情況）；
  - `timelineId` 輸出指定時間軸、active 不變；
  - 未知 id 回 `NotFound`；
  - 釋放決策表的五種組合；
  - saved revision（存檔清除、undo 仍算未存）；
  - `export.list` 的排序；
  - `bytes`。
- `concat-host`：`SingleFlight` 的號碼牌依序、排隊數、等候中取消、`begin()` 可插隊。
- `concat-mcp`：
  - `export_start` 的預設填入；
  - `export_wait` 遇到 queued 的進度；
  - e2e headless：兩個 `export_start` 排隊後都完成，並查得 `export_list`。
- `concat` 視窗：
  - 退出確認的判斷邏輯單元測試；
  - i18n 全語系測試通過；
  - GUI 人工驗證一次：AI 輸出中按關閉 → 確認 → 取消 → 輸出繼續。
- verify-concat 新 journey（基於 spike-2.3）：`export_start`（預設釋放）→ 另一個 session 成功開啟同專案 → 輸出完成，且 `ffprobe` 檢查檔案完整。

**範圍**

- 範圍內：`concat-api`、`concat-host` 的輸出槽／session／requests、`concat-mcp` 的輸出工具、視窗關閉流程與語系檔、`docs/MCP.md`。
- 範圍外：視窗輸出面板、去背／穩定化的快取寫入方式、接手 UI。

## Risks / Trade-offs

- [視窗輸出可能插在 API 佇列之前] → 刻意的選擇：使用者當下的操作優先。已寫進 spec「Queued exports run in submission order」，佇列只是多等一段時間。
- [每個排隊的 job 各占一條等候執行緒] → 預期的佇列很短（估計個位數）。等候用 Condvar，不忙等。若之後有大量排隊的需求，再換成 dispatcher。
- [釋放後硬體編碼卡住，從頭以 CPU 重跑，時間最多約 2 倍] → 釋放的時間窗變長，但 job 不依賴 session。會造成快取同寫的情況已由 DD-7 擋下，不會在這段時間發生。
- [`export.cancel` 不再取消視窗的輸出（BREAKING 行為）] → 過去這是副作用而非設計：呼叫端無法指名視窗的輸出。已寫進 proposal，並在 `docs/MCP.md` 註明。
- [26 語系的新字串由 AI 翻譯] → 每個語系只有三句短文。英文為基準；其他語系參考既有的 `close.*` 用詞，保持一致。
- [saved revision 在 undo 回到存檔狀態時仍算未存] → 保守方向：最多是少釋放一次，不會遺失資料。

## Migration Plan

- 只有新增：RPC 與 MCP 的欄位、variant、方法，沒有資料格式或專案檔的變更，所以不需要遷移。
- 回滾：revert 本 change 的 commits 即可，舊呼叫端不受影響。
- 已查證（2026-10-25）：`concat-api/src/message.rs` 沒有 `deny_unknown_fields`，所以 RPC 的舊版 Concat 收到新欄位會**靜默忽略**。例如帶了 `timelineId`，舊版仍輸出 active 時間軸。對策：
  - 呼叫端應先用 `concat_version` 的 `capabilities` 確認支援。本 change 在新功能生效時加入能力名 `export-queue`，與既有的 `gpu`、`hardware-decode` 同一套機制。
  - MCP 端由 schema 檢查拒絕未知參數，所以 MCP 舊版會明確報錯，不會靜默。

## Open Questions

- （無）DD-1、DD-7、DD-8、DD-9 都已在上面定案。視窗輸出面板的佇列顯示屬於後續需求，不在本 change 範圍。
