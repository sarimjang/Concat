## Context

- 現況：OCR 打碼全在 Concat 之外（concat-egy.6.5）。on-and-above 專案（`~/Desktop/Concat/on-and-above/concat.json`）裡有 19 個外部產生的打碼 clip：12 個「馬賽克：Codex 專案列表」、7 個「馬賽克：LINE」類。它們是素材 `m1`（1920×1080、30 fps、AV1 webm、10,230.581 s）的複本 clip，帶矩形 `shape-mask` 與 `concat.pixelate`（size 32），scale 1、無 crop／flip，所以 mask 可以直接換回 `media-source` px（`x = 960 + mask.x × 1920`，寬高 × 1080）。這是本 change 的比對基準（ground truth，GT）。
- 素材特性（2026-11-06 實測影格）：螢幕錄影，Codex 側欄的「已釘選」是約 12 px 高的灰字，經 AV1 壓縮後人眼也難辨認；LINE 視窗的搜尋框寫「搜尋聊天和訊息」。GT 的 LINE 類時段中有幾段畫面其實是 Meet 或雲端硬碟（5290、6560 s），不是以「搜尋聊天」命中產生的。
- 可重用的：`concat_media::Decoder` 與 `concat_host::frames` 的逐格走法（media-frames）；`concat_vision::runtime::Model`（ort 2.0.0-rc.13，Apple 上 CoreML 在 CPU 之前，Windows 只用 CPU）；`concat_host::models::fetch`（sha256 驗證、續傳、鏡像來源）；`concat_project::source_map::engine_clip` 與 engine 的 `source_time_at`／`timeline_time_of`；`concat_project::mask_rect::to_mask`（Layer 用 `output-frame`，DD-5）；`Command::Batch` 是一個 undo 步驟。
- 缺的：媒體→畫面的正向換算（`to_mask` 只有 media-source → clip-picture 與 output-frame → clip-picture）；時段（區間）對時間軸的對應（`map_source_times` 只答單一時刻）；記憶體內的逐格解碼（`frames::take` 只寫檔）。
- 熱點檔（BOUNDARIES e5）：`concat-mcp/src/tools.rs`、`concat-project/src/commands/mod.rs`、`concat-api/src/message.rs` 只能新增。
- MCP 工具清單 134,143 bytes（57 個工具），上限總長 150,000、每工具 36,000。

**可行性 spike（2026-11-06，Apple M5 Pro，scratchpad 的 ocr-spike）**

模型：PaddlePaddle 官方 Hugging Face 的 ONNX 版，Apache-2.0。

| 檔案 | 來源（固定 commit） | 大小 | sha256 |
| --- | --- | --- | --- |
| `PP-OCRv5_mobile_det.onnx` | https://huggingface.co/PaddlePaddle/PP-OCRv5_mobile_det_onnx/resolve/e6f4fa85f00e168c862bc462aebca69eef9b3d3d/inference.onnx | 4,826,518 | a431985659dc921974177a95adcfbb90fd9e51989a5e04d70d0b75f597b6e61d |
| `PP-OCRv5_mobile_rec.onnx` | https://huggingface.co/PaddlePaddle/PP-OCRv5_mobile_rec_onnx/resolve/ed152b8b495f84de93cda5709d768548a9127622/inference.onnx | 16,534,782 | da72dc72ca4dc220df0dfde68c1dedc31c58d3e76a25871122e5056227d50092 |
| `PP-OCRv5_mobile_rec.yml`（字典） | https://huggingface.co/PaddlePaddle/PP-OCRv5_mobile_rec_onnx/resolve/ed152b8b495f84de93cda5709d768548a9127622/inference.yml | 148,345 | 5dfeb2777f6d0db8177d8128a8acfcf6e6276dc4ac73ea3bf0dc06d6a5e85d8e |

量測（1920×1080 單格 f6600，115 個文字框，第 4 次迭代；實測）：

