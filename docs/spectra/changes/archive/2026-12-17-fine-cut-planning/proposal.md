## Why

RC1 會驗證指定倍率，卻不比較剪點和節省時間。相同長度的安靜畫面，可能是等待、輸入、閱讀或唯一結果。E2 要提出可查證的細剪候選，避免以音量或分類直接決定剪除。

## What Changes

- 在同版、同一段原速影片上，從觀測窗口與兩側證據定位界線。比較原速、局部變速、縮短和刪除，保留選擇與否決理由、來源、預估節省時間。重疊不疊速。
- 比較重錄詞句、檢查詞尾與呼吸，標示跳剪、聲音先入或延續與淡化的限制。不能證實就保留。

## Owns

- `fine-cut-candidates`

## References

- `editing-rules`、`video-evidence`、`time-mapping`、`clip-timing`、`editing-profiles`、`editing-recipes`。只讀取既有輸出。

## Non-goals

不推定剪輯授權，不撰寫或執行命令，不改專案、幀格、引擎或配方。不讀私人影音、不做語音辨識、語意模型或偏好訓練；不把分類當成獨立驗收答案。不解凍 M0–M5。

## Capabilities

### New Capabilities

- `fine-cut-candidates`: 對照同版證據與剪點兩側，提出保守的原速、變速及接點審閱選項。

### Modified Capabilities

無。

## Impact

新增 src/crates/concat-project/src/fine_cut.rs 及 src/crates/concat-project/src/fine_cut/tests.rs，由 src/crates/concat-project/src/lib.rs 匯出。純 Rust，無新依賴、外部 API、MCP、序列化或輸出變更。
