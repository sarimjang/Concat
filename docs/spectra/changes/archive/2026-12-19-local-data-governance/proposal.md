## Why

撤銷只是停止請求並釋放 claim／lock，資料與歷史仍在；真正要刪除時，目前沒有 purge API，只能等程序結束。這讓「已撤權」與「已刪除」混在一起，也無法對使用者說明哪些資料還在。

## What Changes

- 新增 `data-governance`：分開撤銷與刪除，定義資料分類、保留期、例外與回報。
- 刪除指定帳號的原始、快取與衍生資料後，任何命中都不得再交付；晚到結果丟棄。
- 不波及另一個帳號的資料或本機已完成成品；刪除具冪等性，不得復活。
- 每次都回報刪了什麼、留了什麼與理由，不靜默部分完成。

## Non-goals

不改 `project-ownership` 的鎖語意、不改 S5a 的身份、不改 Q1 或 E9、不改 MCP／API 熱點、時間映射或幀格；不新增依賴；不刪使用者的成品或專案檔；不操作平台帳號。

## Owns

- `data-governance`

## References

- `project-ownership`、`release-identities`、`video-evidence`、`variant-sets`。

## Capabilities

### New Capabilities

- `data-governance`: 撤銷、刪除、保留與「刪後不得命中」的可反證規則。

### Modified Capabilities

無。

## Impact

新增 `src/crates/concat-project/src/data_governance.rs` 與 `data_governance/tests.rs`；`src/crates/concat-project/src/lib.rs` 僅追加模組匯出。純 Rust、本機唯讀，無新依賴、無對外 API／MCP／專案格式異動。
