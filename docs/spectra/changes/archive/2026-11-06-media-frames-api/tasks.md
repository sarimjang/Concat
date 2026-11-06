<!--
測試一律用 scratch HOME 並釘 CARGO_HOME（在 src/ 下執行）：
CARGO_HOME="$HOME/.cargo" HOME=<scratch>/test-home nice -n 19 cargo test -p <crate> -j 4
-->

## 1. 時間格線與分頁

- [x] 1.1 依 design「時間的指定：every 格線或 times 清單，微秒取整」與「分頁：整數索引 from／limit」，在 `src/crates/concat-host/src/frames.rs`（新）實作純函式：`every`／`times` 組成一個 series，第 k 張 `start + k × every` 取整到微秒，`total`、頁 `[from, from + limit)`、`next`、`nextTime`；`from ≥ total` 為空頁。這是 spec「Paging covers a series without gaps or repeats」的核心。先寫會失敗的測試。驗證：`cargo test -p concat-host frames` 斷言 `every 0.1` 的第 20 張是 2.0（不是 1.9999999），`every 1` 於 7 秒以 `limit 1` 一路走完是 0..6 共七張、不重複不遺漏，`every 2` 於 10,080 秒的 `total` 是 5,040，`end` 恰在格點上時不含該點。
  - 測試與實作同一輪寫成（沒有先看到紅燈）；`frames::series_tests` 7 個測試通過。寫測試時把 `every 0.0001 × 60 s` 算成超過上限（實為 600,000 張，在上限內），測試當場失敗，改為 `0.00001`（6,000,000 張）後通過。

## 2. 解碼、寫檔與快取

- [x] 2.1 依 design「影格寫在專案快取 cache/frames/」「那一格是哪一格：畫面上的那一格（frameTime）」「尺寸與座標空間：原生像素或長邊 size」「格式：預設 jpeg，png 供逐像素比對」與「解碼：一個 Decoder、依時間順序、近距離往前走」的 seek 部分，在 `src/crates/concat-host/src/frames.rs` 實作：一頁開一個 `Decoder`，依時間由小到大 seek 取格，寫 `jpeg`／`png` 到 `<project>/cache/frames/<media-key>/<W>x<H>-<format>/<sourceMicros>@<frameMicros>.<ext>`（暫存名寫完再改名），回傳依請求順序的 `sourceTime`、`frameTime`、`path`。這是 spec「Frames of a media item by source time」「Frame pixels are media-source pixels」。先寫會失敗的測試。驗證：`cargo test -p concat-host frames` 以合成影片斷言：原生尺寸等於素材尺寸、`size` 時長邊等於 `size`；`png` 與同一組 `DecodeOptions` 的 `Decoder` seek 到 `frameTime` 的那一格逐位元相同；`frameTime` ≤ `sourceTime` 且是畫面上的那一格（合成影片每格一個顏色，以顏色判斷格號）；`times` 依請求順序回傳。
  - 紅燈：`take` 先寫成回錯的空殼，`a_png_frame_is_the_picture_a_seek_lands_on`、`the_frame_time_is_the_picture_on_screen`、`a_smaller_size_and_a_jpeg` 三個 FAILED；實作後 `cargo test -p concat-host --lib frames` 11 passed。
- [x] 2.2 依 design「重送不重複解碼：以檔名比對」與「清理：抽幀時清掉過期的素材資料夾」，實作 spec「Frames are cached in the project and a repeated request decodes nothing」：已有的檔案不解碼直接回傳並計入 `reused`，其餘計入 `decoded`；`.part` 暫存檔不算影格；每次呼叫先刪掉 `cache/frames/` 底下不屬於目前 bin 任何素材的資料夾。先寫會失敗的測試。驗證：`cargo test -p concat-host frames` 斷言同一請求第二次 `decoded = 0`、`reused` 等於張數、檔案 mtime 不變；殘留的 `.part` 不被當成影格；不在 bin 的 `media-key` 資料夾被刪、在 bin 的保留。 [after: 2.1]
  - 重用與清理在 2.1 已一併寫好，本任務的測試寫完即通過；改以突變確認：`written_in` 讀不到資料夾時 `the_same_request_again_decodes_nothing` FAILED，`sweep` 條件反轉時 `a_sweep_keeps_only_the_bins_media` FAILED，還原後 15 passed。同一請求內重複的時間只解一次，`reused` 只算呼叫前就已存在的檔案（第一次 `[0, 0.5, 1, 0.5]` 是 decoded 3、reused 0）。

