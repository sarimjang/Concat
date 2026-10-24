# Concat 自動打碼（依畫面內容產生遮罩）可行性評估

範圍：`/Users/slc_javi/My Projects/app_develop/repo-study/Concat`，排除 `src/patches/`。全程唯讀。
所有路徑相對 `src/crates/`，除非另註明。

---

## 1. 結論摘要

1. Concat 內建 **沒有** OCR、文字偵測、人臉偵測、物件追蹤。`concat-vision` 只做三件事：人物／物件「去背」(cutout) 的逐像素機率遮罩、SlimSAM 智慧筆刷、Real-ESRGAN 放大，外加一套**不靠模型**的相機穩定（Shi-Tomasi 角點 + 金字塔 Lucas-Kanade）。
2. 但它有三塊「可以直接借來做自動打碼」的基礎建設：
   - ONNX Runtime 推論層（CoreML／DirectML／NNAPI／CPU，已涵蓋四個平台）。
   - 「逐來源時刻一張灰階 PNG 遮罩」的快取格式與「分析 → 快取 → 渲染／匯出時讀取」管線。
   - 與 `Tracker` 同源的 LK 光流。
3. **現有 MCP 工具無法組成好解法**：
   - `effect_layer_add` 的調整層沒有 mask／區域欄位，只能整個畫面套。
   - `clip_mask` 的矩形遮罩支援 keyframe，但 keyframe 最小間距是「片段長度 × 0.002」，在 2.8 小時長片段上等於約 20 秒。
   - 所以只能「疊一份已打碼的複製片段 + 矩形 mask + keyframe」，且必須切成短片段。
4. 最佳路線是「新增一種 **Region 遮罩來源**，寫進現有 cutout 遮罩快取」，讓**一份**疊在上方的打碼片段整條時間軸都有效，遮罩逐 0.1 秒由資料決定、不靠 keyframe。

---

## 2. concat-vision 盤點（19 檔，其中 `stabilize/` 5 檔）

Crate 說明：`concat-vision/Cargo.toml:6`。`infer` feature 把 `ort` 隔離出匯出路徑：`concat-vision/Cargo.toml:13-14`、`lib.rs:61-69`。

| 模組 | 一句話 | file:line |
| --- | --- | --- |
| `lib.rs` | 模組總覽；`MASK_RATE = 10`（每來源秒 10 張遮罩）、`MODEL_SIZE = 256`、`MODEL_ID = "selfie-256"` | `concat-vision/src/lib.rs:76`、`:79` |
| `mask.rs` | 8-bit 機率圖（0 背景、255 主體），含取樣、柔化、PNG 讀寫；`is_blank()` = 所有值 < 10 | `mask.rs:15`、`:64`；`BLANK_BELOW` 在 `:10` |
| `store.rs` | 遮罩快取：`<project>/cache/masks/<fnv1a(media path)>-<subject>/<millis>.png`；`REACH_MS` 為 2.5 個分析步長內才算命中 | `store.rs:42`（路徑）、`:65`、`:29`、`:156`、`:186`（`resolved`） |
| `apply.rs` | `cut()` 把遮罩乘到 frame 的 alpha（多執行緒）；`highlight()` 上色預覽；`Mapping` 處理裁切／翻轉回來源分數座標 | `apply.rs:16`、`:74`、`:116` |
| `segment.rs` | 推論：`Kind::{Selfie, Person, Object}` 三個模型輸出機率圖 | `segment.rs:46`、`:57` |
| `runtime.rs` | ONNX Runtime 薄封裝：具名 f32 tensor 進出，掛平台加速器 | `runtime.rs:65`（`ready`）、`:89`（`Model`） |
| `onnx.rs` | 判斷此機器能否跑 ORT（舊版 Intel Mac 不行） | `onnx.rs:54` |
| `models.rs` | 可下載模型表 `ModelId::{Person, Object, BrushEncoder, BrushDecoder, Enhance}`，下載到 `<app data>/cutout-models/`，需 sha256 | `models.rs:24`、`:44` |
| `brush.rs` + `strokes.rs` | SlimSAM（Segment Anything 小型版）智慧筆刷；筆刷點成像素。**以點選的提示分割，非文字／類別偵測** | `brush.rs:47`、`:55`；`strokes.rs:39`、`:65` |
| `enhance.rs` | Real-ESRGAN 4× 放大（分塊、混合） | `enhance.rs:63`（`tiles`）、`:233` |
| `stabilize/track.rs` | **Shi-Tomasi 角點 + 影像金字塔 Lucas-Kanade 光流**；`Tracker` 逐幀推進。這是倉庫裡**唯一的追蹤基元**（追的是相機整體運動，不是物件） | `track.rs:28`（`Gray`）、`:175`（`Pyramid`）、`:222`（`flow`）、`:309`（`corners`）、`:462`（`Tracker`） |
| `stabilize/fit.rs` | 相似變換最小平方 + RANSAC 擬合 | `fit.rs:21`、`:130`、`:224` |
| `stabilize/path.rs` | 運動路徑高斯平滑、補償計算 | `path.rs:34`、`:289` |
| `stabilize/store.rs` | 量測結果快取（`cache/` 下 `motion`） | `stabilize/store.rs:31`、`:76`、`:99` |
| `stabilize/mod.rs` | 穩定化模組入口 | `stabilize/mod.rs:4` |

