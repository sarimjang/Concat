## 1. 輸出槽排隊

- [ ] 1.1 佇列放在共用輸出槽上，以號碼牌排隊：`concat-host` 的 `SingleFlight`（透過 `Exporter`）新增三項能力：
  - 依號碼牌等候輪到自己的取得方式，用 Mutex＋Condvar，不忙等；
  - 目前排隊數的查詢；
  - 等候中看到 job 自己的取消旗標就放棄。

  既有的 `begin()` 不等候，槽空就直接取得，可以插在排隊者之前。驗證：`concat-host` 單元測試涵蓋：三張號碼牌依序取得；排隊數隨取得與放棄而遞減；等候中取消會返回「已取消」且不占槽；排隊者在等時 `begin()` 仍可取得空槽；`cargo test -p concat-host` 全綠。

## 2. 指定時間軸

- [ ] 2.1 指定時間軸以「新增 _in 版本」貫穿：為以下函式新增接受時間軸 id 的版本：`Session` 的 settings、video、flattened clips；`Titles::clips`；`Cutouts::requests`；`Stabilizers::requests`；`export::request`。原函式改為以 active id 呼叫新版本，視窗端的呼叫行為不變。驗證：`concat-host` 單元測試：兩條時間軸、尺寸與標題不同的專案，以非 active 的 id 建出的請求，片段、標題、尺寸、幀率、色彩空間都來自該時間軸；既有測試不改斷言照樣全綠。
- [ ] 2.2 [after: 2.1] Export binds to the requested timeline，並做到「未知 timelineId 在 API 層拒絕」：`ExportSpec` 新增 `timelineId`。`Api::export` 依 export.run request parameters 與 export.run defaults and validation order 的順序驗證，未知 id 回 `NotFound` 且訊息含該 id。輸出不改 `active_timeline_id`。驗證：`concat-api` 測試：
  - `timelineId` 指向非 active 時間軸時，輸出長度與尺寸是該時間軸的，存檔後 `concat.json` 的 `activeTimelineId` 不變；
  - 未知 id 回 `NotFound`、不建 job；
  - 不帶 `timelineId` 時，既有測試照舊通過。

## 3. API 佇列、取消與回報

- [ ] 3.1 [after: 1.1, 2.2] Queued exports run in submission order：`ExportSpec` 新增 `queue`，`JobState` 新增 `Queued`。`queue: true` 的 job 在送出時就建好 Export request snapshot、進入 `queued`，輪到時才占槽並開始 Job phases and progress reporting 的各階段。One export slot at a time 的規則下，不帶 `queue` 仍回 `Busy`。驗證：`concat-api` 測試：
  - 連送三個 `queue: true`，依序 running → done，任一時刻最多一個 running；
  - 排隊期間編輯並存檔，排隊中的 job 輸出的仍是送出當時的內容；
  - 不帶 `queue` 時，忙碌回 `Busy`。
- [ ] 3.2 [after: 3.1] 取消改為逐 job，做到 export.cancel cancels the named job、Queued jobs are independent、Stopping the API stops its queue：
  - 每個 job 用自己的取消旗標，`Api::cancel` 不再呼叫 `Exporter::cancel()`；
  - 排隊中被取消就以 `Cancelled` 結束並發出 `export.failed`；
  - `Stopper::cancel_all` 涵蓋排隊中的 job。

  驗證：`concat-api` 測試：
  - 取消排隊中的 j2 時 j1 不受影響；
  - 共用槽被另一個持有者占著時，取消本 API 的排隊 job 不會升起持有者的旗標；
  - j2 失敗後 j3 照跑；
  - `cancel_all` 讓排隊中的 job 以 cancelled 結束。
- [ ] 3.3 [after: 3.1] 完成大小由檔案系統讀取，並提供 export_wait 與 export.list 的 API 端（涵蓋 export.status reply、Job identity and registry (Book)、Listing the jobs）：
  - export.status reply 與 `export.done` 事件新增 `bytes`，讀取失敗時缺省；
  - 新增 RPC `export.list`，依 Job identity and registry (Book) 與 Listing the jobs 的排序，回傳 `JobStatus[]`。

  `message.rs` 只新增 variant 與欄位（BOUNDARIES e5）。驗證：`concat-api` 測試：done 的 job 的 `bytes` 等於輸出檔的實際大小；`export.list` 在 done／running／queued 混合時的順序正確。
- [ ] 3.4 [after: 3.1] Version advertises the queue：`version` 的 `capabilities` 加入 `"export-queue"`。同時修正 `Event::ExportProgress` 文件中過時的 stage 名稱（實際是 rendering、rendering in software、mixing audio、muxing）。驗證：`version_names_what_the_build_serves` 測試更新後通過。

## 4. 送出後釋放專案

