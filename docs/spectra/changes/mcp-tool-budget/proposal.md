## Why

使用者用 Claude 經 MCP 剪 YouTube，自己不手動剪。`tools/list` 的全部 schema 在每個 session 一直佔著 agent 的上下文：2026-11-06 headless 實測 55 個工具共 187,808 bytes（約 53,700 token，以 bytes/3.5 估計），已逼近 `the_tool_list_fits_an_agents_context` 的 190,000 上限，下一個 change `media-frames-api`（concat-egy.6.1）要新增工具就會超過（concat-egy.16）。其中 `edit_apply` 佔 67,046：它把 59 個編輯指令與 46 個型別的整套 schema 一次放進清單，而大多數 session 只用到其中幾個指令。

## What Changes

- `edit_apply` 的 `inputSchema` 改為索引：`command.op` 是 59 個指令名稱的 enum，`op` 的說明逐行列出每個指令的一句摘要（取自 API 說明的第一句）；`command` 允許其他欄位（`additionalProperties: true`），不再內嵌欄位 schema。實際接受的呼叫不變：server 端仍以 `concat_api::Request` 反序列化並由 API 拒絕錯誤欄位。
- 新唯讀工具 `edit_schema {op}`：回傳該指令 `command` 物件的完整 JSON Schema，它用到的型別各一份放在 `$defs`，欄位說明與型別說明都是 API 的完整說明（比現在 `edit_apply` 裡截成第一句的版本更完整）；`batch` 的子指令以 `$defs.Command` 指回同一份索引。未知的 `op` 拒絕並說明。
- `the_tool_list_fits_an_agents_context` 的總長上限由 190,000 調低為縮減後實測值加餘裕（實測值與上限見 design），每個工具的上限也調低；註解寫上量測結果。
- `docs/MCP.md` 說明 `edit_schema`。
- 量測、原型比較與決定記錄在 `docs/research/2026-11-06-mcp-tool-budget/`。

## Owns

- `mcp-tool-surface`（新）：MCP 工具清單的大小預算、`edit_apply` 的索引形狀、`edit_schema` 按需查詢

## References

（無。本 change 不改任何既有 capability 的 requirement；`edit_apply` 接受的指令集合由各 capability 自己的 spec 定義，本 change 只改它在工具清單上的呈現。）

## Non-goals

- 移除、改名或合併任何既有工具（例如把 `clip_update` 併進 `edit_apply`）：破壞相容，不做
- 刪減或縮短任何欄位說明（上游實測只省 7%，且丟掉 agent 需要的資訊）
- 改 `concat-api` 的型別、schemars 輸出或任何 API 方法的行為
- 改其他工具（含 `clip_update`、`title_add`、`captions_add`）的 schema 形狀
- 在工具之間共用 `$defs`（MCP 每個工具的 schema 各自獨立，無法跨工具引用）
- server 端依 schema 驗證輸入（現況沒有，本 change 也不加）

## Capabilities

### New Capabilities

- `mcp-tool-surface`: MCP 工具清單的大小預算，`edit_apply` 以指令索引呈現，完整指令 schema 經 `edit_schema` 按需取得

### Modified Capabilities

(none)

## Impact

- Affected specs: `mcp-tool-surface`（新）
- Affected code:
  - Modified: src/crates/concat-mcp/src/schema.rs（新增 `Schemas::edit_index`、`Schemas::command_fields`、`Schemas::edit_schema_input` 與新測試；調低預算測試上限）
  - Modified: src/crates/concat-mcp/src/tools.rs（熱點檔，只新增：`Action::EditSchema`、`edit_schema` 工具、`input_schema` 與 `run` 的新分支、測試樣本與測試分支）
  - Modified: docs/MCP.md
  - Modified: docs/spectra/BOUNDARIES.md（只新增 b 表 `mcp-tool-surface` 一列與 c 表 `mcp-tool-budget` 一列）
  - New: docs/research/2026-11-06-mcp-tool-budget/（measure.md、decision.md、dump_tools.py、measure.py、prototype.py、coverage.py、工具清單快照）
