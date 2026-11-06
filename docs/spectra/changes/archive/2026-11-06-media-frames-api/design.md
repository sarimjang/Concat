## Context

- 現況：API／MCP 取得畫面只有 `preview.frame`／`preview_frame`：一次一張、時間軸的合成畫面（`timelineTime`、`output-frame`）。素材本身的畫面（`media-source`）沒有入口。agent 為了 OCR 只能自己跑 ffmpeg（concat-egy.6.1：每 2 秒一張、5115 張 1080p）。
- 單一影格解碼已有：`concat_media::Decoder`（`src/crates/concat-media/src/decode.rs`）。`seek(t)` 之後第一個 `next_frame` 是「t 當下畫面上的那一格」：時間戳在 t 的那一格，沒有就取 t 之前的最後一格；之前的格子不會出來。不給 `scaled_to` 時，輸出就是素材的顯示尺寸（寬像素已還原），與 probe 的寬高相同。`concat_host::media::still_at` 是一次開一個 decoder 抽一格的既有做法，但它超過結尾時會改給第一格，不適合本 change。
- `media-source` px（BOUNDARIES a1）：素材原始畫面、左上原點、y 向下，像素 = 解碼後的素材像素。`setClipMaskRect` 的 `media-source` 用 `MediaItem.width × height` 當素材尺寸（`src/crates/concat-project/src/commands/mask_rect.rs`），與 probe 寫入 bin 的寬高相同。
- 快取慣例：專案的可重建快取都在 `<project>/cache/` 底下（proxy、reverse、art、masks、stabilize、poster），GUI 的清除快取（`concat_host::projects::clear_cache`）整個刪掉。快取檔以素材的路徑、大小、修改時間命名（`concat_host::reverse::target_for`），寫到暫存名再改名（`concat_host::proxy::write`）。
- 寫入範圍：headless MCP 的 `Api` 以 `restrict_writes_to` 把寫入限制在 `CONCAT_MCP_ROOTS`（`Api::writable`）。verify-concat 的專案在 `work/` 底下，scratch 的 AppDirs 不在 roots 內。
- 執行緒：視窗與 `concat-cli serve` 的 API 跑在自己的執行緒（`src/crates/concat-server/src/hub.rs`），一個同步方法只會讓其他 API 呼叫者等，不會卡住視窗的畫面。
- 熱點檔（BOUNDARIES e5）：`src/crates/concat-mcp/src/tools.rs`、`src/crates/concat-api/src/message.rs` 只能新增；`src/crates/concat-project/src/commands/mod.rs` 不需要動。
- MCP 工具清單：`the_tool_list_fits_an_agents_context` 要求總長 < 150,000、每工具 < 36,000；改動前 131,383 bytes（56 個工具）。
- 測試素材 `~/concat-golden/verify-root/fixtures/long1080.mp4`：1920×1080、30 fps、60 秒、H.264、關鍵格每 8.33 秒一個（ffprobe 實測）。同一格 ffmpeg 輸出 PNG 384 KB、JPEG（`-q:v 2`）124 KB（合成測試畫面，實拍素材會更大）。

## Goals / Non-Goals

**Goals:**

- agent 給 `mediaId` 與 `every` 或 `times[]`，拿回影格檔案路徑；影格像素就是 `media-source` px（或寫明縮放比例），量到的框可以直接交給 `setClipMaskRect`。
- 2.8 小時、每 2 秒一張的整集，可以用 `from`／`next` 迴圈抽完，不重複、不遺漏。
- 同一請求重送不重新解碼，可觀察。
- 每種錯誤都有一句可讀的拒絕訊息。
- MCP 工具清單仍 ≤ 150,000 bytes。

**Non-Goals:**

- 寫回遮罩、OCR、偵測（呼叫者的事）。
- 背景 job、進度事件、取消（v1 同步）。
- 時間軸合成畫面的批次輸出、套用 clip 的 crop／flip／效果。
- 靜態圖素材、音訊素材。
- 放大輸出；呼叫者指定輸出路徑；刪除快取的 API。
- 變更既有方法、既有工具或 `ClipMask`。