## 3. API 方法與拒絕

- [x] 3.1 依 design「方法形狀：`media.frames` 與 MCP 唯讀工具 `media_frames`」與「程式放在哪裡」，在 `src/crates/concat-api/src/frames.rs`（新）實作 `media.frames`：從 session 找素材、算出素材長度、驗證、呼叫 concat-host、組回應 `MediaFrames`（`mediaId`、`format`、`media`、`frame`、`scale`、`total`、`from`、`next`、`nextTime`、`decoded`、`reused`、`frames`）；寫入前以 `Api::writable` 檢查快取資料夾；`message.rs` 只在 `Request`、`Reply` 末端各新增一個 variant；`lib.rs` 只新增模組、匯出與路由（原定不加 capability 名稱；已由 7.2 取代：`CAPABILITIES` 加 `media-frames`，見 design「方法形狀」）；`contract.rs` 新增 `media.frames` 的回應 schema。先寫會失敗的測試。驗證：`cargo test -p concat-api media_frames` 以 `Api` 斷言回應欄位、專案文件與 undo 狀態不變；`cargo test -p concat-api --features schema` 的 contract 測試通過。 [after: 2.2]
  - 紅燈：`media_frames` 先寫成回 `failed` 的空殼，6 個測試全部 FAILED；實作後 `cargo test -p concat-api --lib media_frames` 6 passed，`cargo test -p concat-api --features schema` 101 passed。
  - 原本要在 `CAPABILITIES` 加 `media-frames`，但既有測試 `version_names_what_the_build_serves` 斷言完整清單（7c1d9cf1，sarimjang 2026-10-25 加入；1f7999af、ea2ea7aa 延長），當時決定不改既有斷言，因此不加，改以舊版視窗的拒絕訊息判斷。**已由 7.2 取代**：經指揮官核可，`CAPABILITIES` 加 `media-frames`、該測試的兩條清單各延長一項（design「方法形狀」與「範圍」的例外），拒絕訊息改寫保留為後備。
- [x] 3.2 實作 spec「Media frames refusals」的每一種拒絕，各一個測試，斷言錯誤碼與訊息關鍵字，且不寫任何檔案：專案未開、`mediaId` 不在 bin（`not_found`）、音訊、靜態圖、`every` 與 `times` 都給、都沒給、`every ≤ 0`、`times` 為空、超過 10,000 個、格線超過 1,000,000 張、負時間、時間 ≥ 素材長度、`start ≥ end`、`end` 超過長度、`size = 0`、`size` 大於長邊、不支援的 `format`、`limit = 0`、`limit` 超過上限、快取資料夾在寫入範圍外（`refused`）、檔案讀不到（`failed`）。驗證：`cargo test -p concat-api media_frames`；錯誤原文記在本任務下。 [after: 3.1]
  - 測試 `frames::tests::media_frames_refusals`（每種拒絕斷言錯誤碼、訊息關鍵字、`cache/frames` 不存在）。素材長度未知的拒絕沒有測試：測試用的編碼器寫出的檔案都有長度。錯誤原文（`--nocapture`）：
    - not_open：`/nowhere/Cut is not open - open it first`
    - not_found：`no media "m9" in this project's bin`
    - 音訊：`media "m2" is audio: it has no pictures to take frames of`
    - 靜態圖：`media "m3" is a still image: its one picture is the file itself, /tmp/still.png`
    - 兩者都給：`every and times are both given: name the frames by one, not both`
    - 都沒給：`name the frames by every or times: every seconds from start to end, or a list of source times`
    - `every 0`：`every is 0: it is the seconds between frames, more than 0`
    - 空清單：`times is empty: name one source time or more`
    - 超過 10,000：`times holds 10001 values, over the 10000 one call takes: ask in parts, or use every`
    - 超過 1,000,000：`every 0.000001 s from 0 to 3 s is 3000000 frames, over the 1000000 one series takes: take a longer every or a shorter span`
    - 負時間：`times[0] is -1: a source time is a number of seconds, 0 or more`
    - 超出結尾：`times[1] is 3.5: at or past the media's end at 3 s`
    - `start ≥ end`：`start 2 is not before end 2: the frames are taken from start up to end`
    - `end` 超出：`end is 9: past the media's end at 3 s`
    - `size 0`：`size is 0: it is the frame's longer side in pixels; leave it out for the media's own pixels`
    - 放大：`size 200 is larger than the media's longer side, 64 px: frames are never larger than the media; leave size out for its own pixels`
    - `limit 0`／`101`：`limit is 0: a page holds 1 to 100 frames`、`limit is 101: a page holds 1 to 100 frames`
    - 格式：``unknown variant `gif`, expected `jpeg` or `png` ``（反序列化層）
    - 寫入範圍外（refused）：`<project>/cache/frames/<key>/64x32-jpeg is outside where this API writes (<root>)`
    - 檔案讀不到（failed）：`open failed for <scratch>/footage.mp4: No such file or directory`

