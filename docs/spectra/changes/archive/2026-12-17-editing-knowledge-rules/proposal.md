## Why

教學錄影的無聲等待、輸入動作與唯一結果都可能很安靜。剪輯者需要能重播判斷理由、撤回不適用經驗的規則，而不是每支影片重新寫例外。

## What Changes

- 在本機以指定版本查詢 `editingRule` 的來源、適用與禁止條件、反例、證據級別及選用配方引用。
- 將隱私和內容完整性設為不可被經驗覆蓋的限制。對每項建議回報採納、保留或拒絕原因，未辨明的停頓不提加速。
- 分開既有版本重播與新提案；撤回後不再為新提案提供失效規則。

## Owns

- `editing-rules`

## References

無其他 capability 前置。此為 concat-31r.37，依本輪 B 的本機基線實作。

## Non-goals

不選最終風格、不推定長期偏好、不驗證外部來源、不做訊號偵測或配方展開，不執行剪輯、存檔、發布或自動修復。

## Capabilities

### New Capabilities

- `editing-rules`: 具來源、版本、反例和撤回語意的離線剪輯建議與衝突說明。

### Modified Capabilities

無。

## Impact

新增 src/crates/concat-project/src/editing_rules.rs 並由 src/crates/concat-project/src/lib.rs 匯出。只新增 Rust 程式庫介面，不改專案文件、依賴、命令、MCP 或任何預覽及輸出行為。