### 使用的模型與系統框架

| 項目 | 結論 | 證據 |
| --- | --- | --- |
| 推論框架 | ONNX Runtime（`ort =2.0.0-rc.13`） | `src/Cargo.toml:51` |
| 加速器 | Apple CoreML、Windows DirectML、Android NNAPI，其餘 CPU | `concat-vision/Cargo.toml:27`（CoreML）、`:40`（DirectML）、`:43`（NNAPI） |
| Intel Mac | 退用 ORT 1.23.2 且 `load-dynamic` | `concat-vision/Cargo.toml:60` |
| 內建模型 | MediaPipe Selfie Segmentation（Apache-2.0），`include_bytes!` | `concat-vision/models/NOTICE.md` |
| 下載模型 | RVM MobileNetV3（**GPL-3.0**）、IS-Net（Apache-2.0）、SlimSAM encoder／decoder（Apache-2.0）、Real-ESRGAN general x4v3（BSD-3） | `models/manifest.toml:40-84` |
| 語音 | whisper.cpp（whisper-rs）、sherpa-onnx（Kokoro TTS） | `concat-speech/src/transcribe.rs:4`、`concat-speech/Cargo.toml:46`、`:51` |
| Apple Vision | **無**。`objc2` 只用在 `concat` 主程式（檔案管理器等），不涉及 Vision framework | `concat/Cargo.toml:103` |
| OCR／文字偵測／人臉／物件追蹤 | **皆無**（見第 7 節搜尋紀錄） | |

---

## 3. 調整層（effect layer）與 mask 能力：逐項確認

### 3.1 調整層只作用於 mask 區域？ 結論：**不行**

| 事實 | file:line |
| --- | --- |
| 調整層是 `ClipKind::Layer`，無媒體；效果鏈在 `video_effects`，強度 = `opacity`，淡入出 = ramp | `concat-project/src/model.rs:61-66` |
| 匯出解析時，Layer 只取 `effects`／`strength`／`ramp_in`／`ramp_out`，**完全沒讀 `clip.mask`**，且立刻 `continue` | `concat-export/src/resolve.rs:299-312` |
| `Treatment` 結構欄位：`start`／`end`／`track`／`effects`／`strength`／`ramp_in`／`ramp_out`，沒有 mask／region | `concat-export/src/resolve.rs:215-225` |
| 渲染端 `PlannedTreatment`：`track`／`effects`／`strength`，同樣沒有 | `concat-render/src/plan.rs:717-726` |
| 展平時 Layer 只帶 effects／opacity／fade，mask 被丟掉 | `concat-export/src/flatten.rs:65-76` |
| MCP 說明：「it treats everything beneath it」、要作用在單一片段請設該片段 `videoEffects` | `concat-mcp/src/tools.rs:388-392` |

