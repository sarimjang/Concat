## Context

`JevClient::ask` 依序：取 key → 取得 in-flight 名額（`slot`）→ 讀本月用量算預算（`within_budget` → `month_spend` → `Ledger::tokens`）→ 送出 → 回覆計費時 `JevClient::record` → `Ledger::record`（每次 `create_dir_all` 後以 append 開檔、寫一行）。讀取失敗已是 `budget_unknown`；寫入失敗只記 warning。用量檔設計為「只 append、一次 write 一行」，兩個 Concat 同時記帳不需要鎖。

## Goals / Non-Goals

**Goals:**

- 用量檔無法以 append 開啟時，`ask` 在連線前拒絕，回 `budget_unknown`。
- 可寫時對外行為完全不變。

**Non-Goals:**

- 開檔成功後的寫入失敗不拒絕回覆（答案已計費）。
- 不改用量檔格式、不加鎖、不改連線檢查。

## Decisions

### 預算檢查之後、送出之前以 append 開啟本月用量檔，並用同一個 handle 寫回覆那一行

`Ledger` 新增「開啟本月用量檔供 append」的操作，回傳一個寫入器（持有 `File`，需要時先建立 `jev-usage/`）。`ask` 在 `within_budget` 通過後呼叫它；失敗即回 `budget_unknown` 並記 warning（訊息含檔案路徑，不含 key）。回覆計費時以該寫入器 `write_all` 一行；失敗只記 warning、照常回傳答案。

放在預算檢查之後：被 `budget_exceeded` 拒絕的請求不必建立檔案；`no_key`、`busy` 也不會建立。本月第一次真正要送出的請求，會先建立空的本月檔，再送出。

替代方案「送出前寫一個探測檔再刪」：多一次 I/O、仍可能在探測與寫入之間失效，且留下殘檔風險，不採用。替代方案「回覆後寫入失敗就回錯誤」：答案已計費，丟掉只會多花錢，不採用。

月份以開檔當下為準；跨月份邊界的通話記在開檔的那個月，與原本「回覆當下」相差最多一次呼叫的時間，可接受。

## Implementation Contract

- **Behavior**：`jev-usage/` 或本月用量檔無法以 append 開啟時，`ask` 回 `Unavailable::BudgetUnknown`，不開任何連線，並記一則不含 key 的 warning。可開啟時與現行相同：回覆計費後該檔多一行 `<unix seconds>\t<model>\t<tokens>`。開啟成功後寫入失敗：回覆照常回傳，記 warning。
- **Interface / data shape**：`Ledger` 新增 crate 內部的 append 開啟方法與其寫入器型別（取代 `Ledger::record` 在 `ask` 路徑上的用法）；用量檔格式、`Unavailable` 列舉、wire 理由字串 `budget_unknown` 都不變。`JevClient::check` 不呼叫它。
- **Failure modes**：開啟失敗 → `budget_unknown`（對呼叫端可見）；開啟後寫入失敗 → 只在 log 可見。
- **Acceptance**：`concat-host` jev 測試：唯讀 `jev-usage/` 時 `ask` 回 `budget_unknown` 且 `Untouched` 測試埠未被連線；既有 `a_reply_appends_one_content_free_line`、預算表格、新月份歸零、連線檢查不建立用量檔等測試照舊通過；`cargo test --workspace` 通過。
- **In scope**：`src/crates/concat-host/src/jev/mod.rs` 的 `ask`／`record` 路徑、`src/crates/concat-host/src/jev/ledger.rs`、jev-client delta spec、相關測試。
- **Out of scope**：jev-settings UI、MCP 工具說明、其他失敗理由。

## Risks / Trade-offs

- 本月第一次送出前就建立空檔：之後若通話失敗（`offline`、`timeout` 等），會留下 0 行的本月檔。讀取時等同 0 花費，不影響預算；spec 情境「不使用 Jev 的行程不留痕跡」不受影響，因為只有真正要送出的 `ask` 才會建立。
- handle 跨整個網路通話持有：最多 4 個並行通話，各持一個 append handle，資源可忽略；append 模式下各自一次 `write_all`，維持既有「並行記帳不互蓋」的性質。
