## Problem

`jev-usage/` 資料夾或本月用量檔無法寫入時（例如曾以其他帳號或 sudo 執行 Concat 而留下唯讀資料夾、專案資料在唯讀磁碟），`JevClient::ask` 每次仍照常送出並被 TypeSafe 計費，但回覆後的用量紀錄寫不進去，只留下一則 warning。本月花費因此永遠讀成 0，月預算（預設 US$1）永遠不會拒絕，擋不住失控的呼叫迴圈。

## Root Cause

讀取路徑是 fail closed：用量檔存在但讀不到時回 `budget_unknown`、不連線。寫入路徑不是：送出前沒有確認用量檔寫得進去；回覆後 `JevClient::record` 呼叫 `Ledger::record` 失敗只記 log（jev-client 當初的取捨：少記一次好過丟掉這次回覆）。資料夾一直不可寫時，「少記一次」變成「永遠不記」，預算形同關閉。

## Proposed Solution

- 送出請求前，在預算檢查之後，以 append 模式打開本月用量檔（需要時建立 `jev-usage/` 與檔案）。打不開就回 `budget_unknown`，不開任何連線。
- 回覆計費的那一行，透過同一個已開啟的 handle 寫入。開啟成功之後才發生的寫入失敗（例如通話途中磁碟滿了）仍回傳答案並記 log，保留原本「少記一次好過丟掉回覆」的取捨。
- 連線檢查（`GET /v1/models`）照舊不受預算限制、不建立用量檔。
- 規格補上這個拒絕條件與情境；把現有測試 `an_answer_outlives_a_usage_file_that_cannot_be_written` 改成驗證新行為。

## Non-Goals

- jev-settings（設定頁輸入 key、顯示用量）的任何 UI。
- 其他失敗原因的語意，以及用量檔格式。
- 通話途中寫入失敗時拒絕回覆：答案已計費，丟掉它只會多花錢。

## Capabilities

### Modified Capabilities

- `jev-client`：Requirement「A monthly budget refuses requests before they are sent」新增「本月用量檔無法以 append 開啟時回 `budget_unknown`、不連線」。

## Success Criteria

- `jev-usage/` 不可寫時，`ask` 回 `budget_unknown`，測試用的伺服器沒有收到任何連線（`concat-host` jev 測試）。
- 可寫時行為不變：既有 jev 測試全數通過，回覆仍新增一行用量。
- 連線檢查仍不建立 `jev-usage/`（既有測試與 spec 情境「no usage file was created」）。
- `cargo test --workspace` 全數通過。

## Impact

- Affected code:
  - Modified: src/crates/concat-host/src/jev/mod.rs, src/crates/concat-host/src/jev/ledger.rs
  - Modified: docs/spectra/specs/jev-client/spec.md（經 delta spec，archive 時套用）
- 預估 diff 50–100 行（含測試），為估計值；以實作後 `git diff --stat` 確認。
- 相關 bead：concat-egy.9.3.1。
