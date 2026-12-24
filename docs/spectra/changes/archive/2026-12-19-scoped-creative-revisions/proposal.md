## Why

S4a 產生候選計畫、S4b 套用核准版，但「只改一個角色、其餘保留」的局部修改還沒有一個能拒絕過期或不一致請求的語義層。直接修改時間軸容易改錯對象，或讓未指定的內容悄悄變動。

## What Changes

- 新增唯讀 `revision-intents`：輸入父候選（發行身份與計畫）、單一 occurrence 實例、改項與保留項，輸出語義差異與受影響的依賴。
- 重複的要求必須得到空差異；過期、版本不符、同名歧義或衝突整批拒絕，絕不部分套用。
- 只重算受影響的部分；未指定或保留的內容不得改變。
- 不建立新時間軸，不核准，不發布。

## Non-goals

不改 S4b 的核准與身份、不改 M2 的求值或快取、不改 MCP／API 熱點、時間映射或幀格；不新增依賴；不猜未指定的改動；不把候選當已套用。

## Owns

- `revision-intents`

## References

- `edit-plans`、`alternate-edits`、`release-identities`、`creative-intents`。

## Capabilities

### New Capabilities

- `revision-intents`: 把局部修改要求轉成可反證的語義差異與保留範圍。

### Modified Capabilities

無。

## Impact

新增 `src/crates/concat-project/src/revision_intents.rs` 與 `revision_intents/tests.rs`；`src/crates/concat-project/src/lib.rs` 僅追加模組匯出。純 Rust、本機唯讀，無新依賴、無對外 API／MCP／專案格式異動。
