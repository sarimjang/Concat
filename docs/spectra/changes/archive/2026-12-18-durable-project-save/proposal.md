## Why

專案存檔目前只有原子寫入：磁碟回傳不同位元組不會被發現，也沒有上一版可回復。開啟時，型別不符會讓整個專案開不起來，settle 又會靜默丟棄重複或孤兒內容，下一次自動存檔就把縮短的版本寫回。這可能造成不可逆的資料遺失。上游已在 `save.rs` 與 `942194dc` 提供可借鏡的協定（唯讀參考，不直接搬程式）。

## What Changes

- 存檔寫入後讀回比對；不一致即失敗，原檔不動。
- 保留上一版可回復副本；rename 被長期佔用時保留已驗證的新檔，下次開啟接手。
- rename 後盡可能讓父目錄持久化。
- 首次存檔前保留「開啟時」的副本，絕不覆寫。
- 開啟時保留本版讀不懂的欄位與紀錄，附具名說明；不得靜默丟棄。
- 不改專案格式版本、MCP／API、時間映射或幀格政策。

## Non-goals

不改 `project-ownership` 的鎖語意；不改 settle 對真正無效內容的既有拒絕規則，只要求「丟棄必須有紀錄且不覆寫原檔」；不引入新依賴；不重寫文件模型；不把讀回比對當成跨程序 exactly-once 保證。

## Owns

- `project-durability`

## References

- `project-ownership`（沿用既有跨程序 ProjectLock，不改其契約）。

## Capabilities

### New Capabilities

- `project-durability`: 專案檔案在存檔、失敗與開啟時的完整性与可回復性。

### Modified Capabilities

無。

## Impact

`src/crates/concat-host/src/projects.rs`（存檔、讀取、副本）、`src/crates/concat-project/src/doc.rs`（解析、settle、未知內容保留）及其測試。無新依賴、無對外 API／MCP／格式版本異動。