| 執行 | 偵測 | 辨識（115 框，每批 8） | 備註 |
| --- | --- | --- | --- |
| CPU（8 執行緒） | 33 ms | 1.00 s | 115 框 |
| CoreML（預設 NeuralNetwork） | 69 ms | 0.47–0.52 s | 只有 106 框：CoreML 的偵測結果與 CPU 不同 |
| CoreML MLProgram（CPU+GPU） | 180 ms | 7.2 s | 不採用 |
| CoreML MLProgram（All） | 73 ms | 4.1 s | 不採用 |

server 版辨識模型（84,503,027 B）在 CPU 上同一格要 6.1 s，不採用。

辨識品質（mobile rec，21 格，GT 時段內）：「已釘選」被讀成「已钉選／已钉退／已红退／已钉组」；「搜尋聊天和訊息」被讀成「搜得聊天和讯息／损尋哪天和讯息」。模型常輸出簡體字。字典 18,383 字，含「已釘選搜尋聊天」每個繁體字。

## Goals / Non-Goals

**Goals:**

- agent 只給素材、範圍與規則（資料），Concat 在本機產生打碼時段、寫成 Layer，全程離線（模型下載除外）。
- 漏遮可見：報告逐項指出可能漏的位置與原因，帶 `sourceTime`。
- 寫入是一個 undo 步驟；沒有命中就不寫任何東西；永遠不會因空遮罩或缺遮罩變成整張打碼。
- 對 on-and-above 的 GT：以「搜尋聊天」「已釘選」規則產生的時段覆蓋 GT（逐段報告覆蓋率與多遮）。

**Non-Goals:**

- 追蹤、臉或物件偵測、雲端推論、region-matte、GUI。
- 以 mask key 讓同一個 Layer 跟著框移動。
- 內建繁簡轉換表。
- 讓 placement 有 key 或穩定化的 clip 也能寫入（拒絕並說明）。

## Decisions

### 模型：PP-OCRv5 mobile 偵測 + mobile 辨識，官方 ONNX，下載到 `<data>/ocr-models/`

兩個模型與字典如上表，固定 commit 與 sha256。下載經 `concat_host::models::fetch`（與 cutout 模型同一套：sha256 不符就刪檔、可續傳、`Trust::System`），放在 `<data>/ocr-models/`，不進 repo。`fetch` 會先試專案的 GitHub 鏡像（`models-v1` release 沒有這些檔案，回 404 後改用上游），這只是對公開檔名的請求，不帶任何素材資料。

替代方案：server 辨識（準但每格 6 s，整集 20,461 格要 30 小時以上）；RapidOCR 轉檔版（非官方來源）；Apple Vision（只在 Mac，Windows 無法用，且不走既有 ort）。

字典從 yml 的 `character_dict` 讀出，前面補 CTC blank、後面補空白字元；載入時檢查 `字典數 + 2 == 辨識輸出的類別數`（18,385），不符就拒絕，避免 yml 格式漂移造成錯字。

### 執行：偵測與辨識都用 CPU

偵測在 CPU 上快一倍（33 vs 69 ms），且 CoreML 的偵測框與 CPU 不同（115 vs 106），改用 CPU 才有可重現的結果。辨識在 CoreML 上快約 1.9 倍，但時間主要被「每格重新辨識的框數」決定（見「效能：框的辨識結果跨格重用」），重用之後辨識不再是瓶頸時，CoreML 的差距就不值得多一條數值不同的路。`runtime.rs` 只新增 `Model::from_file_cpu`（只註冊 CPU provider），不改既有建構函式。apply 的效能任務在 5 分鐘片段上量 CoreML 辨識；若整體快 1.5 倍以上且命中集合相同，才改辨識走平台加速器，並記入 tasks。

### 比對：以 CTC 機率做關鍵字比對，不比對貪婪解碼的字串

