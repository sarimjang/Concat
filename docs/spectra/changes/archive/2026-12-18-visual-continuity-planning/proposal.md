## Why

兩個相鄰鏡頭可以硬切、可以形似、也可以重新對位；目前沒有能力把前後授權窗的形狀、位置、方向、尺度與色彩放在一起比較，並如實標示缺測與反例。CL1 已提供有版本的概念，S1 提供觀測。

## What Changes

- 新增唯讀 `continuity-candidates`：比較前後兩個已授權、已定位窗口的視覺連續性，輸出各維證據、缺測、反例、原切點與替代切點。
- 可附經確認的概念關係（例如 match cut），但不得由幾何代推眼動、因果或觀眾理解。
- 每個候選標示成本上限；不直接套用轉場、不改剪點。

## Non-goals

不改 E2 的語音邊界或 veto；不決定敘事；不重做 S3 策略；不生成影片、不渲染、不寫時間軸；不改 MCP／API 熱點、時間映射或幀格；不新增依賴。

## Owns

- `continuity-candidates`

## References

- `creative-intents`、`video-evidence`、`time-mapping`、`clip-mask`。

## Capabilities

### New Capabilities

- `continuity-candidates`: 在授權且已定位的前後窗口中提出可反證的視覺連續候選。

### Modified Capabilities

無。

## Impact

新增 `src/crates/concat-project/src/continuity_candidates.rs` 與 `continuity_candidates/tests.rs`；`src/crates/concat-project/src/lib.rs` 僅追加模組匯出。純 Rust、本機唯讀，無新依賴、無對外 API／MCP／專案格式異動。
