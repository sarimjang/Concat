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

`Schemas::edit_index()` 取 `edit.apply` 方法的參數，把 `command` 換成索引物件：`op` 為 59 個指令名稱的 enum，`op` 的說明每行一個 `<op>: <第一句>`（取自 API 對該 variant 的完整說明，經 `first_sentence`）；`command` 的說明是本 server 自己的一句，第一句就指向 `edit_schema`（見「驗收後的修正」）；`additionalProperties: true`。索引不帶 `$defs`。選這個而不是 (a)：(a) 只省 2,158 bytes（原型），(b) 實測省 56,222。

### edit_schema 回傳單一指令的 schema，型別放在 $defs

`Schemas::command_fields(op)` 回傳該 variant（`op` 為 const），它引用的每個型別各一份放在 `$defs`，內容是 API 原樣（完整說明，型別自己的說明與欄位的說明並存）。不用 `inline()`：`inline()` 讓欄位說明蓋掉型別說明，會丟掉 21 段型別說明（例如 ClipPatch 的「A partial update to one clip.」），測試 `no_name_or_description_of_the_whole_vocabulary_is_lost` 抓到這點。`batch` 的 `$defs.Command` 是同一份索引物件（`properties` 相同），不是整套詞彙，所以 `edit_schema batch` 只有 8,246 bytes（第一版 8,466）。

### 每次 edit_schema 呼叫重新產生 Schemas

`run()` 拿不到 `Toolbox` 的 `Schemas`；改 `run()` 的簽名要改熱點檔的既有行。`edit_schema` 是少見的唯讀呼叫，所以在它的分支裡呼叫 `Schemas::generate()`。它不碰 backend（測試以會 panic 的 `Untouched` backend 呼叫證明）。

### tools.rs 只新增

`input_schema` 在既有的 `Action::Method { method, .. }` 分支前新增一個 `Action::Method { method: "edit.apply", .. } => schemas.edit_index()` 分支；`edit_apply` 的目錄項目、`run()` 對它的處理都不變。新增 `Action::EditSchema`、目錄最後的 `edit_schema` 項目、`input_schema` 與 `run()` 的分支、函式 `edit_schema`、測試樣本與 `every_sample_fits_its_schema_and_reads_as_its_request` 的 `continue` 分支（它沒有 Request 可建）。唯一的例外是 `edit_apply` 目錄項目的說明字串（tools.rs:347）：它是 `method(...)` 呼叫裡的字面值，要在開頭兩句提到 `edit_schema`，沒有只新增的做法。`git diff 3b9ad246 -- src/crates/concat-mcp/src/tools.rs` 只有這一行 `-`。

### 預算上限調低

總長上限 190,000 → 150,000，每個工具 72,000 → 36,000。實測 131,586 與最大工具 `clip_update` 27,756，各留 18,414 與 8,244 的餘裕。

## Implementation Contract

- 行為：`tools/list` 多一個 `edit_schema`（56 個工具）；`edit_apply` 的 `inputSchema.properties.command` 是索引；其他 54 個工具的項目逐 byte 不變。`edit_schema {op}` 回傳 `structuredContent` 為該指令的 JSON Schema。
- 介面：`edit_schema` 輸入 `{"op": <edit_apply 索引中的名稱>}`，`readOnlyHint` true、`idempotentHint` true、`destructiveHint` false。`Schemas::edit_index() -> Option<Value>`、`Schemas::command_fields(&str) -> Option<Value>`、`Schemas::edit_schema_input() -> Value`。
- 失敗：`op` 缺少或不是字串 → `invalid`「`op` names the edit command」；未知的 `op` → `invalid`「there is no edit command `<op>`: edit_apply's `command.op` is one of `addMedia`, …」，列出全部 59 個。`edit_apply` 拒絕的呼叫與改動前相同；`command` 讀不成指令時，訊息是原本的句子加上「; call edit_schema {"op":"<op>"} for its fields」（`batch` 裡是最內層讀不成的那個指令；沒有 `op` 或 `op` 不存在時用通用寫法），碼仍是 `invalid`；`path` 等 `command` 以外的錯誤不加。
- 驗收：`cargo test -p concat-mcp` 的新測試（schema.rs 的五個、tools.rs 的五個）與調低後的預算測試；`coverage.py` 逐 op 0 缺漏、改壞一個 op 時失敗；headless dump 總長 ≤ 150,000；verify-concat 全部 journey PASS。
- 範圍：只改 src/crates/concat-mcp、docs/MCP.md、BOUNDARIES 新增兩列、本 change 與 research 目錄。