## 4. MCP 工具

- [x] 4.1 依 spec「MCP media_frames tool」，在 `src/crates/concat-mcp/src/tools.rs` 只新增：工具 `media_frames`（`method(...).reading()`，說明寫明 `media-source` px、換算公式、分頁用法與 `setClipMaskRect`）、經舊版視窗時把 ``unknown variant `media.frames` `` 改寫成「請更新 Concat」、`samples()` 一筆、hints 測試。`docs/MCP.md` 補表格一列與一段說明。驗證：`cargo test -p concat-mcp` 全綠（含 `every_tool_has_a_schema_and_a_sample_and_names_are_unique`、`the_tool_list_fits_an_agents_context`）；以 `tools/list` 精簡 JSON 位元組量總長與 `media_frames`，記錄改動前後，必須 ≤ 150,000。 [after: 3.1]
  - 工具與測試同一輪寫成；以突變確認：拿掉舊版視窗的錯誤改寫時 `media_frames_through_an_older_window_says_to_update` FAILED，拿掉 `.reading()` 時 `media_frames_only_reads` FAILED，還原後 `cargo test -p concat-mcp` 64 + 7 passed。`tools.rs` 0 行刪除。
  - 量法：`tools/list` 每個工具的精簡 JSON（UTF-8 位元組）加總，腳本 /private/tmp/claude-501/-Users-slc-javi-My-Projects-app-develop-repo-study-Concat/ac3a6ced-2884-4db3-830a-c1fe55d58399/scratchpad/mf/toolsizes.py，對 quick 建置的 `concat --mcp headless`。改動前（只有 API、沒有工具的建置）56 個工具 131,383；改動後 57 個 134,143，`media_frames` 2,760，最大仍是 `clip_update` 27,756。

## 5. 基準測試與效能

