## Why

Q1 能驗片，S4b 能套用核准版，但驗片失敗之後沒有有界的下一步：重試無上限、或直接交人，都會讓失敗反覆或無人處理。需要「最多一次、確定性、可重驗、失敗也保留」的修復流程。

## What Changes

- 新增唯讀規劃的 `bounded-repairs`：只在已有 Q1 報告、明確且唯一的技術問題、且已授權時提出一次修復。
- 修復後以同一計畫與同一門檻重驗；只有原問題消失且沒有新增 `Blocked`／`Failed`／`Unchecked` 才接受。
- 隱私 `Blocked` 優先於任何修復；不可修、無確定解、多等價解、身份不明或已用過一次即交人。
- 保留 Before、Failed 與 Accepted，失敗版不得冒充接受版；次數不因 E9 或換版本重置。

## Non-goals

不改 Q1 的門檻或規則；不改 S4b 的核准與身份；不發布、不上傳；不改 MCP／API 熱點、時間映射或幀格；不新增依賴；不做美感或專業判斷；不保證修好。

## Owns

- `bounded-repairs`

## References

- `render-diagnostics`、`alternate-edits`、`editorial-reviews`、`editing-rules`。

## Capabilities

### New Capabilities

- `bounded-repairs`: 對已驗片失敗的成品做最多一次、可重驗、可交接的確定性修復。

### Modified Capabilities

無。

## Impact

新增 `src/crates/concat-project/src/bounded_repairs.rs` 與 `bounded_repairs/tests.rs`；`src/crates/concat-project/src/lib.rs` 僅追加模組匯出。純 Rust、本機唯讀，無新依賴、無對外 API／MCP／專案格式異動。
