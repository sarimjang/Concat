# 決定：edit_apply 改為指令索引，加 edit_schema 按需查詢（2026-11-06，concat-egy.16）

## 結論

選 (b)。`edit_apply` 的 schema 只列 59 個指令的 `op` 與一句摘要，指令的欄位由新的唯讀工具 `edit_schema {op}` 回傳。實測 `tools/list` 由 187,808 降到 131,586 bytes（約 53,700 降到 37,600 token，估計值），比目標 150,000 少 18,414；驗收後的修正再降到 131,383。`the_tool_list_fits_an_agents_context` 的上限由 190,000 / 72,000 調低到 150,000 / 36,000。數字與重現方式見 `measure.md`。

## 選擇標準

1. Agent 能取得的資訊不能變少：每個欄位的說明都要在某處拿得到。
2. 縮減後 ≤ 150,000，給 `media-frames-api`（6.1）和之後至少 2 個新工具留空間。
3. 改動少，不改上游的程式碼結構；`tools.rs` 只新增（BOUNDARIES e5）。
4. 舊的 `edit_apply` 呼叫照樣能用；不移除、不合併工具。

## 方案比較

| 方案 | 縮減後總長 | 對 agent 的影響 | 資訊 | 和上游衝突的風險 |
| --- | ---: | --- | --- | --- |
| (a) 每個工具內 `$defs` + `$ref` | 185,650 | 無多餘往返 | 不變 | 低（只改 `schema.rs`），但達不到目標 |
| (b) `edit_apply` 索引 + `edit_schema` | 131,586（實測） | 第一次用某個指令前多一次唯讀呼叫；常用的 typed 工具不受影響 | 變多：`edit_schema` 給完整說明，原本只有第一句 | 低：`schema.rs` 新增三個函式；`tools.rs` 只新增 |
| (c) 在 (b) 之上 `clip_update` 改查 `edit_schema` | 104,736（原型） | 最常用的編輯工具每次都要先查，猜錯欄位的機會變高 | 不變 | 中：要改 `clip_update` 既有的 schema 產生方式 |
| 把 `clip_update` 併進 `edit_apply` | — | 既有的使用者 allow-list 與指示失效 | — | 破壞相容（`tools.rs` 開頭：工具只增不改名），排除 |

## 為什麼不是 (a)

- 量測顯示 `edit_apply` 沒有重複展開：它早就用 `$defs` 把每個型別放一次（`schema.rs` 的 `SHARED`）。它大，是因為一次帶著整套 59 個指令。
- 跨工具的重複（`TextStyle` 在 `clip_update`、`title_add`、`captions_add` 各一份）無法用 `$ref` 消除：每個工具的 `inputSchema` 是獨立文件，`$ref` 只能指向同一份 schema 內的 `$defs`。
- 支援度不是阻礙。Anthropic API 的 tool `input_schema` 是 JSON Schema（<https://platform.claude.com/docs/en/agents-and-tools/tool-use/define-tools）；structured> outputs / strict tool use 的限制清單把 `$ref`、`$defs`、`definitions` 列為支援，只排除外部 `$ref`（<https://platform.claude.com/docs/en/build-with-claude/structured-outputs> ，JSON Schema limitations）。更直接的證據是這個 repo 自己：改動前的 `edit_apply` 就帶著 `"$ref": "#/$defs/Command"`（`schema.rs` 的 `SHARED` 與測試 `a_batch_keeps_the_one_reference_it_must_and_carries_its_definition`），使用者每天從 Claude Code 經 MCP 使用它。Claude Code 本身對 `$ref` 的處理沒有查到官方文件，標記為 [UNVERIFIED]；本決定不依賴它，因為 (a) 只省 1.1%，不論支援與否都不會選。

## 為什麼是 (b)

- 省下的 56,222 bytes 幾乎全來自一處（`edit_apply` 由 67,046 降到 9,155），其他 54 個工具一個 byte 都沒變。
- 資訊沒有變少，反而變多：`edit_schema` 回傳 API 的完整說明與型別本身的說明，改動前 `edit_apply` 只有截成第一句的版本。`coverage.py` 與 Rust 測試證明舊的每個 property 名稱與說明都找得到（0 缺漏）。
- 舊呼叫不受影響：server 從來不依 schema 驗證輸入，而是把參數反序列化成 `concat_api::Request`，由 API 拒絕錯誤欄位。索引的 `command` 設 `additionalProperties: true`，舊呼叫也符合清單上的 schema。
- 代價：agent 第一次用某個不熟的指令前多一次唯讀往返。常見的編輯都有 typed 工具（`clip_update`、`clip_trim`、`title_add` 等），schema 仍完整列在清單上；`edit_apply` 本來就是「其他所有編輯」的出口。拒絕訊息與改動前相同，都是 API 的句子。

## 為什麼不是 (c)

`clip_update` 是 agent 最常用的編輯工具之一，`patch` 有 20 多個欄位，各有範圍與 null 的語意。把它們移出清單會讓最常見的編輯也要先查，而 (b) 已經達到目標，不需要這 26 KB。之後若清單再逼近上限，(c) 是下一個候選。

## 被拒絕的做法

- 刪減或縮短說明：上游實測只省 7%，且丟掉 agent 需要的資訊（`schema.rs` 測試註解）。
- 出錯時在回應附上該指令的整份 schema：一個 `updateClip` 就有 27 KB，錯一次就塞進 context。驗收後改成只附一句指引（`call edit_schema {"op":"<op>"} for its fields`），以 `run()` 新增的 `edit.apply` 分支做到，既有的錯誤路徑不變（design「驗收後的修正」）。

## 給使用者的預設

- 每個工具的上限一併由 72,000 調低到 36,000（目前最大的是 `clip_update` 27,756）。理由：`edit_apply` 縮小後，72,000 已失去預警作用。若某個型別成長使 `clip_update` 超過，測試會先失敗，屆時再評估 (c)。