貪婪解碼的字串常錯一兩個字（上面的「已钉退」），編輯距離門檻會在漏與誤之間兩難。改為直接用辨識模型每個時間步的機率：對每個文字框，求關鍵字（每個字可以是一組寫法）在該框輸出序列中作為子字串的最佳對齊，分數是對齊上每個字機率的幾何平均；關鍵字的兩個字之間若夾著別的字，該時間步以 `P(blank) + P(前一字)` 計分，等於懲罰插字。分數在 0..1。

- 實測（21 格 3,135 個框）：真命中 0.175–1.355（修正前有重複類別相加，修正後上限 1），非命中最高 0.001。預設門檻 `minScore` 0.05；0.01..0.05 列為「接近門檻」交人工檢查。
- 繁簡：規則的 `keywords` 可以列多種寫法（例：`["已釘選", "已钉选"]`）。等長的寫法逐字合併成字集一起比對（「已钉選」這種混寫也能命中），不等長的各自比對取最高。MCP 說明寫明模型常輸出簡體，應同時列出簡體寫法。不內建轉換表：要嘛是新依賴（OpenCC 資料），要嘛是一份要維護的表；規則是資料，由 agent 提供。

### 區域規則：命中框四邊各自的位移，或到畫面邊

```json
{"id": "codex-sidebar", "keywords": ["已釘選", "已钉选"], "minScore": 0.05,
 "region": {"left": -150, "top": -100, "right": 300, "bottom": 530}}
```

`region` 的四個值是 `media-source` px：`x0 = 框.x0 + left`、`y0 = 框.y0 + top`、`x1 = 框.x1 + right`、`y1 = 框.y1 + bottom`；任一邊也可以寫字串 `"frame"`，表示畫面的那一邊。結果夾在畫面內。省略 `region` 就是文字框本身。座標空間固定為 `media-source` px（a1.1：在 schema 寫死並寫明）。

替代方案：「整行」「整欄」等具名模式。整欄需要再推論版面，誤判時會縮小區域；位移是可預測、可審計的資料，agent 看了影格就能定。

### 錨點：同一塊私密區域的其他穩定文字，各自帶區域

只靠標題（「已釘選」「搜尋聊天」）在第一輪整集比對漏了三處：Finder 視窗蓋住側欄標題 215 s（c2516）、清單捲動後標題離開畫面（c2527），以及沒有規則對應的瀏覽器分享畫面（c2507–c2511）。內容比標題留得久，所以規則改成「一塊區域、幾個錨點」：

```json
{"id": "codex-pinned", "keywords": ["已釘選", "已钉选"],
 "region": {"left": -140, "top": -100, "right": 330, "bottom": 640},
 "anchors": [{"keywords": ["新對話", "新对话"], "region": {"left": -150, "top": -20, "right": 350, "bottom": 815}},
             {"keywords": ["語音", "语音"], "region": {"left": -305, "top": -710, "right": 215, "bottom": 75}}]}
```

- 規則自己的 `keywords`／`region`／`minScore` 是第一個錨點，`anchors` 是其餘的；每個錨點的 `region` 從它自己的文字框量，指向同一塊區域。舊的單錨點 JSON 不變。
- 辨識端把所有規則的錨點攤平成一張表（`redact::anchors`），`Seen.scores` 一個錨點一個分數。
- 同一格、同一規則的命中，區域 IoU ≥ `iou` 的合成一個命中（區域取聯集），再照原本的方式接進時段；所以標題與頁尾同時看到是一段，不是兩段。
- `opens: false` 的錨點只能延續、不能開新段。例：分享畫面規則以 Chrome 的「改為共用這個分頁」（講者離開被分享的分頁）或 Meet 的「還有另外 N 位使用者」開段，LINE 視窗蓋在前面時以「搜尋聊天」延續；但單獨打開 LINE 時不會把整個右半邊糊掉。不用「停止分享」開段：分享列整場都在畫面上，第一版以它開段時 0–5336 s 整個畫面都被糊掉（全片 10,231 s 每一刻都有遮罩，6,054.5 s 沒有 GT）；換成上述兩個錨點後，300–900 s 的對照片段 0 個時段，c2507–c2512 仍完整涵蓋。
- 錨點的選法：用 CTC 分數（不是貪婪解碼的字串）在實際影格上量。c2516 的 215 s 裡，Finder 只留下側欄下方的清單與頁尾，頁尾的「語音」分數 1.35–1.41（spike 量法），清單本身是私密內容，不當錨點；帳號名稱也穩定，但它是個資，而且在 LINE 裡也會出現，不採用。區域以每個 GT 框外加 10 px（比對以 4 px 格子算「完整」）反推。
- 報告：時段在少了某個先前命中過的錨點時仍繼續，記為 `anchorLost`（`missing` 列出不見的錨點），把「標題消失但區域還在」與「錨點換手」都標出來。

