## Why

S5a 能識別發行身份、S7 能登記實驗、P9 能保存可追溯的歷史指標，但還沒有能力把授權的本機報表匯入成同口徑的快照，並在觀察窗內評估。不同分母、自然與付費流量、24 小時與 7 天若混在一起，會得到看似精確卻是錯的結論。

## What Changes

- 新增唯讀 `release-metrics`：匯入經授權的本機報表，以發行身份、`metricWindow` 與取樣時間去重；修訂保留舊快照與來源。
- 不同分母、自然與付費、不同窗口不得混算；只有全片指標時不得推斷逐秒流失。
- 未提供的分享數、完播率、留存曲線記為未知，不補零。
- 支援移除帳號資料與衍生樣本。
- 選用 P9／P4 時處理 AK 預填零、API 空回應與重複觀察；同窗衝突保留來源待核對。
- 未綁成品的歷史貼文只能供選題，不算剪輯成效。

## Non-goals

不改 S5a 身份、不改 S7 登記、不改 P9 歷史語義、不改 MCP／API 熱點、時間映射或幀格；不新增依賴；不連網、不操作帳號；不判斷因果或觀眾理解。

## Owns

- `release-metrics`

## References

- `release-identities`、`editing-profiles`；選用 `ak-import`、`threads-observations`。

## Capabilities

### New Capabilities

- `release-metrics`: 同口徑、可追溯、可移除的發行成效快照與觀察窗。

### Modified Capabilities

無。

## Impact

新增 `src/crates/concat-project/src/release_metrics.rs` 與 `release_metrics/tests.rs`；`src/crates/concat-project/src/lib.rs` 僅追加模組匯出。純 Rust、本機唯讀，無新依賴、無對外 API／MCP／專案格式異動。