## Decisions

### 方法形狀：`media.frames` 與 MCP 唯讀工具 `media_frames`

```text
media.frames {
  path:    string             // 已開啟的專案資料夾
  mediaId: string             // bin 裡的影片素材
  every?:  number             // 秒；與 times 二選一
  start?:  number             // every 的起點，sourceTime 秒，預設 0
  end?:    number             // every 的終點（不含），預設素材長度
  times?:  number[]           // sourceTime 秒，最多 10000 個；與 every 二選一
  size?:   integer            // 長邊像素，只縮不放；不給 = 原生
  format?: "jpeg" | "png"     // 預設 jpeg
  from?:   integer            // 這一頁從第幾張起，預設 0
  limit?:  integer            // 這一頁最多幾張，預設與上限皆 MAX_FRAMES_PER_CALL
}
→ {
  mediaId, format,
  media: { width, height },   // media-source 尺寸（MediaItem）
  frame: { width, height },   // 影格尺寸
  scale,                      // frame.width / media.width
  total, from, next?, nextTime?,
  decoded, reused,
  frames: [ { sourceTime, frameTime, path } ]
}
```

- 方法放在 `media.*`：它讀素材，不讀時間軸。
- MCP 工具 `media_frames` 以 `.reading()` 標為唯讀、冪等（同 `timeline_chapters`、`edit_schema`）。它會寫檔，但只寫進專案自己可重建的快取，檔名由 Concat 決定，不覆寫呼叫者指定的檔案；`preview_frame` 不標唯讀是因為 `output` 可以覆寫任何路徑，這裡沒有這個參數。
- `version` 的 capabilities 加 `media-frames`，比照 `source-time` 與 `jev`：`CAPABILITIES` 加一項，`version_names_what_the_build_serves` 的兩條清單各延長一項（7c1d9cf1 加入此測試，1f7999af、ea2ea7aa 各自延長，本次經指揮官核可，照同一先例）。MCP 依既有慣例在送出前判斷：`src/crates/concat-mcp/src/backend.rs` 的 `MEDIA_FRAMES`，`media_frames` 工具先問 `backend.serves(MEDIA_FRAMES)`，視窗的 `version` 沒有這個名稱就回 `invalid`，訊息寫明缺 `"media-frames"` 並請更新 Concat，請求不送出（同 `jev_status`、`timeline_map_source`）。
- 原本的錯誤改寫保留在 capability 判斷之後：視窗回 ``unknown variant `media.frames` `` 時同樣改寫成「請更新 Concat」。兩者的關係：capability 判斷是主要依據，舊版視窗的 `version` 一定沒有 `media-frames`，請求在送出前就被擋下；錯誤改寫只是後備，涵蓋不覆寫 `serves` 的 backend（trait 預設回 true），以及 `version` 已快取、之後連線換成舊版視窗的情況。`tools.rs` 只新增不刪除，保留它不增加成本。
- 替代方案：給 `preview_frame` 加 `mediaId` 模式。否決：preview 的時間是 `timelineTime`、空間是 `output-frame`，混在同一個工具會讓 agent 弄錯座標空間（a1.1）。

### 時間的指定：every 格線或 times 清單，微秒取整

- `every` 模式的第 k 張是 `start + k × every`（k 從 0 起，整數乘法，不累加），只取 `< end` 的。`total = ceil((end − start) / every)`，扣掉取整後等於 `end` 的那一張。
- 每個時間都取整到微秒（與 `timeline_time_of` 相同精度）。`2.0` 不會因為 `0.1 × 20` 的浮點誤差變成 `1.9999999`，落到前一格。
- `times[]` 依呼叫者的順序回傳，重複的時間照列。
- 範圍：`0 ≤ t < 素材長度`；`start < end ≤ 素材長度`。素材長度取 probe 檔案的長度，沒有就取 `MediaItem.duration`，兩者都沒有就拒絕（無法判斷範圍）。
- `every` 的總張數上限 1,000,000（例：`every` 0.0001 秒抽 60 秒是 600,000,000 張，拒絕）。2.8 小時每 2 秒是 5,040 張。