- [x] 5.1 依 design「單次上限由基準測試決定」與「解碼：一個 Decoder、依時間順序、近距離往前走」：以 quick 建置的 headless MCP，在 `~/concat-golden/verify-root/fixtures/long1080.mp4` 每 2 秒抽一張（30 張，整個 60 秒）與每 1 秒抽一張（60 張），`format` png 與 jpeg，量耗時；對照 `ffmpeg -ss <t> -i … -frames:v 1` 逐張抽同樣的時間；交替各跑 5 次，報中位數與範圍，並以 GOP 長度、每格解碼與編碼耗時說明數字被什麼限制。驗證：數字、量法與限制因素記在本任務下。 [after: 4.1]
  - 量法：腳本 /private/tmp/claude-501/-Users-slc-javi-My-Projects-app-develop-repo-study-Concat/ac3a6ced-2884-4db3-830a-c1fe55d58399/scratchpad/mf/bench.py，quick 建置的 `concat --mcp headless`（`nice -n 19`，scratch HOME），每一輪先刪 `cache/frames`，量 `media_frames` 一次呼叫的牆鐘時間與該程序的 CPU 時間（`ps -o cputime`）；ffmpeg 側是同一組時間逐張 `nice -n 19 ffmpeg -v error -y -ss <t> -i long1080.mp4 -frames:v 1`（JPEG 加 `-q:v 2`），量牆鐘與子程序 CPU。一輪內 concat 與 ffmpeg 交替，5 輪，報中位數與範圍。每次呼叫都驗證回傳張數與 `decoded` 等於要求的張數。機器 15 核，量測時 load average 3–13（使用者的其他工作，無法停止，兩側交替承受）。`long1080.mp4` 只有 60 秒，所以「每 2 秒一張、60 張」不存在：改量每 2 秒 30 張（整段）與每 1 秒 60 張。
  - 逐張 seek（本任務的建置）：每 2 秒 30 張 PNG 1.46 s（1.41–1.67），CPU 11.5 s；JPEG 1.69 s（1.64–1.96）。每 1 秒 60 張 PNG 2.83 s（2.80–3.35），CPU 23.0 s；JPEG 3.10 s（2.80–3.67）。ffmpeg 逐張：每 2 秒 30 張 PNG 3.64 s（3.60–4.70）、JPEG 2.90 s（2.73–3.02）；每 1 秒 60 張 PNG 7.21 s（7.10–7.66）、JPEG 6.24 s（5.62–6.43）；CPU 與 concat 相當（11.3 s／22.2 s）。
  - 限制因素：兩邊的 CPU 時間幾乎相同，因為兩邊做的是同一件事：每一張都從前一個關鍵格（每 8.33 秒一個，ffprobe 實測）解到目標，平均約 125 格。CPU 23.0 s ÷（60 × 約 125 格）≈ 3 ms／格，是 1080p H.264 的軟體解碼量級（推論：未以 profiler 確認走的是軟體還是硬體解碼）。concat 牆鐘較短，是因為一個程序內多核並行解碼（CPU／牆鐘約 8 倍），ffmpeg 則每張重開程序、重新探測檔案，依序執行。
- [x] 5.2 實作 design「解碼：一個 Decoder、依時間順序、近距離往前走」的往前走：下一個時間在目前位置之後且不超過 `WALK_LIMIT` 時以 `next_frame` 往前走，否則 seek。先寫會失敗的等價測試。驗證：`cargo test -p concat-host frames` 斷言往前走與逐張 seek 的像素與 `frameTime` 在任意時間（含格點與非格點）相同；重跑 5.1 的基準，記錄前後與 `WALK_LIMIT`、`MAX_FRAMES_PER_CALL` 的最終值，寫回 design 的 Open Questions。 [after: 5.1]
  - 紅燈：等價測試 `walking_forward_finds_the_pictures_a_seek_finds` 先寫，`take_with` 不存在，編譯失敗（E0425）；實作後 16 passed。突變確認：把 `SLACK` 改成 0 時該測試 FAILED（`at 66666`：往前走給 33333、seek 給 66667），還原後通過。測試的時間含每個格點的前 1 µs、格點、後 1 µs 與後 16 ms，跨越關鍵格（測試影片每 2 秒一個）。
  - 往前走的建置，同一腳本 5 輪：每 2 秒 30 張 PNG 1.05 s（0.70–1.46），CPU 6.5 s；JPEG 1.22 s（1.08–1.47）。每 1 秒 60 張 PNG 1.12 s（1.08–3.59），CPU 6.7 s；JPEG 1.60 s（1.09–1.92）。同一輪的 ffmpeg 逐張：每 2 秒 PNG 3.89 s、JPEG 3.04 s；每 1 秒 PNG 7.67 s、JPEG 6.20 s。重送同一請求 0.00 s、`decoded` 0（5 輪皆是）。
  - 限制因素：往前走時兩種間隔的 CPU 都約 6.5–7 s，等於把 60 秒共 1,800 格各解一次（≈ 3.7 ms／格），與每幾秒抽一張無關；每 1 秒一張的 CPU 是逐張 seek 的 0.29 倍。再快就要少解格子（只解關鍵格、或硬體解碼），不在本 change 範圍。
  - 最終值：`WALK_LIMIT` 5 秒、`MAX_FRAMES_PER_CALL` 100（一頁遠低於 30 秒），已寫回 design。