所以 `effect_layer_add` + `clip_mask` 的組合**無效**：調整層沒有遮罩通道。

### 3.2 mask 是否支援 keyframe？ 結論：**支援，但有兩個限制**

- 可動畫的 mask 屬性：`maskX／maskY／maskWidth／maskHeight／maskRotation／maskRoundness／maskFeather`（`concat-project/src/model.rs:1037-1056`）。`opacity` 也可 key（`:1048` 一帶）。
- MCP 暴露：`keyframe_set`（`concat-mcp/src/tools.rs:375-380`）、`clip_mask`（`:321-330`）。
- 實作者在管線中的位置：效果鏈先跑，然後 mask 與淡入出加權（`concat-render/src/plan.rs:21`）。

**限制 1（致命）：key 的 `at` 是片段長度的分數，且 `KEY_EPSILON = 0.002`**
（`concat-project/src/model.rs:1276`；取代邏輯 `:307-312`、`:362-372`）。
兩個 key 距離 < 0.2% 片段長度會被視為同一個而被取代。
2.8 小時片段 = 10080 秒 → 最小間距約 20 秒；若切成 1 分鐘片段 → 0.12 秒。
所以要在長片段上做精細的遮罩動畫，必須先切成短片段，這正是你痛點 (c)。

**限制 2：沒有 hold／step 內插**。`KeyEase` 只有 cubic-bezier 四點（`model.rs:1195-1235`），無法精確做階梯。要「瞬間開關」得用相隔一格的兩個 key（又受限制 1）。

**座標單位**：mask 的 x／y 是「從畫面中心起算、佔畫面**寬**的分數」，width／height 是「佔**短邊**的分數」（`model.rs:882-911`）。所以 agent 手上的像素框 `(x0,y0,x1,y1)` 需要換算：
`maskX = ((x0+x1)/2 − W/2)/W`、`maskY = ((y0+y1)/2 − H/2)/W`（注意 y 也除以寬）、`maskWidth = (x1−x0)/min(W,H)`、`maskHeight = (y1−y0)/min(W,H)`。MCP 沒有像素座標 API，這是 P0 要補的。

### 3.3 目前可行的 MCP-only 替代解（不改碼）

```
lane 2:  [overlay: 同一支影片, muted, videoEffects=[pixelate 32], clip_mask 矩形, keys]
lane 1:  [原片段，未處理]
```

- overlay 是複製片段，區域外 mask 為透明，下層原片段透出，所以「只打碼 mask 內」成立。
- 整條時間軸需要的是「每種目標一份 overlay」（Codex 側欄一份、LINE 一份），而不是「每時段一份」。
- 但要靠 keyframe 開關與移動，受限制 1 約束，需把 overlay 切成 ≤1 分鐘小段；2.8 小時 ≈ 170 段 × 2 類，管理量與現況相當，只是少了複製。
- 結論：**只能小幅改善痛點 (b)，無法解決 (a)(c)**。

---

## 4. 其他相關基礎建設（可重用）

