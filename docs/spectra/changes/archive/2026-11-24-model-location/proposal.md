## Why

目前語音模型固定放在 Concat 的資料目錄，無法沿用使用者集中管理的模型位置，容易重複下載大型檔案。使用者要求可選資料夾，並唯讀使用 Hugging Face 快取中已驗證的 whisper.cpp 模型。

## What Changes

- 設定頁可分別選擇或重設轉錄與語音生成模型資料夾；未設定時保持既有預設。
- GUI 與 headless 讀取相同的模型位置設定，不改其他 AppDirs 資料、錄音或複製聲音的資料位置。
- 優先使用所選模型目錄，否則尋找 Hugging Face 的 whisper.cpp GGML 快取；檔案大小及 SHA-256 符合已知模型後直接借用，不複製。
- 模型狀態標示來源；不允許刪除或覆寫借用的 HF 模型。
- 設定損壞、指定資料夾不可用或儲存失敗時明確回報，不偷偷回預設位置下載。
- 避免在 UI 執行大型摘要檢查；路徑切換須保持執行中工作與已載入模型的一致性，具體操作時機於 design 定義。

## Owns

model-location：語音模型的路徑設定、解析與唯讀快取借用。

## References

transcription：沿用已知模型清單、供應／下載與載入契約，公開 RPC 格式保持不變。

## Non-goals

不轉換 PyTorch、MLX、ONNX 等格式；不增加 Qwen3-TTS 或其他引擎；不寫入 Hugging Face 快取；不自動搬移或刪除舊模型；不修改 transcription API 的公開行為；不改其他模型、錄音或使用者素材位置。實作測試只用 scratch，不掃描真實快取、不下載模型、不呼叫外部服務。上游同步依本輪授權略過，不 commit／push。

## Capabilities

### New Capabilities

- `model-location`：設定語音模型位置，跨 GUI/headless 一致解析，安全唯讀借用 Hugging Face 的已驗證模型。

### Modified Capabilities

無；transcription 僅 reference。

## Impact

- src/crates/concat-speech/src/locations.rs：新增共用設定與模型位置解析，不把 AppDirs.data 當成可切換模型根。
- src/crates/concat-speech/src/lib.rs、src/crates/concat-speech/src/transcribe.rs、src/crates/concat-speech/src/tts.rs：整合下載、狀態、載入與刪除，模型快取識別納入實際來源。
- src/crates/concat-speech/src/chatterbox.rs：保留既有 bundle 佈局，確認沿用傳入路徑。
- src/crates/concat/src/host.rs、src/crates/concat/src/panes/speech.rs：轉錄與 TTS 共用同一 ModelStore，語音工作在排程前取得作業保護；不搬動錄音或聲音資料。
- src/crates/concat/src/transcription.rs、src/crates/concat/src/panes/captions.rs、src/crates/concat/src/panes/settings.rs：視窗／headless 共用設定，工作與切換時機協調、非同步模型探索。
- src/crates/concat-api/src/transcription.rs：在內部 Transcription trait／Work 新增可選的作業接納保護，涵蓋排程前到下載／推論結束；不修改公開 RPC 型別或 schema。
- src/crates/concat-host/src/models.rs：公開既有唯讀 SHA-256 helper，供 resolver 重用，不新增雜湊實作或依賴。
- src/crates/concat/ui/dialogs/settings.slint 與既有 locale 資源：資料夾選取／重設、來源與錯誤提示。
- 合成模型 manifest、暫存目錄與 symlink 測試；無新外部服務。