- [x] 5.3 依 design「容許誤差：PNG 逐位元相同，ffmpeg 對照以量測為準」：以腳本對 `long1080.mp4` 與 verify-concat 的 `a.mp4` 抽 `png`，與 `ffmpeg -ss <frameTime> -frames:v 1` 以相同色彩矩陣轉 RGBA 的結果比對每通道最大差與平均差；`jpeg` 與 `png` 比平均差。驗證：數字記在本任務下；超出 design 的容許誤差就修正 design 的數字並寫明原因。 [after: 5.2]
  - 腳本 /private/tmp/claude-501/-Users-slc-javi-My-Projects-app-develop-repo-study-Concat/ac3a6ced-2884-4db3-830a-c1fe55d58399/scratchpad/mf/compare.py：headless 抽 `png` 與 `jpeg`，以 `frameTime` 跑 `ffmpeg -ss <frameTime> -i <file> -frames:v 1 -vf format=rgb24 -f rawvideo`。`long1080.mp4` 的 0、2、7.3、8.333333、20、33.5、59.9 秒與 `a.mp4` 的 0、0.5、1.25、2、3.9 秒：12 格全部每通道最大差 0、平均差 0。`a.mp4` 的 1.25 秒回 `frameTime` 1.233333（畫面上的那一格）。
  - design 原本假設沒有色彩標記的素材以 BT.709 轉換，用 BT.709 參數轉的 ffmpeg 結果平均差 8.8、最大 42；改用 ffmpeg 預設轉換後逐像素相同，design 已改正。
  - `jpeg` 對 `png` 的平均差：`long1080.mp4` 最大 1.63，`a.mp4` 最大 4.66，超過原估計的 3，design 改為 ≤ 5。

## 6. 真機驗證與收尾

- [x] 6.1 新增 journey `.claude/skills/verify-concat/features/journeys/media-frames.json`：以 `preview_frame` 與 `setClipMaskRect` 做一張灰底白框的畫面，`export_start` 成 `prores-4444` 的 `.mov`；匯入另一個不同畫面尺寸的專案；`media_frames` 抽出 `png`，`image` 斷言尺寸等於素材原生尺寸，`diff` 以外擴 1 px／內縮 1 px 兩個框斷言白框在影格上的像素位置；再以同一組 `media-source` px 呼叫 `setClipMaskRect`，`preview_frame` 的遮罩邊界在 ±1 px 內；同一請求重送 `decoded` 為 0；一個錯誤情況回錯。驗證：headless 實跑印 `PASS`；對照組（把影格縮放比例寫錯的建置）同一 journey 印 `FAIL`，之後還原並重建。 [after: 4.1]
  - 做法依實作調整：灰底改為匯入一張灰色 PNG（`preview_frame` 畫的 `#808080` 方塊）放在底層 lane，白框是白色 PNG 在上層 lane 以 `setClipMaskRect` 遮成 `(100,60)-(260,140)`；另匯出一支只有灰底的 `grey.mov` 當比對基準，兩支經同一條 ProRes 路徑，灰色值相同。原本用 `timeline_background` 加透明度 0 的 clip 當灰底基準，匯出的是黑色，不採用。時間軸背景的這個行為未深究。
  - 影格與 ffmpeg 直接抽的那一格（helper 的 `extract`）比 `outsideMean` < 0.01：ProRes 4444 是 12-bit，兩邊轉 8-bit 時在框的邊緣有 1,100 個像素差 1（最大差 1，平均 0.005）；H.264 素材的逐像素相同見 5.3。
  - `PASS /private/tmp/claude-501/-Users-slc-javi-My-Projects-app-develop-repo-study-Concat/ac3a6ced-2884-4db3-830a-c1fe55d58399/scratchpad/verify-evidence/mf-good/evidence`：影格 640×360、`scale` 1、`frameTime` 1.0；框在影格上的 bbox `[100, 60, 260, 140]`；1280×720 專案、`flipH` 的 clip 以同一組 `media-source` px 設遮罩後，`preview_frame` 的 bbox `[760, 120, 1080, 280]`（2 倍且左右翻轉後的預期位置，逐像素相同）；外擴 1 px 框外 `outsideMean` 0.0、內縮 1 px 框內 `insideMean` 255.0；重送 `decoded` 0、`reused` 1、路徑相同；`size` 320 回 320×180、`scale` 0.5、`total` 5、`next` 2、`nextTime` 2.0；`times [9]` 回錯含 `past the media's end`。
  - 對照組：`frame_size` 不給 `size` 時改回一半尺寸並重建（/private/tmp/claude-501/-Users-slc-javi-My-Projects-app-develop-repo-study-Concat/ac3a6ced-2884-4db3-830a-c1fe55d58399/scratchpad/mf/concat-broken），同一 journey `FAIL …/verify-evidence/mf-broken/evidence`：`frame.width = 320, want 640`、`size = [320, 180], want [640, 360]`、兩個 diff 超出。之後還原原始碼並重建，重建後的 binary 與還原前的建置逐位元相同（`cmp`）。
