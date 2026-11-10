## Why

使用者讓 Claude 經 MCP 剪輯整集錄影（on-and-above，一個約 2.8 小時的 webm）。畫面上的 Codex 側欄、LINE 視窗會露出私人的專案名稱與聊天，必須打碼。目前做法全在 Concat 之外：外部腳本（ocrbox.py、detect.py、merge_spans.py，原檔已遺失）抽幀、做 OCR、以關鍵字找區域、合併成時段，再手寫成帶 mask 與 pixelate 的 clip（concat-egy.6.5）。這條路要 Python 環境、要把整集抽成上千張圖，結果也沒有任何「哪裡可能漏了」的紀錄。漏偵測就是隱私外洩，所以 Concat 本身需要一條純本機、可重跑、可審計的路：偵測、合併、寫入、並交出覆蓋率報告。

前置都已 archive：抽幀（media-frames）、效果層遮罩（effect-layer-mask）、像素矩形（mask-pixel-rect）、素材時間對應（source-time-mapping），D-5 = A（user 2026-11-06）。

## What Changes

- 新 RPC `ocr.start`／`ocr.status`／`ocr.cancel`：對專案 bin 的一個影片素材，在 `sourceTime` 範圍內每 `every` 秒取一格（預設 0.5 s），以本機 PP-OCRv5 ONNX 模型（經既有 ort runtime）偵測文字並比對呼叫者給的關鍵字規則。背景 job，一次一個；缺模型時先下載（狀態 `fetching`）。完成後回傳打碼時段與覆蓋率報告，時段可分頁。
- 規則是資料，不寫死：每條規則有 `id`、關鍵字（可列繁簡等多種寫法）、命中門檻、以及「命中的文字框往四邊各擴多少 `media-source` px（或到畫面邊）」的區域規則。
- 時段合併：同一條規則相鄰取樣格的區域 IoU 夠大、間隔不超過 `bridge` 秒就合併；框移動到 IoU 不足就切成新時段（不用 key）。每段向前、向後各延伸一個取樣間隔，因此相鄰兩段必定重疊，遮罩不會在兩格之間空掉。
- 覆蓋率報告：每段的命中格數、最低與平均信心、被橋接的空白；每段兩端的取樣盲區；關鍵字消失時區域內仍有文字的位置；接近門檻但沒過的候選；從未命中的規則。每一項都帶 `sourceTime`，指出該人工檢查的地方。
- 新 `edit_apply` 指令 `addRedactionLayers`：把時段（`media-source` px 矩形 + `sourceTime` 起訖）經 engine 的素材→時間軸對應找出每個播到它的 clip，經該 clip 的 crop、flip、placement 換成 `output-frame` px，寫成每段一個 Layer clip（預設 `concat.pixelate`）加矩形 `layer-mask`，放在新增的 lane 上。一次寫入是一個 undo 步驟。沒有時段時拒絕，不產生任何 Layer。
- MCP 新工具 `ocr_redaction`（啟動、等待、取消同一個工具）；寫入走 `edit_apply` 的 `addRedactionLayers`。`version` capabilities 加 `ocr-redaction`，舊版視窗在送出前就回「請更新 Concat」。`docs/MCP.md` 補說明。
- 新 verify-concat journey：合成影片上的已知文字，偵測、寫入、`preview_frame` 證明文字被打碼、文字外不變。

## Owns

- `ocr-redaction`（新 capability）

## References

- `media-frames`：取樣格是 `media-source` px，與 `media.frames` 同一套解碼與「畫面上的那一格」定義
- `effect-layers`：Layer 的 `layer-mask` 空間是 `output-frame`（DD-5）；空 layer-mask 的語意
- `clip-mask`：`ClipMask` 型別、`mask-units`、`setClipMaskRect` 對 Layer 的換算（`output-frame` px）
- `time-mapping`：`sourceTime` → `timelineTime` 一律經 engine 的 `Clip::timeline_time_of`／`source_time_at`
- `keyframes`：placement 有 key 的 clip 換算與時間有關（a1.3），本 change 拒絕並說明
- `vision-analysis`：沿用 ort runtime（`concat-vision/src/runtime.rs`；Windows 只用 CPU）與模型下載的慣例
- `jev-client`：條件式（concat-egy.9.7 證實 Jev 第二意見有效時），本 change 不使用

## Non-goals

- 追蹤（屬 mask-tracking，BOUNDARIES #13）
- 臉、物件偵測
- 雲端推論；任何影格或素材送上網路
- raster `region-matte`（D-5 = A，不存在）
- 用 mask key 讓一個 Layer 隨框移動
- 繁簡自動轉換表（規則自行列出寫法，見 design）
- Jev 第二意見
- GUI（偵測與寫入只經 API／MCP）
- 修改 `ClipMask` 格式、既有 clip／Layer／mask 的行為

## Capabilities

### New Capabilities

- `ocr-redaction`: 本機 OCR 偵測素材上的關鍵字、依規則得出區域、合併成 `sourceTime` 時段、寫成帶矩形 `layer-mask` 的效果層，並交出指出漏遮風險的覆蓋率報告；含 RPC、MCP 工具 `ocr_redaction`、`edit_apply` 指令 `addRedactionLayers`、模型下載

### Modified Capabilities

(none)

## Impact

- src/crates/concat-vision/src/ocr.rs（新）：模型表、偵測與辨識的前後處理、CTC 關鍵字比對
- src/crates/concat-vision/src/redact.rs（新）：規則、合併、報告（純函式）
- src/crates/concat-vision/src/runtime.rs：只新增只用 CPU 的建構函式
- src/crates/concat-vision/src/lib.rs：只新增模組宣告
- src/crates/concat-host/src/frames.rs：只新增記憶體內逐格解碼的公開函式
- src/crates/concat-api/src/ocr.rs（新）：job、請求驗證、模型下載
- src/crates/concat-api/src/message.rs、src/crates/concat-api/src/lib.rs：只新增 variant、路由與 capability
- src/crates/concat-api/tests/ocr_replay.rs（新，`#[ignore]`）：整集 OCR 錄一次、以任意規則重播合併（第三輪的迭代工具）
- src/crates/concat-project/src/commands/redaction.rs（新）、src/crates/concat-project/src/commands/mod.rs（只新增）
- src/crates/concat-mcp/src/tools.rs、src/crates/concat-mcp/src/backend.rs（只新增）
- docs/MCP.md
- 新 journey .claude/skills/verify-concat/features/journeys/ocr-redaction.json
- 模型（不進 repo）：PP-OCRv5_mobile_det 4,826,518 B、PP-OCRv5_mobile_rec 16,534,782 B 與字典 148,345 B，Apache-2.0，下載到 `<data>/ocr-models/`
- 預估 diff 2,500–3,500 行（含文件與測試；估計值，收尾時以 git diff --shortstat main 實測）