替代方案：把錨點寫成多條規則。覆蓋一樣是聯集，但每條規則各自結束，換手時沒有一段能說「標題不見了、靠頁尾撐著」，報告就標不出來。

### 沒有命中時的延續：先看留下的框，再看保持秒數

時段沒有任何錨點命中的取樣格，依序判斷：

1. `persisted`：最近一次命中時，區域內的文字框有 ≥ 3 個（`PERSIST_BOXES`）在這一格的同一位置仍有框（IoU ≥ 0.5）。這是「窗擋住標題，但清單原地不動」。只和最近一次命中比、不逐格更新，所以清單一捲動或換成別的視窗就不成立。不設時間上限：靜止的畫面（區域裡的側欄、選單不動）會讓它一直成立，整集實測單段最長 998 s（1 次命中）；但在第二輪第一次整集結果（仍是「停止分享」開段）上模擬把 `persisted` 截在最近命中後 60 s 或 120 s，分別有 6 與 4 個 GT 取樣格露出（c2524、c2526、c2527 的開頭），300 s 才 0 個，而沒有 GT 的遮罩時間只從 6,054.5 s 降到 5,356.5 s。漏遮優先，所以不截；長段落都在 `persisted` 裡，人工檢查從那裡看。
2. `held`：規則的 `hold` 秒數內，最近一次命中的區域（不是整段的聯集）裡還有任何文字框。這是安全網，負責兩種情況：所有錨點同時被誤讀超過 `bridge`，以及別的視窗短暫經過。
3. 都不成立：時段結束；之後只要上次的區域裡還有文字，就一路跟著（最多 600 s），報成一筆 `textRemains`（`at`..`to`）。開段時往前也一樣跟著。這是「可能結束得太早」的預警：第一輪 c2516 與 c2527 的漏遮，都會落在這種段落裡。

`hold` 的上限 600 s 與第一輪相同：大區域（LINE 視窗）關掉後，後面的視窗也有文字，無上限會一路延到片尾（第一輪片段上多遮從 30% 升到 67%）。`Merger` 保留 600 s 的文字框中心點（每格約一百個點）給往回找。

### 預設值往保護隱私的方向

| 參數 | 第一輪 | 現在 | 理由 |
| --- | --- | --- | --- |
| `hold` | 0 | 30 s | 時段晚結束只是多糊一點，早結束就露出私密內容；30 s 涵蓋短暫的誤讀與視窗經過，延續的格子都列在 `held`。第一輪整集估算：hold 30 比 0 多遮的時間比例見 Open Questions。 |
| `textRemains` | 只報一格 | 跟到文字消失（≤ 600 s） | 漏遮要在報告裡看得出範圍，不是一個時刻。 |
| `minScore` | 0.05 | 0.05 | 非命中最高 0.001，真命中最低 0.175；已在保守側。 |

### 取樣、盲區與邊界

在 `[start, end)` 每 `every` 秒取一格（預設 0.5 s，最小 0.04 s），時間取整到微秒，取「畫面上的那一格」（與 media-frames 同義）。兩個取樣格之間看不到，所以每段時段從「第一個命中格的前一個取樣格」開始、到「最後一個命中格的下一個取樣格」結束（夾在 `[start, end]`），盲區由延伸吸收，報告仍列出每段兩端各有一個 `every` 的不確定。