| 能力 | 位置 | 用途 |
| --- | --- | --- |
| 來源抽幀 `still_at(path, seconds, width)` | `concat-host/src/media.rs:818` | P0 `media.frames` 的現成基底 |
| 影片條 `filmstrip` ／ `filmstrip_between` | `concat-host/src/media.rs:396`、`:414` | 多張縮圖 |
| 解碼選項：`starting_at`／`scaled_to`／`at_rate`／`limited_to` | `concat-media/src/decode.rs:177-195` | 以 2 秒間隔串流抽幀，不用 ffmpeg 外部程序 |
| 探測 | `concat-media/src/probe.rs:90`；API `media.probe` `concat-api/src/message.rs:146` | |
| 分析驅動樣板（執行緒、進度、取消、Tripwire、續跑） | `concat-host/src/cutout.rs:239`（`Cutouts::analyse`）、`concat-host/src/stabilize.rs:144`（`Stabilizers::analyse`） | 新分析器照抄 |
| 匯出前自動補分析 | `concat-api/src/lib.rs:723-730`；進度 stage `"cutout"` 在 `concat-api/src/job.rs:67`、`message.rs:429` | 無頭（MCP／server）也會先跑分析 |
| 遮罩進入渲染：在解碼後、放置前 `job.cut()` | `concat-export/src/lib.rs:1796-1805`；`concat-export/src/resolve.rs:21-83` | 遮罩乘在 alpha，**早於** 效果鏈 |
| cutout 可由 `edit_apply` 設定 | `concat-project/src/commands/mod.rs:529`（`SetClipCutout`）；MCP 無專用 `clip_cutout` 工具 | |
| pixelate 實作 | `concat-effects/packages/concat.pixelate/effect.wgsl:7-19`；param `size` 2–64 `effect.toml` | 16 次 bilinear taps／方塊，alpha 預乘平均 |
| 其他模糊 | `concat.gaussian-blur` 等 | |
| MCP 工具表／命名 | `concat-mcp/src/tools.rs:236-262`（method 定義）；API 請求 `concat-api/src/message.rs` | 新增工具的位置 |
| ffmpeg 濾鏡白名單含 `ocr` 字串 | `concat-effects/src/filters.rs:228` | **只是在「禁用清單」測試裡**，不是 OCR 功能 |

### 兩個與 P1 設計直接相關的陷阱

1. **空遮罩 = 顯示整張原圖**：`store.rs:220-222`（非 corrected 且 `is_blank()` → `None`）→ `resolve.rs` 的 `cut()` 回 `None` → `export/lib.rs:1796-1805` 用原 frame。對去背正確，對「只打碼區域」**相反**：沒偵測到目標的時刻，overlay 會把**整張圖**都打碼。Region 來源必須有自己的空值語意（空 = 全透明）。
2. **遮罩先於效果鏈**：打碼 overlay 的 alpha 先被切成矩形，pixelate 再對「矩形邊緣 + 透明」做預乘平均，邊緣會被 32px 方塊格線軟化／縮進。要嘛把矩形對齊到 block 格線外擴，要嘛 Region 路徑改成「效果鏈先、遮罩後」（`plan.rs:21` 的 clip 形狀 mask 就是這個順序，可複用 `PlannedLayer.mask`）。

---

## 5. 分階段方案

圖例：diff 為作者估計值，非實測。

### P0：最小可行（讓 agent 少繞路，不引入模型）

| 項目 | 內容 |
| --- | --- |
| 目標 | 砍掉 ffmpeg 外部抽幀；提供像素座標 mask 輸入；縮短 overlay 切段 |
| 新增 API | `media.frames`：`{path, start, end, interval, width}` → 寫 PNG 到指定資料夾並回傳檔名＋時間；`clip_mask` 增 `rectPx: [x0,y0,x1,y1]`＋`frameSize`，內部換算第 3.2 節公式 |
| 可選 | `keyframe_set` 增 `hold: true`（兩個 key 之間階梯），並放寬 `KEY_EPSILON` 為「依片段秒數」而非分數（例如 ≥ 1 frame） |
| 改動檔案 | `concat-api/src/message.rs`（+`Request::MediaFrames`，約 25 行）、`concat-api/src/lib.rs`（dispatch，約 40 行）、`concat-host/src/media.rs`（以 `still_at` 迴圈或單一 `Decoder` + `at_rate`，約 80 行）、`concat-mcp/src/tools.rs`（工具表＋schema＋測試，約 50 行）、`concat-server/src/json.rs` ／ grpc 對應（約 40 行）、`concat-project`（`rectPx` 換算於 MCP 層即可，約 30 行） |
| 預估 diff | **250–400 行**（含測試）；`hold` ＋ KEY_EPSILON 重構另 +150–250 行，且動到資料模型（需 schema 版本評估） |
| 跨平台 | 全平台。純 ffmpeg 解碼（`concat-media`），Android 同路徑 |
| 依賴／授權 | 無新依賴。AGPL 無疑慮 |
| 效果 | agent 仍需自己做 OCR（痛點 a 只解一半），但 mask 與抽幀都在 Concat 內；痛點 b、c 未解 |

