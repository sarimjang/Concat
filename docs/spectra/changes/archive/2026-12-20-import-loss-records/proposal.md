## Why

開啟專案時，解析失敗的條目、settle 的重複或孤兒內容，以及較新版本，可能被靜默丟棄，下一次存檔就覆寫原檔。durable-project-save 已加入開啟副本與未知欄位保留，但缺少匯入／遷移層的具名紀錄與原文保留契約。

## What Changes

- 新增 `import-records`：凡是匯入、遷移或 settle 丟棄或縮短內容，都必須有具名 note。
- note 含項目種類、timeline、原 id、原因、是否保留原文、下一步。
- 無法讀取的紀錄保留原文，不刪除。
- residual 合併時若 key 衝突，保留原值並記 note，不靜默取新。
- note 回給呼叫端，不只寫 log；較新版本整份拒絕且檔案不變。

## Non-goals

不改專案格式版本、不改 settle 的合法拒絕規則、不改 S1 觀測、不改 MCP／API 熱點、時間映射或幀格；不新增依賴；不刪使用者的原檔。

## Owns

- `import-records`

## References

- `project-durability`（沿用開啟副本與存檔協定）、`video-evidence`。

## Capabilities

### New Capabilities

- `import-records`: 匯入與遷移的遺失紀錄、原文保留與衝突處理。

### Modified Capabilities

無。

## Impact

新增 `src/crates/concat-project/src/import_records.rs` 與 `import_records/tests.rs`；`src/crates/concat-project/src/lib.rs` 僅追加模組匯出。純 Rust、本機唯讀，無新依賴、無對外 API／MCP／專案格式異動。