### 分頁：整數索引 from／limit

- 一頁是格線（或清單）中的 `[from, from + limit)`。回應的 `next = from + 回傳張數`，`nextTime` 是第 `next` 張的 `sourceTime`；最後一頁沒有這兩欄。`from ≥ total` 回空頁、沒有 `next`。
- 用整數索引而不用「下一頁的起始時間」：游標不帶浮點誤差，`every` 模式下兩頁銜接處不會重複或漏掉一張；與 `transcription_wait` 的 `from`／`next` 同一種用法。
- 單次上限 `MAX_FRAMES_PER_CALL` 由基準測試決定（見「單次上限由基準測試決定」）。

### 尺寸與座標空間：原生像素或長邊 size

- 不給 `size`：影格尺寸 = 解碼器的顯示尺寸，等於 `MediaItem.width × height`，`scale = 1`，框的像素直接是 `media-source` px。
- 給 `size`：長邊縮到 `size`，短邊依比例四捨五入（至少 1）。回應帶 `media` 與 `frame` 兩組尺寸與 `scale`；換回 `media-source` px 是 `x × media.width / frame.width`、`y × media.height / frame.height`（短邊取整後兩軸比例可能差一點點，所以工具說明寫兩軸各自換算）。
- 拒絕：`size = 0`；`size` 大於素材長邊（只縮不放，原生請省略 `size`）。
- 解碼出的尺寸與 bin 記錄不同（例如檔案換過但 bin 沒更新）時，以 bin 為 `media` 尺寸並照實回報 `frame` 尺寸，`scale` 仍是兩者之比，呼叫者看得出來。

### 那一格是哪一格：畫面上的那一格（frameTime）

- 第 k 張是 `sourceTime` 當下畫面上的那一格，與 `Decoder::seek` 的定義相同（時間戳 ≤ `sourceTime` 的最後一格）。回應的 `frameTime` 是那一格的時間戳（微秒取整）。
- 超過結尾不退回第一格（`still_at` 會），而是在驗證時就拒絕；解碼器在範圍內卻拿不到格子時，回 `failed` 並寫出素材長度。
- 與 ffmpeg 對照時要用 `frameTime`：`ffmpeg -ss T -i … -frames:v 1` 給的是時間戳 ≥ T 的第一格，T 不在格點上時差一格。

### 格式：預設 jpeg，png 供逐像素比對

- `jpeg` 用既有的 `concat_media::jpeg`，品質固定 2（最好）。`png` 用 RGBA 8-bit，像素與解碼結果逐位元相同。
- 預設 `jpeg`：2.8 小時每 2 秒 5,040 張，實拍 1080p 的 PNG 約每張數 MB（估計，合成測試畫面實測 384 KB）、JPEG 約為其三分之一以下（實測 124 KB），整集差距是 GB 級。OCR 與偵測用 JPEG 已足夠；要逐像素比對時指定 `png`。實際大小記在 tasks 的基準測試。

### 影格寫在專案快取 cache/frames/

```text
<project>/cache/frames/<media-key>/<W>x<H>-<format>[-full|-limited]/<sourceMicros>@<frameMicros>.<ext>
media-key = fnv1a(路徑, 檔案大小, 修改時間秒) 的 16 位十六進位
```

