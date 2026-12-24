## Why

代理需要先知道「現在這個版本、這個權限下有什麼可用」，才能在不載入整個專案的情況下規劃。工具清單很長，若只靠名稱或整份 schema，會浪費上下文，也容易把未交接的能力當成可執行。

## What Changes

- 新增唯讀 `creative-discovery`：以同一份契約服務 API 與 MCP，只列當前允許的能力、支援層級與需要補的角色。
- 預設精簡，按需描述；分頁時阻擋原因不得被截掉。
- 不另建能力目錄或套用路徑，直接查既有 owner（詞義、配方、已交接介面）。
- 未授權項目不得洩漏，也不得回整份專案。
- 記錄冷啟動成本（token、往返、首個合格結果），不要求另一個模型。

## Non-goals

不改 MCP 工具預算或既有工具語義、不改 S4b 核准、不改 MCP／API 熱點語意、時間映射或幀格；不新增依賴；不要求另一個模型；不模擬未交接功能。

## Owns

- `creative-discovery`

## References

- `creative-intents`、`editing-recipes`、`mcp-tool-surface`；選用 `module-authoring`、`variant-sets`、`motion-arrangements`、`continuity-candidates`。

## Capabilities

### New Capabilities

- `creative-discovery`: 精簡、權限正確、可量測成本的能力查詢契約。

### Modified Capabilities

無。

## Impact

新增 `src/crates/concat-project/src/creative_discovery.rs` 與 `creative_discovery/tests.rs`；`src/crates/concat-project/src/lib.rs` 僅追加模組匯出。不新增 MCP 工具，無對外 API 欄位異動，無新依賴。
