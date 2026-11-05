## Context

`tools/list` 的每個工具 schema 由 `concat_api::request_schema()` 切出（src/crates/concat-mcp/src/schema.rs）。改動前 headless 實測 55 個工具 187,808 bytes，上限 190,000；`edit_apply` 佔 67,046，因為它在 `$defs` 帶著整套編輯詞彙（59 個指令、45 個型別，說明截成第一句）。量測顯示 `edit_apply` 內部沒有重複展開，跨工具的 `TextStyle` 重複無法以 `$ref` 消除（每個工具的 schema 各自獨立）。量測、原型與決定：docs/research/2026-11-06-mcp-tool-budget/measure.md、decision.md。

## Goals / Non-Goals

**Goals:**

- `tools/list` 總長 ≤ 150,000 bytes，給 `media-frames-api` 與之後的工具留空間。
- Agent 能取得的資訊不變少：改動前 `edit_apply` 與 `clip_update` 的每個 property 名稱與說明，改動後都找得到。
- 舊的 `edit_apply` 呼叫照樣成功；不移除、不合併工具。
- `tools.rs` 只新增行（BOUNDARIES e5）。

**Non-Goals:**

- 改 `clip_update`、`title_add`、`captions_add` 等其他工具的 schema（方案 (c)，見 decision.md）。
- 刪減說明；server 端依 schema 驗證輸入；改 API 型別。

## Decisions

### edit_apply 以指令索引呈現

`Schemas::edit_index()` 取 `edit.apply` 方法的參數，把 `command` 換成索引物件：`op` 為 59 個指令名稱的 enum，`op` 的說明每行一個 `<op>: <第一句>`（取自 API 對該 variant 的完整說明，經 `first_sentence`）；`command` 的說明保留 API 對該欄位與 `Command` 型別的說明，並指向 `edit_schema`；`additionalProperties: true`。索引不帶 `$defs`。選這個而不是 (a)：(a) 只省 2,158 bytes（原型），(b) 實測省 56,222。

### edit_schema 回傳單一指令的 schema，型別放在 $defs

`Schemas::command_fields(op)` 回傳該 variant（`op` 為 const），它引用的每個型別各一份放在 `$defs`，內容是 API 原樣（完整說明，型別自己的說明與欄位的說明並存）。不用 `inline()`：`inline()` 讓欄位說明蓋掉型別說明，會丟掉 21 段型別說明（例如 ClipPatch 的「A partial update to one clip.」），測試 `no_name_or_description_of_the_whole_vocabulary_is_lost` 抓到這點。`batch` 的 `$defs.Command` 是同一份索引物件（`properties` 相同），不是整套詞彙，所以 `edit_schema batch` 只有 8,466 bytes。

### 每次 edit_schema 呼叫重新產生 Schemas

`run()` 拿不到 `Toolbox` 的 `Schemas`；改 `run()` 的簽名要改熱點檔的既有行。`edit_schema` 是少見的唯讀呼叫，所以在它的分支裡呼叫 `Schemas::generate()`。它不碰 backend（測試以會 panic 的 `Untouched` backend 呼叫證明）。

### tools.rs 只新增

`input_schema` 在既有的 `Action::Method { method, .. }` 分支前新增一個 `Action::Method { method: "edit.apply", .. } => schemas.edit_index()` 分支；`edit_apply` 的目錄項目、`run()` 對它的處理都不變。新增 `Action::EditSchema`、目錄最後的 `edit_schema` 項目、`input_schema` 與 `run()` 的分支、函式 `edit_schema`、測試樣本與 `every_sample_fits_its_schema_and_reads_as_its_request` 的 `continue` 分支（它沒有 Request 可建）。`git diff main -- src/crates/concat-mcp/src/tools.rs` 沒有刪除行。

### 預算上限調低

總長上限 190,000 → 150,000，每個工具 72,000 → 36,000。實測 131,586 與最大工具 `clip_update` 27,756，各留 18,414 與 8,244 的餘裕。

## Implementation Contract

- 行為：`tools/list` 多一個 `edit_schema`（56 個工具）；`edit_apply` 的 `inputSchema.properties.command` 是索引；其他 54 個工具的項目逐 byte 不變。`edit_schema {op}` 回傳 `structuredContent` 為該指令的 JSON Schema。
- 介面：`edit_schema` 輸入 `{"op": <edit_apply 索引中的名稱>}`，`readOnlyHint` true、`idempotentHint` true、`destructiveHint` false。`Schemas::edit_index() -> Option<Value>`、`Schemas::command_fields(&str) -> Option<Value>`、`Schemas::edit_schema_input() -> Value`。
- 失敗：`op` 缺少或不是字串 → `invalid`「`op` names the edit command」；未知的 `op` → `invalid`，訊息說明 `edit_apply` 的 `command.op` 列出全部指令。`edit_apply` 的拒絕與改動前相同（API 的句子）。
- 驗收：`cargo test -p concat-mcp` 的新測試（schema.rs 的三個、tools.rs 的兩個）與調低後的預算測試；`coverage.py` 0 缺漏；headless dump 總長 ≤ 150,000；verify-concat 全部 journey PASS。
- 範圍：只改 src/crates/concat-mcp、docs/MCP.md、BOUNDARIES 新增兩列、本 change 與 research 目錄。

## Risks / Trade-offs

- [第一次用某指令多一次往返] → typed 工具的 schema 仍完整列在清單上；`edit_apply` 與 `command` 的說明都指向 `edit_schema`。
- [Agent 不查就猜欄位] → 錯誤欄位由 API 拒絕並回傳 API 的句子，不會有部分修改；與改動前一樣。
- [Claude Code 對 `$ref` 的處理沒有官方文件] → `edit_schema` 的 `$ref` 只出現在工具回傳的內容裡，不在 `inputSchema` 裡；`batch` 的 `$ref` 改動前就在清單上。
- [上游改 `schema.rs` 或 `edit_apply`] → 新函式獨立，`method()`、`finish()`、`inline()` 不變；衝突面是 `input_schema` 的一個新增分支。