### 合併：IoU 與間隔；框移動就切段，不加 key

同一條規則，依時間掃過命中：一個命中與某個進行中時段的最後區域 IoU ≥ `iou`（預設 0.3）且時間差 ≤ `bridge`（預設 2 s）就併入，時段的矩形取所有命中的聯集；否則開新段。一格有多個命中時各自處理。被橋接的空白（兩個命中之間沒命中的取樣格）列入報告。

不用 key 的理由：mask key 是 clipFraction 上的 cubic-bezier 插值，框跳動時中間的格子會被插到半路，正好露出文字；`keyEpsilon` 0.002 在長 clip 上也逼 key 至少相隔數十秒。切段加上前後各延伸一格，相鄰兩段至少重疊兩個取樣間隔，遮罩不會空掉。代價是框移動時多遮一點，方向安全。

### 報告：每一段的證據與該人工檢查的地方

`ocr.status` 完成時回傳：

```json
{"spans": [{"id": "s1", "rule": "codex-sidebar", "sourceStart": 6587.5, "sourceEnd": 7968.5,
   "rect": {"x0": 446, "y0": 291, "x1": 896, "y1": 951}, "hits": 2510, "samples": 2762,
   "minScore": 0.06, "meanScore": 0.71, "bridged": [{"from": 6700.0, "to": 6701.5}]}],
 "report": {"every": 0.5, "samples": 20461, "start": 0, "end": 10230.581,
   "edgeUncertainty": 0.5, "recognized": 81234, "reused": 2101180,
   "rules": [{"id": "codex-sidebar", "hits": 9000, "spans": 12}],
   "review": [{"kind": "textRemains", "at": 7969.0, "span": "s1", "boxes": 14},
              {"kind": "nearMiss", "at": 4300.5, "rule": "codex-sidebar", "score": 0.02, "rect": {"x0": 1, "y0": 2, "x1": 3, "y1": 4}},
              {"kind": "bridged", "span": "s1", "from": 6700.0, "to": 6701.5},
              {"kind": "lowScore", "span": "s1", "at": 6612.0, "score": 0.06},
              {"kind": "neverMatched", "rule": "line-window"}]}}
```

`review` 的種類（共九種）：

- `anchorLost`：時段繼續，但先前命中過的錨點（`missing`）不見了：標題被擋、捲走，或錨點換手。
- `persisted`：時段因「上次命中的框還在原位」而延續的取樣格。
- `textRemains`：時段結束後（及開始前），沒有錨點但上次的區域裡仍有文字框的取樣格，從 `at` 到 `to`（最多 600 s），`boxes` 是緊鄰時段那一格的框數。這是「關鍵字消失但區域可能還在」。
- `nearMiss`：分數在 0.01..`minScore` 之間、沒有成為命中的框。
- `bridged`：被併入時段的空白。
- `held`：時段因 `hold` 被延長的取樣格（沒有命中，但矩形內有文字）。
- `lowScore`：時段內分數低於 `2 × minScore` 的命中。
- `neverMatched`：整個範圍沒有命中的規則。
- `decodeFailed`：解不出來的取樣格（時間）。

`review` 依時間排序，最多 1,000 筆；超過時回 `reviewTruncated: true` 與總數。

### 寫入：`addRedactionLayers` 一個指令，經 engine 對應時間與 clip 的 placement 換算位置

```json
{"op": "addRedactionLayers", "mediaId": "m1", "effectId": "concat.pixelate", "params": {"size": 32},
 "name": "Redaction", "spans": [{"sourceStart": 6587.5, "sourceEnd": 7968.5, "rect": {"x0": 446, "y0": 291, "x1": 896, "y1": 951}}]}
```

