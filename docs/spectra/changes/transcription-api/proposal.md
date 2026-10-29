## Why

User 要做章節進度條，需要知道每支影片的章節從哪裡開始。錄影多半沒有章節頁或大綱，只能從講話內容判斷，所以 AI 要先知道「什麼時候說了什麼」。Concat 已經會把語音轉成文字（字幕用的 whisper），但只有 GUI 的按鈕能用，AI 透過 MCP 叫不動它（spec time-mapping 寫明「Transcription SHALL be available only in the GUI」）。

User 2026-10-26 同意把轉錄開放給 MCP，2026-10-27 決定了做法（BOUNDARIES c 表 #19、d 節）。本 change 只負責「把聲音變成帶時間的文字」；判斷章節由 AI 做，章節標記與進度條是 #8、#14 的事。

## What Changes

### 背景轉錄 job（RPC）

- `transcription.start`：對專案裡的一個 media 轉錄，立刻回傳 job 編號（`t1`、`t2`…），轉錄在自己的執行緒上跑，不占用 API 的執行緒。可選 `audioStream`、`sourceStart`、`duration`、`model`、`language`。同一個 API 一次只跑一個轉錄。
- `transcription.status`：回報狀態（下載模型中、轉錄中、完成、失敗、已取消）與進度；完成後分頁回傳逐字稿，每段 `{sourceStart, sourceEnd, text}`，時間是素材的 `sourceTime` 秒。這和 MCP `captions_add` 收「素材秒數字幕」的格式相同，可以直接交給它放上時間軸；只要知道時間軸位置時，用既有的 `timeline.mapSourceTime`。省略 `job` 時回報最近一個。
- `transcription.cancel`：停止轉錄或模型下載。
- `transcription.models`：列出可用的模型、是否已安裝，以及預設模型。
- 最近結束的 4 個 job 的結果會保留，可以重複分頁讀取。

### MCP 工具

- `transcription_models`、`transcription_start`、`transcription_wait`、`transcription_cancel`。
- `transcription_start` 預設先等 60 秒（user 2026-10-27 核准）：短片一次就拿到第一頁，長片之後用 `transcription_wait` 繼續等或翻頁。
- 連到不支援轉錄的 Concat（舊版視窗、`concat-cli`、獨立的 `concat-mcp`）時，在送出前就拒絕並說明原因。
- 視窗模式斷線重連時，不會重送 `transcription.start`。

### 模型

- 轉錄模型表加入 whisper large-v3-turbo 的 q8_0 版（ggml，874,188,075 bytes）。設定頁的轉錄模型列也會出現它。MCP 轉錄沒指定模型時預設用它。
- 模型沒安裝時，在轉錄當下自動下載：
  - 視窗開著時，走設定頁原有的下載流程：轉錄模型那一列顯示進度，完成時跳出「模型已就緒」。
  - 沒有視窗時（`concat --mcp headless`），直接下載，進度寫在 job 狀態裡。
  - 視窗模式下，取消一個正在下載模型的轉錄之後馬上再開始，新的轉錄會等被取消的下載真正停下，再開始或加入下載，不會拿到被取消那次的錯誤；取消也只停 job 自己開始的下載（2026-10-28 review 之後加入）。
  - 視窗模式下，取消在設定頁的下載真正開始之前送到時，下載一回報進度就會被停下，不會整個下載完（2026-10-28 第二次 review 之後加入）。
- 可選 `language`（whisper 的語言代碼，例如 `zh`、`en`），省略時由 whisper 自動判斷。逐字稿不做繁簡轉換。

### 結構

- `concat-api` 新增「轉錄服務」介面，由嵌入 API 的程式提供；`concat-api` 不依賴 `concat-speech`，所以 `concat-cli`、`concat-server` 不會因此連結 whisper。
- `concat` 程式（視窗與 `concat --mcp headless`）提供這個服務；`concat-mcp` 新增讓 `concat` 在 headless 模式注入服務的入口。
- `version` 的 `capabilities` 只在有服務時列出 `transcription`。

## Owns

- `transcription`（新）
- `time-mapping`：只限 MODIFY「GUI transcription places captions through the source-to-timeline map」裡「Transcription SHALL be available only in the GUI; no API, MCP or server method exposes it.」那一句（BOUNDARIES b 表 time-mapping 序列 ③）。

## References

- `time-mapping`：呼叫者把逐字稿交給 MCP `captions_add`（素材秒數的字幕），或用 `timeline.mapSourceTime`／MCP `timeline_map_source` 對到時間軸；本 change 不改它們。

## Non-Goals

