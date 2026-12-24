## Why

S1 目前給的是每一幀的介面框與文字引用；下游無法可靠回答「這是同一個按鈕嗎」「它何時可見」「兩個同名按鈕是哪一個」。沒有穩定身份與可見區間，構圖、焦點與批次修改只能靠猜。

## What Changes

- 新增唯讀 `ui-targets`：把 S1 的介面觀測整理成具穩定鍵的目標，含半開可見區間、信心與證據。
- 同名多目標不得默選第一筆；文字改變但外形相同、遮擋、離開畫面等情況明列 Conflict 或 Missing。
- 未授權目標不洩漏；不以檔名、位置或單一 OCR 字串當身份。
- 只輸出目標與區間，不追蹤像素、不構圖、不寫時間軸。

## Non-goals

不做 OCR 或新模型；不改 S1 的觀測規則；不做遮罩追蹤、鏡頭規劃或構圖；不改 MCP／API 熱點、時間映射或幀格；不新增依賴；不判定授權或隱私。

## Owns

- `ui-targets`

## References

- `video-evidence`、`time-mapping`；選用 `mask-tracking`、`ocr-redaction`。

## Capabilities

### New Capabilities

- `ui-targets`: 從既有介面觀測建立穩定、可反證的目標身份與可見區間。

### Modified Capabilities

無。

## Impact

新增 `src/crates/concat-project/src/ui_targets.rs` 與 `ui_targets/tests.rs`；`src/crates/concat-project/src/lib.rs` 僅追加模組匯出。純 Rust、本機唯讀，無新依賴、無對外 API／MCP／專案格式異動。
