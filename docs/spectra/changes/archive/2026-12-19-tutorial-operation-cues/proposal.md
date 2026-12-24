## Why

教學影片的重點是「他按了哪裡、畫面怎麼變」。S1 能記錄可見操作與區間，S3 能比較策略，但沒有能力把操作事件轉成字幕、焦點、推近與停留的提示；若直接從動作或畫面變化解釋，容易把先後當因果、把游標位置當理解。

## What Changes

- 新增唯讀 `operation-cues`：從 S1 已觀測的操作事件產生提示候選（操作前後的焦點、短暫強調、說明文字時機、停留與返回）。
- 每項提示記錄來源 span、操作類型、時間、焦點目標、強度、停止條件與靜態替代。
- 授權案例先讓人讀清請求，再指向選項，最後短暫強調外框並停住；不得催促或暗示應同意。
- 無觀測、遮擋、跨 occurrence、無聲操作或缺少必要步驟時拒絕，不以幾何或先後代推。
- 只輸出候選，不寫時間軸、不渲染。

## Non-goals

不改 S1 的觀測規則或 S3 的策略；不做 OCR 或新模型；不改 MCP／API 熱點、時間映射或幀格；不新增依賴；不判斷觀眾理解或成效。

## Owns

- `operation-cues`

## References

- `video-evidence`、`editing-strategies`、`social-diagnostics`、`edit-plans`。

## Capabilities

### New Capabilities

- `operation-cues`: 把已觀測的操作事件轉成可審閱、可拒絕的教學提示候選。

### Modified Capabilities

無。

## Impact

新增 `src/crates/concat-project/src/operation_cues.rs` 與 `operation_cues/tests.rs`；`src/crates/concat-project/src/lib.rs` 僅追加模組匯出。純 Rust、本機唯讀，無新依賴、無對外 API／MCP／專案格式異動。