- 時間：對 active timeline 上每個播到 `mediaId` 的 Video clip（與 `map_source_times` 同一個判定，含 Enhance 複本的 offset），以 engine clip 的 `source_time_at` 求它播出的素材區間，與時段取交集，兩端經 `timeline_time_of` 換成 `timelineTime`；交集碰到 clip 的頭或尾時就用 clip 的頭或尾。一段 `sourceTime` 時段因此可以對到 0 個、1 個或多個 clip（剪成兩段、或同一素材出現兩次）。新增 `source_map::map_source_span`，只呼叫 engine，不自己做時間算術（a2.1）。
- 位置：`media-source` px 矩形先夾進 clip 的 crop（被裁掉的部分看不到），經 flip、`fitted_picture` 與 placement（scale、stretch、offset、rotation）換成 `output-frame` px；有 rotation 時取四角的外接矩形（多遮）；最後夾進畫面。換算是 `to_mask` 的 media-source 與 output-frame 兩個分支的正向組合，放在新函式 `mask_rect::media_to_frame`，以「正向換算再經 `to_mask` 的 output-frame 分支，等於 `to_mask` 的 media-source 分支」的往返測試綁住，不另寫一份公式。
- 寫成：每個 (時段, clip) 一個 Layer clip，`video_effects` 為 `effectId` 加 `params`，mask 為該 `output-frame` 矩形經 `to_mask`（Layer 的 media = 畫面尺寸、無 crop／placement，與 `setClipMaskRect` 對 Layer 的做法相同）。Layer 放在新增的 lane（疊在最上面），以區間著色分配，同一條新 lane 上的 Layer 互不重疊，所以不會被 `nearest_free_start` 移位。
- 整個指令在一個 `edit.apply` 裡，就是一個 undo 步驟；undo 後專案逐欄回到寫入前。
- 拒絕（整個指令不生效）：`spans` 為空（「沒有時段：不寫任何 Layer」）；`mediaId` 不在 bin；矩形不合法；交到的 clip 的 placement 有 key（沿用 DD-2 的拒絕）、啟用穩定化、或 stretch 且非直角旋轉（`to_mask` 的同一句）；`effectId` 不是畫面效果。跳過（不算錯）：clip 在隱藏的 lane、矩形完全被 crop 掉或完全在畫面外、時段沒有對到任何 clip。跳過的情形不回報給呼叫者（edit 回傳只有編輯後的狀態）；呼叫者可用 `timeline_read` 看寫入的 Layer。

替代方案：在 batch 裡組 `addLayerClip` + `setClipMaskRect`。batch 不能引用同一批新建的 clip id，`addLayerClip` 撞到既有 clip 時會被移到最近的空隙（時間跑掉就是漏遮），因此不可行。

### 介面：RPC `ocr.*` 背景 job，MCP 一個工具 `ocr_redaction`

- `ocr.start {path, mediaId, rules[], start?, end?, every?, iou?, bridge?}` → `{job, mediaId, start, end, every, samples}`。一次一個 job，另一個在跑時回 `busy`。
- `ocr.status {job?, from?}` → `{job, state, done, samples, received?, total?, spans?, report?, next?}`；`state ∈ {fetching, running, finished, failed, cancelled}`；`spans` 每頁 200 個，以 `from`／`next` 分頁。
- `ocr.cancel {job?}`。
- version capabilities 加 `ocr-redaction`；`version_names_what_the_build_serves` 的兩條清單各延長一項（照 media-frames 先例）。
- MCP `ocr_redaction`：給 `path`、`mediaId`、`rules` 就啟動；給 `job` 就繼續等；`cancel: true` 取消。每次最多等 `timeoutSeconds` 秒（預設 60，上限 600，與 transcription 工具同名），回傳目前狀態。經舊版視窗時，`version` 沒有 `ocr-redaction` 就在送出前回「請更新 Concat」，送出後若回 ``unknown variant `ocr.start` `` 也改寫成同一句。
- 寫入走既有的 `edit_apply`（新指令名稱只多一行列名）。

整集 2.8 小時是長工作，同步呼叫會卡住其他 API 呼叫者；沿用 transcription 的 job 與等待模式，不併入 export 的 Book。

