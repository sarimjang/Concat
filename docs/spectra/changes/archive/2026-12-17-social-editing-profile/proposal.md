## Why

對同一支教學片，理解、留存與分享是不同目標。若只保存節奏旗標與分享數，後續無法分辨創作者限制、適用的公開規定和待驗假設，也無法知道分享零次是否為真實觀測。

## What Changes

- 建立單片 `editingProfile`，保留平台、發布面、定義版本、受眾和目標；分開本次風格、禁改、必留、專業規則和個人偏好。
- 判斷所附公開規定的適用性及 Threads 指標是否有依據。明示意圖不互相改寫，不會把單次手改推定為長期偏好。未驗證或缺值不補零。

## Owns

- `editing-profiles`

## References

- 無（BOUNDARIES §c 的 S0 列 References 為 —）。
- 唯讀權威：家族 README §S0、`editing-expertise.md`、`capability-internalization.md`；僅供脈絡，不代表本 change 擁有其能力。

## Non-goals

- 不接帳號、不查 Threads 或其他平台資料，也不產生平台指標。
- 不做 NLP 或意圖推斷；不保存長期偏好（H1 未建立）。
- 不改專案檔案格式，不加入序列化，不新增 API 指令或 MCP 工具。
- 不實作 S1、S2、S3、S4a、S4b、S5a、S5b、S6 或 RV1。
- 不改 `sound-layers`、M 系列快照、時間映射或遮罩語意。
- 不新增 crate 依賴，不改 `Cargo.lock`。

## Capabilities

### New Capabilities

- `editing-profiles`: 有範圍的本次創作要求、平台規定與指標資格；未知與真零分開。

### Modified Capabilities

（無。）

## Impact

- 新增 `src/crates/concat-project/src/editing_profile.rs`。
- `src/crates/concat-project/src/lib.rs` 只加一行模組註冊。
- 無依賴、API、MCP、檔案格式或資料庫影響。