### P1：內建 OCR／區域偵測 → 產生時段＋遮罩（主要價值）

建議的**資料流**（沿用 cutout 快取，不新增 keyframe）：

```
 media ──decode 每 0.5~2s──> OCR/偵測 ──框(分數座標)──> 時段合併(IoU)
                                                          │
          cache/masks/<hash>-region-<name>/<ms>.png  <────┘   (0 = 不打碼, 255 = 打碼)
                                                          │
 上方 overlay 片段(同媒體, muted, pixelate) ──job.cut()──> 只有矩形區域有 alpha
```

兩種做法，建議 **A**：

**A. 新增 `Subject::Region` ＋ `RegionSpec`（資料驅動，一份 overlay）**

| 項目 | 內容 |
| --- | --- |
| 新模組 | `concat-vision/src/detect.rs`（文字偵測＋可選識別）、`concat-host/src/redact.rs`（分析驅動，抄 `cutout.rs:239`）、`concat-vision/src/region.rs`（框 → 灰階遮罩，含 IoU 合併、時間平滑、閉合小缺口） |
| 修改 | `concat-project/src/model.rs`：`Subject` 加 `Region`（`:457`）、`Cutout` 加 `region: Option<RegionSpec>`（`:426`）— 規格含 `anchors: Vec<String>`（錨點關鍵字）、`pad`、`merge_iou`、`expand_to_block`；`store.rs:220` 空遮罩語意；`concat-api/src/lib.rs:723`、`job.rs:67` 加 stage `"redact"`；`concat-mcp`：`clip_redact`（設定）、`media_ocr`（回傳文字框，供 agent 自己判斷） |
| 預估 diff | detect 約 700–1000、region 約 250、host 約 350、model／commands／schema 約 250、API／MCP／server 約 300、UI 面板另計（可延後）→ **約 1,800–2,400 行（無 UI）**；含 UI 約 3,000 |
| 一份 overlay | 使用者只需在「原片段上方」放一份同媒體 muted 片段，套 pixelate，`SetClipCutout`（Region）。痛點 (c) 解決；(b) 視窗移動因為遮罩逐 0.1 秒更新而解決 |

**B. 只做 `media.ocr` API，遮罩仍由 agent 組（較省）**

| 項目 | 內容 |
| --- | --- |
| 做法 | 回傳 `[{t, text, box(分數), conf}]`；agent 沿用現有 IoU 合併流程，但直接呼叫 Concat |
| 預估 diff | detect 約 700–1000 ＋ API／MCP 約 200 → **約 900–1,200 行** |
| 效果 | 只解 (a)；(b)(c) 仍在 |

**OCR 引擎選項（跨平台關鍵決策）**

| 選項 | macOS | Windows | Linux | Android | 授權／風險 |
| --- | --- | --- | --- | --- | --- |
| **PaddleOCR（PP-OCRv4/v5）ONNX，走現有 ORT**（det + rec，多語含中日韓） | OK（CoreML） | OK（DirectML） | OK（CPU） | OK（NNAPI；需驗算子支援） | 模型 Apache-2.0，可進 `manifest.toml` 下載（需 sha256 與 mirror release）。字典與後處理要自寫（CTC decode、DB postprocess）。**單一程式碼路徑，推薦**。需注意 manifest 採「模型不進 bundle、首用下載」(`manifest.toml:1-9`) |
| Apple Vision（`VNRecognizeTextRequest`） | 最佳品質、零模型 | 無 | 無 | 無 | 僅 macOS／iOS，需 `objc2-vision` 新依賴與 `cfg(target_vendor="apple")`；agent 現行就是用它，但無法跨平台 |
| Windows.Media.Ocr | 無 | OK | 無 | 無 | 需 `windows` crate；語言包依系統 |
| Android ML Kit | 無 | 無 | 無 | OK | 需 JNI（`concat-android` 已有 `jni`）；Google Play services 依賴，授權非開源，與 AGPL 無衝突但分發需評估 |
| Tesseract | OK | OK | OK | 難 | 需 C 函式庫與語言資料，中文品質與速度差，不推薦 |
| 純 Rust `ocrs` | OK | OK | OK | OK | 只英文／拉丁字母為主，不適合中文 UI |