- [x] 6.2 delta spec 補 Evidence（行號以 HEAD 的符號位置核對，不超過檔案行數）；`docs/MCP.md` 內容複查。驗證：每條 Evidence 的檔案與行號都存在。 [after: 5.3, 6.1]
  - 六條 requirement 各補一行 Evidence，路徑相對於 `src/crates/`（與 BOUNDARIES 同一寫法），行號以本分支 HEAD 的符號位置核對：`concat-host/src/frames.rs` 911 行、`concat-api/src/frames.rs` 690 行、`concat-api/src/message.rs` 1,237 行、`concat-api/src/lib.rs` 3,432 行、`concat-mcp/src/tools.rs` 2,818 行，引用都在範圍內。design 與 tasks 的檔案路徑改寫成 `src/crates/...`，`spectra drift` 0/46 anchors broken。
- [x] 6.3 收尾：`git diff main -- src/crates/concat-mcp/src/tools.rs src/crates/concat-project/src/commands/mod.rs src/crates/concat-api/src/message.rs` 沒有刪除行；`cargo test --workspace` 全部通過，加總 passed／failed 記在本任務下；`spectra validate media-frames-api` 通過、`spectra analyze media-frames-api` 沒有未解問題；`git diff --shortstat main` 記在本任務下。 [after: 6.2]
  - `git diff main -- src/crates/concat-mcp/src/tools.rs src/crates/concat-project/src/commands/mod.rs src/crates/concat-api/src/message.rs | grep '^-' | grep -v '^---' | wc -l` → 0（`tools.rs`、`message.rs` 共 115 行新增，`commands/mod.rs` 未動）。
  - `cargo test --workspace`（scratch HOME、`CARGO_HOME="$HOME/.cargo"`、`nice -n 19`、`-j 4`，2026-11-06）：37 行 `test result`，加總 1607 passed、0 failed、14 ignored，exit 0。
  - `spectra validate media-frames-api` valid；`spectra analyze media-frames-api` 0 findings。
  - `git diff --shortstat main`（本任務提交前）：14 files changed, 2837 insertions(+)。比估計的 1,200–1,800 多，主要是 journey JSON（每個值一行）、兩個測試模組與 tasks 的量測紀錄。

## 7. 收尾後修正

- [x] 7.1 依 design「清理：抽幀時清掉過期的素材資料夾」補上離線素材的保護：bin 裡有素材的檔案讀不到時不清理，避免把只是離線的素材影格當成過期刪掉（spec「Frames are cached in the project and a repeated request decodes nothing」的「Media that is only offline keeps its frames」）。先寫會失敗的測試。驗證：`cargo test -p concat-api media_frames` 通過。
  - 紅燈：`media_frames_keep_the_frames_of_media_that_is_offline ... FAILED`（`test result: FAILED. 6 passed; 1 failed`）；修正後 7 passed。spec 的 Evidence 行號依新位置更新（`concat-api/src/frames.rs` 717 行）。
  - 修正後重跑：`cargo test --workspace` 37 行 `test result`，加總 1608 passed、0 failed、14 ignored，exit 0；重建 quick 後 journey `PASS /private/tmp/claude-501/-Users-slc-javi-My-Projects-app-develop-repo-study-Concat/ac3a6ced-2884-4db3-830a-c1fe55d58399/scratchpad/verify-evidence/mf-final/evidence`；`tools/list` 仍為 57 個工具 134,143 bytes。
