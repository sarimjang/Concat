## Why

選題常來自貼文文字，但剪輯只能依據影片實際拍到的內容。現在沒有能力把「貼文怎麼說」「影片拍到什麼」「平台數字多少」分開，容易把一句宣稱當成實測，或把高互動當成觀眾留存。

## What Changes

- 新增唯讀 `evidence-splits`：把輸入逐項標為文字主張、影片觀測或平台統計，永不互換。
- 文字只支持題材與敘事；不得推視覺節奏、留存或受眾偏好。
- 沒有影片證據的主張列為缺拍；缺一聲道只讓覆蓋不完整，不抹掉其他已證實的觀測。
- 每項附來源（貼文 id、span occurrence、統計欄位）與版本。
- 只輸出分流結果，不剪輯、不發布。

## Non-goals

不改 S1 的觀測規則、不改 S3 的策略、不改 S2 的診斷、不改 E8 的分析；不改 MCP／API 熱點、時間映射或幀格；不新增依賴；不操作帳號；不把平台數字當因果。

## Owns

- `evidence-splits`

## References

- `video-evidence`、`editing-strategies`、`social-diagnostics`、`reference-style-profiles`。

## Capabilities

### New Capabilities

- `evidence-splits`: 把文字、影片與平台資料分流並標示缺拍的可反證結果。

### Modified Capabilities

無。

## Impact

新增 `src/crates/concat-project/src/evidence_splits.rs` 與 `evidence_splits/tests.rs`；`src/crates/concat-project/src/lib.rs` 僅追加模組匯出。純 Rust、本機唯讀，無新依賴、無對外 API／MCP／專案格式異動。
