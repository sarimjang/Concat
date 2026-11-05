## 1. 量測與決定

- [x] 1.1 改動前的 `tools/list` 快照與每個工具的長度、`edit_apply` 的組成、重複子樹可以重跑重現；驗證：`dump_tools.py`、`measure.py` 在 docs/research/2026-11-06-mcp-tool-budget/ 重跑得到 measure.md 的數字（總長 187,808）
- [x] 1.2 (a)、(b)、(c)、(a)+(b) 四個方案各有量出的縮減後總長，決定與理由寫成 decision.md；驗證：`prototype.py tools-before.json` 的輸出與 decision.md 的比較表一致

## 2. 指令索引與按需查詢

- [x] 2.1 Requirement「edit_apply lists the edit commands as an index」：`edit_apply` 的 schema 是指令索引（每個 `op` 一行摘要、`additionalProperties: true`、不帶 `$defs`），舊的呼叫符合它；驗證：先失敗後通過的測試 `edit_apply_lists_every_command_by_name_and_still_takes_any`、`old_edit_apply_calls_fit_the_index_and_their_commands_schema`
- [x] 2.2 Requirement「edit_schema gives one command's full schema」：`edit_schema {op}` 回傳該指令的 schema，型別以 API 原樣放在 `$defs`，`batch` 指回索引，未知 `op` 以 `invalid` 拒絕且不碰 backend（每次呼叫重新產生 Schemas，見 design）；驗證：先失敗後通過的測試 `each_command_has_its_whole_schema_on_demand`、`edit_schema_gives_one_commands_fields_and_refuses_an_unknown_one`
- [x] 2.3 Requirement「No field description is lost from the tool surface」：整套詞彙的每個 property 名稱與說明在索引或某個 `edit_schema` 回傳裡找得到；驗證：先失敗後通過的測試 `no_name_or_description_of_the_whole_vocabulary_is_lost`，與 headless dump 上的 `coverage.py`（0 缺漏）
- [x] 2.4 `tools.rs` 只新增行，唯一例外是 `edit_apply` 的說明字串（design「tools.rs 只新增」）；驗證：`git diff 3b9ad246 -- src/crates/concat-mcp/src/tools.rs` 只有該行是 `-` 開頭的內容行

## 2b. 驗收後的修正

- [x] 2b.1 `edit_apply` 的頂層說明前兩句、`command` 說明的第一句指向 `edit_schema`，`command` 的說明不帶上游 Rust 內部註解；驗證：先失敗後通過的測試 `edit_apply_says_first_where_the_commands_fields_are`、`the_command_says_where_its_fields_are_and_not_how_rust_holds_it`
- [x] 2b.2 `command` 讀不成指令時，拒絕訊息保留原句並指向該指令的 `edit_schema`（`batch` 裡是失敗的那個），碼仍為 `invalid`；驗證：先失敗後通過的測試 `a_command_edit_apply_cannot_read_points_at_edit_schema`，與 headless 實際送出缺欄位、欄位名稱錯、型別錯的 `edit_apply`
- [x] 2b.3 `edit_schema` 對未知 `op` 列出全部 `op`；驗證：先失敗後通過的測試 `edit_schema_lists_every_command_for_an_unknown_one`
- [x] 2b.4 資訊流失的比對逐 op 進行；驗證：`no_name_or_description_of_the_whole_vocabulary_is_lost` 改為逐 op、`a_field_one_command_lost_is_caught_though_others_have_it`；`coverage.py` 逐 op 0 缺漏，刪掉 `setClipSpeed` 的 `clipId` 時 exit 1

## 3. 預算與文件

- [x] 3.1 Requirement「The tool list stays within a size budget」：`the_tool_list_fits_an_agents_context` 的上限調低為總長 150,000、每個工具 36,000，註解記下 2026-11-06 的量測；驗證：該測試在改動前失敗（187,808）、改動後通過
- [x] 3.2 headless `tools/list` 總長 ≤ 150,000（驗收後的修正後 131,383），改動前後每個工具的長度列在 measure.md；驗證：`dump_tools.py` 對本分支 quick 建置的 dump 與 `measure.py`
- [x] 3.3 docs/MCP.md 說明 `edit_schema` 與 `edit_apply` 的索引；驗證：內容審閱
- [x] 3.4 BOUNDARIES 只新增 b 表 `mcp-tool-surface` 與 c 表 `mcp-tool-budget` 兩列；驗證：`git diff main -- docs/spectra/BOUNDARIES.md` 只有兩行 `+`

## 4. 驗證

- [x] 4.1 舊格式的 `edit_apply` 呼叫在真機照樣成功；驗證：verify-concat 的 features/journeys/ 下全部 journey 以本分支 quick 建置 PASS
- [x] 4.2 全 workspace 測試綠燈；驗證：`cargo test --workspace -j 4`（暫存 HOME）所有 `test result:` 行 0 failed
