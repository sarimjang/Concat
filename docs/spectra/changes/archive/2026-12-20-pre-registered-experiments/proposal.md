## Why

沒有事先登記，發布後的數字只能做事後描述：很容易換了假設、改了開場或配樂，卻仍宣稱是同一場實驗。P0 也顯示多數平台欄位無法代表完播或留存，必須先寫清楚什麼能評、什麼不能。

## What Changes

- 新增唯讀 `experiment-plans`：登記假設、唯一變因、對照、成功／失敗條件、樣本、相同觀察窗與登記時間。
- 登記後若改動超過唯一變因（例如同時換開場與配樂），必須重新登記或改觀察，不得沿用。
- 不可得指標標「不可評估」，不以零代替；`views` 不當完播，lifetime 數字不回推觀察窗。
- 只有已登記且已分派的比較可用因果語氣；其餘只描述。
- 綁定發行身份與成品摘要；不同專案不得相比。

## Non-goals

不改 S5a 的身份、不改 S2／S3、不改 MCP／API 熱點、時間映射或幀格；不新增依賴；不連網、不操作帳號；不產生統計顯著性宣告；不把平台數字當觀眾理解。

## Owns

- `experiment-plans`

## References

- `release-identities`、`editing-strategies`、`social-diagnostics`。

## Capabilities

### New Capabilities

- `experiment-plans`: 可反證的事前登記與比較條件，並明確標示不可評估的指標。

### Modified Capabilities

無。

## Impact

新增 `src/crates/concat-project/src/experiment_plans.rs` 與 `experiment_plans/tests.rs`；`src/crates/concat-project/src/lib.rs` 僅追加模組匯出。純 Rust、本機唯讀，無新依賴、無對外 API／MCP／專案格式異動。