建議：**主線 PaddleOCR ONNX**（單一路徑，所有平台共用 `runtime.rs:89`），macOS 可再加 Apple Vision 當可選加速後端（`cfg(target_vendor="apple")`，+約 200 行）。

**效能估算**（需實測，標 [UNVERIFIED]）：

- 2.8 小時、每 2 秒一格 = 5040 格，agent 目前 5115 張，量級一致。
- PP-OCR det（mobile）在 CPU 約每張 50–150 ms；整體 4–12 分鐘；CoreML／DirectML 更快。可先以低解析度（如 960 寬）偵測，只在命中錨點時精讀。
- 區域遮罩需 0.1 秒一張（`MASK_RATE`），不可逐格偵測；應「偵測點 2 秒 → 時段合併 → 時段內以固定框填滿遮罩」，只在邊界附近細化。這與 agent 現行流程等價但全在 Concat 內。

**授權風險（AGPL-3.0-or-later，`src/Cargo.toml:9`）**

- 程式碼：自行實作或使用 MIT／Apache 依賴皆可併入 AGPL。
- 模型：必須納入 `THIRD_PARTY_NOTICES.md`（現有做法）與 `manifest.toml` 的 `licence` 欄位。PaddleOCR 權重 Apache-2.0，可。避免 AGPL 不相容或非商用條款的模型（例如某些社群權重的 CC-BY-NC）。
- 現有 `cutout-person` 為 GPL-3.0（`manifest.toml:45`），與 AGPL 3.0 §13 相容，專案已處理（`THIRD_PARTY_NOTICES.md:12`）。
- CLA（`CLA.md`）存在，外部貢獻需簽署。
- **隱私**：打碼功能的對象是敏感資訊。OCR 必須在本機執行，不得外送；建議在 `manifest` 描述與 UI 明講。

### P2：追蹤＋keyframe 遮罩

| 項目 | 內容 |
| --- | --- |
| 目標 | 視窗移動／縮放時遮罩跟隨；並可匯出為 keyframe 以便人工微調 |
| 做法 1（便宜） | 重用 `stabilize/track.rs` 的 `Pyramid::flow`（`:222`）＋`corners`（`:309`）：在框內取角點，逐幀 LK 追蹤，RANSAC 擬合相似變換（`fit.rs:224`），更新框。螢幕錄影的視窗平移／縮放這方法很穩（紋理豐富、無遮擋）；視窗被其他視窗遮住時失敗，需用 OCR 錨點重新初始化（drift 防護） |
| 做法 2（精確） | 每個偵測點重新 OCR 校正，LK 只負責偵測點之間 |
| 做法 3（通用物件追蹤） | 引入 ONNX 追蹤模型（OSTrack／NanoTrack 等），螢幕錄影非必要，風險高 |
| keyframe 輸出 | 新增 `Command::SetClipMaskTrack`：把軌跡簡化（Douglas-Peucker）成 `ClipKey` 列。**先解決 `KEY_EPSILON` 與 hold 問題（P0 可選項）**，否則長片段無法承載 |
| 新增檔案 | `concat-vision/src/track_region.rs`（約 400–600 行）、`concat-host/src/redact.rs` 擴充（約 200）、命令／API／MCP 約 250、測試 fixtures 約 200 |
| 預估 diff | **約 1,000–1,500 行** |
| 跨平台 | 純 CPU 算術，全平台；不需新模型（做法 1） |
| 風險 | LK 追蹤在「視窗內容大幅變化（切換聊天）」時角點失效 → 必須以 OCR 錨點重置；2.8 小時累積漂移 |

