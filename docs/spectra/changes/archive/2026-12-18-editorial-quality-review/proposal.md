## Why

Q1 只檢查輸出是否技術正確，S2 找的是具體問題，S3 比較策略；還沒有一個能力回答「這版剪輯作為專業作品好不好、好在哪裡、哪個證據支持」，也沒有區分技術通過與專業通過。

## What Changes

- 新增唯讀 `editorial-reviews`：對已授權的剪輯計畫或輸出，逐項審查節奏、可讀性、連續性、重點、聲音與可存取性。
- 每一項判定都引用 S1 觀測、S2 診斷、S3 比較、E0 規則或 Q1 報告，分開「技術通過」「專業判定」「個人偏好」。
- 明列反例、未測與不可由本機判斷的項目，不自我核准，也不改任何門檻。

## Non-goals

不改 Q1 的技術門檻或規則；不重新渲染；不套用剪輯；不改 MCP／API 熱點、時間映射或幀格；不新增依賴；不判斷市場成效、觀眾理解或創作者偏好為事實。

## Owns

- `editorial-reviews`

## References

- `editing-strategies`、`social-diagnostics`、`video-evidence`、`editing-rules`、`render-diagnostics`。

## Capabilities

### New Capabilities

- `editorial-reviews`: 以可追溯的證據評估剪輯的專業品質，並嚴格區分技術、專業與偏好。

### Modified Capabilities

無。

## Impact

新增 `src/crates/concat-project/src/editorial_reviews.rs` 與 `editorial_reviews/tests.rs`；`src/crates/concat-project/src/lib.rs` 僅追加模組匯出。純 Rust、本機唯讀，無新依賴、無對外 API／MCP／專案格式異動。
