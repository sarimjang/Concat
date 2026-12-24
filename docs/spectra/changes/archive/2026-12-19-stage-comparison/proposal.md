## Why

現在有 S4b 的多個版本、Q1 的技術報告與 E9 的專業評價，但沒有一個能力把它們放在一起比較而不壓成單一分數。版本一多，容易把「比較好看」與「技術通過」「成本較低」混為一談，或把不相關的兩個專案拿來比。

## What Changes

- 新增唯讀 `edit-stage-comparisons`：以發行身份與成品摘要識別各階段，輸出四份分開的報告：盲評偏好、技術（Q1）、成本（實測時間／空間）、失敗。
- 差異只有在有因果證據時才歸因；否則標為觀察到的相關。
- 同成品摘要不得產生偏好；不同專案或未驗證成品拒絕；不合併成單一分數。
- 保留每個階段的報告，不標任何階段可發布。

## Non-goals

不改 Q1 的門檻或規則、不改 E9 的判定、不改 S4b 的核准、不重算舊報告、不改 MCP／API 熱點、時間映射或幀格；不新增依賴；不發布。

## Owns

- `edit-stage-comparisons`

## References

- `alternate-edits`、`render-diagnostics`、`editorial-reviews`、`fine-cut-candidates`、`release-identities`。

## Capabilities

### New Capabilities

- `edit-stage-comparisons`: 在多個已識別階段之間並列品質、成本與失敗，而不把它們混成單一分數。

### Modified Capabilities

無。

## Impact

新增 `src/crates/concat-project/src/stage_comparisons.rs` 與 `stage_comparisons/tests.rs`；`src/crates/concat-project/src/lib.rs` 僅追加模組匯出。純 Rust、本機唯讀，無新依賴、無對外 API／MCP／專案格式異動。