- [ ] 4.1 釋放判定的順序與 saved revision（第一部分）：`Session` 新增 edit revision。apply、undo、redo 會遞增它；開啟與存檔成功時記錄 saved revision；提供「是否有未存編輯」的查詢。驗證：`concat-host` 單元測試：剛開啟時沒有未存；編輯後有；存檔後沒有；存檔後編輯再 undo 仍算有。
- [ ] 4.2 [after: 4.1, 3.1] Export release goes through OpenProjects::release：`ExportSpec` 新增 `release`，`Started` 新增 `released` 與 `reason`。job 送出後依序判定：
  1. 輸出時間軸上有 cutout／stabilize → `analysis-cache`；
  2. 有未存編輯 → `unsaved`；
  3. 都沒有 → 走 `Api::close(save:false)` 的同一條路徑。

  這也落實「RPC 維持相容預設，MCP 採新預設」的 RPC 端：缺值視同 false。驗證：`concat-api` 測試涵蓋 spec 決策表的五種組合；釋放後同一個 `OpenProjects` 可以被另一個持有者 claim，而 job 仍以 done 結束。

## 5. MCP 工具與文件

- [ ] 5.1 [after: 3.2, 3.3, 4.2] MCP export tools，並落實「RPC 維持相容預設，MCP 採新預設」的 MCP 端：
  - `export_start` 的 `queue` 與 `release` 沒給時填入 true，明確給 false 時照傳；說明寫明「預設會排隊並釋放專案，之後要繼續編輯需重新 `project_open`」；
  - 新增 `export_list` 工具；
  - `export_wait` 把 `queued` 視為未結束，並以 stage "queued" 回報。

  `tools.rs` 只新增（BOUNDARIES e5）。驗證：
  - `concat-mcp` 單元測試：預設值填入、明確給 false 時保留、queued 進度不推進；
  - `concat-mcp/tests/e2e.rs`：headless 連送兩個 `export_start`，兩個都以 done 結束，`export_list` 列出兩者。
- [ ] 5.2 [after: 5.1] `docs/MCP.md` 的輸出段落寫明：`timelineId`、排隊、釋放與 `reason`、`export_list`、`export-queue` 能力檢查，以及 `export.cancel` 不再取消視窗輸出的行為改變。驗證：內容審閱，並確認文件中的工具名、欄位名與 `tools.rs` 一致。

## 6. 退出確認

- [ ] 6.1 [after: 1.1] 退出確認插在關閉動作之前，做到 Window asks before quitting while exports run：
  - 新增 `Confirm::QuitWhileExporting { count }`，`count` = 槽被占用的 1 加上排隊數；
  - 視窗自己的所有關閉路徑（標題列關閉、系統關閉請求、close-window 選單、版本切換）在呼叫 `close_window` 的關閉動作前先檢查，數量大於 0 就顯示確認並返回；
  - 確認後照原本流程關閉；
  - 新增三個 i18n key，補齊 26 個語系；
  - OS 終止路徑維持現狀。

  驗證：
  - `concat` 單元測試：判斷邏輯在「無輸出」「僅執行中」「執行中＋排隊」三種情況下的數量與是否詢問；
  - `every_shipped_locale_parses_names_itself_and_keys_off_the_inventory` 通過。
- [ ] 6.2 [after: 6.1, 4.2] 人工 GUI 驗證退出確認：透過 API 啟動一個輸出 → 按視窗的關閉 → 出現確認，並寫明 1 個輸出 → 取消後視窗與輸出都繼續 → 再按關閉並確認後，App 結束。驗證：在 bd notes 記錄操作步驟與結果（含截圖路徑）。

## 7. 驗收與 spec 同步

- [ ] 7.1 [after: 5.1] verify-concat 新 journey（基於 spike-2.3）：
  - headless 下以預設參數 `export_start`，回覆 `released: true` → 第二個 session `project_open` 同一專案成功 → `export_wait` 到 done → `ffprobe` 確認長度與音軌完整；
  - 另一個 journey 連送兩集，兩者依序 done，`export_list` 的狀態變化符合 spec。

  驗證：兩個 journey 都 PASS，證據放在 scratchpad。
- [ ] 7.2 [after: 7.1, 6.2] spec 同步收尾：
  - 為本 change 的 delta requirement 補上 Evidence 行，使用實作後的位置；
  - archive 前移除 export-pipeline Known Gaps 中屬 concat-egy.2.1、2.2 的條目，並把 project-ownership 的 Known Gap「export keeps the API's claim」改寫為現況；
  - 更新 BOUNDARIES 中本 change 的狀態。

  驗證：`spectra validate export-timeline-and-queue` 與 `spectra validate --specs` 通過；`spectra analyze export-timeline-and-queue` 沒有 Critical。
