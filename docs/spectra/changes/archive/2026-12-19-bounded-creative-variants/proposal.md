## Why

一次要比較多組素材、風格、尺寸與時長時，逐一在代理迴圈裡產生候選既慢又容易超額；若先做再檢查，會浪費大量工作。還沒有一個能力先查乘積與配額、產生穩定身份、只做分層代表預覽並明列例外。

## What Changes

- 新增唯讀 `variant-sets`：一次提交素材角色集合、樣式軸、播放尺寸、時長與預算。
- 先檢查乘積與配額；溢位、超額或全批撤權時不得啟動任何工作。
- 候選有穩定身份：固定種子下重排輸入仍可逐一對照；缺一角色只隔離受影響候選。
- 依風格與尺寸分層選代表預覽，另列異常與未覆蓋組；一個預覽不代表其餘已驗證。
- 重用 RV1 的差異與 M2 的合法快取；只產生候選與預覽請求，不提交專案、不啟外部服務、不批次輸出。
- 單代理可用，不依賴 M5。

## Non-goals

不改 M2 的求值或快取規則、不改 S4b 的核准、不改 MCP／API 熱點、時間映射或幀格；不新增依賴；不輸出成品；不操作帳號；不宣稱所有候選都已驗證。

## Owns

- `variant-sets`

## References

- `design-constraints`、`revision-intents`、`composition-evaluation`（M2 合法快取）、`alternate-edits`。

## Capabilities

### New Capabilities

- `variant-sets`: 在有界預算內產生可對照的候選集合與分層代表預覽。

### Modified Capabilities

無。

## Impact

新增 `src/crates/concat-project/src/variant_sets.rs` 與 `variant_sets/tests.rs`；`src/crates/concat-project/src/lib.rs` 僅追加模組匯出。純 Rust、本機唯讀，無新依賴、無對外 API／MCP／專案格式異動。
