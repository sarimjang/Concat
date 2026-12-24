## Why

AK-Threads-Booster 的歷史資料有預填零、沿用舊值與缺少來源時間的情況。若直接把這些數字當觀測，會把「沒抓到」誤成「真的是 0」，也無法區分同一貼文在不同時間的變化。P0 已列出哪些欄位可信、哪些不可得。

## What Changes

- 新增唯讀 `metric-history`：把 AK 匯出的每筆數字標為 Observed、Carried 或 Missing，附來源與擷取時間。
- 缺值不補零；只有平台明確回報 0 才是真零。
- 同一貼文、同一指標、同一窗口的後續擷取形成校正歷史，不覆寫舊值。
- 舊格式欄位依文件對應；未知欄位保留。
- 身份以帳號＋貼文 id，不以檔名或時間。

## Non-goals

不改 AK 原始檔、不改 S5a 身份、不改 S7 登記、不改 MCP／API 熱點、時間映射或幀格；不新增依賴；不連網、不操作帳號；不判斷成效或因果。

## Owns

- `metric-history`

## References

- `release-identities`、`experiment-plans`。

## Capabilities

### New Capabilities

- `metric-history`: 可追溯、可校正、缺值誠實的歷史指標。

### Modified Capabilities

無。

## Impact

新增 `src/crates/concat-project/src/metric_history.rs` 與 `metric_history/tests.rs`；`src/crates/concat-project/src/lib.rs` 僅追加模組匯出。純 Rust、本機唯讀，無新依賴、無對外 API／MCP／專案格式異動。
