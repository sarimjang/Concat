## Why

S5b 能匯入同口徑的成效，S7 能登記實驗，E9 能評專業品質，但還沒有一個能力把這些整理成「這一輪的檢討」：哪些樣本可比、差異是相關還是因果、什麼可以校準、何時可撤回。沒有它，策略只會憑印象改變。

## What Changes

- 新增唯讀 `outcome-reviews`：依帳號、平台、發布面、題材、長度、流量與觀察窗選可比樣本，列樣本量、缺失與預期／實際差異。
- 無事前預測不得補造；缺少有效實驗只報相關；少量或單支爆量只描述。
- 分列專業評估、平台成效與創作者偏好；高互動但操作缺失不得升級為專業規則；單次偏好需同意才保存。
- 校準結果是新候選版本，經確認才供下一輪 S3 參考，可撤回，不回寫本輪假設。
- 預測只有在後續保留樣本優於明示基準時才顯示。
- Threads 文字、圖片、單影片、混合輪播分群；未綁剪輯版本的資料不進影片策略校準；只有文字時輸出題材觀察並標影片證據不足。

## Non-goals

不改 S5b 匯入、S7 登記、E9 評價或 S3 策略本身；不改 MCP／API 熱點、時間映射或幀格；不新增依賴；不連網、不操作帳號；不把相關當因果，也不把高互動當專業品質。

## Owns

- `outcome-reviews`

## References

- `release-metrics`、`editing-profiles`；選用 `edit-experiments`、`format-evidence`、`editorial-reviews`。

## Capabilities

### New Capabilities

- `outcome-reviews`: 有可信度標示、可撤回的成效回顧與策略校準候選。

### Modified Capabilities

無。

## Impact

新增 `src/crates/concat-project/src/outcome_reviews.rs` 與 `outcome_reviews/tests.rs`；`src/crates/concat-project/src/lib.rs` 僅追加模組匯出。純 Rust、本機唯讀，無新依賴、無對外 API／MCP／專案格式異動。