- SRT 經 API 輸出。
- GUI 的其他改動。例外：
  - 轉錄模型表新增的 turbo 會出現在設定頁；
  - MCP 觸發的模型下載走設定頁原有的下載流程，顯示在轉錄模型列與「模型已就緒」提示；
  - `small` 的說明文字從「Best quality offered, any language.」改成「Noticeably better wording, any language.」：turbo 加入之後，`small` 已不是表上最好的模型。
- 模型位置與 Hugging Face 快取（→ #20 model-location，concat-egy.15）。
- 繁簡轉換；`initial_prompt` 提示詞參數。
- 停頓表、場景／投影片偵測、內嵌章節、縮圖表、OCR。
- 用 Jev 判斷章節、說話者分離、翻譯。
- 字級時間戳、信心值、回報偵測到的語言。
- 轉錄進行中先回傳部分結果；轉錄 job 的事件（Event）通知。
- 視窗模式共用字幕面板的轉錄器（concat-jfk）。

## Capabilities

### New Capabilities

- `transcription`：API 與 MCP 的背景轉錄：服務由嵌入 API 的程式提供、模型清單與預設模型、缺模型時的下載、job 的狀態與分頁結果、取消與關閉、MCP 工具與舊版視窗的拒絕。

### Modified Capabilities

- `time-mapping`：「GUI transcription places captions through the source-to-timeline map」的最後一句改成：API 與 MCP 也能轉錄，拿到 `sourceTime` 的段落、不自動加字幕；呼叫者用 `captions_add` 或 `timeline.mapSourceTime` 放到時間軸；沒有任何方法一步完成「轉錄並加字幕」。

## Impact

### 程式碼

- `src/crates/concat-speech/src/transcribe.rs`：`TranscribeRequest` 加 `language`，`Transcriber::transcribe` 的語言選擇改用新的 `whisper_language()` 並檢查語言碼；模型表加 turbo q8_0，表上方的註解與 `small` 的說明文字跟著改（見 Non-Goals 與 design 的 Risks）。`models/manifest.toml` 加對應的一列。
- `src/crates/concat-api/src/transcription.rs`（新）：服務介面、job store、分頁。`src/crates/concat-api/src/message.rs`（只新增，BOUNDARIES e5）與 `src/crates/concat-api/src/lib.rs`（熱點）：新 request／reply 與能力；`lib.rs` 另外改了 2 行，是 `Stopper::cancel_all` 的說明與回傳值，讓關閉時一併停止轉錄。`src/crates/concat-api/src/rpc.rs`：轉錄方法的 JSON-RPC 測試。
- `src/crates/concat-mcp/src/tools.rs`（只新增）、`src/crates/concat-mcp/src/backend.rs`、`src/crates/concat-mcp/src/lib.rs`：四個工具、能力檢查、重送規則、headless 注入入口。`src/crates/concat-mcp/src/protocol.rs` 的伺服器說明提到轉錄；`src/crates/concat-mcp/src/schema.rs` 的工具清單總量上限改為 170,000 bytes（見 design 的 Risks）。`src/crates/concat-mcp/tests/e2e.rs`：端對端測試，確認獨立的 `concat-mcp` 不提供轉錄，並指向 `concat --mcp headless`。
- `src/crates/concat/src/`：
  - 包住 `concat_speech::Transcriber` 的服務；
  - `main.rs` 的 headless 接線；
  - `panes/settings.rs`：視窗 API server 注入服務、替 API 下載模型的訊息、turbo 的準確度星數；
  - `panes/captions.rs`：`TranscribeRequest` 補上 `language: None`，行為不變；
  - `panes/mod.rs`：API 替 job 向設定頁要模型或不再等待時，活動日誌各記一行模型名稱。
- `.claude/skills/verify-concat/`：helper 可以把模型預先放進 scratch HOME；新增轉錄 journey。
- 第 6 組（2026-10-28，verify 與 review 之後）：`src/crates/concat/src/transcription.rs` 的 `Fetches` 與 `Sheet`、`src/crates/concat/src/panes/settings.rs` 的 `JobDownloads` 與 `ModelFinished` 的處理（視窗取消之後暫緩新請求），以及把星數規則抽成函式；`src/crates/concat-mcp/src/tools.rs` 與 `src/crates/concat-api/src/transcription.rs` 只加測試。
- 第 7 組（2026-10-28，第二次 verify 與 review 之後）：`src/crates/concat/src/transcription.rs` 的 `Fetches::progress` 與 `src/crates/concat/src/panes/settings.rs` 的 `ModelProgress` 處理（取消在下載真正開始前送到時，收到進度再停一次）；`src/crates/concat-speech/src/transcribe.rs` 只加測試。
- 不新增 crate 依賴：whisper-rs 已由 `concat` 連結。

