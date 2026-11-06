## Why

使用者讓 Claude 經 MCP 一次處理整集影片（約 2.8 小時），找出要打碼的畫面區域。現在 API 與 MCP 只有 `preview_frame`：一次一張、而且是時間軸的合成畫面，不是素材本身。實際案例中 agent 只能改用外部 ffmpeg 每 2 秒抽一張，共 5115 張 1080p，抽完才能做 OCR 或物件偵測（concat-egy.6.1）。偵測框若以素材原生像素（`media-source` px）表示，可以直接交給既有的 `setClipMaskRect` 寫回遮罩；缺的是一個從素材按 `sourceTime` 批次抽幀、座標空間明確的入口。它也是 ocr-redaction 與 mask-tracking 的資料入口（BOUNDARIES #5、W1）。

## What Changes

- 新 RPC 方法 `media.frames`（唯讀於專案）：對已開啟專案 bin 裡的一個影片素材，按 `sourceTime` 秒抽出影格，寫成檔案並回傳路徑清單。時間以兩種方式之一指定：`every` 秒一張（可加 `start`、`end`），或 `times[]` 清單。可選 `size`（長邊像素，只縮不放）與 `format`（`jpeg` 或 `png`）。
- 回應寫明影格與素材的尺寸、縮放比例，以及每張影格的 `sourceTime` 與實際解出的那一格的時間（`frameTime`），因此 agent 在影格上量到的框，除以縮放比例就是 `media-source` px。
- 單次呼叫有上限，並以整數索引分頁：`from` 與 `limit` 指定這一頁，回應帶 `total` 與 `next`（下一頁的 `from`），以及 `nextTime`（下一頁第一張的 `sourceTime`）。最後一頁沒有 `next`，agent 用迴圈即可抽完整集（DD-6）。
- 影格寫在專案的快取資料夾 `cache/frames/` 底下，以素材檔的路徑、大小與修改時間，加上影格尺寸與格式命名。同樣的請求重送時，已存在的檔案直接回傳、不再解碼；回應的 `decoded` 與 `reused` 計數可以觀察到這一點。素材已不在 bin 或檔案已改變的影格資料夾，會在下一次抽幀時清掉；GUI 的清除快取與刪除專案也會一併移除。
- 錯誤都有可讀的拒絕訊息：專案沒開、素材不在 bin、素材是音訊或靜態圖、時間超出素材範圍、`size` 不合理、格式不支援、`every` 與 `times` 同時給或都沒給、分頁參數不合理。
- MCP 新唯讀工具 `media_frames`，對應 `media.frames`。經由視窗時，若視窗是還不認得 `media.frames` 的舊版，回「請更新 Concat」。`version` 的 capabilities 加 `media-frames`，經由視窗時 `version` 沒有這個名稱就在送出前回「請更新 Concat」（見 design）。`docs/MCP.md` 補一段說明。
- 新 verify-concat journey：從抽出的影格量框、以 `setClipMaskRect` 的 `media-source` px 寫回，渲染結果的邊界與框相差不超過 1 px。

## Owns

- `media-frames`（新 capability）

## References

- `time-mapping`：時間參數使用 `sourceTime`（素材內的秒數）的定義；本 change 不做 `timelineTime` 與 `sourceTime` 的換算，呼叫者若需要時間軸位置，用既有的 `timeline.mapSourceTime`
- `clip-mask`：輸出影格的像素座標即 `media-source` px（a1），與 `setClipMaskRect` 的 `space: "media-source"`、`unit: "px"` 使用同一組素材尺寸（`MediaItem.width × height`）

## Non-goals

- 寫回遮罩（呼叫者自行以 `setClipMaskRect` 接上，BOUNDARIES #4）
- 併入 Book job registry 或背景 job：v1 用同步呼叫、單次上限加分頁（等 export-timeline-and-queue 的 job 模型另議）
- 合成畫面的批次輸出（屬 preview-rendering）
- OCR、物件偵測或任何影像分析（屬 ocr-redaction）
- 靜態圖素材抽幀（檔案本身就是唯一的畫面）
- 放大輸出、裁切、依時間軸套用 crop／flip／效果
- 由 agent 指定輸出路徑；呼叫者主動刪除快取的 API
- 其餘見 design.md 的 Goals / Non-Goals

## Capabilities

### New Capabilities

- `media-frames`: 從專案 bin 的影片素材按 `sourceTime` 批次抽幀成檔案，含時間指定、尺寸與座標空間、格式、單次上限與分頁、快取位置與重送不重複解碼、拒絕條件，以及 MCP 工具 `media_frames`

### Modified Capabilities

(none)

## Impact

- `src/crates/concat-host/src/frames.rs`（新）：時間格線與分頁、快取資料夾的命名與清理、解碼與寫檔
- `src/crates/concat-host/src/lib.rs`：只新增模組宣告
- `src/crates/concat-api/src/frames.rs`（新）：請求驗證、拒絕訊息、回應型別
- `src/crates/concat-api/src/message.rs`：只新增 `Request::MediaFrames` 與 `Reply::MediaFrames`
- `src/crates/concat-api/src/lib.rs`：只新增模組宣告、匯出與路由
- `src/crates/concat-api/src/contract.rs`：新增 `media.frames` 的回應 schema
- `src/crates/concat-mcp/src/tools.rs`：只新增工具、舊版視窗的錯誤改寫與測試樣本
- `docs/MCP.md`
- 新 journey `.claude/skills/verify-concat/features/journeys/media-frames.json`
- 預估 diff 1,200–1,800 行（含 spec 文件、測試與 journey；估計值，收尾時以 git diff --shortstat main 實測記入 tasks）