### 推薦順序

```
P0 (2-3 天)  media.frames + rectPx           → agent 去掉 ffmpeg，立即可用
P1-B (1 週)  media.ocr (PaddleOCR via ORT)   → agent 去掉 ocrmac，跨平台
P1-A (2 週)  Subject::Region + 單一 overlay   → 解 (b)(c)，agent 只下 1~2 個指令
P2   (1 週)  LK 追蹤 + keyframe 匯出          → 視窗移動
```

---

## 6. 未解事項與風險

1. **未實測任何建置／模型**：全程唯讀，估算 diff 與效能皆為推估，標 [UNVERIFIED]。
2. **PaddleOCR ONNX 在 CoreML／NNAPI 的算子支援**未驗證；失敗時 `runtime.rs` 會退 CPU，但需實測延遲。
3. **效果鏈與遮罩順序**（第 4 節陷阱 2）需決定：Region 路徑是否改為「效果先、遮罩後」。需讀 `concat-render/src/gpu.rs` 的實際 pass 順序確認（本次僅由 `plan.rs:21` 註解推得，未逐行驗證 GPU 與 CPU 兩條路徑一致）。
4. **KEY_EPSILON 與資料模型相容性**：改成秒為單位會動 `.concat` 專案檔語意，需遷移策略。
5. **無頭模式（MCP／server）能否載入 ONNX 模型**：`concat-api/src/lib.rs:294` 已建立 `Cutouts`，推測可行，但模型下載需網路與 app data 目錄，未實測。
6. **MCP 目前沒有 `clip_cutout` 工具**，只能走 `edit_apply` 的 `setClipCutout`（`tools.rs` 中無對應命令條目）；P1-A 需新增。
7. **UI 不在評估內**：Studio（Slint）面板、時間軸顯示等需另估。
8. **隱私與合規**：自動打碼是「盡力而為」；漏偵測會洩漏。建議輸出「偵測覆蓋率報告」並提供 `preview_frame` 抽查（現有 `tools.rs:461`）。
9. 專案另有 `/Users/slc_javi/My Projects/app_develop/repo-study/concat`（小寫）為額外工作目錄，本次未納入。

---

## 7. 搜尋紀錄（找不到的項目與實際搜過的範圍）

**目錄**：整個 repo 根（`assets audit docs models scripts src`）；`src/crates/` 下全部 16 個 crate（`concat concat-android concat-api concat-cli concat-core concat-effects concat-export concat-host concat-mcp concat-media concat-project concat-render concat-server concat-speech concat-text concat-vision`）；`concat-vision/{src,src/stabilize,models}`；`models/manifest.toml`；`concat-effects/packages/`（全部 effect 目錄清單）。排除 `src/patches/`、`Cargo.lock`。

**Pattern（rg，大小寫不分）**：
`ocr\b|text.?detect|face.?detect|object.?track|VNRecognize|VNDetect|objc2.?vision|tesseract|paddle|craft|yolo|rten|ocrs|windows.?media.?ocr|mlkit|ml_kit`
結果：只命中 `concat-effects/src/filters.rs:228`（ffmpeg 濾鏡禁用清單裡的 `"ocr"` 字串）與無關的自然語言字串（`craft` 在翻譯檔／README 等）。
另搜：`redact|mosaic|pixelat|blur.*face|privacy`（README；僅 pixelate 效果）、`objc2|core-?video|Vision\.framework`（Cargo.toml；僅 `concat/Cargo.toml` 的 objc2/objc2-foundation，與 Vision 無關）、`ClipKind::Layer`、`Treatment`、`KEY_EPSILON`、`BLANK_BELOW`、`is_blank`、`Subject`、`Cutouts::`、`Stabilizers::`、`"media.probe"|"preview.frame"`。

**結論**：倉庫內沒有 OCR、文字偵測、人臉偵測、通用物件追蹤；也沒有任何「區域限定的調整層」。