### 執行時

- 沒有呼叫轉錄就不會下載或載入任何模型。第一次用預設模型時會下載約 874 MB。
- 視窗模式要從 MCP 使用，需要安裝本 change 之後的新版 Concat；舊版視窗會被事先拒絕。

### 測試

- `concat-api` 用假的轉錄服務測試，不連結 whisper：驗證、忙碌、狀態、分頁、保留數量、取消、關閉。
- `concat-mcp` 的工具測試（headless 與舊版視窗）。
- `concat-speech`：語言參數的判斷、模型表與 manifest 一致（`scripts/models.py --check`）。
- verify-concat journey：用 macOS `say` 產生的中英文語音與 tiny 模型實際轉錄，並確認 headless 轉錄後正常結束。
- 在 M5 Pro 上實測 turbo q8 的速度與 VAD 耗時，並記進 design。
- 視窗模式的下載顯示：人工檢查。
- 第 6 組：視窗取消之後暫緩新請求的 `Fetches` 測試（同一模型、別的模型、兩列同時下載中）、設定頁星數、`timeout_seconds` 的預設與上限、取消回覆的狀態與下載中的 `Busy`。改完後在最終的程式上重跑全部測試、clippy 與兩種跑法的真模型 journey（任務 6.5）；視窗人工檢查不重做（user 2026-10-28 決定）。
- 第 7 組：`Fetches` 收到被停模型的進度時再停一次的測試、turbo 摘要不符時下載失敗的測試。改完後同樣在最終的程式上重跑全部測試、clippy 與兩種跑法的真模型 journey（任務 7.3）；視窗人工檢查不重做（user 2026-10-28 決定）。
- 實際 diff（2026-10-28 量：`git diff --numstat main`，加上 6 個尚未進版控的新檔，程式 2 個、verify-concat 4 個）：
  - 程式 18 個檔案 +4,099／−27 行。其中 Rust 程式 1,949 行、測試 2,141 行，`models/manifest.toml` 9 行。測試行數是每個檔案 `#[cfg(test)]` 測試模組裡新增的行，加上 `tests/` 資料夾裡新增的行。
  - 兩個新檔是 `src/crates/concat-api/src/transcription.rs`（1,890 行，其中測試 1,022 行）與 `src/crates/concat/src/transcription.rs`（848 行，其中測試 434 行）。
  - verify-concat skill 7 個檔案 +726／−12；`docs/MCP.md` +15／−1。
  - 原估計 1,500–2,000 行（含測試），實際約為上限的兩倍，一半以上（2,141／4,099，52%）是測試。
- 第 6 組之後的實際 diff（2026-10-28 任務 6.5 量；量的是工作區，含尚未 commit 的第 6 組；測試行數的算法同上）：
  - 第 6 組（`git diff --numstat 1c4afe72`）：程式 4 個檔案 +323／−28 行，其中 Rust 程式 69 行、測試 254 行。原估計 250–350 行，落在範圍內。
  - 整個 change（`git diff --numstat main`）：程式 18 個檔案 +4,401／−34 行，其中 Rust 程式 2,014 行、測試 2,378 行（54%），`models/manifest.toml` 9 行；verify-concat skill 與 `docs/MCP.md` 的行數和上面相同。
- 第 7 組之後的實際 diff（2026-10-28 任務 7.3 量；量的是工作區，含尚未 commit 的第 6、7 組；測試行數的算法同上）：
  - 第 7 組（第 6 組沒有 commit，以 7.1 開始前存下的 3 個檔案為基準，`git diff --no-index --numstat`）：3 個檔案 +163／−10 行，其中程式 26 行、測試 137 行。測試行數裡有 33 行是 rustfmt 把第 6 組 6 處測試呼叫拆成多行，只動排版。
  - 整個 change（`git diff --numstat main`）：程式 18 個檔案 +4,554／−34 行，其中 Rust 程式 2,038 行、測試 2,507 行（55%），`models/manifest.toml` 9 行；verify-concat skill 與 `docs/MCP.md` 的行數不變（8 個檔案 +741／−13）。

### 文件與規範

- `docs/MCP.md`：轉錄的工具與用法。
- 新 spec `docs/spectra/specs/transcription/spec.md`（archive 時由 delta 建立）；time-mapping 改一句。
- BOUNDARIES 已在 66b62671 寫好本 change 的決定，archive 時再更新狀態。
