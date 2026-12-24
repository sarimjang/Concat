## Why

S2 能指出問題，S3 能比較策略，但兩者之間還缺一個可審閱的輸出：逐鏡分鏡、必要步驟、替代剪法與拒絕理由。沒有它，S4b 只能從散落的建議直接套用，代理人與人也無法先比較「原序」與「成果先行」。

## What Changes

- 新增唯讀 `edit-plans` 規劃器：輸入 S0 profile、S1 證據、S2 診斷、S3 比較，選用 RC1 配方與 E2 候選，輸出一份不含時間軸寫入的 `EditPlan`。
- 至少並列原序與成果先行兩案；逐鏡記錄 occurrence、來源與時間 span、焦點、動態引導、停留、轉場、證據引用、鎖定與來源。
- 每案列必要步驟、理由、替代剪法（含被否決者與無效果者）及拒絕理由。
- 無聲、授權、因果、眼動與缺證據一律拒絕或標未測，不以幾何或先後代推。
- 可把自選 Threads 貼文轉成分鏡，但逐段分開文字主張、素材證據與缺拍清單。

## Non-goals

不改 S2／S3 的規則或排序；不寫時間軸、不建立隔離版本、不預覽、不輸出、不跑 Q1；不選倍率或轉場實作；不新增 MCP 工具或 API 方法；不改時間映射或幀格；不新增依賴；不在 M0–M5 未交付時宣稱模組能力；不判斷觀眾理解、成效或美感。

## Owns

- `edit-plans`

## References

- `editing-strategies`、`social-diagnostics`、`video-evidence`、`editing-recipes`、`fine-cut-candidates`、`editing-rules`、`editing-profiles`。

## Capabilities

### New Capabilities

- `edit-plans`: 把已診斷、已選策略的證據整理成可比較、可拒絕、可審閱的唯讀分鏡與候選剪輯計畫。

### Modified Capabilities

無。

## Impact

新增 `src/crates/concat-project/src/edit_plans.rs` 與 `edit_plans/tests.rs`；`src/crates/concat-project/src/lib.rs` 僅追加模組匯出。純 Rust、本機唯讀，無新依賴、無對外 API／MCP／專案格式異動。