- 放在專案資料夾而不是 AppDirs：跟著專案、刪專案就沒了；GUI 的清除快取已經會刪；headless 的寫入範圍檢查以專案資料夾判斷，verify-concat 能跑。寫之前以 `Api::writable` 檢查資料夾，在範圍外就拒絕。
- 素材檔被換掉（大小或修改時間不同）就是另一個 `media-key`，不會讀到舊的影格。
- bin 項目的 `color_range` 有設定時，尺寸資料夾名稱加 `-full` 或 `-limited`；沒設定（讀檔案標記）時不加，與先前的資料夾相同。改了範圍就是另一個資料夾，會重新解碼。這條路徑上，bin 項目會影響像素的欄位只有 `color_range`：`Reader::open` 只把 `in_range(color_range)` 與 `scaled_to` 傳給 `DecodeOptions`；`color_space` 不傳（解碼器讀檔案自己的標記，`deep` 為預設的 false），旋轉與遮罩是 clip 的屬性，不是 bin 的，alpha 一律寫 RGBA。
- 範圍放在尺寸資料夾而不放進 `media-key`：`media-key` 同時是清理時保留的依據，放進去的話，每次切換範圍都會把另一個範圍的影格當成過期刪掉，切回來又要全部重解。放在同一個 `media-key` 底下，素材移出 bin 時一起清掉。代價：切換過的範圍的影格會留到素材移出 bin 或清除快取為止。
- 寫入前除了 `Api::writable`，還確認影格資料夾解析 symlink 後仍在專案自己的 `cache/frames/` 底下（以 `resolved` 比對專案的 canonical 路徑）。`cache`、`cache/frames` 或某個 `media-key` 資料夾是 symlink、指向別處時，回 `refused`，訊息寫出它實際通往哪裡，並且不清理、不寫入。不管有沒有 roots 都檢查：視窗與 serve 模式沒有 roots，`writable` 直接放行。選擇拒絕而不是「跳過清理、照常寫入」：照常寫入會把影格寫到 symlink 指向的地方，等於把專案外的資料夾當成快取，agent 也拿到不在專案裡的路徑；拒絕時訊息說明怎麼修（把 symlink 換成資料夾），與「在寫入範圍外」的拒絕一致。
- 檔名同時帶 `sourceTime` 與 `frameTime`：重用時不必解碼也能回報 `frameTime`。
- 替代方案：AppDirs 的 data 底下。否決：headless 的 roots 不含它；專案刪掉後檔案留著，要另寫清理。

### 重送不重複解碼：以檔名比對

- 一次呼叫先列出該尺寸與格式的資料夾，以 `sourceMicros` 建索引；這一頁已有檔案的時間直接回傳（`reused`），其餘才開解碼器（`decoded`）。整頁都有就不開解碼器。
- 寫檔先寫 `.<名稱>.part-<pid>-<序號>`，寫完才改名成正式檔名；中斷時留下的 `.part` 不會被當成影格，下次照樣解碼並覆蓋。兩個程序同時寫同一張，改名是原子的，結果相同。

### 清理：抽幀時清掉過期的素材資料夾

- 每次 `media.frames` 先刪掉 `cache/frames/` 底下、不是目前 bin 中任何素材之 `media-key` 的資料夾（素材已移出 bin，或檔案已改變）。只刪 `cache/frames/` 底下，不碰其他快取。
- 只刪真的資料夾：`sweep` 先確認 `cache/frames` canonical 後等於「專案的 canonical 路徑 + `cache/frames`」（`cache` 或 `cache/frames` 是 symlink 時不相等，什麼都不刪）；逐項以 `DirEntry::file_type`（不跟著 symlink）判斷，`cache/frames` 裡的 symlink 連同它指向的東西都不動。`remove_dir_all` 本身不跟著子項目的 symlink。這是 API 拒絕之外的第二道防線，`sweep` 是 `pub`，可以被別的呼叫者直接使用。
- bin 裡有任何素材的檔案讀不到（外接硬碟沒接上、路徑搬走）時，這一次不清理：那個素材算不出 `media-key`，若照常清理，它的影格（整集可能數千張、要重解數分鐘）會被當成過期刪掉。代價是這段期間過期資料夾留著，下次所有素材都讀得到時再清。
- 其餘由既有機制處理：GUI 清除快取、刪除專案。v1 不提供刪除 API（Non-goal）。

### 解碼：一個 Decoder、依時間順序、近距離往前走

