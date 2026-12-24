## Why

S4a 只產生候選計畫。要把其中一版真正套用並輸出，必須先有可撤銷的隔離版本、明確核准與驗片；否則失敗的剪輯可能冒充成品，或把候選當成授權。

## What Changes

- 新增 `alternate-edits`：接受 S4a `PlanSet`、S5a 身份、RC1 配方與 S1 證據，在隔離版本以既有命令套用，預覽後才輸出。
- 只輸出一版已核准且身份完整的版本；過期、版本不合、撤權或把候選當授權一律拒絕。
- 接 Q1 `Report`：`Blocked`、`Failed`、`Unchecked` 都阻擋，不改門檻。
- 保存 Before、Accepted 與每次 Failed；被否決的替代方案不得升為接受版。
- 撤銷使用既有 Editor undo，原版不變。

## Non-goals

不改 Q1 規則或門檻；不發布、不上傳、不操作帳號；不改 MCP／API 熱點、時間映射或幀格；不新增依賴；不支援 GUI 即時提交任意命令；不重算 Q1；不判斷觀眾理解或成效。

## Owns

- `alternate-edits`

## References

- `edit-plans`、`release-identities`、`render-diagnostics`、`editing-recipes`、`fine-cut-candidates`、`project-ownership`。

## Capabilities

### New Capabilities

- `alternate-edits`: 把已核准的候選計畫在隔離版本中套用、驗片並登記為可撤銷的成品。

### Modified Capabilities

無。

## Impact

新增 `src/crates/concat-project/src/alternate_edits.rs` 與 `alternate_edits/tests.rs`；`src/crates/concat-project/src/lib.rs` 僅追加模組匯出。無新依賴、無對外 API／MCP／專案格式異動。