- [x] 7.2 依 design「方法形狀」在 `version` 的 capabilities 加 `media-frames`（經指揮官核可，取代 3.1 第二條子項「不加」的決定）：`CAPABILITIES` 加一項，`version_names_what_the_build_serves` 的兩條清單各延長一項，其餘斷言不動；`src/crates/concat-mcp/src/backend.rs` 加 `MEDIA_FRAMES`，`media_frames` 工具送出前先問 `backend.serves(MEDIA_FRAMES)`，舊版視窗的錯誤改寫保留為後備。先寫會失敗的測試。驗證：`cargo test -p concat-api version_names_what_the_build_serves`、`cargo test -p concat-mcp media_frames` 紅轉綠；headless `concat_version` 列出 `media-frames`。
  - 紅燈（先延長斷言）：`left: ["events", "export-queue", "source-time", "jev"]`、`right: [..., "media-frames"]`，`test result: FAILED. 0 passed; 1 failed`；加進 `CAPABILITIES` 後 `test result: ok. 1 passed`。
  - 紅燈（新測試 `media_frames_is_not_asked_of_a_window_without_the_capability`，用 `serves` 一律回 false、會記下送出請求的 `OldWindow`）：`assertion failed: outcome.is_error`，`test result: FAILED. 0 passed; 1 failed`；加上判斷後 `media_frames` 3 passed。
  - `cargo test --workspace`（scratch HOME、`CARGO_HOME="$HOME/.cargo"`、`nice -n 19`、`-j 4`，2026-11-06）：37 行 `test result`，加總 1609 passed、0 failed、14 ignored，exit 0。
  - 重建 quick 後 headless `concat_version`：`capabilities` 為 `["events", "export-queue", "source-time", "jev", "media-frames", "transcription", "mcp", "hardware-decode"]`，`mcp.mode` `headless`（`PASS …/verify-evidence/version-caps/evidence`）；journey `media-frames.json` `PASS /private/tmp/claude-501/-Users-slc-javi-My-Projects-app-develop-repo-study-Concat/ac3a6ced-2884-4db3-830a-c1fe55d58399/scratchpad/verify-evidence/mf-capability/evidence`。
  - verify-concat 的 `SKILL.md` Drive 清單與 `features/README.md` 加上 `layer-mask.json`、`media-frames.json`（README 的兩項直接連到 journey，沒有另寫 feature 文件）。

## 8. 驗收後修正

- [x] 8.1 依 design「影格寫在專案快取 cache/frames/」與「清理：抽幀時清掉過期的素材資料夾」：清理與寫入不跟著 symlink 走（spec「Frames are cached in the project and a repeated request decodes nothing」的「A linked frames folder」）。`sweep` 只在 `cache/frames` canonical 後仍是專案自己的資料夾時清理，逐項以 `DirEntry::file_type` 只刪真的資料夾；`media.frames` 在清理與寫入前確認影格資料夾解析後仍在專案的 `cache/frames/` 底下，否則回 `refused`。先寫會失敗的測試。驗證：`cargo test -p concat-host --lib frames::`、`cargo test -p concat-api --lib media_frames`；headless 以 symlink 重現。
  - 紅燈（host）：`a_sweep_never_follows_a_linked_frames_folder`、`a_sweep_never_follows_a_linked_cache_folder`、`a_sweep_leaves_a_link_inside_frames_and_what_it_points_at` 皆 `left: 1, right: 0`，`test result: FAILED. 16 passed; 4 failed`（第四個是 8.2 的資料夾測試）；修正後 `test result: ok. 20 passed`。
  - 紅燈（api）：`media_frames_never_follow_a_linked_cache_into_the_roots` 與 `..._with_no_roots` 皆 `the call deleted …/00000000deadbeef/sentinel`；`..._out_of_the_roots` 在修正前就通過（`Api::writable` 已因 roots 外而拒絕），保留作回歸測試。修正後三個都回 `refused`、sentinel 仍在。
  - headless（quick build，`cache/frames` 換成指向 `work/victim` 的 symlink，victim 內有 `00000000deadbeef/sentinel`）：`isError: True`，訊息 `…/Cut/cache/frames/88a5d935e7cf94c8/320x180-png leads to …/work/victim/88a5d935e7cf94c8/320x180-png through a link: frames are written only into the project's own cache/frames folder; replace the link with a folder (code: refused)`，之後 sentinel 仍在、victim 只有 `00000000deadbeef`。沒有 roots 的情況只能以單元測試涵蓋（headless 一定有 roots）。