### 效能：框的辨識結果跨格重用，影格在記憶體內解碼

- 螢幕錄影大部分時間靜止。每個偵測框若與上一個取樣格的某個框位置相差 ≤ 2 px、且框內像素的平均絕對差 ≤ 2（0..255），就沿用上一格的比對分數，不再辨識。報告的 `recognized` 與 `reused` 是兩者的計數。
- 寬度小於高度 1.2 倍的框不辨識（單一圖示、單字），關鍵字至少兩個字。
- 辨識的一批（8 個框）補到該批最寬的框、至少 64 px，不補到 PaddleOCR 的 320 px：13 格螢幕錄影上，補到 320 px 時辨識慢 1.6 倍，且最弱的關鍵字分數較低（0.175 → 0.488、0.244 → 0.739），非關鍵字框兩種寬度都 ≤ 0.001。
- 影格經 `concat_host::frames` 新增的 `each` 在記憶體內逐格交給 OCR，與 `take` 共用同一個走法（往前走或 seek），不寫影格檔、不占快取。

### 程式放哪裡

- `concat-vision/src/ocr.rs`（`infer` 後）：模型表、字典、偵測前後處理（DB：門檻 0.3、框分數 0.6、unclip 1.5）、辨識前處理（BGR、高 48、雙線性）、CTC 關鍵字比對、跨格重用。
- `concat-vision/src/redact.rs`（純函式，不需 `infer`）：規則、區域、合併、報告的型別與演算法，以假的偵測結果測試。
- `concat-api/src/ocr.rs`：請求驗證、job、模型下載、`ocr.*` 路由。
- `concat-project/src/commands/redaction.rs`、`source_map::map_source_span`、`mask_rect::media_to_frame`：寫入。
- 不新增 crate。

### 需要模型的測試以 `#[ignore]` 標記，環境變數指向模型資料夾

模型不進 repo，CI 與一般 `cargo test --workspace` 沒有模型。純邏輯（規則、合併、報告、換算、時間對應、指令）在一般測試裡；需要模型的（合成影片上的偵測誤差）標 `#[ignore]`，以 `CONCAT_OCR_MODELS=<資料夾> cargo test -- --ignored ocr` 執行，結果記入 tasks。

## Implementation Contract

- 行為：agent 經 `ocr_redaction` 啟動偵測，等到 `finished`，取得 `spans` 與 `report`；把 `spans`（可刪改）交給 `edit_apply` 的 `addRedactionLayers`；預覽與輸出在每個時段、每個播到該素材的 clip 上，對應的畫面區域被 pixelate。
- 介面：上面的 JSON 形狀；`ocr-redaction` capability；`media-source` px 寫死在 `rect` 與 `region`。
- 失敗：每種拒絕一句可讀的訊息；job 失敗時 `state: failed` 與 `error`；模型 sha256 不符時刪檔並失敗；`cancel` 後 `cancelled`。
- 驗收：
  - 合成影片（ffmpeg 在已知位置、已知時段畫字）：偵測框包住文字實際範圍、各邊外擴 ≤ 12 px（DB unclip 1.5 讓框比字大；實測外擴 2.0–8.7 px），時段兩端與實際出現時間相差 ≤ 1 個 `every`，且時段包含實際出現區間。
  - 座標鏈：placement 縮放、位移、crop、flip 的 clip，journey 以 `preview_frame` 證明文字區域被打碼、區域外像素不變。
  - 時間鏈：改速、剪成兩段時，Layer 的 `timelineTime` 與 engine 的對應一致。
  - GT：`docs/research/2026-11-06-ocr-redaction/` 的比對腳本讀 GT 與 `ocr.status` 的結果，報告每段 GT 被涵蓋的時間比例與面積比例、多遮的面積時間。
  - 沒有命中：`spans` 為空，`addRedactionLayers` 拒絕，時間軸不變。
  - undo：一次 undo 回到寫入前，專案 JSON 逐欄相同。
