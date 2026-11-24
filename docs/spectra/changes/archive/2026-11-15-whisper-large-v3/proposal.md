## Why

使用者已有可用的 GGML Large v3，卻因 Concat 的允許清單不能選用。暫存測試已用專案建置的 whisper.cpp 1.8.3 解碼兩分鐘音訊，但尚未驗證 Rust Transcriber 的完整流程；需要正式註冊並補上隔離測試，而不是冒用 Turbo 的模型名稱。

## What Changes

- 在 small 與 large-v3-turbo-q8_0 之間加入多語模型 large-v3，保留 Turbo 的表尾位置與 API 預設。
- 經現有模型狀態、供應檔案、摘要校驗與載入流程支援 Large v3，不改模型路徑解析規則。
- 加入不連網的清單與拒絕測試，以及顯式使用暫存資料根的真實轉錄測試，輸出既有 Segment 信心值供檢查。
- 本次 user 已同意略過上游同步，依現有版本製作；無 commit 或 push 授權。

## Owns

- transcription：僅模型清單與 Large v3 註冊。

## References

無其他 capability。

## Non-goals

不改 Turbo 預設；不做通用模型匯入或搜尋；不修改 Memo 與真實 Concat 資料；不增加公開 API 信心值；不設定字幕警示門檻；不把自動字幕當正確逐字稿。不下載模型或進行未授權對外查詢。

## Capabilities

### New Capabilities

無。

### Modified Capabilities

- `transcription`：模型清單增加 large-v3，描述安裝與正式轉錄契約。

## Impact

- src/crates/concat-speech/src/transcribe.rs：模型資料與測試、隔離轉錄診斷。
- src/crates/concat-api/src/transcription.rs：測試用模型表與拒絕訊息預期；預設常數不變。
- src/crates/concat/src/transcription.rs：主程式真實模型表清單測試同步為八項（全工作區測試發現的既有預期值）。
- src/crates/concat/src/panes/settings.rs：既有 starts_with("large") 已給五顆星，僅補 Large v3 測試案例，不重構。
- docs/spectra/BOUNDARIES.md：登記 owner 與本次同步例外。
- 未引入新依賴；不將模型、錄音或個人路徑寫入正式程式。