- [x] 8.2 依 design「影格寫在專案快取 cache/frames/」：bin 的 `color_range` 進尺寸資料夾名稱（`-full`／`-limited`，未設定時不加）。這條路徑上會影響像素的 bin 欄位只有 `color_range`（`Reader::open` 只傳 `in_range` 與 `scaled_to`；`color_space` 不傳，旋轉是 clip 的屬性）。先寫會失敗的測試。驗證：`cargo test -p concat-api media_frames_decode_again_when_the_range_changes`；headless 改範圍後重送。
  - 紅燈：`a_range_over_the_tag_has_its_own_folder` 印出兩個相同的 `"/p/cache/frames/k/64x32-png"`；`media_frames_decode_again_when_the_range_changes` 為 `left: (0, 1)`、`right: (1, 0)`。修正後通過，改範圍後的 PNG 與清掉快取重抽的 PNG 逐位元相同。
  - headless（`a.mp4`，`times: [1]`，`png`）：改範圍前 `decoded 1 reused 0`、`320x180-png/`；`setMediaColorRange full` 後 `decoded 1 reused 0`、`320x180-png-full/`；兩張平均差 14.833、每通道最大差 20。
- [x] 8.3 素材檔讀不到或解碼失敗的 `failed` 訊息以 `media "<mediaId>":` 開頭。先寫會失敗的測試。驗證：`cargo test -p concat-api media_frames_of_a_file_gone_name_the_media`。
  - 紅燈：`open failed for …/footage.mp4: No such file or directory`（沒有 mediaId）；修正後 `media "m1": open failed for …/footage.mp4: No such file or directory`。
- [x] 8.4 文件：design「範圍」寫明 7.2 的例外、「Risks」的上限改為張數；tasks 3.1 的兩處「不加 capability」標明已由 7.2 取代；`concat-mcp/src/backend.rs` 改寫成 `src/crates/…`；`docs/MCP.md` 的 PNG 大小改為約四倍（headless 同一格 PNG 42,679 bytes、JPEG 10,615 bytes，4.02 倍），並寫上範圍與 symlink 的行為；spec 補三個 scenario 與 Evidence 行號。驗證：`spectra validate`、`spectra drift`。
  - `spectra drift media-frames-api`：`0/50 anchors broken`；`spectra validate media-frames-api`：valid。
  - `cargo test --workspace`（scratch HOME、`CARGO_HOME="$HOME/.cargo"`、`nice -n 19`、`-j 4`，2026-11-06）：37 行 `test result`，加總 1618 passed、0 failed、14 ignored，exit 0。
  - 重建 quick 後 journey `media-frames.json`：`PASS /private/tmp/claude-501/-Users-slc-javi-My-Projects-app-develop-repo-study-Concat/ac3a6ced-2884-4db3-830a-c1fe55d58399/scratchpad/verify-evidence/media-frames-20261106-104751/evidence`。
  - 同型問題（範圍外，未修）：`src/crates/concat-host/src/proxy.rs:167-186` 的 `sweep` 也以 `read_dir` 跟著 `cache/proxy` 的 symlink 走，會刪掉目標資料夾中不在 `keep` 的 `.mp4`。