- 範圍：只新增；熱點檔沒有刪除行；不改 `ClipMask`、不改既有指令行為。

## Risks / Trade-offs

- [辨識品質] 12 px 灰字在 AV1 壓縮後很難辨識，單格可能漏。→ 時段合併的 `bridge` 與前後延伸吸收零星漏格；`nearMiss` 與 `textRemains` 指出可疑處。
- [關鍵字不在畫面] GT 有些時段中關鍵字不在畫面上（例：Codex 側欄沒有「已釘選」標題的版面、對話框蓋住側欄），只靠這兩個關鍵字不可能涵蓋。→ 比對報告逐段列出原因；規則可再加錨點（例：「新對話」），由 agent 決定。
- [多遮] 區域用位移資料，GT 本身也多遮；報告寫明多遮量。
- [placement 有 key] 拒絕而非猜測。→ 訊息指出 clip id；呼叫者可先移除 key 或改用 `setClipMaskRect` 的 `atTime`。
- [模型下載] 首次使用要約 21.5 MB 網路下載。→ 與 cutout 模型同一套 sha256 驗證；離線時 job 失敗並說明。
- [跨格重用] 框內像素小幅變化（游標閃爍）就會重新辨識，速度隨畫面變化而變。→ 報告 `recognized`／`reused`，效能任務以實測說明。

## Open Questions

- 耗時（已實測，Apple M5 Pro，兩個模型都在 CPU，`nice -n 19`，機器上同時有其他工作，load average 12–30）：6500–6800 s 片段 600 格，辨識行補到 320 px 時 291 s（0.485 s／格），補到 64 px 時 148.9 s（0.248 s／格）；整集 20,462 格 5,796.6 s（96.6 分鐘，0.283 s／格）。單獨解碼同樣 600 格 7.96 s（13 ms／格，VideoToolbox），所以限制因素是辨識：全新的一格 0.5–2 s，框沿用的一格 60–90 ms；整集辨識 417,684 個框、沿用 1,413,488 個（77%）。不寫影格檔：專案複本裡沒有產生 `cache/`，整個執行資料夾 22 MB。細節在 `docs/research/2026-11-06-ocr-redaction/README.md`。
- CoreML 辨識：8 格全新影格上（補 64 px）辨識 CPU 平均 1.52 s、CoreML 1.01 s（約 1.5 倍），但 CoreML 的偵測框數不同（111 vs 145），命中集合沒有對齊驗證，且整體每格時間有 77% 的框是沿用、不經辨識，整體加速會低於 1.5 倍。依本文件「執行」一節的條件，維持 CPU。未解：只換辨識（偵測留 CPU）的整集量測。
- GT（整集，hold 30 s 的估計）：Codex 的 GT 時間 94.3% 完整涵蓋、LINE 38.7%；19 段中 17 段完整。漏的原因：c2516 的 215 s 標題被 Finder 視窗蓋住、c2527 捲動後保持用完、c2507–c2511 的 GT 是瀏覽器右側整塊（不是 LINE 視窗，規則的區域不含上下兩條）。多遮主要是區域比手動框寬（沒有保持時，只有 0.4% 的 OCR 面積時間落在完全沒有 GT 的時刻）。`hold` 無上限時 LINE 一段一路延到片尾，多遮 86%：這是 `hold` 改成秒數上限的依據。
- GT 第二輪（整集，最終規則與預設值，程式 316e5c0f）：21 段 GT 每個取樣時刻都完整涵蓋；有遮罩的時間 7,663 s，其中 3,486.5 s 沒有 GT（第一輪 hold 30 估計為 4,556.5 s 與 614.5 s）。剩下的多遮主要是靜止畫面上的 `persisted`（單段最長 1,124 s）；截短它會漏遮，見「沒有命中時的延續」。耗時扣掉筆電睡眠後每格 0.260 s，與第一輪 0.283 s 相當。細節在 research README 的 Round 2。
