## Why

效果庫的搜尋只比對英文名稱與說明的子字串（`concat/src/studio.rs` 的 `shelves()`），效果名稱沒有在地化，所以中文查詢一定落空；AI 經 MCP `effects_list` 也只能依 `kind` 列出全部、自己推理。spike concat-egy.9.5.1 用 30 個中文查詢量到分頁內前 5 名 30/30、現行子字串 0/30，過了 concat-egy.9.1 的門檻，因此照 D-7 把 Jev 嵌入既有的搜尋入口（BOUNDARIES a6 `jevEmbedded`）。前置的 jev-client（#15）與 jev-mcp-tools（#17）已 archive。

## What Changes

- 共用的搜尋核心（`concat-host` 的 `jev::search`）：每個分頁的候選、照 spike 形狀組 Jev 請求（一個 Choice，選項附「名稱（分類）：說明」，加 `no_match`）、讀回排名、依 `(kind, query)` 快取並記錄結果版本、算出共用的 `JevJudgement`。
- UI 效果目錄搜尋框：打字停頓 400 ms 後，在自己的執行緒問 Jev；結果到達後寫進快取，`ShelfStamp` 帶快取版本，`shelves()` 只讀快取。Jev 選中的效果排在最前面，其餘子字串命中照舊。
- RPC `catalogue.list` 新增 `query`（MCP `effects_list` 經 schema 自動帶上）。有 `query` 時回覆 `{packages, jev}`：`jev.state` 是 `ranked`（附模型與共用判斷）或 `fallback`（附原因碼）；沒有 key、離線、逾時、預算用完時回子字串結果，不報錯。沒有 `query` 的回覆不變。
- API 的 hub 不等 Jev：要問 Jev 的搜尋交給自己的執行緒回覆，其他請求照常處理。

## Owns

- `asset-search`

## References

- `jev-client`：`JevClient`、`JevConfig`、`Unavailable` 原因碼。
- `jev-mcp-tools`：`JevJudgement`、`JevBand`、`RuleVerdict`、`BandThresholds`，以及 `KeySource`。

## Non-Goals

- 改效果目錄內容；生成效果說明文字。
- 範本與字型搜尋（templates 屬 #8）；音效素材清單的搜尋（新 UI 功能，不是嵌入，D-7）。
- 修改 `catalogue.list` 既有欄位或沒有 `query` 時的回覆（只新增 `query`，e5）。
- Jev 的開關、key 輸入與預算設定 UI（jev-settings #16）；指向本機假伺服器的正式設定或環境變數。
- 用真的 Jev 跑「非作者寫的查詢與更多負例」：需要 key，本 change 不做，列在 design 的 Open Questions。

## Capabilities

### New Capabilities

- `asset-search`：效果庫搜尋在子字串之外加上 Jev 的語意排名，UI 搜尋框與 `catalogue.list` / `effects_list` 的 `query` 共用同一個核心；沒有 Jev 時退回子字串結果。

### Modified Capabilities

（無。jev-client 與 jev-mcp-tools 的行為不變；本 change 只在 hub 多一條不等 Jev 的路。）

## Impact

- `src/crates/concat-host/src/jev/search.rs`（新）：候選、請求、排名、快取、判斷與搜尋用的 `JevConfig`；`jev/mod.rs` 宣告模組，測試用的假伺服器改為 crate 內可見。
- `src/crates/concat/src/studio/search.rs`（新）：防抖、執行緒、到達處理；`studio.rs` 的 `shelves()` 多一個排名參數、`ShelfStamp` 多一個版本欄位、`Studio` 多一個欄位。
- `src/crates/concat-api/src/search.rs`（新）：`Api::search_later`、`Api::ask_jev_at` 與搜尋處理。`message.rs`（只新增，e5）：`CatalogueList.query`、`Reply::Search`、`Search`、`Searched`。`lib.rs`（只新增）：模組宣告、`Api` 欄位、`run` 的一個分支。
- `src/crates/concat-server/src/hub.rs`：搜尋交給 `Api::search_later`，其他照舊。
- `src/crates/concat-mcp/src/tools.rs`：`effects_list` 說明加上 `query`（不改名稱、位置與分派）。`docs/MCP.md` 同步。
- 正式依賴不變；只有 `src/crates/concat-server/Cargo.toml` 的 `[dev-dependencies]` 多了 `concat-host`，給測試用。預估 diff 900–1,500 行（含文件），實際值在收尾時記入 tasks。