- 一頁只開一個 `Decoder`（原生不給 `scaled_to`；有 `size` 時 `scaled_to`；`in_range` 用 bin 記錄的 `color_range`，與剪輯時讀素材的方式相同；硬體解碼跟隨程序設定，與預覽、輸出相同）。
- 這一頁要解的時間由小到大處理，回應仍依請求順序。
- 下一個時間在目前位置之後且距離不超過 `WALK_LIMIT`（估計 5 秒，由基準測試確認）時，以 `next_frame` 往前走，保留最後一個時間戳 ≤ 目標的格子；否則 `seek`。關鍵格間距 8.33 秒、每 2 秒一張時，往前走每張約解 60 格，每次 seek 平均約解 125 格。實測（tasks 5.2）：每 1 秒 60 張的 CPU 時間由逐張 seek 的 23.0 秒降到 6.7 秒。
- 往前走與 seek 的結果必須相同：測試以任意時間（含剛好在格點上的時間）比對兩種走法的像素。

### 單次上限由基準測試決定

- `MAX_FRAMES_PER_CALL` 定 100。先前估計 1080p 每張 0.1–0.2 秒；實測（tasks 5.1、5.2）`long1080.mp4` 往前走時每張約 0.02–0.04 秒，一頁 100 張遠低於 30 秒，因此不調低。
- 上限是張數而不是時間：同一請求每次切出同樣的頁，重送才能命中同樣的檔案。

### 容許誤差：PNG 逐位元相同，ffmpeg 對照以量測為準

- 同一進程內：`format: png` 的影格與以同一組 `DecodeOptions` 開 `Decoder`、`seek` 到 `frameTime` 的那一格，逐位元相同（容許誤差 0）。
- 對照 ffmpeg：`ffmpeg -ss <frameTime> -i <file> -frames:v 1 -pix_fmt rgb24`（FFmpeg 預設的轉換）。容許誤差 0：每個通道最大差 0。實測 `long1080.mp4` 7 格與 `a.mp4` 5 格皆逐像素相同（tasks 5.3）。原因：素材沒有色彩標記時，Concat 的解碼器把轉換交給 swscale 讀畫格自己的標記（`concat-media` 的 `video_filter`），與 ffmpeg 命令列相同；最初假設的「視為 BT.709」是錯的，以 BT.709 轉換的 ffmpeg 結果反而平均差 8.8。
- 素材有 `color_range` 覆寫（bin 記錄）或是 HDR／廣色域時，Concat 依覆寫或轉成 BT.709，與 ffmpeg 預設不同；這時的對照基準是 Concat 自己的單格解碼（第一條），不是 ffmpeg。
- `jpeg` 與同一格 `png` 的平均差：實測 `long1080.mp4` 最大 1.63、`a.mp4`（testsrc2，細節多）最大 4.66。容許誤差定為平均差 ≤ 5。

### 程式放在哪裡

- `src/crates/concat-host/src/frames.rs`（新）：與專案無關的部分。時間格線與頁（`Series`、`Page`），快取資料夾與檔名、清理，解碼與寫檔。
- `src/crates/concat-api/src/frames.rs`（新）：從 session 找素材、驗證、把錯誤寫成 `ApiError`、回應型別 `MediaFrames`。
- `message.rs`、`lib.rs`、`contract.rs`、`tools.rs` 只新增 variant、路由、schema 對應、工具、舊版視窗的錯誤改寫與測試樣本。`concat-media` 不改。

## Implementation Contract

**行為**：已開啟的專案中，`media.frames` 對 bin 的影片素材在指定 `sourceTime` 抽格、寫進 `<project>/cache/frames/...`，回傳每張的 `sourceTime`、`frameTime`、`path`，以及 `media`／`frame` 尺寸、`scale`、`total`、`from`、`next`、`nextTime`、`decoded`、`reused`。專案文件、undo 歷史、未存狀態不變。

**介面**：見「方法形狀」。MCP 工具 `media_frames` 的參數就是方法參數（schema 由 `Request::MediaFrames` 產生），`readOnlyHint: true`、`destructiveHint: false`、`idempotentHint: true`。

**錯誤**（`invalid`，除非另註）：