## Risks / Trade-offs

- [第一次用某指令多一次往返] → typed 工具的 schema 仍完整列在清單上；`edit_apply` 與 `command` 的說明都指向 `edit_schema`。
- [Agent 不查就猜欄位] → 錯誤欄位由 API 拒絕，不會有部分修改；拒絕訊息指向該指令的 `edit_schema`。
- [Claude Code 對 `$ref` 的處理沒有官方文件] → `edit_schema` 的 `$ref` 只出現在工具回傳的內容裡，不在 `inputSchema` 裡；`batch` 的 `$ref` 改動前就在清單上。
- [上游改 `schema.rs` 或 `edit_apply`] → 新函式獨立，`method()`、`finish()`、`inline()` 不變；衝突面是 `input_schema` 的一個新增分支。

## 驗收後的修正（2026-11-06）

獨立驗收判 FAIL：`edit_apply` 的頂層說明沒提 `edit_schema`；欄位錯誤的拒絕訊息不指向它；未知的 `op` 不列出名稱；`coverage.py` 把所有結果放進同一個池子比對；`command` 的說明開頭是 Rust doc 的內部註解。

- 頂層說明：第二句改為「Commands are listed by `op` and one sentence only: edit_schema {"op": "<op>"} gives a command's fields.」。這是 tools.rs 唯一改到的既有行（見「tools.rs 只新增」）。
- 拒絕訊息：`run()` 在既有的 `Action::Method { method, reply }` 分支前新增 `Action::Method { method: "edit.apply", reply }` 分支，與 `input_schema` 的做法相同，`request()` 與既有分支不動。只有 `edit_apply` 加指引，typed 工具（`clip_speed` 等）的訊息不變，因為它們的 schema 本來就完整列出。找出失敗的指令的方法是把 `command` 單獨再讀一次，`batch` 就逐一讀內層的指令，取第一個讀不成的；成本只在錯誤路徑上。`op` 是否存在要用 `Schemas::generate()` 判斷，理由同「每次 edit_schema 呼叫重新產生 Schemas」。
- 未知 `op`：`edit_schema` 的錯誤訊息列出全部 `op`（`Schemas::ops()` 改為 `pub(crate)`）。這是本 change 自己新增的函式，不算熱點檔的既有行。
- `command` 的說明：原本是 API 對 `Request::EditApply` 欄位（concat-api message.rs:133，「Boxed because a command is the largest thing a request carries」）與 `Command` 型別的 doc 註解，講 Rust 怎麼存與 `apply` 在哪裡，agent 用不到。改在 concat-mcp 的 `Schemas::index()` 寫自己的一句，上游的 doc 註解不動。原文裡對 agent 有用的部分是「tagged `op` plus camelCase fields」與「notes state the contract」，新句子保留了這兩點。代價是上游改寫這兩段時不會出現在清單上；這兩段因此從資訊流失的比對中豁免（spec 寫明），其他說明照樣逐 op 比對。`edit_apply` 由 9,155 降到 8,952 bytes，總長 131,383。
- 資訊流失的比對改成逐 op：Rust 測試 `no_name_or_description_of_the_whole_vocabulary_is_lost` 與 `coverage.py` 都改成拿每個 `Command` 變體比同名 `op` 的 `edit_schema` 結果，沿 property 路徑比對名稱、type、required 與說明。新測試 `a_field_one_command_lost_is_caught_though_others_have_it` 刪掉 `setClipSpeed` 的 `clipId`（另有 22 個指令有同名欄位），證明比對抓得到；同樣的改壞資料給舊的混池 `coverage.py` 時沒有抓到（measure.md）。

## Known issues

- `tools.rs` 的 `effects_list` 測試有一行（`assert_eq!(properties["query"]["type"], …)`）在 3b9ad246 就不符合 `cargo fmt`；本 change 不動它，`cargo fmt --check` 會報這一行。