- 專案未開啟：既有的 not-open 錯誤。
- `mediaId` 不在 bin：`not_found`。
- 素材是音訊或靜態圖。
- `every` 與 `times` 都給或都沒給；`every` ≤ 0 或非有限值；`times` 為空或超過 10,000 個；格線超過 1,000,000 張。
- 任何時間 < 0、≥ 素材長度或非有限值；`start ≥ end`；`end` 超過素材長度；素材長度未知。
- `size = 0` 或大於素材長邊。
- `format` 不是 `jpeg`／`png`（schema 與反序列化層拒絕）。
- `limit = 0` 或超過上限。
- 快取資料夾在寫入範圍外：`refused`。
- 影格資料夾經 symlink 通往專案的 `cache/frames/` 以外：`refused`，不清理、不寫入。
- 素材檔讀不到或解碼失敗：`failed`，訊息以 `media "<mediaId>":` 開頭，後接 FFmpeg 的原因。

**驗收**：

- 單元與整合測試：每種錯誤一個測試；`png` 與單格解碼逐位元相同；往前走與 seek 相同；以最小 `limit` 走完一段素材，張數與時間不重複、不遺漏；重送時 `decoded = 0` 且檔案 mtime 不變；過期資料夾被清掉。
- 基準測試：`long1080.mp4` 每 2 秒，與 `ffmpeg -ss … -frames:v 1` 逐張對照耗時與像素。
- journey `media-frames.json` headless PASS：抽出的影格尺寸等於素材原生尺寸，框在影格上的位置 ±1 px，`setClipMaskRect` 以 `media-source` px 寫回後 `preview_frame` 的遮罩邊界 ±1 px；重送 `decoded` 為 0。
- `git diff main -- src/crates/concat-mcp/src/tools.rs src/crates/concat-project/src/commands/mod.rs src/crates/concat-api/src/message.rs` 沒有刪除行；`tools/list` ≤ 150,000 bytes。

**範圍**：只新增 `media.frames` 與 `media_frames`。不改其他方法、工具、`ClipMask`、預算常數、其他 spec 主檔、BOUNDARIES。既有測試斷言不改，唯一的例外是「方法形狀」所述、經指揮官核可的 `version_names_what_the_build_serves` 兩條清單各延長一項（tasks 7.2）。

## Risks / Trade-offs

- [同步呼叫占住 API 執行緒，一頁期間其他 API 呼叫者要等] → 單次上限以張數控制（`MAX_FRAMES_PER_CALL` = 100，依基準測試，一頁 1080p 遠低於 30 秒）；視窗畫面不受影響（API 在自己的執行緒）。背景 job 等 export-timeline-and-queue 的 job 模型另議。
- [快取吃磁碟：整集 PNG 可達 GB 級] → 預設 JPEG；GUI 清除快取可刪；素材移出 bin 後下一次抽幀清掉。
- [往前走與 seek 在變動幀率或時間戳異常的檔案上結果不同] → 等價測試涵蓋格點與非格點時間；`WALK_LIMIT` 外一律 seek。
- [硬體解碼的像素與軟體路徑不同，重送時快取的檔案可能來自另一條路徑] → 兩條路徑都在 ffmpeg 對照的容許誤差內量測；快取不區分路徑，視為同一格。
- [bin 記錄的尺寸與檔案不符] → 照實回報 `frame` 與 `media` 尺寸，`scale` 讓呼叫者看得出來。

## Migration Plan

純新增：沒有文件格式或既有行為改變。舊版視窗經 MCP 時，以它對未知方法的拒絕改寫成請 agent 更新。回退只需移除新方法與工具；快取資料夾可由 GUI 清除快取刪掉。

## Open Questions

- 已決（tasks 5.2）：`MAX_FRAMES_PER_CALL` = 100、`WALK_LIMIT` = 5 秒，維持原估計。`long1080.mp4` 每 1 秒 60 張一頁 1.1 秒（中位數），往前走時一頁的成本約是「該段素材的每一格都解一次」：每 2 秒一張、100 張一頁的 1080p 實拍約解 6,000 格，以本機每格約 3.6 ms CPU、約 6 核並行估計約 4 秒（估計，未以實拍素材量測）。
