# Concat 功能負責邊界（Spectra 步驟 0）

> 狀態：baseline（as-is）已建立於 `docs/spectra/specs/*/spec.md`（10 個 baseline capability，皆 `spectra validate --specs` valid）；另有規劃中的新 capability（b 表「新」）。
> 本檔是**所有後續 Spectra change 的上位約束**：詞彙、capability 負責人、change 範圍、波次、防污染流程。
> 任何 proposal 與本檔衝突時，先改本檔（需 user 核可），再改 proposal；不得在 proposal 內自行重新定義本檔的詞彙。
>
> 引用格式：`spec <capability>:<行>` 指 `docs/spectra/specs/<capability>/spec.md` 的行號；程式碼路徑相對於 `src/crates/`；以 HEAD e47a1051 為準。

```text
                 ┌──────────── 步驟 0（本檔）────────────┐
                 │ 詞彙 · owner 表 · change 清單 · 波次   │
                 └───────────────────┬───────────────────┘
   Quick-fix 車道（W0，不開 change）  │
   1.1–1.4 · 2.3 · 2.5 · 3.1 · 3.3 · 4.1(a)│  ← 必須在擁有該 capability 的 change propose 前完成
                                     ▼
 W1 地基：export-timeline-and-queue · linked-retime · source-time-mapping · mask-pixel-rect · media-frames-api
          · jev-client
                                     ▼  （各自前置 archive 後）
 W2：effect-layer-mask · keyframe-time-precision · timeline-markers-chapters · preview-auto-quality
     · project-ownership-handoff · jev-settings · jev-mcp-tools · asset-search（前置 9.5 spike 達標）
                                     ▼
 W3：ocr-redaction · mask-tracking · chapter-overlay-clip · region-matte（條件式，D-5 = B）
                                     ▼
 W4（只在 D-5 = B 時存在）：ocr-redaction 順延到此（前置 region-matte 在 W3）
```

---

## a. 共用詞彙（Glossary）

每個詞彙分三欄：**現況定義**（baseline spec + 程式碼 file:line）、**標準名稱**（之後所有 proposal / spec delta / API 參數 / MCP 說明 MUST 使用）、**禁止事項**。

### a1. 座標空間

Concat 現有**四個**座標空間，不是兩個。報告 B/C 把「畫面」等同輸出 frame，這是錯的（見 a1.2）。

| 標準名稱 | 現況定義 | 原點 / 軸向 | 單位 | 證據 |
| --- | --- | --- | --- | --- |
| `output-frame` | 時間軸輸出畫面：active timeline 的 `video.width × video.height` 像素格；preview tier 只是它的縮放 | 左上 (0,0)，x 右、y 下 | `px`（整數像素）或 `fraction`（0..1，各軸除以自己的寬/高） | spec preview-rendering:41-47；concat/src/studio.rs:2773-2777；concat-api/src/lib.rs:984-985 |
| `clip-picture` | clip 自己的畫面：crop 與 flip 之後、placement（scale/offset/rotation/stretch）之前；尺寸 = `Geometry.fitted`（crop 矩形以 contain 方式 fit 進 output-frame，未乘 scale/stretch） | **中心**原點，x 右、y 下 | `mask-units`：x = 畫面**寬**的比例；y = 畫面**高**的比例；width/height/feather = 畫面**短邊**的比例 | spec clip-mask:9-14、:90-95；concat-project/src/model.rs:917-952；concat-core/src/mask.rs:100-108、:211-214；concat-render/src/plan.rs:349-359、:621-635 |
| `media-source` | 素材原始畫面（as shot），crop/flip 之前 | 左上 (0,0)，x 右、y 下 | `fraction`（cutout 遮罩用）；`px` = 解碼後的素材像素 | spec vision-analysis:9-14、:68-73；concat-vision/src/lib.rs:39-45；concat-vision/src/apply.rs:10-43（`Mapping` 反做 flip 再反做 crop） |
| `stabilize-space` | 穩定化追蹤內部座標 | 中心原點，y 下 | frame 高 = 1 | spec vision-analysis:172-177；concat-vision/src/stabilize/mod.rs:25-28；stabilize/track.rs:498-503 |

**a1.1 單位標籤（MUST）**：任何新 API 參數若帶座標，必須同時帶 `space ∈ {output-frame, clip-picture, media-source}` 與 `unit ∈ {px, fraction, mask-units}`，或在 schema 中寫死其中一組並在說明寫明。`stabilize-space` 只限 vision 內部，不得出現在 API。
bd 3.4 原稿的 `space:'frame'|'source'` 改稱 `output-frame` / `media-source`。

**a1.2 已知錯誤公式（MUST NOT 沿用）**：報告 C §3.2 寫 `maskY = ((y0+y1)/2 − H/2)/W`，y 除以**寬**，這是錯的。程式碼的 y 除以**高**：concat-core/src/mask.rs:214、model.rs:935-936。bd 3.4 描述中的 `w=(x1-x0)/1080` 是「短邊 = 輸出高」的特例，只在 `Geometry.fitted` 等於 1920×1080 時成立。所有換算一律以 `Geometry.fitted` 為準。

**a1.3 `output-frame` → `clip-picture` 會隨時間變**：這個換算取決於 clip 的 placement，而 scale/offsetX/offsetY/rotation 可以設 key（spec keyframes:9-14）。因此一個 px 矩形換成 mask 時，結果與時間有關。處理方式（拒絕／在指定時間換算／逐 key 換算）由 `mask-pixel-rect` 的 design.md 決定（見 f2 的 DD-2）。

**a1.4 沒有媒體的 clip，畫面空間未定義**：`ClipKind::Layer`（畫面效果層）沒有媒體，也沒有 `Geometry.fitted`，所以 `clip-picture` 對它沒有定義。由 `effect-layer-mask` 的 design.md 決定，並以 **effect-layers** spec delta（ADDED requirement）落實，不寫入 clip-mask；建議令 Layer 的 `clip-picture` 等於 `output-frame`（DD-5）。在那之前，任何 change 都不得假設 Layer 有 mask 空間。**（已解除：effect-layer-mask 2026-11-06 archive，DD-5 定案為 `output-frame`，見 effect-layers「Layer mask space and states」。）**

### a2. 時間域

| 標準名稱 | 現況定義 | 單位 | 證據 |
| --- | --- | --- | --- |
| `timelineTime` | 時間軸上的秒數。`Clip.start` / `duration`、captions、preview、export 都用它 | f64 秒；export 內部量化到輸出 frame grid（Rational） | spec clip-timing:9-14；spec preview-rendering（shared：FrameSpec.time）；concat-project/src/model.rs:2283-2286；concat-export/src/resolve.rs:237-239、:334-365 |
| `sourceTime` | 素材內的秒數；`Clip.source_start` 是 in-point | f64 秒（core 端用 Rational） | spec clip-timing:9-14；model.rs:2288；concat-core/src/timeline.rs:63-74 |
| `clipFraction`（線上欄位名 `at`） | clip **timeline 長度**的比例 0..=1，`fraction = clamp((t − start)/duration, 0, 1)`。ClipKey、effect ParamKey、SpeedPoint **三者共用** | 無單位 | spec keyframes:21-26；concat-project/src/model.rs:1308-1309、:1330；concat-core/src/timeline.rs:240-248；effect：concat-export/src/lib.rs:2009-2053 |
| `maskCacheTime` | cutout 遮罩快取的時間 = `sourceTime` 的毫秒值，落在 100 ms 格（MASK_RATE = 10）上，檔名 `<millis:09>.png` | ms | spec vision-analysis:20-25、:36-41；concat-vision/src/lib.rs:77-80；store.rs:64-67、:153-171 |
| `layerSpan` | Treatment 的生效區間：`timelineTime` 量化到 frame grid 後的半開區間 `[start, end)` | Rational 秒 | spec effect-layers:71-76；resolve.rs:334-365 |

**a2.1 映射方向（MUST）**：

- `timelineTime → sourceTime` 只能經由 `Clip::source_time_at`。它是半開區間；hold 時回 `source_start`；有曲線時用 `consumed(x)*duration`。見 spec time-mapping 的「Timeline-to-source map is defined once in the engine」；concat-core/src/timeline.rs:313-332。現況中 engine 與 renderer 經由它；GUI 的 playhead 換算也已由 `source-time-mapping` 改為經由它，包括 `Studio::source_at_playhead`（cutout 筆刷記錄的時間、cutout 空白提示、筆刷點的穩定化校正、Enhance 的「預覽這一格」）與 `Studio::freeze_at_playhead`（凍結畫格），見 concat/src/studio.rs 的 `source_held_to` 與 spec time-mapping 的「GUI reads the source time under the playhead through the engine map」。仍未經由它的瞬間換算各有 bd 追蹤：GUI 拖曳 head trim 的即時回饋（concat-egy.3.12）、GUI 時間軸 clip 的波形與濾鏡條（concat-egy.3.13）、輸出轉場的 `last_frame_held` 忽略平滑曲線的 slope（concat-egy.3.14）。clip-timing 的編輯規則（head trim、split、FreezeFrame 指令、MergeClips）與輸出的聲音分段依曲線計算，由各自的 spec 定義；`source_start + duration × speed` 是素材長度（a2.2），不算繞道。新程式碼 MUST NOT 新增繞道。
- `sourceTime → timelineTime` 只能經由 `Clip::timeline_time_of`：`source_time_at` 的反函式，同樣是半開區間；hold 的 clip 沒有答案；曲線用二分搜尋反解，取整到微秒。見 spec time-mapping 的「Source-to-timeline map is defined once in the engine」；concat-core/src/timeline.rs:349-368。由 `source-time-mapping` 定義：專案層是 `concat_project::source_map::map_source_times`（組出引擎 Clip 再呼叫）；對外是 RPC `timeline.mapSourceTime(mediaId, sourceTimes[], timelineId?)`，每個時間回傳全部命中 `{clipId, trackId, timelineTime, clipStart, clipEnd, hidden}`，可能 0 個或多個（spec time-mapping 的「Mapping a media item's source time onto a timeline」）；MCP 是 `timeline_map_source`。GUI 轉錄放字幕（concat/src/panes/captions.rs 的 `caption_span`）與 MCP `captions_add` 的素材時間模式都經由它。其他 change 一律呼叫它，**MUST NOT** 自寫 `start + (src − sourceStart)/speed`。
- 依 **D-12（`c-1`，2026-11-23 user 核可）**，時間映射明確採雙域分工：`concat_project::source_map::engine_clip` 保留 clip 的微秒時間，專供專案編輯連動（`linked_retime`）、音訊輸出（`audio_pieces`）、轉錄字幕（`captions_add` 與 GUI 轉錄）、波形讀取與 `timeline.mapSourceTime`（含跨剪點 `run` 判定）使用；影片輸出／預覽（`concat_export::resolve::build_timeline`）與面向影片畫格的 GUI 讀取路徑（`source_at_playhead`、`freeze_still`）則透過共用量化邏輯（`quantise_video_time`、`video_engine_clip`、`video_source_at`）依活動時間軸的輸出 `FrameRate` 對齊幀格後再進入引擎映射（見 concat-egy.3.15 與 `time-mapping` spec）。

**a2.2** 變速語意（source covered 不變，duration 改變）屬 `clip-timing` 定義，見 spec clip-timing:21-43；properties.rs:166、:173、:370-376。

### a3. Ripple

| 項目 | 現況定義 | 證據 |
| --- | --- | --- |
| 範圍 | 2026-10-24 盤點時是 **lane**：只影響同一 `track_id`。上游 1385c36b（2026-10-26 同步）加入 **linkage**：時間軸層級的開關，預設開，關閉時文件存 `linkage: false`。開著時，主軌（最低一條有影片或靜態圖的 lane）的 ripple 會帶動其他 lane：<br>• 變更點之後的 clip 跟著移。<br>• 跨越變更點的 clip 不動。<br>• 完全落在被移除範圍內的字幕／標題被刪除。<br>• 主軌加速被當成移除舊範圍的尾端（concat-egy.3.16；linked-retime 已 archive 2026-11-02，改為重映射）。<br>其他 lane 的 ripple 仍只動自己那條 | spec clip-timing「Linked lanes follow the main lane」；properties.rs:512-537；clips.rs:909-964 |
| 旗標 | 每個指令各自帶的 wire 旗標 `ripple`（serde 預設 false），**不存進專案**。GUI 由 `prefs.magnetic` 決定 | spec clip-timing:82-87；commands/mod.rs:468、:618、:710、:734；concat/src/prefs.rs:116、:310 |
| 觸發 | (a) `ripple && moved≠0`（雙向）；(b) clip 變長後蓋到後面的 clip（pushed），與 ripple 無關 | spec clip-timing:50-55；properties.rs:510-512 |
| 相接容差 | 兩個同值常數：`placement::TOUCH = 1e-6` 與 `JOIN_EPSILON = 1e-6` | placement.rs:19；commands/clips.rs:797 |

**標準名稱（MUST）**：

- （2026-10-27 作廢 `rippleScope`）ripple 會不會帶動其他 lane，由時間軸的 `linkage` 決定（上游 1385c36b，預設開）。不另設每個指令的範圍參數。
- 新文字中，「變更點（change point）」指觸發位移的 timelineTime；改速時 = 被改速 clip 的舊 end。
- 相接容差統一稱 `touchEpsilon`（1e-6 s）。`linked-retime` 決定不合併：`TOUCH` 與 `JOIN_EPSILON` 維持兩個常數（2026-11-02）。

**跨越變更點的 clip 如何處理**（D-3，2026-10-27 已決，見 f1）。原可選項：

1. 不動，保持原位（可能錯位）
2. 整段平移 `moved`（起點也跟著移）
3. 起點不動，end 隨 `moved` 伸縮（text/layer/image 可行；video/audio 等於 trim）
4. 在變更點拆開，右半段平移
5. 拒絕整批（all-or-nothing），由呼叫者先 split
6. **比例重映射**：其他 lane 上**完全落在被改速 clip 範圍內**的 clip，依新速度縮放 start/duration，讓它跟著畫面內容走。原始 friction（馬賽克、徽章在改速後錯位）真正需要的是這一項。

Marker 是否跟隨 ripple，不在 clip-timing 定義，由 `timeline-markers` capability 定義（見 D-2）。

### a4. 遮罩語意

現況有**兩種機制**。之後的文字 MUST NOT 只寫「mask」而不加限定詞。

| 標準名稱 | 是什麼 | 空間 / 時間 | 套用順序 | 空遮罩的意思 | 證據 |
| --- | --- | --- | --- | --- | --- |
| `shape-mask` | `Clip.mask: ClipMask`，參數化形狀（circle/rectangle/…）。只能經 `updateClip.patch.mask` 寫入；MCP `clip_mask` 原樣轉送 | `clip-picture` / `mask-units`；可用 7 個 `mask*` key 隨 `clipFraction` 變化 | 效果鏈**之後**，在 GPU quad 內與 wipe、opacity 相乘進 alpha | 沒有 mask 就是整個畫面可見。export 時對 Video / Image clip 生效，也對 Text / Shape 畫成的標題 still 生效（still 是整個輸出畫面，mask 的比例以畫面計；3.10，2026-10-25）：Audio 丟棄；Layer 走 effect-layers 的 flatten（mask 取空預設）；SoundLayer 走 sound-layers 的 flatten（hidden，mask 取空預設，concat-export/src/flatten.rs:108-123） | spec clip-mask:9、:58、:74、:122-127、:133-148；spec effect-layers:43-59；concat-export/src/flatten.rs:52-59、:69-85、:126-139；concat-host/src/titles.rs:338；concat-render/src/gpu.rs:224-233、:1750-1798；concat-export/src/resolve.rs:346-365 |
| `cutout-matte` | vision 分割產生的 8-bit 機率遮罩（0 = 背景，255 = 主體），存在快取中 | `media-source` fraction / `maskCacheTime` | 效果鏈**之前**，乘進解碼 frame 的 alpha | **空（None）= 整張畫面保留**：沒分析到、沒有快取、或空白且未修正時都是如此。對去背是對的，對打碼則相反 | spec vision-analysis:9-14、:52-57；concat-vision/src/store.rs:180-222；concat-export/src/lib.rs:1833-1841 |

**後續 change 新增的標準名稱**：

- `layer-mask`：效果層上的 `shape-mask`，限制 Treatment 只在區域內生效。由 `effect-layer-mask` 定義。空間見 a1.4。**空 = 該層不作用於任何像素（不打碼）**；沒有 mask = 現況的全畫面。這兩種狀態 MUST 能區分。`layer-mask` 不適用於 `ClipKind::SoundLayer`。
- `region-matte`：條件式（D-5 選 B 才存在）。屬 raster 遮罩，**空 = 透明 / 不作用**，語意與 `cutout-matte` 相反，因此 MUST 使用不同的 subject key 與型別，不得重用 cutout 的空遮罩路徑。由 `region-matte` change 定義。
- 「redaction / 打碼」指「在區域內套用 pixelate/blur Treatment」，不是去背。`cutout-matte` MUST NOT 用於打碼。

### a5. Keyframe 時間單位

| 項目 | 現況 | 證據 |
| --- | --- | --- |
| key 位置 | `at` = `clipFraction`，不是秒，也不是 sourceTime | spec keyframes:21-26；model.rs:1308-1309 |
| 同一 key 的判定 | `KeyTolerance` 依所屬 timeline 的 f64 FPS 與片段時長計算半幀 band：min(1, (0.5/FPS)/duration)；ClipKey／ParamKey 共用。無效 context 僅精確匹配，固定 0.002 已移除 | spec keyframes:45-71；concat-project/src/model.rs 的 `KeyTolerance` |
| 重新錨定 | trim/split/freeze/merge 會呼叫帶 context 的 rewindow；改速**不會**（key 隨 clip 一起拉伸） | spec keyframes:140-162；concat-project/src/model.rs 的 `rewindow_keys_with_tolerance` |
| 值 | 屬性自身單位的絕對值；mask key 直接取代 mask 的對應欄位 | spec keyframes:33-38；flatten.rs:263-284 |
| 插值 | cubic-bezier，沒有 hold/step | spec keyframes:76-81 |

**標準名稱**：位置一律稱 `clipFraction`（線上欄位仍是 `at`）；相同 key 的判定距離稱 `keyEpsilon`，並 MUST 標明單位（`fraction` / `seconds` / `frames`）。

**要改的話怎麼改** — **D-4 已決：保持 clipFraction，改用半幀容差**。`at` 有三個 capability 共用，所以 `keyframe-time-precision` MUST NOT 單方面改 `at` 的儲存單位，選項見 f1。改 `at` 的儲存單位等於修改 clip-timing（SpeedPoint）與 effect-layers（ParamKey）的語意。

### a6. Jev 判斷（G7，concat-egy.9）

Jev 是 TypeSafe 的 System One 分類模型：輸入結構化 state 與問題，回傳**機率**（Noul = 是的機率；Choice = 各選項機率），不生成文字。現況已有 `jev-client`、狀態工具及效果搜尋；設定頁尚待 `jev-settings`。連線由 `jev-client` 定義，各「嵌入 Jev 的既有功能」定義自己的問題。

| 標準名稱 | 定義 | 禁止事項 |
| --- | --- | --- |
| `jevConfidence` | Jev 回傳的機率，0..1。Noul 為「是」的機率；Choice 為勝出選項的機率 | MUST NOT 當作「整體流程正確率」或「可以執行」的許可 |
| `jevBand ∈ {auto, review, reject}` | 程式碼依門檻把一筆判斷分成三段：`auto` = 規則與 Jev 都有把握且一致，直接採用；`review` = 不一致或沒把握，交呼叫者（LLM）複核；`reject` = 都有把握地排除 | MUST NOT 使用 `needs_review` 或其他同義欄位名；門檻 MUST 依各功能的資料校準，並依 state 版型分別校準（state 鍵序會位移機率，見 `docs/research/2026-10-24-ai-ops/jev/REPORT.md`） |
| `safeDirection` | `auto` 段只能自動執行「可逆」或「錯了也安全」方向的操作。例：打碼可自動**加遮**；自動判定**不遮**須更嚴格，並由程式碼做時間平滑（前後數秒內任一判為要遮 → `review`） | MUST NOT 讓 `auto` 段自動執行不可逆、或錯誤方向會外洩資料的操作 |
| `jevEmbedded` | 「嵌入」= Jev 加在**既有入口**（UI 與既有 MCP 工具）的某一步，沒有 key、離線或關閉時退回原本行為 | MUST NOT 為單一功能另建專用 MCP 工具（例外見 `jev-mcp-tools`） |

Jev MUST NOT 接收需要數值精度的判斷：座標、時間換算、計數一律由程式碼完成。

---

### a7. 模組化創作 family（2026-11-20，使用者核可規劃登記）

本family僅取得規劃登記，不等於授權實作、資料外送、provider費用或executor上線。共同詞彙與跨change契約基準為 `docs/spectra/families/modular-creation/contract-v3.md`（實測後short-main/wide-time修訂規劃基準；v1/v2保留為歷史，新政策仍待review）；任何語意修訂須先更新該基準、列出受影響前後change並重新審查，不得各自改名。

| 標準名稱 | 規劃定義 | 禁止混同 |
|---|---|---|
| `module definition` / `definitionDigest` | immutable published typed graph與固定內容身分；draft不是published definition | 固定效果選單、單純展開clip清單 |
| `module instance` / `instanceId` | 帶pin、slot/parameter bindings與overrides的可編輯實例 | 烘焙影片、衍生render object |
| `composition-surface` | 有surface identity的intrinsic logical-pixel extent，左上原點、y向下 | 不重新定義output-frame/clip-picture/media-source |
| `document handle` / `sessionEpoch` / `documentRevision` | 受權live Session身分與公開提交版本 | private dirty/saved counter、UI playhead/selection |
| `operationId` / `operation receipt` | 一個操作的同epoch去重身分與最小結果 | taskId、跨crash exactly-once |
| `draftHandle` | caller/workspaceEpoch綁定的immutable graph snapshot | 共寫的可變working draft |
| `task grant` / `executor` / `presence` | 可撤銷權限、實際worker執行器、暫態語意活動 | actor顯示名稱、裝飾游標、多人共同編輯 |
| M5 `runId` / `logicalTaskId` / `attemptId` / `authorityTaskId` | immutable DAG run、run-local邏輯任務、一次獨立執行、映射到既有authority的task-authorization身份；各自不可混用 | operationId仍是底層操作身份；actor label不是principal；runtime task不是M0 grant record |
| M5 `agent-execution` authority namespace | M5自己的runtime start/outcome journal與service epoch，不是document/workspace store | 不提供跨authority原子提交或撤銷、不取代M0/M1 ledger |
| M4 `grapheme` / `shaping cluster` / `glyph` / `text atom` | 分別為Unicode延伸字素、shaper來源群、固定face內glyph、經不可分邊界閉包形成的安全動畫單位；logical/visual order分開 | 不把codepoint當glyph，不逐字重塑形，不把derived unit ID當canonical可寫物件 |
| M4 `TypeStyleV1` / `PaintStyleV1` / `TextLayout` / `TextModifier` | 新trusted registry值型別／derived layout／通用unit transform值；資源仍FontRef，時間仍modulePhase | 不新增浮動stylesheet authority、不改M1 node-v1或Project requiredFeatures字串集合 |
| `moduleTime` / `moduleContentSpan` / `modulePhase` / `moduleTimeMap` | 模組內容秒數／有限內容區間／其正規化比例／呼叫端時間到內容時間的顯式正向映射；M2新版定義求值、M3接既有linkage | 不重定義timelineTime/sourceTime/clipFraction；不把播放時長直接當內容span；不默示reverse/freeze/音訊/補幀 |

### a8. 社群剪輯（2026-12-15，規劃登記）

- `editingProfile`：平台、發布面、受眾、目標與規則版本。平台公開規定、創作假設、帳號觀察分列，不推定推薦權重。
- `evidenceAnchor`：綁定不可變輸入版本、來源或合成取樣、時間域與覆蓋範圍的證據定位。`editPlan` 是附理由與前提的候選編輯，不是已套用的命令。
- `releaseIdentity`：剪輯快照、輸出設定及成品內容身份；另連到實際發布紀錄，不以名稱或暫時的 session revision 代替。`metricWindow` 包含發布後觀察區間、指標定義、分母及資料來源，缺值非零。
- `beatMap`：音源 `sourceTime` 拍點與信心，非固定 BPM、`timelineTime` 或 `modulePhase`。`track-matte` 取另一畫面的 alpha 或亮度，與 a4 的 `shape-mask`、`cutout-matte`、`layer-mask` 分開。

- Threads First：`metricObservation` 帶帳號、貼文、範圍、指標定義、取樣時間、來源與缺值狀態。`formatEvidence` 區分題材需求、貼文互動與可追溯的影片證據。兩者都不是逐秒留存。

- 專業剪輯：`editingRule` 是可追溯的條件、例外及衝突處理規則；`editorialReview` 是綁版本與時間位置的專業判斷，不能替代技術驗片或成效樣本。`operationEvent` 區分已授權紀錄、手動標記及片源推測，不授予錄製權。

- 能力內化：`editingRecipe` 是依能力與證據展開的有版本宣告，不是可執行外部程式、M1 元件登錄或寫入權。`revisionIntent` 綁定父版本、修改範圍與保留項，不是 session revision 或長期偏好。介面身份、操作事件、視覺引導及隱私遮蔽各自判定。

- 專業創作語言：`creativeIntent` 是綁定詞義版本、動作者、參照、時間與保留項的分鏡要求，不是觀測或授權。`variantSet` 是含預算與例外狀態的候選集合，不是已套用專案、發行版或輸出佇列。

## b. Capability 負責表

**規則（MUST）**：

1. **Owner 是一個序列，在 archive 時交接。** 每個 capability 在任一時刻**最多只有一個進行中的 change** 可以寫它的 spec delta（ADDED/MODIFIED/REMOVED）。序列的基本形式是「① W0 quick-fix → ② owner change」（見規則 3）；唯一的多 change 序列是 project-ownership（見該列與規則 3 的例外）：② MUST 等 ① 完成並同步 spec（e3）之後才能 propose；多 change 序列（目前只有 project-ownership）中，後一個 MUST 等前一個 archive。表中 ① W0 後面的括號限制的是 **W0 quick-fix 車道**：W0 只能修改括號內列出的 requirement / Known Gaps 條目；② 的 owner change 不受括號限制，例外：templates 列，與 project-ownership 列的 ②（括號即該 change 對此 capability 的完整範圍）。
2. 不在 owner 欄的 change **只能 reference**：可以讀、可以在 design 引用，不得寫 delta。需要改動時，必須回到本檔申請加入 owner 序列。**Reference 關係以 §c 的 References 欄為準（normative）**；本表最後一欄由 §c 推導，兩者不一致時以 §c 為準。change 要 reference §c 未列的 capability，先改 §c。
3. **每個 capability 恰好有一個 owner change**（W0 quick-fix 車道不是 change）。例外：(i) owner 為條件式且條件未成立的 capability 處於**凍結**狀態，可以沒有 owner（目前：vision-analysis 在 D-5 = A 時；sound-layers 尚無規劃 change），凍結期間任何 delta 都必須先回到本檔指定 owner；(ii) **project-ownership** 有兩個依序的 owner change：export-timeline-and-queue 只限括號內範圍，archive 後才輪到 project-ownership-handoff。除 (ii) 外，「序列」只用於 W0 → owner change 的交接：W0 修正必須在 owner change propose 前完成並同步 spec（e3）。不得有兩個**同時進行中**的 change 列在同一個 capability 的 Owns（(ii) 的兩個 change 依序進行，不同時）。Layer 的遮罩空間與行為屬 effect-layers（spec effect-layers:43-59 已定義 Layer flatten 時 mask 取空預設；clip-mask:142-157 只涵蓋 Video / Image），因此 effect-layer-mask 不需要擁有 clip-mask。

| Capability | 狀態 | Owner 序列（依序） | 只能 reference 的 change（由 §c References 推導） |
| --- | --- | --- | --- |
| export-pipeline | baseline | ① quick-fix 車道 W0（1.2/1.3 只改「Encoder threading」「Hardware decode」）→ ② **export-timeline-and-queue** → ③ **module-instance-lifecycle**（planning限定：module/retained-timing entries的sample extent、共用origin及video/audio local endpoint；不改ordinary-only或encoder政策） | timeline-markers-chapters、preview-auto-quality、project-ownership-handoff、chapter-overlay-clip |
| export-queue | 新（已 archive，2026-10-25） | ① **export-timeline-and-queue**（已 archive）→ ② **mac-quit-asks**（只限 MODIFIED「Window asks before quitting while exports run」） | — |
| project-ownership | baseline | ① W0（2.5 只改 `OpenProjects::claim` 的鎖競態相關 requirement；2.3 只改 Known Gaps 的 spike 結果）→ ② **export-timeline-and-queue**（只限 ADDED「`export.run` 的 release 經 `OpenProjects::release` 釋放 claim」，與改寫 Known Gap「export keeps the API's claim」）→ ③ **project-ownership-handoff** | — |
| clip-timing | baseline | ① W0（3.1 只改「MCP clip_speed forwards」）→ ② **linked-retime**（已 archive，2026-11-02；只限 linkage 下改速的部分：「Lane follows a retimed clip」「Linked lanes follow the main lane」、MCP `clip_speed` 說明、Known Gaps 3.2／3.16） → ③ **linkage-gap-sync**（只限 Known Gaps 中 concat-egy.3.16 那一條：`timeline_read` 已回報 linkage）→ ④ **transitions-follow-cut**（只限「Linked lanes follow the main lane」中轉場 clip 的規則，與 Known Gaps 中 concat-egy.18 那一條）→ ⑤ **module-instance-lifecycle**（planning限定：新module-main carry envelope及retained ordinary timing的保存/間接mutation/duplication；不全域改最低長度） | source-time-mapping、keyframe-time-precision、timeline-markers-chapters、chapter-overlay-clip |
| time-mapping | baseline | ① W0（3.3 只改「MCP timeline summary exposes constant timing only」，已改名為「MCP timeline summary exposes clip timing and speed curve」）→ ② **source-time-mapping**（含 3.6；已 archive）→ ③ **transcription-api**（只限 MODIFY「GUI transcription places captions through the source-to-timeline map」裡「Transcription SHALL be available only in the GUI」那一句）→ ④ **timeline-summary-linkage**（只限 MODIFY「MCP timeline summary exposes clip timing and speed curve」：摘要加 `linkage`）→ ⑤ **captions-across-cuts**（只限 MODIFY「Mapping a media item's source time onto a timeline」「timeline.mapSourceTime request and reply」「MCP captions_add places captions in timeline or source seconds」：接續的 clip 與字幕延伸）→ ⑥ **video-grid-time-mapping**（只限 concat-egy.3.15 雙域時間契約：專案／音訊微秒映射與影片輸出幀格對齊區分、共用量化邏輯、GUI 影片讀幀改走輸出幀格，並結案 concat-egy.3.15 Known Gap） | export-timeline-and-queue、linked-retime、media-frames-api、timeline-markers-chapters、ocr-redaction、mask-tracking |
| clip-mask | baseline | ① W0（3.3 只改 Known Gaps 的摘要條目；3.10 只改「Mask reaches export only for Video and Image clips」，已改名為「Mask reaches export for every picture clip」）→ ② **mask-pixel-rect**（已 archive，2026-11-06）→ ③ **effect-layer-mask**（只限 setClipMaskRect 接受 Layer）→ ④ **mask-min-widen**（只限「Pixel rectangle refusals」的尺寸下限，與 Known Gaps 中 concat-egy.6.9 那一條） | media-frames-api、effect-layer-mask、region-matte、ocr-redaction、mask-tracking |
| keyframes | baseline | ① W0（3.3 只改 Known Gaps「MCP summary hides key positions/values (and the mask itself)」條目，刪除 mask 子句；key 位置/值部分保留）→ ② **keyframe-time-precision**（已 archive，2026-11-18） | linked-retime、mask-pixel-rect、effect-layer-mask、ocr-redaction、mask-tracking |
| sound-layers | baseline（docs/spectra/specs/sound-layers，concat-egy.11） | 凍結（無規劃 change）；例外 **linkage-gap-sync**（只限 Known Gaps 中 linkage 下聲音圖層偏移的那一條，2026-11-12 user 決定） | linked-retime |
| effect-layers | baseline | **effect-layer-mask**（已 archive，2026-11-06） | linked-retime、keyframe-time-precision、region-matte、ocr-redaction、mask-tracking |
| vision-analysis | baseline | **region-matte**（條件式，D-5 = B）；否則凍結 | export-timeline-and-queue（cutout/stabilize stage）、mask-pixel-rect（沿用 `Mapping`）、effect-layer-mask（cutout 不上 Layer）、project-ownership-handoff（快取併發）、ocr-redaction（沿用 ort runtime）、mask-tracking（沿用 LK tracker） |
| preview-rendering | baseline | ① W0（4.1 若選 a）→ ② **preview-auto-quality** | mask-pixel-rect（`output-frame` 定義）、chapter-overlay-clip、keyframe-time-precision（既有 GUI FrameSpec 的 timelineTime） |
| templates | baseline | ① **timeline-markers-chapters**（已 archive，2026-11-05；REMOVED「Timeline data model carries no markers」與其 Known Gap）→ ② **module-instance-lifecycle**（只限含module或retained-timing required feature文件的bundle closure/asset preservation與實例化；未採feature舊專案行為不變） | creation-module-kernel、creation-typography-style |
| timeline-markers | 新（已建立，2026-11-05） | ① **timeline-markers-chapters**（已 archive）→ ② **timeline-marker-ui**（concat-egy.5.3；僅新增視窗旗標與編輯互動，沿用既有 marker 指令） | chapter-overlay-clip |
| chapter-overlays | 新（已建立，2026-11-06） | ① **chapter-overlay-clip**（已 archive）→ ② **chapter-overlay-follow-end**（只限主軌連動刪除後 overlay 尾端裁短／移除與同一步 undo） | module-instance-lifecycle（僅consume既有Video/Image cap的typed timing adapter；不把Module加入觸發/剩餘picture集合，改規則另核可） |
| transcription | 新（現況：whisper 轉錄只在 GUI，concat-speech 只被 `concat` crate 依賴） | ① **transcription-api**（已 archive）→ ② **shared-transcriber**（已 archive；只限 ADDED「In a window the API and the captions panel share one transcriber」）→ ③ **whisper-large-v3**（已 archive；只限模型清單與 Large v3 註冊，Turbo 保持預設）→ ④ **caption-confidence-warning**（只限 GUI 轉錄字幕的信心資料保存與時間軸／inspector 人工檢查提示；不擴充公開 TranscriptSegment） | model-location（模型的下載與載入） |
| model-location | 新（現況：轉錄與語音生成的模型固定在 Concat 資料夾的 `whisper-models/`、`tts-models/`，不能改位置，也不讀 Hugging Face 快取） | **model-location** | — |
| media-frames | 新 | **media-frames-api**（已 archive，2026-11-06） | ocr-redaction、mask-tracking |
| ocr-redaction | 新 | **ocr-redaction**（已 archive，2026-11-10） | — |
| mask-tracking | 新 | **mask-tracking** | — |
| jev-client | 已建立 | ① **jev-client**（已 archive）→ ② **jev-settings**（只限桌面有效開關／預算政策、設定世代、金鑰更換／清除失效；不改傳輸信任或 headless 授權來源） | jev-mcp-tools、asset-search、jev-band-rules、ocr-redaction（條件式） |
| jev-settings | 新 | **jev-settings** | — |
| jev-mcp-tools | 已建立 | ① **jev-mcp-tools**（已 archive，2026-11-02；只限 `jev_status` 與共用的 `jevBand` 回傳型別）→ ② **jev-key-rejected**（已 archive；只限加 `key_rejected`）→ ③ **jev-settings**（只限視窗 status 反映有效桌面政策與使用者停用原因；不改共用 `jevBand`） | asset-search、jev-band-rules |
| asset-search | 新（已 archive，2026-11-02；現況：效果目錄的 UI 搜尋框與 `catalogue.list` / `effects_list` 的 `query`，在查詢含非 ASCII 字元或子字串命中少於 3 個時，經 Jev 一個 Choice 排序該分頁候選；沒有 key、離線、逾時、預算用完或 panic 時退回子字串結果；UI 防抖 400 ms、背景執行緒、(kind, query) 快取，`ShelfStamp` 含搜尋版本；問 Jev 的搜尋 API 與 UI 各最多 4 個，超過回 fallback／busy；範本與音效素材清單無 Jev 搜尋） | ① **asset-search**（已 archive；含 UI 效果目錄搜尋框與新增的 `catalogue.list` / `effects_list` `query` 參數）→ ② **search-name-first**（已 archive；只限子字串結果的順序）→ ③ **jev-settings**（只限桌面搜尋開關／預算接線、金鑰與設定更動的快取／進行中結果失效）→ ④ **jev-band-rules**（只限搜尋的詞彙證據與第二訊號；不自行改共用分流公式／門檻） | — |
| mcp-tool-surface | 新（現況：`tools/list` 每個工具的 schema 由 API 的 schema 切出並展開；`edit_apply` 帶整套編輯詞彙，2026-11-06 實測全清單 187,808 bytes） | **mcp-tool-budget**（已 archive，2026-11-06） | — |

| project-durability | 新（現況：存檔有原子寫入與同進程排序，但無讀回比對、無上一版備份；開啟時 settle 會靜默丟資料） | **durable-project-save** | project-ownership（沿用跨進程鎖，不改其語意） |
| edit-plans | 新（規劃：唯讀分鏡與候選計畫，輸出不含時間軸寫入） | **director-edit-plan** | editing-strategies、social-diagnostics、video-evidence、editing-recipes、fine-cut-candidates、editing-rules、editing-profiles |
| alternate-edits | 新（規劃：核准一版的隔離剪輯與輸出，失敗版保留） | **alternate-edit-versions** | edit-plans、release-identities、render-diagnostics、editing-recipes、fine-cut-candidates、project-ownership |
| beat-cuts | 新（規劃：拍點到剪點與動態提示，沿用 B1／S1／E2） | **beat-cut-mapping** | beat-maps、video-evidence、fine-cut-candidates、editing-strategies |
| editorial-reviews | 新（規劃：專業品質審查，與 Q1 技術檢查分離） | **editorial-quality-review** | editing-strategies、social-diagnostics、video-evidence、editing-rules、render-diagnostics |
| continuity-candidates | 新（規劃：跨鏡視覺連續候選） | **visual-continuity-planning** | creative-intents、video-evidence、time-mapping、clip-mask |
| design-constraints | 新（規劃：跨角色與多比例版面的相容條件） | **scene-role-constraints** | creative-intents、editing-strategies、creation-typography（選用）、lighting-scenes（選用） |
| mix-proposals | 新（規劃：語音優先的混音候選，不套用） | **audio-direction-planning** | editing-rules、video-evidence、render-diagnostics、sound-layers、editing-strategies |
| operation-cues | 新（規劃：由可觀測操作產生教學提示，不代推） | **tutorial-operation-cues** | video-evidence、editing-strategies、social-diagnostics、edit-plans |
| ui-targets | 新（規劃：介面目標的穩定身份與可見區間） | **ui-target-identity** | video-evidence、time-mapping、mask-tracking（選用）、ocr-redaction（選用） |
| soundtrack-assets | 新（規劃：本機程序化配樂，輸出可重製素材） | **procedural-soundtrack** | editing-strategies、mix-proposals（下游） |
| bounded-repairs | 新（規劃：驗片後最多一次確定性修復與重驗） | **repair-and-reverify** | render-diagnostics、alternate-edits、editorial-reviews、editing-rules |
| camera-candidates | 新（規劃：鎖鏡、推近、平移等構圖候選，不提交） | **virtual-camera-planning** | ui-targets、editing-strategies、continuity-candidates、reference-style-profiles、clip-mask |
| revision-intents | 新（規劃：局部修改的語義差異與保留範圍） | **scoped-creative-revisions** | edit-plans、alternate-edits、release-identities、creative-intents |
| edit-stage-comparisons | 新（規劃：多階段剪輯與版本品質比較） | **stage-comparison** | alternate-edits、render-diagnostics、editorial-reviews、fine-cut-candidates、release-identities |
| reference-style-profiles | 新（規劃：參考影片的風格特徵，需授權素材） | **reference-style-analysis** | video-evidence、editing-strategies、beat-maps、render-diagnostics |
| variant-sets | 新（規劃：有界批次候選與代表預覽） | **bounded-creative-variants** | design-constraints、revision-intents、composition-evaluation（M2 合法快取）、alternate-edits |
| data-governance | 新（規劃：撤銷、刪除、保留與不得再命中） | **local-data-governance** | project-ownership、release-identities、video-evidence、variant-sets |
| evidence-splits | 新（規劃：文字主張、影片觀測、平台統計分流） | **topic-evidence-routing** | video-evidence、editing-strategies、social-diagnostics、reference-style-profiles |
| import-records | 新（規劃：匯入遺失的具名紀錄與原文保留） | **import-loss-records** | project-durability、video-evidence |
| experiment-plans | 新（規劃：先登記假設與比較條件才可談成效） | **pre-registered-experiments** | release-identities, editing-strategies, social-diagnostics |
| metric-history | 新（規劃：AK 歷史的缺值、來源與校正） | **ak-history-corrections** | release-identities、experiment-plans |
| creative-discovery | 新（規劃：代理的精簡能力查詢與首次使用成本） | **agent-creative-discovery** | creative-intents、editing-recipes、mcp-tool-surface、module-authoring（選用）、variant-sets（選用）、motion-arrangements（選用）、continuity-candidates（選用） |
| request-identity | 新（規劃：transport 已認證 principal 與 delegation） | **transport-principal** | project-ownership、mcp-tool-surface、document-authority |
### b1. 新模組化創作能力（planning-only 登記）

| Capability | Owner序列（apply/交接仍需前者archive） |
|---|---|
| document-authority | shared-document-authority |
| creation-modules | creation-module-kernel → composition-visual-runtime（只限 surfaceRef 參數及其 compositionItem 輸出宣告，見 A-20261222-surface-parameter.md）→ module-instance-lifecycle → creation-typography-style（只限新typed文字/style能力） |
| composition-evaluation | composition-visual-runtime → module-instance-lifecycle（只限timeline instance接線）→ creation-typography-style（只限文字/style evaluation） |
| module-authoring | creation-module-kernel（definition/draft/schema）→ composition-visual-runtime（preview/diagnostics）→ module-instance-lifecycle（instance lifecycle/GUI）→ creation-typography-style（typed文字/style authoring） |
| creation-typography | creation-typography-style |
| agent-execution | optional-agent-execution |

此表的後繼change可依e9規劃例外提前propose並park；不得因此同時apply同一capability。前序尚未archive時只引用其已審查planning contract，不宣稱它是已發布spec。

**嵌入規則**：在某個既有工具或 UI 流程加 Jev 參數或欄位，由**擁有該功能的 change** 擁有（例：`effects_list.query` 屬 asset-search），jev-mcp-tools 不擁有其他工具的參數。

**非同步規則**：Jev 是網路呼叫，MUST NOT 在 UI 同步路徑內呼叫。以效果庫為例，`shelves()` 每次 UI 同步都會執行（由 `ShelfStamp` 把關，concat/src/studio/keyframes.rs:1517-1536）。流程應為：子字串比對先產生候選 → 防抖後非同步呼叫 Jev → 結果以 `(kind, query)` 為鍵快取 → `shelves()` 只讀快取；`ShelfStamp` MUST 加入 Jev 結果版本，結果到達時畫面才會重新同步。

---

### b2. 社群剪輯能力（owner 登記）

S0、S1、B1、E0 依 §h 第一輪 B 建立正式 change。RC1、E2、Q1 分別依 §h 的單案 B 授權建案。S2、S5a、S3、CL1 依 §h 的授權建案。S0、S1、B1、E0、RC1、E2、Q1、S2、S5a、S3 均已歸檔。其餘列仍為規劃登記；工作包登記本身不表示已建案、實作或交接。

§c「社群剪輯」、「Threads First」、「專業剪輯」、「能力內化」與「專業創作語言」五表兼作本節 owner 表：每列 Owns 為一個新能力，唯一 owner 為同列 Change。References 不取得既有能力的修改權；若需改 M 系列、舊遮罩、命令、時序或輸出契約，先申請相應 owner 交接。八項驗收增補沿用 b1 原 owner，不另立重複能力。

## c. Change 清單

**命名變更**：

- `region-redaction` 拆成 `effect-layer-mask`（6.2）與 `region-matte`（6.4，條件式）。原因：6.2 改 effect-layers 的 Layer 管線（讓 Layer 帶 `shape-mask`，只 reference clip-mask 的型別與單位），6.4 改 vision-analysis 的 raster 空遮罩語意。兩者機制、空間、時間域都不同（a4），放在同一個 change 會同時持有兩個不相干的 capability。
- `ocr-region-redaction` 更名為 `ocr-redaction`，只擁有新 capability ocr-redaction。它只消費 layer-mask / region-matte，不定義它們。
- `3.6` 由 quick-fix 改為併入 `source-time-mapping`。原因：它修改 time-mapping:93「GUI transcription…」，並呼叫 3.5 新建的函式。分開做等於同一個 capability 被修改兩次。
- `chapter-overlay-generator` 更名為 `chapter-overlay-clip`（2026-10-26）。原因：D-10 選 (c)，章節進度條改為新的原生 clip 種類，在渲染時依 markers 畫出，不再「生成」一般片段，舊名會誤導。它擁有的 capability 仍名為 `chapter-overlays`。
- `timeline-wide-ripple` 縮小並更名為 `linked-retime`（2026-10-27）。原因：上游 1385c36b 的 linkage 已讓其他 lane 跟著主軌的 ripple 移動。剩下的只有改速的情況：被改速片段範圍內的 clip 沒跟著畫面走，加速時字幕還會被刪（concat-egy.3.16）。
- 其餘沿用 bd 原名。`timeline-markers-chapters` 沿用，它擁有的 capability 名為 `timeline-markers`。

| # | Change | Wave | Owns | References | bd | 前置（必須已 archive／已決策） | Non-goals |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | **export-timeline-and-queue** | 1 | export-pipeline、export-queue（新）、project-ownership（只限 b 表 ② 的範圍） | vision-analysis（cutout/stabilize stage）、time-mapping | concat-egy.2.1、2.2、2.7、2.8 | W0：1.2、1.3、2.5 已修並同步 spec；2.3 ① 結果已同步 spec | 接手 UI 與占用者顯示（→handoff）；章節文字輸出（→markers）；硬解/執行緒（W0）；cutout 快取併發的修正（2.3 ②；本 change 只以 DD-7 避開） |
| 2 | **linked-retime**（原 timeline-wide-ripple；已 archive 2026-11-02） | 1 | clip-timing（只限 b 表 ② 的範圍） | time-mapping（曲線改速用引擎的時間對應）、keyframes、effect-layers、sound-layers（Layer、SoundLayer 也是 lane 上的 clip） | concat-egy.3.2、3.16 | **D-3** | 每個指令的 `rippleScope`（linkage 就是開關）；改上游 ripple delete／trim／freeze 的 linkage 規則；跨越變更點的 clip 的處理（沿用上游的「不動」）；marker 位移（→#8）；moveClips 語意 |
| 3 | **source-time-mapping** | 1 | time-mapping | clip-timing（欄位與速度語意） | concat-egy.3.5、3.6 | W0：3.3 | 轉錄/SRT 進 API；字幕綁定素材（報告方案 C） |
| 4 | **mask-pixel-rect**（已 archive 2026-11-06） | 1 | clip-mask | preview-rendering（`output-frame`）、vision-analysis（`Mapping`）、keyframes（mask key） | concat-egy.3.4 | W0：3.3 | Layer 遮罩（→#6）；改檔案格式；raster 遮罩；追蹤；改 MCP `clip_mask` 現有預設值（只記錄） |
| 5 | **media-frames-api**（已 archive 2026-11-06） | 1 | media-frames（新） | time-mapping（`sourceTime`）、clip-mask 詞彙（輸出 `media-source` px） | concat-egy.6.1 | 無 | 寫回遮罩（呼叫者自行接 #4）；併入 Book job registry（v1 用同步呼叫、單次上限、分頁；等 #1 archive 後另議）；合成畫面批次（屬 preview） |
| 6 | **effect-layer-mask**（已 archive 2026-11-06） | 2 | effect-layers（含 Layer 遮罩空間 DD-5 與 `layer-mask` 行為，以 effect-layers 的 ADDED/MODIFIED requirement 寫入）；clip-mask（只限 setClipMaskRect 接受 Layer，DD-5） | clip-mask（`ClipMask` 型別、`mask-units`、#4 的像素矩形 API）、keyframes（mask key 在 Layer 上的評估）、vision-analysis（cutout 不上 Layer） | concat-egy.6.2 | #4 archive | raster region-matte；OCR；CPU compositor（只在 cfg(test) 中使用，spec effect-layers:166）；驗證未知 effect id |
| 7 | **keyframe-time-precision** | 2 | keyframes | clip-timing（SpeedPoint.at）、effect-layers（ParamKey）、preview-rendering（GUI 導航時間傳遞，FrameSpec 不改格式） | concat-egy.6.3 | **D-4**；W1 全部 archive（`at` 被多個 W1 change 引用） | hold/step 插值（除非 D-4 選擇納入）；改 SpeedPoint 的 epsilon |
| 8 | **timeline-markers-chapters**（已 archive 2026-11-05） | 2 | timeline-markers（新）；templates（只限「no markers」那條 requirement） | clip-timing（ripple 觸發）、time-mapping（由 sourceTime 建 marker）、export-pipeline（timelineId 命名） | concat-egy.5.2（5.3 的 ruler UI 移到後續 change：只能在視窗驗證） | **D-2** | 讓 export.run 產生章節檔（章節文字改走唯讀 RPC/MCP，由呼叫者寫檔）；章節 overlay（→#14） |
| 9 | **preview-auto-quality** | 2 | preview-rendering | export-pipeline（preview.frame 與 export 共用 flatten） | concat-egy.4.2 | **D-1**（4.1） | 改 headless `preview.frame` / MCP `preview_frame` 的尺寸規則 |
| 10 | **project-ownership-handoff** | 2 | project-ownership | export-pipeline、vision-analysis（快取併發） | concat-egy.2.4 | 2.5（W0）；#1 archive | 改 export.run 語意（API 端送出後釋放已由 #1 的 2.7 提供） |
| 11 | **region-matte**（條件式） | 3 | vision-analysis | effect-layers、clip-mask | concat-egy.6.4 | **D-5 = B**；#6 archive | OCR；改 cutout 語意 |
| 12 | **ocr-redaction**（已 archive，2026-11-10） | 3（D-5 = B 時順延為 4） | ocr-redaction（新） | media-frames、effect-layers、clip-mask、time-mapping、keyframes、vision-analysis（ort；Windows 只用 CPU）、jev-client（條件式：concat-egy.9.7 證實 Jev 第二意見有效時） | concat-egy.6.5 | #3、#4、#5、#6 archive；**D-5**（若選 B 則加 #11 archive，並順延至 W4） | 追蹤（→#13）；臉/物件偵測；雲端推論 |
| 13 | **mask-tracking** | 3 | mask-tracking（新） | vision-analysis（LK、`stabilize-space`）、keyframes、clip-mask、effect-layers、media-frames、time-mapping（沿用唯一引擎映射，不解決 3.15） | concat-egy.6.6 | #4、#6、#7 archive（均已完成） | OCR；自動偵測初始框（任何呼叫者都能提供 seed）；更改時間對齊政策 |
| 14 | **chapter-overlay-clip**（已 archive 2026-11-06） | 3 | chapter-overlays（新：原生的章節 overlay clip，D-10 = (c)） | timeline-markers（章節來源）、clip-timing（新 clip kind 的剪接與 ripple 規則）、export-pipeline 與 preview-rendering（新 clip kind 在預覽與輸出都要畫，兩邊一致） | concat-egy.5.4 | #8 archive；**D-10**（已決） | 擴充範本引擎做參數化；新增 KeyProperty；生成一般 text／shape 片段（D-10 排除的 (a)、(b)）；左側章節面板等其他版型（v1 只做底部進度條與右上徽章） |
| 15 | **jev-client** | 1 | jev-client（新） | — | concat-egy.9.2 | D-7、D-9 | 任何功能的 Jev 問題設計（→各嵌入功能）；鑰匙圈（D-7）；行動版 |
| 16 | **jev-settings** | 2 | jev-settings（新）；jev-client、jev-mcp-tools、asset-search（各限 b 表新增範圍） | — | concat-egy.9.3 | #15、#17、jev-key-rejected、search-name-first archive；D-11 | 公開金鑰管理 RPC；讀回已存明文；headless 規則；模型切換；共用分流／門檻；proxy |
| 17 | **jev-mcp-tools**（已 archive 2026-11-02） | 2 | jev-mcp-tools（新） | jev-client | concat-egy.9.4 | #15 archive | `jev_ask` 通用工具（D-7 已排除）；其他工具的 Jev 參數（→各擁有者） |
| 18 | **asset-search**（已 archive 2026-11-02） | 2 | asset-search（新） | jev-client、jev-mcp-tools（`jevBand` 型別） | concat-egy.9.5 | 9.5 spike 達標（中文查詢 top-5 ≥ 80%）；#15、#17 archive | 改效果目錄內容；生成效果說明文字；範本與字型搜尋（templates 屬 #8）；音效素材清單的搜尋（屬新 UI 功能，不是嵌入，D-7）；修改 `catalogue.list` 既有欄位（只新增 `query`，遵守 e5） |
| 19 | **transcription-api** | 2 | transcription（新）；time-mapping（只限 b 表 ③ 的那一句） | time-mapping（呼叫者用 `timeline_map_source` 把 source 秒的段落對到時間軸） | concat-egy.5.5 | 無（source-time-mapping 已 archive） | SRT 經 API 輸出；GUI 的其他改動（例外：轉錄模型表新增的 turbo 會出現在設定頁；MCP 觸發的模型下載走設定頁原有的下載流程，顯示在轉錄模型列與「模型已就緒」提示）；模型位置與 Hugging Face 快取（→#20）；繁簡轉換；停頓表；場景／投影片偵測；內嵌章節；縮圖表；OCR；用 Jev 判斷章節；說話者分離；翻譯 |
| 20 | **model-location** | 2 | model-location（新） | transcription（模型的下載與載入） | concat-egy.15 | #19 archive（兩者都改 concat-speech 的模型路徑與設定頁的下載流程） | 轉錄 API 的行為（→#19）；把 PyTorch、MLX、ONNX 等其他格式轉成 ggml；Qwen3-TTS 等新的語音生成引擎；本機語言模型；寫入 Hugging Face 快取 |
| 21 | **mcp-tool-budget**（已 archive 2026-11-06） | 1 | mcp-tool-surface（新） | — | concat-egy.16 | 無 | 移除、改名或合併既有工具（例：`clip_update` 併入 `edit_apply`）；刪減欄位說明；改 `concat-api` 型別或 schemars 輸出；改其他工具的 schema 形狀；跨工具共用 `$defs`；server 端依 schema 驗證輸入 |
| 22 | **timeline-summary-linkage** | 1 | time-mapping（只限 b 表 ④ 的那條 requirement） | clip-timing（`linkage` 的語意與 setTimelineLinkage） | concat-egy.3.18 | 無（time-mapping ①–③ 已 archive） | 改 linkage 的行為；每個指令的 rippleScope；GUI；摘要的其他欄位 |
| 23 | **linkage-gap-sync** | 1 | sound-layers（只限 b 表那一條 Known Gap）；clip-timing（只限 b 表 ③ 那一條 Known Gap） | linked-retime（已 archive）、timeline-summary-linkage（已 archive） | concat-egy.3.17 | 無 | 改任何 requirement 或程式；sound-layers 的其他內容（仍凍結） |
| 24 | **jev-key-rejected** | 2 | jev-mcp-tools（只限 b 表 ② 那條 requirement） | jev-client（401 的判定、`Secret`） | concat-bqh | 無 | 被拒後不再送 Jev 請求（搜尋照舊送、照舊退回）；設定頁 UI（→jev-settings）；把拒絕記錄寫到磁碟 |
| 25 | **search-name-first** | 2 | asset-search（只限 b 表 ② 那條 requirement） | jev-client | concat-pw5 | 無 | 命中 ≥3 時改送 Jev；GUI 效果架的排列；Jev 回答的排序 |
| 26 | **captions-across-cuts** | 2 | time-mapping（只限 b 表 ⑤ 的三條 requirement） | clip-timing（split 的語意）、placement（`TOUCH`） | concat-egy.3.11 | 無（time-mapping ①–④ 已 archive） | GUI 轉錄放字幕（只轉一個 clip）；改 `hits` 的排序或命中判定；跨 lane 或跨素材的延伸 |
| 27 | **shared-transcriber** | 2 | transcription（只限 b 表 ② 的那條 ADDED requirement） | — | concat-jfk | 無（transcription-api 已 archive） | 排隊等候（第二個轉錄仍是失敗）；headless 的轉錄器；字幕面板的其他行為 |
| 28 | **mac-quit-asks** | 2 | export-queue（只限 b 表 ② 的那條 requirement） | — | concat-egy.2.16 | 無（export-timeline-and-queue 已 archive） | Mac 以外的平台；作業系統強制結束；改 winit/Slint 上游；新的確認文字 |
| 29 | **transitions-follow-cut** | 2 | clip-timing（只限 b 表 ④） | — | concat-egy.18 | 無 | linkage 關閉或非主軌 ripple 時的轉場；匯出的 `cut_under`；把轉場在文件中綁到剪點 |
| 30 | **mask-min-widen** | 2 | clip-mask（只限 b 表 ④） | ocr-redaction（addRedactionLayers 經同一個換算，也會放大並說明） | concat-egy.6.9 | 無 | 改 `ClipMask::MIN_SIZE`；放大到上限以外的情況；GUI 顯示 notes |
| 31 | **whisper-large-v3** | 2 | transcription（只限 b 表 ③） | — | concat-39j | shared-transcriber 已 archive；user 同意本次略過 g1 上游同步 | 改 Turbo 預設；通用模型匯入或搜尋；字幕警示與校準；API 信心值欄位；操作 Memo 或真實 Concat 資料 |

| 32 | **caption-confidence-warning** | 2 | transcription（只限 b 表 ④） | time-mapping（沿用 GUI caption_span） | concat-ps4 | whisper-large-v3 已 archive；user 同意本次略過 g1 上游同步 | 公開 TranscriptSegment 信心欄位；門檻校準；重新下載樣本；自動改字或刪字幕；舊字幕回填 |

| 33 | **chapter-overlay-follow-end** | 2 | chapter-overlays（只限 b 表 ②） | clip-timing（沿用主軌、linkage 與 ripple delete） | concat-egy.5.7 | chapter-overlay-clip 已 archive；本輪 g1 豁免 | 改速／trim／非 ripple 刪除；linkage 關閉；重新定義 timeline duration；改 marker 或輸出渲染規則 |

| 34 | **timeline-marker-ui** | 2 | timeline-markers（只限 b 表 ②） | — | concat-egy.5.3 | timeline-markers-chapters 已 archive；本輪 g1 豁免 | 改 marker/linkage 後端語意；改公開 API；搶占 M 靜音或既有自訂快捷鍵；章節 overlay 渲染 |

### 後續搜尋規則變更

| # | Change | Wave | Owns | References | bd | 前置（必須已 archive／已決策） | Non-goals |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 35 | **jev-band-rules** | 2 | asset-search（只限 b 表 ④） | jev-client、jev-mcp-tools（沿用既有分流型別／公式） | concat-e0w | #16 archive；對外校準另需資料範圍／次數授權 | 改共用分流公式或未校準門檻；改模型；把 exists 當作勝出候選正確性的獨立證據；未授權 API 呼叫 |
| 36 | **video-grid-time-mapping** | 2 | time-mapping（只限 b 表 ⑥） | export-pipeline、preview-rendering | concat-egy.3.15 | **D-12（已決 c-1）**；2026-11-15 g1 同步豁免 | 不改 `engine_clip` 微秒行為與 `audio_pieces`、不改 `linked_retime`／`captions_add`／GUI 轉錄與波形、不新增 `timeline.mapSourceTime` RPC 或 MCP 參數、不放寬 `mask-tracking` v1 準入規則 |

### 新模組化創作 change family（2026-11-20 planning-only）

| Change | Owns | References | Apply前置／Non-goals |
|---|---|---|---|
| shared-document-authority（M0） | document-authority | project-ownership、clip-timing、keyframes、mcp-tool-surface | 不移除ProjectLock、不改legacy project.open、不啟動worker/model、不做module引擎 |
| creation-module-kernel（M1） | creation-modules；module-authoring的definition/draft/schema子集 | document-authority、mcp-tool-surface、templates | M0 archive；不提前宣稱preview/instances/文字動畫 |
| composition-visual-runtime（M2） | composition-evaluation；module-authoring的preview/diagnostics子集；creation-modules限surfaceRef參數及其compositionItem輸出宣告（2026-12-22） | document-authority、preview-rendering、export-pipeline、clip-timing、time-mapping、keyframes、clip-mask、effect-layers、mcp-tool-surface | M1 archive；含核可的完整視覺模組固定/曲線/父子時間映射，不改非模組既有時間政策、不做光流/快門blur/音訊保音高/reverse/freeze/任意code執行 |
| module-instance-lifecycle（M3） | creation-modules；composition-evaluation限timeline接線；module-authoring限instance/GUI；templates限module/retained-feature bundle；clip-timing限versioned module-main/retained clips；export-pipeline限feature sample extent/shared endpoint | document-authority、project-ownership、preview-rendering、export-pipeline、clip-timing、time-mapping、keyframes、clip-mask、effect-layers、chapter-overlays（僅consume既有Video/Image cap之typed timing adapter）、mcp-tool-surface | M1/M2 archive；版本/compatibility gate先通過；模組須沿既有linkage/retime保證跟隨，不增加因module而拒絕/略過的例外；不破壞舊template/FillSlot語意 |
| creation-typography-style（M4） | creation-typography；creation-modules/composition-evaluation/module-authoring限文字/style擴充 | document-authority、templates、preview-rendering、export-pipeline、keyframes、clip-mask、mcp-tool-surface | M3 archive；不以codepoint切圖冒充shaping、不自動生成/下載素材 |
| optional-agent-execution（M5） | agent-execution | document-authority、creation-modules、composition-evaluation、module-authoring、project-ownership、export-queue、mcp-tool-surface | M0/M3 archive；executor信任/egress另核可；非多人共同編輯；不讓游標取代真執行 |

實測後修訂範圍見families/modular-creation/amendments/A-short-main-wide-time.md；本登記只允許形成/審查提案，不等於新numeric/carry政策已接受或實作授權。所有既有owner交接仍需完成。M2新增module-only wide trace不得重寫普通引擎政策。

本輪規劃依M0→M1→M2→M3→M4→M5逐次完成並park。M5 apply可不等待M4，但共享熱點修改仍須序列化。新增既有capability的MODIFIED範圍若超出上表，仍需先核可本檔。

**Quick-fix 車道（W0，不開 change）**：1.1、1.2、1.3、1.4、2.3（spike；① 已通過並同步 spec，② 待測）、2.5（鎖競態 bug，修完跑 formal-verify-project-lock）、3.1、3.3、3.10（2026-10-25 user 選 (a) 納入：title/shape 的 still 帶 mask）、4.1（決策；若選 a 則一併修改）、以及 bd-plan 新增的 docs-drift 與 magnetic 確認。

---

### 社群剪輯（concat-31r，2026-12-15 登記）

[家族登記、前置與反證條件](families/social-editing/README.md)｜[M1–M4 驗收增補](families/modular-creation/amendments/A-social-editing-acceptance.md)。本表保留名稱與責任範圍，正式建案範圍見 §b2，不沿用 e9 的提案或同步例外。若開放 MCP，該列另共同 References `mcp-tool-surface`。

| ID | Change | Owns | References |
|---|---|---|---|
| S0 | social-editing-profile | editing-profiles | — |
| S1 | video-evidence-index | video-evidence | transcription、media-frames、preview-rendering、time-mapping、clip-timing |
| S2 | social-edit-diagnostics | social-diagnostics | editing-profiles、video-evidence、editing-rules（選用） |
| S5a | edit-release-identity | release-identities | editing-profiles、export-pipeline |
| S3 | editing-strategies | editing-strategies | editing-profiles、social-diagnostics、video-evidence、format-evidence（選用）、editing-rules（選用）、reference-style-profiles（選用） |
| S4a | director-edit-plan | edit-plans | editing-strategies、video-evidence、time-mapping、clip-timing、format-evidence（選用）、fine-cut-candidates（選用）、mix-proposals（選用） |
| Q1 | render-quality-checks | render-diagnostics | video-evidence、preview-rendering、export-pipeline |
| B1 | audio-beat-map | beat-maps | time-mapping |
| S5b | release-metric-import | release-metrics | release-identities、editing-profiles、ak-import（選用）、threads-observations（選用） |
| S4b | alternate-edit-versions | alternate-edits | edit-plans、release-identities、render-diagnostics、project-ownership、clip-timing、export-queue |
| B2 | beat-alignment-plan | beat-alignment | beat-maps、video-evidence、time-mapping、clip-timing、keyframes |
| S7 | edit-experiment-plan | edit-experiments | edit-plans、release-identities、editing-profiles |
| Q2 | bounded-render-repair | render-repair | render-diagnostics、alternate-edits、release-identities |
| S6 | editing-outcome-review | outcome-reviews | release-metrics、editing-profiles、edit-experiments（選用）、format-evidence（選用）、editorial-reviews（選用） |
| X1 | social-motion-integration | social-motion-binding | alternate-edits、beat-alignment、creation-modules、composition-evaluation、module-authoring、templates、release-identities、operation-cues（選用） |
| G1 | geometric-mask-composition | geometric-masks | creation-modules、composition-evaluation、module-authoring、clip-mask |
| G2 | track-matte-composition | track-mattes | creation-modules、composition-evaluation、module-authoring、clip-mask、effect-layers |

### Threads First（concat-31r，規劃登記）

[工作包、直接前置、資料契約與實測界線](families/social-editing/threads-first.md)。P0 是調查，登記的是能力矩陣的責任歸屬，不代表已有產品介面。只驗證自有 Threads 帳號；P5、P7 延後，未授權存取帳號、排程或發布。沿用 §e、g，不延伸 e9；若開放 MCP 另共同 References `mcp-tool-surface`。

| ID | Change | Owns | References |
|---|---|---|---|
| P0 | threads-capability-audit | threads-capabilities | — |
| P8 | social-data-governance | social-data-policy | threads-capabilities |
| P9 | ak-tracker-import | ak-import | social-data-policy、threads-capabilities |
| P1 | threads-read-authorization | threads-read-access | social-data-policy、threads-capabilities |
| P2 | threads-read-connector | social-read-adapter | threads-read-access、threads-capabilities、social-data-policy |
| P3 | threads-post-import | threads-posts | social-read-adapter、social-data-policy |
| P4 | threads-insight-snapshots | threads-observations | threads-posts、social-read-adapter、social-data-policy |
| P6 | threads-reply-demand | reply-demand | threads-posts、social-read-adapter、social-data-policy |
| P10 | cross-format-evidence | format-evidence | social-data-policy、ak-import（選用）、threads-posts（選用）、threads-observations（選用）、reply-demand（選用） |
| P5 | retention-evidence-mapping | retention-alignment | release-identities、release-metrics、video-evidence、time-mapping |
| P7 | threads-publishing | threads-publish-access | release-identities、social-data-policy、social-read-adapter |

### 專業剪輯（concat-31r，規劃登記）

[工作包、驗收、能力去重與來源](families/social-editing/editing-expertise.md)。只登記七個 owner；E10 併 E0，其餘增補沿用原 owner。References 不等於硬前置，不解凍 `sound-layers`、不建立第二套時間映射、提交或修復流程。仍須 §e、g 同步決策；§e9 不延伸，若開放 MCP 另共同 References `mcp-tool-surface`。

| ID | Change | Owns | References |
|---|---|---|---|
| E0 | editing-knowledge-rules | editing-rules | — |
| E2 | fine-cut-planning | fine-cut-candidates | editing-rules、video-evidence、time-mapping、clip-timing、editing-profiles（本次限制）、editing-recipes（唯讀候選） |
| E6 | audio-direction-planning | mix-proposals | editing-rules、video-evidence、sound-layers、beat-maps（選用）、operation-cues（選用）、render-diagnostics（選用） |
| E8 | reference-style-analysis | reference-style-profiles | video-evidence、beat-maps、time-mapping |
| E9 | editorial-quality-review | editorial-reviews | editing-rules、video-evidence、render-diagnostics |
| E12 | edit-stage-comparison | edit-stage-comparisons | alternate-edits、fine-cut-candidates、editorial-reviews、release-identities、mix-proposals（選用） |
| E14 | tutorial-operation-cues | operation-cues | video-evidence、time-mapping、clip-timing、clip-mask |

### 能力內化（concat-31r，2026-12-16 規劃登記）

[R2–R19 研究移交、直接前置、既有驗收及非目標](families/social-editing/capability-internalization.md)。以下只保留新責任；References 非硬依賴，不轉移既有 owner。V1/V2 等 A6；既有 capability 若需變更另申請範圍與交接，不改 M1–M4 快照、`sound-layers` 凍結或 D-12。遵守 §e、g，不延伸 e9，開放 MCP 時共同 References `mcp-tool-surface`。

| ID | Change | Owns | References |
|---|---|---|---|
| C1 | ui-target-identity | ui-targets | video-evidence、time-mapping、clip-mask、mask-tracking、ocr-redaction |
| D1 | virtual-camera-planning | camera-candidates | ui-targets、editing-strategies、time-mapping、clip-mask、keyframes |
| V1 | lighting-scene-composition | lighting-scenes | creation-modules、composition-evaluation、module-authoring、effect-layers、preview-rendering、export-pipeline |
| V2 | focus-cue-composition | focus-cues | creation-modules、composition-evaluation、module-authoring、ui-targets、operation-cues、lighting-scenes（選用）、camera-candidates（選用） |
| RC1 | executable-editing-recipes | editing-recipes | editing-rules、video-evidence、editing-profiles（本次限制）、clip-timing（唯讀命令能力）、creation-modules（選用）、module-authoring（選用） |
| RV1 | scoped-creative-revisions | revision-intents | editing-profiles、release-identities、edit-plans、time-mapping、editing-recipes（選用） |
| AU1 | procedural-soundtrack | soundtrack-assets | editing-strategies、sound-layers（唯讀）、beat-maps（選用） |

既有 owner 的選用交接：S1、E14 可引用 `ui-targets`；E0 只保留配方識別與版本，S4a 可引用 `editing-recipes`、`camera-candidates`、`revision-intents`；E6 可引用 `soundtrack-assets`；S4b 仍是唯一獲准套用路徑，X1 整合 `lighting-scenes`、`focus-cues` 及 `camera-candidates`。這些引用不構成反向前置，首輪可用固定資料，跨案驗收則須直接接真實輸出。

### 專業創作語言（concat-31r，2026-12-17 規劃登記）

[工作包、直接前置、既有驗收增補與 MVP](families/social-editing/creative-language.md)。只登記以下六項新責任。References 不等於 blocks 或修改權；不搬移既有規則、配方、素材權限、樣式、快取、提交或驗片責任。公開介面須另審，遵守 §e、g，不延用 e9。

| ID | Change | Owns | References |
|---|---|---|---|
| CL1 | creative-intent-vocabulary | creative-intents | editing-rules（選用） |
| MC1 | group-motion-planning | motion-arrangements | creative-intents、creation-modules、composition-evaluation、module-authoring |
| VC1 | visual-continuity-planning | continuity-candidates | creative-intents、video-evidence、time-mapping、clip-mask |
| DS1 | scene-role-constraints | design-constraints | creative-intents、editing-strategies、creation-typography（選用）、lighting-scenes（選用） |
| BC1 | bounded-creative-variants | variant-sets | design-constraints、revision-intents、edit-plans、release-identities、composition-evaluation（選用）、preview-rendering（選用） |
| AC1 | agent-creative-discovery | creative-discovery | creative-intents、editing-recipes、mcp-tool-surface、module-authoring（選用）、variant-sets（選用）、motion-arrangements（選用）、continuity-candidates（選用） |

選用交接：E8 可用 `creative-intents` 的概念鍵描述觀測；S4a 可引用 `creative-intents`、`continuity-candidates`、`design-constraints`；X1 可消費 `motion-arrangements` 與 `design-constraints`；RV1、E12、S4b 可對照 `variant-sets` 中的個別候選，不依賴 BC1 即可完成原案。M0–M5 保留原 owner 序列。

| 37 | **durable-project-save** | 2 | project-durability | project-ownership（沿用鎖，不改語意） | concat-1x4、concat-w6k | 本輪 g1 豁免（user 2026-12-17）；U1＋U2 分析見吸收清單 | 不改專案格式版本、MCP／API、時間映射或 settle 的合法拒絕；不引入新依賴 |
| 38 | **director-edit-plan** | 2 | edit-plans | editing-strategies、social-diagnostics、video-evidence、editing-recipes、fine-cut-candidates、editing-rules、editing-profiles | concat-31r.14 | 本輪 g1 豁免（user 2026-12-18「S4a go」）；S3 已歸檔 | 不改 S2／S3 規則、不寫時間軸、不建隔離版、不預覽或輸出、不跑 Q1、不改 MCP／API 熱點、不新增依賴 |
| 39 | **alternate-edit-versions** | 2 | alternate-edits | edit-plans、release-identities、render-diagnostics、editing-recipes、fine-cut-candidates、project-ownership | concat-31r.18 | 本輪 g1 豁免（user 2026-12-18 指示續做 S4b）；S4a、S5a、Q1 已歸檔 | 不改 Q1 門檻、不發布、不改 MCP／API 熱點、不新增依賴、不支援 GUI 即時提交任意命令 |
| 40 | **beat-cut-mapping** | 2 | beat-cuts | beat-maps、video-evidence、fine-cut-candidates、editing-strategies | concat-31r.19 | 本輪 g1 豁免（user 2026-12-18 同意）；B1、S1、S3 已歸檔 | 不改 B1 偵測規則、不改 E2 veto、不改幀格或時間映射、不新增 MCP／API 工具、不新增依賴 |
| 41 | **editorial-quality-review** | 2 | editorial-reviews | editing-strategies、social-diagnostics、video-evidence、editing-rules、render-diagnostics | concat-31r.41 | 本輪 g1 豁免（user 2026-12-18 同意） | 不改 Q1 技術門檻、不自我核准、不改 MCP／API 熱點、不新增依賴 |
| 42 | **visual-continuity-planning** | 2 | continuity-candidates | creative-intents、video-evidence、time-mapping、clip-mask | concat-31r.53 | 本輪 g1 豁免（user 2026-12-18 同意）；CL1 已歸檔 | 不決定敘事、不重做 E2 語音邊界、不由幾何推眼動、不改幀格或時間映射 |
| 43 | **scene-role-constraints** | 2 | design-constraints | creative-intents、editing-strategies、creation-typography（選用）、lighting-scenes（選用） | concat-31r.54 | 本輪 g1 豁免（user 2026-12-18 同意）；CL1、S3 已歸檔 | 不建立第二套風格儲存、字型、排版或鏡頭服務；不改 MCP／API 熱點；不新增依賴 |
| 44 | **audio-direction-planning** | 2 | mix-proposals | editing-rules、video-evidence、render-diagnostics、sound-layers、editing-strategies | concat-31r.39 | 本輪 g1 豁免（user 2026-12-18 同意） | 不改 Q1 量測門檻、不合成音樂（AU1）、不改音色或 MCP／API、不新增依賴 |
| 45 | **tutorial-operation-cues** | 2 | operation-cues | video-evidence、editing-strategies、social-diagnostics、edit-plans | concat-31r.43 | 本輪 g1 豁免（user 2026-12-19 同意）；S1、S3 已歸檔 | 不改 S1 觀測、不改 S3 策略、不改 MCP／API 熱點、不新增依賴 |
| 46 | **ui-target-identity** | 2 | ui-targets | video-evidence、time-mapping、mask-tracking（選用）、ocr-redaction（選用） | concat-31r.44 | 本輪 g1 豁免（user 2026-12-19 同意）；S1 已歸檔 | 不做 OCR 或新模型、不改 S1 觀測、不改 MCP／API 熱點、不新增依賴 |
| 47 | **procedural-soundtrack** | 2 | soundtrack-assets | editing-strategies、mix-proposals（下游） | concat-31r.50 | 本輪 g1 豁免（user 2026-12-19 同意）；S3、E6 已歸檔 | 不解凍 sound-layers、不改 MCP／API 熱點、不新增依賴、不連網 |
| 48 | **repair-and-reverify** | 2 | bounded-repairs | render-diagnostics、alternate-edits、editorial-reviews、editing-rules | concat-31r.21 | 本輪 g1 豁免（user 2026-12-19 同意）；Q1、S4b、E9 已歸檔 | 不改 Q1 門檻、不改 S4b 核准、不發布、不改 MCP／API 熱點、不新增依賴 |
| 49 | **virtual-camera-planning** | 2 | camera-candidates | ui-targets、editing-strategies、continuity-candidates、reference-style-profiles、clip-mask | concat-31r.45 | 本輪 g1 豁免（user 2026-12-19 同意）；C1、S3、VC1 已歸檔 | 不改 C1 定位、不改 S3 策略、不改 VC1 匹配、不改 MCP／API 熱點、不新增依賴、不假造 3D 或真環拍 |
| 50 | **scoped-creative-revisions** | 2 | revision-intents | edit-plans、alternate-edits、release-identities、creative-intents | concat-31r.49 | 本輪 g1 豁免（user 2026-12-19 同意）；S4a、S4b、S5a、CL1 已歸檔 | 不改 S4b 核准、不改 M2 求值、不改 MCP／API 熱點、不新增依賴 |
| 51 | **stage-comparison** | 2 | edit-stage-comparisons | alternate-edits、render-diagnostics、editorial-reviews、fine-cut-candidates、release-identities | concat-31r.42 | 本輪 g1 豁免（user 2026-12-19 同意）；S4b、E2、E9 已歸檔 | 不改 Q1 門檻、不改 E9 判定、不改 MCP／API 熱點、不新增依賴、不合併成單一分數 |
| 52 | **reference-style-analysis** | 2 | reference-style-profiles | video-evidence、editing-strategies、beat-maps、render-diagnostics | concat-31r.40 | 本輪 g1 豁免（user 2026-12-19 同意）；S1、B1、S3 已歸檔 | 不改 S1 觀測、不改 S3 策略、不複製參考時間軸、不宣稱受眾偏好、不改 MCP／API 熱點、不新增依賴 |
| 53 | **bounded-creative-variants** | 4 | variant-sets | design-constraints、revision-intents、composition-evaluation（M2 合法快取）、alternate-edits | concat-31r.55 | 本輪 g1 豁免（user 2026-12-19 同意）；DS1、RV1 已歸檔 | 不改 M2 求值、不改 S4b 核准、不提交專案、不啟外部服務、不批次輸出、不改 MCP／API 熱點、不新增依賴 |
| 54 | **local-data-governance** | 2 | data-governance | project-ownership、release-identities、video-evidence、variant-sets | concat-31r.27 | 本輪 g1 豁免（user 2026-12-19 同意）；P0 研究文件已完成 | 不改 project-ownership 的鎖語意、不改 S5a 身份、不改 MCP／API 熱點、不新增依賴、不刪本機成品 |
| 55 | **topic-evidence-routing** | 2 | evidence-splits | video-evidence、editing-strategies、social-diagnostics、reference-style-profiles | concat-31r.34 | 本輪 g1 豁免（user 2026-12-19 同意）；S2、S3、E8 已歸檔 | 不改 S1 觀測、不改 S3 策略、不改 MCP／API 熱點、不新增依賴、不以文字代替實測 |
| 56 | **import-loss-records** | 2 | import-records | project-durability（沿用開啟副本與存檔協定）、video-evidence | concat-v0p | 本輪 g1 豁免（user 2026-12-19 同意）；durable-project-save 已歸檔 | 不改專案格式版本、不改 settle 的合法拒絕、不改 MCP／API 熱點、不新增依賴、不把 note 只留在 log |
| 57 | **pre-registered-experiments** | 2 | experiment-plans | release-identities、editing-strategies、social-diagnostics | concat-31r.20 | 本輪 g1 豁免（user 2026-12-19 同意）；P0 研究完成 | 不改 S5a 身份、不改 S2/S3、不改 MCP／API 熱點、不新增依賴、不操作帳號 |
| 58 | **ak-history-corrections** | 2 | metric-history | release-identities、experiment-plans | concat-31r.28 | 本輪 g1 豁免（user 2026-12-19 同意）；P0、S7 已歸檔 | 不改 AK 原始檔、不改 S5a 身份、不改 MCP／API 熱點、不新增依賴、不連網 |
| 59 | **agent-creative-discovery** | 2 | creative-discovery | creative-intents、editing-recipes、mcp-tool-surface、module-authoring（選用）、variant-sets（選用）、motion-arrangements（選用）、continuity-candidates（選用） | concat-31r.56 | 本輪 g1 豁免（user 2026-12-19 同意）；CL1、RC1、VC1、E8、BC1 已歸檔 | 不改 MCP 工具預算、不改既有工具語義、不改 S4b 核准、不改 MCP／API 熱點語意、不新增依賴、不要求另一個模型 |
| 60 | **transport-principal** | 2 | request-identity | project-ownership、mcp-tool-surface、document-authority | concat-0k2 | 本輪 g1 豁免（user 2026-12-19 同意）；M0 進行中 | 不改 M0 prepared diff 語義、不改 GUI、不改工具預算、不改 MCP／API 熱點語意、不新增依賴 |
## d. Waves

**W0（前置，非 change）**：quick-fix 會改到 baseline requirement，必須在該 capability 的 owner change propose **之前**完成並同步 spec（規則見 e3）。否則 change 的 delta 會以過時的 baseline 為基準。

**W1：地基。六個 change 擁有的 capability 兩兩不相交**（export-pipeline + export-queue + project-ownership（限定範圍）/ clip-timing / time-mapping / clip-mask / media-frames / jev-client）。

- `jev-client`：Jev 連線基礎（key 儲存、預算、逾時、離線退回）。只改 concat-host，不碰任何既有 capability。

- `export-timeline-and-queue`：定義「輸出流程」與 job 語意。之後的 handoff、章節、media-frames 背景化都要引用它。
- `linked-retime`：linkage 之下，主軌改速時，片段範圍內其他 lane 的 clip 依時間對應重映射（D-3）。只補上游 linkage 沒做的部分。會改到上游的 `make_room`／`follow_main`（熱點，見 e5），日後可整理成 upstream PR（g2.3）。
- `source-time-mapping`：唯一的 `sourceTime → timelineTime`。OCR 時段、由素材時間建 marker、字幕都依賴它。
- `mask-pixel-rect`：把 a1 的空間名稱與換算落實成 API。OCR、tracking、layer-mask 都依賴它。
- `media-frames-api`：OCR 的資料入口（P0）。bd 原本寫 6.1 被 3.4 blocks，但 6.1 只需要輸出空間名稱一致（`media-source` px），不需要 3.4 的程式碼，因此降為 related，放進 W1。
- 程式碼熱點（spec 不衝突，但檔案會撞）：`concat-mcp/src/tools.rs`、`concat-project/src/commands/mod.rs`、`concat-api/src/message.rs`、`concat-api/src/lib.rs`。處理規則見 e5。

**W2：前置 change archive 或決策完成後才 propose。**

- `effect-layer-mask`：不改 clip-mask，但 `layer-mask` 引用 mask-pixel-rect 定義的空間詞彙與像素矩形 API，因此必須等 mask-pixel-rect archive。
- `keyframe-time-precision`：`at` 被 W1 的 mask-pixel-rect、linked-retime 引用，避免在 W1 期間移動語意。另外受 D-4 卡住。
- `timeline-markers-chapters`：依 D-2（marker 用絕對時間，跟著主軌的 linkage 移動）。linkage 已由上游提供，不再等 #2。
- `preview-auto-quality`：沒有前置 change，只等 D-1。放 W2 是為了控制同時進行的數量，不是因為依賴；也可以提前，只要不與 W1 衝突。
- `project-ownership-handoff`：project-ownership 的第 ③ 個 owner，等 #1 archive（#1 持有 ② 範圍）與 W0 的 2.5。
- `jev-settings`、`jev-mcp-tools`：jev-client 已 archive；jev-mcp-tools 已 archive（2026-11-02），jev-settings 尚未。
- `asset-search`：Jev v1 的主功能（效果庫語意搜尋）。已 archive（2026-11-02）；9.5 spike 達標，jev-client 與 jev-mcp-tools 皆已 archive。
- `transcription-api`：把 whisper 轉錄開放給 MCP（user 2026-10-26 同意），讓 Claude 從語音辨識章節，給 #8 的 markers 與 #14 的進度條當來源。沒有前置 change；只改 time-mapping 那一句「only in the GUI」，因此 time-mapping 的 owner 序列加 ③。user 2026-10-27 已決：背景 job；轉錄模型表加入 whisper large-v3-turbo（ggml q8_0，約 874 MB），MCP 轉錄省略模型時預設用它；缺模型時在轉錄當下自動下載，視窗開著時走設定頁原有的下載流程顯示進度；逐字稿不做繁簡轉換（最後產出是繁體或英文）。語言參數、分頁大小等其餘細節交給它的 design.md（f2）。
- `model-location`：設定頁可選模型資料夾（轉錄與語音生成都適用），並在 Hugging Face 快取裡找 whisper.cpp 的 ggml 模型，大小與 sha256 相符就直接用、不複製（user 2026-10-27：「要可以調整位置」，兩種都做）。等 #19 archive，因為兩者都改 concat-speech 的模型路徑與設定頁的下載流程。

**W3：消費者。**

- `ocr-redaction`：需要抽幀、layer-mask、mapSourceTime、像素矩形全部到位。
- `mask-tracking`：需要秒或幀精度的 key（6.3）與座標 API。bd 原本寫 6.6 被 6.5 blocks，但 seed 框可由任何呼叫者提供，因此降為 related，與 ocr-redaction 可並行（owns 不相交）。
- `chapter-overlay-clip`：需要 markers 資料模型（#8）。D-10 = (c) 之後，章內進度由 `timelineTime` 直接算，不用 key，因此與 keyframe-time-precision（#7）無關。改動橫跨 concat-project（新的 `ClipKind`）、concat-render 與 concat-export（逐格依時間畫）、concat-host 與 concat-text（標籤字形）、GUI；熱點檔只新增（e5）。
- `region-matte`（條件式）：只在 D-5 選 B 時存在。前置 effect-layer-mask（W2）archive，所以放 W3。

**W4（只在 D-5 = B 時存在）**：`ocr-redaction` 的前置多了 region-matte（W3），因此順延到 W4。D-5 = A（建議）時沒有 W4。

---

## e. 防污染規則與流程

1. **Propose 前**：先依 g1 同步上游。proposal.md MUST 有 `## Owns` 與 `## References` 兩節，capability 名稱必須與本檔 b 表一致；另需 `## Non-goals`（抄 c 表後可擴充）。執行 `spectra analyze <change>`，結果不得有未解的一致性問題。若 Owns 中的 capability 已有其他進行中 change（`spectra list` 查得到）→ 停止 propose。
2. **詞彙**：spec delta 與 design.md MUST 使用 a 節的標準名稱（`output-frame` / `clip-picture` / `media-source` / `timelineTime` / `sourceTime` / `clipFraction` / `shape-mask` / `cutout-matte` / `layer-mask` / `linkage` / `keyEpsilon` / `jevConfidence` / `jevBand` / `safeDirection` / `jevEmbedded`）。需要新詞時，先改本檔再寫 proposal。
3. **Quick-fix 與 baseline 同步**：豁免 change 的修正若改變了某條 baseline requirement 的行為，MUST 在同一個 commit 中修改該 spec 的 requirement/scenario 文字、移除對應的 Known Gaps 條目，並跑 `spectra validate --specs`（該指令會忽略 ITEM，從輸出中讀自己那一行）。若該 capability 已有進行中的 change，就改為把修正加進那個 change 的 tasks.md，不另行直接改 spec。
4. **Apply 前**：執行 `spectra drift <change>`。若 drift 指向本 change 不擁有的 capability，或指向其他 change 已修改的熱點檔案，先 rebase 並更新 design，再 apply。
5. **熱點檔案**：任何 change（不限 W1）修改 `tools.rs`、`commands/mod.rs`、`message.rs` 時，只能**新增**（新增 variant、tool、欄位），不得重排或改名既有項目；每個 apply session 開始前先 rebase。
6. **bd 只當索引**：進度以 change 的 `tasks.md` 為準。bd task 只記 `change:<name>` / `wave:<n>` 標籤、前置依賴與決策結果；不得在 bd 描述中寫規格細節，有寫的以 spec 為準。
7. **Archive 時交接**：archive 後才能 propose owner 序列中的下一個 change。archive 時檢查本檔 b 表的 Known Gaps 對應是否已移除。
8. **事實紀律**：報告與程式碼不一致時以程式碼為準。已知不一致：maskY 除以寬（a1.2）、DirectML（實際上 Windows 只用 CPU，concat-vision/src/runtime.rs:242-248）、通知方法名（實際是 `export.done` / `export.failed`，concat-api/src/message.rs:886-912）、MCP `preview_frame` 並非全解析（預設長邊 1280，concat-mcp/src/tools.rs:1284-1305）。

---

### e9. M0–M5 的規劃專用例外（user 2026-11-20 核可）

- 僅本family允許前序尚未實作/archive時，依序建立、審查、validate並park後繼proposal。這是propose階段對b1/e7 archive先後要求的例外，不是apply/owner交接豁免。
- 每個change必須三份獨立Plan候選、主審整合、一個fresh adversarial critic；需修訂則再審。保持共同contract，任何偏移列明修正影響。
- g1上游同步對本輪規劃豁免；不fetch/rebase/merge/commit/push。不得把此豁免延伸為未來實作同步的默示授權。
- 只授權規劃文件與本檔登記；不實作、不改Jev10/12、不呼叫provider或操作真實專案。executor/版本/sampling等上線門仍由各change明列。

## f. 待決策事項

### f1. 需要 user 拍板（產品／架構）

| ID | 決策 | 選項 | 建議 | 卡住 |
| --- | --- | --- | --- | --- |
| **D-1**（concat-egy.4.1） | 預覽預設品質 | (a) 預設改 Full（約 1 行，加改測試 concat/src/panes/monitor.rs:455-465）；(b) 維持 Half，由 4.2 提供 Auto（播放降級、暫停後升到全解析）並在畫面標示；(c) 依機器效能決定 | **(b)**，並讓 Auto 成為 4.2 完成後的新預設。「看起來模糊」的根因是暫停時沒有 refine，也沒有標示；直接改 Full 會讓 4K 播放變慢。若想先止血，可以 (a) 當暫時方案，等 4.2 完成時再切到 Auto | preview-auto-quality |
| **D-2**（concat-egy.5.1，**已決 (a)**，user 2026-10-24；2026-10-27 依 linkage 改寫） | Marker 錨定方式 | (a) 用 `timelineTime` 絕對時間，跟著主軌的 linkage 移動；(b) 錨定 clip + offset；(c) 兩者都支援（`anchor` 欄位） | **(a)**。YouTube 章節本身就是時間軸位置。(b) 在多 lane 時不確定該跟哪個 clip，被錨定的 clip 刪掉時也無法定義；(c) 留到需要時再加。marker 和其他 lane 的 clip 用同一套 linkage 規則：插入點之後的順移，被移除範圍之後的回移，落在被移除範圍內的落到剪點（不刪除）。其他 lane 的 ripple、或 linkage 關閉時，marker 不動 | timeline-markers-chapters |
| **D-3**（**已決 (A)**，user 2026-10-27） | linkage 之下，主軌改速時範圍內的其他 lane clip | 原選項見 a3 的 1–6。上游 linkage 已定：跨越變更點的不動（1）、之後的平移、加速等同移除舊範圍尾端 | **6**：完全落在被改速 clip 舊範圍內的其他 lane clip，依該 clip 舊→新的時間對應重映射（等速為比例縮放，曲線用引擎的對應），fade 秒數同步縮放並以新 duration 夾限，不刪除。跨越與之後的 clip 沿用上游規則。原建議的 3（伸縮）與 5（拒絕整批）不採用：會和上游 linkage 的跨越規則衝突 | linked-retime |
| **D-4**（已決 (a)，user 2026-10-24；concat-egy.6.7 已關閉） | keyframe 時間精度與遷移 | (a) `at` 維持 `clipFraction` 儲存，`keyEpsilon` 改以秒或幀表示，每個 clip 換算成比例（不需遷移）；(b) `at` 改存秒（要遷移專案檔、改 SpeedPoint/ParamKey）；(c) 同 (a)，並另加 hold/step 插值 | **(a)，epsilon 取半幀**（依 timeline fps）。hold/step 拆成另一個 bd，不放進本 change | keyframe-time-precision |
| **D-5**（已定案 2026-11-06：**A**，user 選擇） | OCR 打碼的表示方式，以及 6.4 是否保留 | (A) 用 `shape-mask` 矩形：每個時段一個 Layer clip，加上 `layer-mask`（必要時用 key）；(B) 用 raster `region-matte`（依 media-source 快取），需要 6.4，且 compositor 要支援用 raster 限制 Treatment 的範圍 | **(A)**。重用 #4、#6，不需要新的 raster 管線，可審計、可經 MCP／`updateClip` 手改（GUI 目前沒有 Layer 遮罩編輯，不在本 change 範圍）。上游已讓桌面 GUI 只能以 Layer 加畫面效果，D-5 (A) 與實際操作方式一致。6.4 延後（defer），在 mask-tracking 之後重新評估 | region-matte、ocr-redaction |
| **D-6**（concat-egy.2.6，**已決 (a)**） | 專案占用的處理方式 | (a) App 顯示占用者與開始時間，並提供「接手」；(b) export 送出後釋放占用；(c) 唯讀開啟 | **已決 (a)**，前提 2.5（鎖競態）先修。spike 2.3 ① 證實輸出不依賴 session，因此 (b) 的 API 端部分改由 #1 的 2.7 提供（不再是 D-6 的選項），接手 UI 的急迫性降低 | project-ownership-handoff |
| **D-7**（concat-egy.9.1，**已決**） | Jev v1 範圍 | — | 不另建 Jev 工具，嵌入既有流程（`jevEmbedded`）；v1 = jev-client + jev-settings + jev-mcp-tools（只限 `jev_status` 與 `jevBand` 型別）+ asset-search；MCP 只新增 `jev_status`，不做 `jev_ask`；key 存 0600 私有檔（不用鑰匙圈：自行 build 的 App 簽章常變）；headless 只讀 `CONCAT_JEV_API_KEY`；只做桌面版；預算預設每月 US$1、可調 | jev-client、jev-mcp-tools、asset-search |
| **D-8**（concat-egy.10） | 何時與上游斷開 | 見 g3 的條件 | 目前**繼續跟隨**：上游的方向（UI、Android、素材正確性）與我們（AI 操作、Jev）幾乎不重疊，跟隨的成本低，又能拿到素材修正。符合 g3 任一條件時，再提出討論 | — |
| **D-9**（concat-egy.9.2，**已決 (a)**，user 2026-10-24） | Jev 連線信任哪些根憑證 | (a) `net::strict_agent()`：只信任 Concat 隨附的根憑證（上游 41ca63a4 用於音效清單與更新 manifest）；(b) `net::agent()`：隨附加上系統根憑證。兩者是 2026-10-24 的程式碼，上游 c2847c16 已移除，改為 `net::get` 加 `Trust::System`／`Trust::Shipped`（concat-host/src/net.rs:28-42） | **(a)**。2026-10-26 同步後，Jev 改用我們加回的 `strict_agent_without_redirects`：只信任隨附根憑證（與 `Trust::Shipped` 共用同一份 TLS 設定）、不走 proxy、不轉址（concat-host/src/net.rs:275-305），(a) 的效果不變。下載改成先走系統 proxy，Jev 不走，因此只能經 proxy 出網的環境 Jev 視同離線（concat-egy.9.12）。api.typesafe.ai 的憑證鏈到 GTS Root R4，在隨附清單內，兩者都連得上。差別在會攔截 TLS 的網路（公司閘道、防毒）：(b) 照樣連線，Bearer key 和送出的查詢會被中間設備看到；(a) 會失敗，Jev 視同離線並退回原行為，key 不外流。代價是這類網路下無法使用 Jev | jev-client |
| **D-10**（concat-egy.5.4，**已決 (c)**，user 2026-10-26） | 章節進度條（含右上徽章，例「法則 01 / 10」）的做法 | (a) 生成器把 markers 轉成一般 text／shape 片段，填色用 `offsetX` 或 `mask*` key（原 #14 方案）；(b) 生成器每章先畫好一張「整條進度條＋徽章」的 still，另加一條填色片段；(c) 新的原生 clip 種類：渲染時依 markers 與 `timelineTime` 畫出分格、標籤、目前章節反白、章內填色與徽章 | **已決 (c)**。剪接或 markers 改動後自動正確，不必重新生成；時間軸只多 1 個片段（(a) 約為章節數的 4 倍），MCP 每次回傳的摘要不會膨脹；同時可見的 still 數固定。(a) 的每個 Text／Shape 都以整張輸出畫面大小的 still 合成（concat-export/src/flatten.rs:52-59），但修正 B（concat-egy.1.6）讓 still 的貼圖可以重用之後，23 個 still 的真實切片從 17 fps 升到 52 fps（docs/research/2026-10-24-ai-ops/bench/BASELINE.md:174-179），三者的輸出速度差距已不大。代價：改動最大（見 d 節 W3）；舊版 Concat 會把不認得的 clip kind 讀成 Video（concat-project/src/model.rs 的 `wire::clip_kind`），相容方式由 design 決定 | chapter-overlay-clip |
| **D-11**（已決，user 2026-11-18） | 桌面 Jev 控制 | 單一桌面開關，預設關閉 | 同時控制 App 搜尋與視窗提供的 AI 存取；headless 維持環境變數規則。模型只顯示既有固定版本，不提供切換；已存金鑰不得讀回 UI，僅寫入替換／清除。設定與金鑰更動須同步更新有效狀態並失效舊 client／cache／進行中結果；測試連線須由使用者明確操作，不自動送出專案資料 | jev-settings |
| **D-12**（concat-egy.3.15，**已決 (c-1)**，user 2026-11-23） | 素材↔時間軸微秒映射 vs. 影片輸出幀格取整 | (a) 全域改依 `FrameRate` 取整；(b) 維持現況僅文件說明；(c-1) 區分「專案／音訊微秒」與「影片輸出幀格」雙域，共用量化邏輯並修正 GUI 影片讀幀（暫不擴張 `timeline.mapSourceTime` 參數）；(c-2) 同 (c-1) 並於 API/MCP 新增可選對齊模式 | **已決 (c-1)**。實測證實 330 格影片輸出全數符合輸出取整模型，但 `audio_pieces` 保留原始秒數且 `with_runs`/`linked_retime` 依賴微秒連續性。(c-1) 消除 Freeze／cutout 筆刷／stabilize 筆刷／Enhance 預覽的畫格落差而不傷及音訊、轉錄與 `run` 語意，並零消耗 MCP `tools/list` 預算 | video-grid-time-mapping |
| **D-13**（concat-e0w，**已決 (1 + 2A + 3)**，user 2026-11-24） | `asset-search` 的 Jev band 詞彙規則與非 ASCII 第二訊號邊界 | (1) 分離 candidate 與 no_match 規則、0 命中判 Unsure；(2A) 不把同次請求的 exists 當獨立規則，非 ASCII 0 命中維持 Unsure→review；(2B) 單頁 no_match 用 exists 自洽檢查；(2C) 本機多語詞表；(3) 維持共用公式與 0.2/0.5 門檻不變、不發真實 API | **已決 (1 + 2A + 3)**。9.13 實測 14 筆 ASCII 中 8 筆為 0 命中卻被誤判 No，僅 1 筆（reverb→stadium vs hall）有他項詞彙反證；spike 9.5 亦證實全目錄 127 套件下 exists 不可靠（9/60 正例 < 0.5，最低 0.13）且屬同次呼叫自評，不得作為勝出候選或獨立規則證據。故採分離規則（`candidate_rule` / `no_match_rule`）、非 ASCII 0 命中誠實維持 Unsure→review、純離線落地且不動共用 `BandThresholds` 與 0.2/0.5 門檻 | jev-band-rules |

### f2. 交給 owner change 的 design.md 決定（不需 user；其他 change 不得再爭論）

| ID | 所屬 change | 題目 | 預設建議 |
| --- | --- | --- | --- |
| DD-1 | export-timeline-and-queue | 未知的 `timelineId` 該拒絕，還是沿用 flatten 的退回第一條（flatten.rs:251-259）？ | 在 API 層拒絕 |
| DD-2 | mask-pixel-rect | placement 有 key 時，`output-frame` 矩形如何換算 | 預設拒絕，並提供可選的 `atTime` 參數 |
| DD-3 | mask-pixel-rect | MCP `clip_mask` 只帶 shape 時，一律套用 circle 的預設值 | 記錄成現況；要不要改另議 |
| DD-4 | source-time-mapping | `mapSourceTime` 多處命中或被剪掉時；`captions_add{sourceTime}` 的行為 | 回傳全部命中；captions 預設取第一個命中；沒有命中就拒絕。**已落實**：每筆字幕寫成 `{sourceStart, sourceEnd}`，加上頂層的 `mediaId`（不是 `{sourceTime}`）；「第一個命中」取第一個不在隱藏 lane 上的命中，全部隱藏時才取第一個；終點留在同一個 clip，至少 0.2 s；任一筆沒有命中就整批拒絕（design「captions_add 的終點留在同一個 clip」） |
| DD-5 | effect-layer-mask | Layer 的 `clip-picture` 空間 | 等於 `output-frame` |
| DD-6 | media-frames-api | 輸出格式、單次呼叫上限、時間參數 | `sourceTime` 秒；PNG/JPEG；單次上限加分頁 |
| DD-7 | export-timeline-and-queue | 2.7 何時釋放專案（2.3 ② 雙份 `Cutouts`/`Stabilizers` 快取同寫未驗證） | MCP `export_start` 的 `release` 預設開；RPC `export.run` 預設 false（既有腳本相容），MCP 預設 true。判定「有分析需求」= 時間軸上任一 clip 啟用 cutout 或 stabilize；有則不釋放，回 `released:false`、`reason:"analysis-cache"`，專案保持開啟；沒有則送出後立即釋放。2.3 ② 實測通過後再放寬 |
| DD-8 | export-timeline-and-queue | 2.7 的「有未存編輯」如何判定 | session 目前只有 `can_undo`（concat-host/src/session.rs:214），沒有未存判定；新增 saved revision（存檔時記錄 undo 位置），不同就不釋放，回 `released:false`、`reason:"unsaved"`。不採「先自動存檔再釋放」 |
| DD-9 | export-timeline-and-queue | 2.8 退出確認的判斷來源 | 查視窗與 API 共用的 `Exporter` 輸出槽是否被占用（spec export-pipeline:90），而不是 API 的 `Book`（每個 `Api` 各一份，會漏掉視窗自己啟動的輸出） |

### f3. 未納入管理的觀察（沒有 bd id，只記錄）

- Studio::open_project 在新專案的占用被拒絕時，畫面上會變成沒有任何專案（concat/src/studio/project_files.rs:20-51）。記入 2.4 的 notes。
- template.instantiate 失敗時可能留下做到一半的專案資料夾（concat-host/src/templates.rs:297-344）[UNVERIFIED]。
- MCP 沒有 `clip_cutout`、`template_save`，也沒有 typed 的 key 清除工具。
- `AddLayerClip` 不驗證 effect_id，也不驗證 `sound` 與套件 kind 是否一致（clips.rs:202-294）。
- 改速在極短 clip 上會被 MIN_CLIP_DURATION 打破「source covered 不變」（properties.rs:173、:379）。
- `moveClips` 以移到最近的空隙解決碰撞，自身重疊時不動作；以大量 move 手動重排時間很脆弱（concat-project/src/placement.rs:74）。（原 clip-timing spec 的 Observations）
- GUI 改速傳 `prefs.magnetic` 欄位，刪除用含手機預設的 `prefs.magnetic()` 方法；手機上從未設定的使用者，刪除會 ripple、改速不會（concat/src/studio/text.rs:374 vs concat/src/prefs.rs:310）。是否刻意未明。bd id 待建：bd-plan.json new_tasks[4]（W0 確認 task）；建立後移入 clip-timing Known Gaps。（原 clip-timing spec 的 Observations）
- 字幕不綁定素材；重剪或改速後字幕留在原本的時間軸時間（concat-project/src/model.rs:2273）。（原 time-mapping spec 的 Observations；source-time-mapping 的 Non-goal「字幕綁定素材」）
- 轉錄與 SRT 匯入/匯出只在 GUI，API/MCP/server 沒有入口（`rg -il "transcri|srt::" concat-api concat-mcp concat-server` 無結果）。（原 time-mapping spec 的 Observations；source-time-mapping 的 Non-goal）
- GUI 遮罩把手在 stretch_x≠stretch_y 時位置偏移（concat/src/studio/masking.rs:13-16）。

## g. 上游同步與分叉準備

本 repo 目前跟隨上游 Concat（`origin` = github.com/jub0t/Concat），但預期有一天會斷開，自行維護。理由：主要操作者是 LLM，我們在實際使用中會持續發現上游不會優先處理的需求。以下規則讓「繼續跟隨」與「斷開」都保持便宜。

**g1. 跟隨期間（MUST）**

1. **Propose 前同步**：每個 Spectra change propose 前，先 `git fetch origin`，把工作分支 rebase 到 `origin/main`，再執行 `docs/spectra/tools/reanchor.py <舊基準> HEAD --write`，換算 spec 與 bd 的行號。`CHANGED` 的引用必須由人或 agent 重讀並修正 spec。最後在 h 節同步紀錄加一行。main 上已有 merge commit，或 spec／bd 已引用我們的 commit hash 時，改用 merge：在同步分支上 `git merge origin/main`，建置與測試全綠後 main 快轉；reanchor.py 的 `<舊基準>` 用合併前的 main HEAD。rebase 會讓被引用的 hash 失效。換算範圍是現行文件（BOUNDARIES 與 specs）和 bd；`changes/archive` 底下的歸檔文件保留寫作當時的行號，不換算。bd 先 `bd export`，對 `.beads/issues.jsonl` 跑 reanchor.py，再 `bd import --allow-stale` 寫回資料庫（jsonl 只是匯出檔；不加 `--allow-stale` 時，`updated_at` 沒變的紀錄會保留資料庫的舊內容）。
2. **同步前先留備份分支**：命名為 `backup/pre-upstream-sync-<日期>`，用來換算舊行號，也可以在同步出錯時退回。
3. **Archive 後換算 spec 行號**：archive 把 delta 併進主 spec，會讓 BOUNDARIES、spec 與 bd 引用的 `<spec>:N-M` 行號移位。archive 用 `docs/spectra/tools/archive_refs.py --bd --write --archive <change>`（或 archive 後用 `--base <archive 前的 commit>`）：引用的文字在原 requirement 下原樣找到就改成新行號（RELOCATED），找不到就列為 LOST（結束碼 1），由人或 agent 重讀並修正。`--bd` 會先 `bd export`，有改寫時再 `bd import --allow-stale`。
4. **我們的改動要能列舉**：每個 commit 標 bd id 或 change 名稱。`git log origin/main..HEAD` 必須等於「我們的全部差異」。

**g2. 保持可分離（SHOULD；偏離要在 design.md 說明）**

1. 新能力優先放在**新模組或新檔案**（例：`concat-host` 的 `jev` 模組、新 capability），少改上游核心檔案的既有邏輯。熱點檔案只做新增（e5）。
2. 我們依賴的上游行為，寫進 baseline spec 的 requirement。斷開後，spec 就是我們自己的規格來源，不再依賴上游文件。
3. 修上游也有的 bug 時（例：2.5 鎖競態），commit 訊息寫清楚動機，日後可以整理成 upstream PR，也可以單獨保留。

**g3. 斷開條件（D-8，需 user 拍板；符合任一項就提出討論）**

- 上游改動破壞我們的 API／MCP 契約，或與 BOUNDARIES 的設計方向衝突，而且無法用新增的方式繞過。
- 連續兩次同步，處理衝突加重讀 `CHANGED` 引用的時間，超過該週期實作時間的三成。
- 我們需要的架構改動（例：輸出 job 模型、專案模型的時間單位）上游不會接受，或會造成長期衝突。
- 上游停止維護，或授權改變。

**g4. 斷開之後**：上游改成**選擇性擷取**來源，只 cherry-pick 素材正確性、安全性的修正（例：#457 系列解碼修正、41ca63a4 憑證信任），並在 h 節記錄每次擷取了什麼、略過了什麼。

## h. 上游同步紀錄

| 日期 | 從 | 到 | 上游 commit 數 | 衝突 | CHANGED 引用 | 備註 |
| --- | --- | --- | --- | --- | --- | --- |
| 2026-10-24 | 1d04d147（e47a1051） | 971ad1d9 | 41 | 0 | docs 1、bd 0（concat-export/src/lib.rs 的進度回報；初版腳本把縮排誤判為改動，已改用 `git diff -w`） | 第一次同步；備份分支 `backup/pre-upstream-sync` |
| 2026-10-26 | 971ad1d9（main 2661f154） | 2429c0ca | 11 | 2（concat-project/src/lib.rs、concat-mcp/src/tools.rs）；另 2 處自動合併後編譯不過（concat-host/src/export.rs、concat-export/src/lib.rs 的測試），都因上游 #456 新增的 `canvas` 欄位 | docs 0、bd 0（換算 docs 215、bd 37；歸檔文件 42 處不換算） | 第一次用 merge（user 決定），hash 不變；備份分支 `backup/pre-upstream-sync-2026-10-26`；上游 captions 的 `runs` 規則移植到 captions.rs（74d1b199）；golden：S2–S7 逐位元相同，S1 畫面相同、音訊因 #535 不同（webm 素材的聲音改從剪點開始），已重拍基準；發現上游 setVideo 會重設 canvas（concat-egy.13） |
| 2026-10-26 | 2429c0ca（main ada2fb8d） | 9e20c562 | 26 | 4（concat-host/src/net.rs、concat-host/src/lib.rs、concat-export/src/lib.rs、concat/src/studio.rs）；另 2 處編譯不過（cutout.rs 的 `Ordering` import、測試缺 `ReplaceClipMedia.offset`）；1 處語意衝突：上游 7db37f2a 讓 Enhance 只處理片段顯示的範圍，`map_source_times` 沒扣 `enhanced.offset`（9aee7255 修正，89caf885 擋手寫文件的異常 offset） | docs 3、bd 3，都已重讀修正（換算 docs 293、bd 64、skill 2；net.rs 的 `strict_agent` 已被上游移除，改寫 jev-client 證據與 concat-egy.9.2） | 備份分支 `backup/pre-upstream-sync-2026-10-26-2`。測試（scratch HOME）：workspace 1326 passed、grpc 31、doctor 與 9 個 journey 通過。baseline spec 依上游改寫：clip-timing（linkage）、templates（`linkage` 欄位）、sound-layers 與 time-mapping（linkage 下主軌 ripple 帶動其他 lane）、clip-mask（標題畫布超出畫面時，遮罩以放大後的畫布計）、preview-rendering 與 export-pipeline（透明畫布、ProRes 4444／VP9 alpha）、vision-analysis（Enhance 實測兩個引擎取快）；因 spec 改寫而移動的 spec 行號引用 4 處已改（DD-9、bd 1.2／1.3／3.1）。同步前就已失準的 Evidence 約 45 條記在 concat-1e8；MCP 說明沒提 alpha codec 記在 concat-84x。golden：S2、S5、S6 逐位元相同；S3、S4、S7 只因 f55451e6（沒指定 style 的 title 改用 Hanken Grotesk），把舊字型寫死後逐位元相同；S1（webm）音訊回到 v0 的 md5：e0111c01 讓有畫面的 Matroska 依畫面索引提早 1 秒 seek、解碼後再精確裁切，與今早的差異沒有時間位移（最大差 0.051），已重拍基準 `golden/sync-20261026-2`。fmt：18 個檔的差異都是上游原本的排版；clippy 只剩本機 Rust 1.99 的 deprecation 警告（concat-media）。上游測試 `the_directories_are_named_by_the_identifier` 在真實 HOME 下把 `app.concat.editor` 改名並留下連結（concat-3l1）。Jev 不走系統 proxy（concat-egy.9.12）；linkage 與 #2 的關係見 D-3 |
| 2026-11-05 | 9e20c562（main c88e845a） | 483c9d6a | 95 | 9（concat/src/studio.rs，上游 c4854685 拆成 studio/ 十六個模組，我們的改動移到 keyframes.rs、chains.rs、edit.rs、menus.rs；concat-export/src/lib.rs；concat-speech/src/transcribe.rs；concat/src/panes/settings.rs；concat/src/lib.rs；concat-mcp/src/schema.rs；concat-api/src/lib.rs；concat/src/panes/captions.rs；.gitignore）；合併後編譯不過 1 處：上游 80ed9457 的 JSON Schema 契約缺我們的 reply 型別（00223fb3） | docs 54、bd 18，都已重讀修正（換算 docs 469、bd 107；歸檔文件不換算）。多數指向 studio.rs 拆分後的新模組；其中十餘處同步前就已指錯（concat-1e8），這次改到需求所說的程式。bare `monitor.rs` 因 studio/monitor.rs 出現而有歧義，改寫完整路徑。concat-egy.18 依合併後的程式寫成，不換算 | 備份分支 `backup/pre-upstream-sync-2026-11-05`；之前三個備份分支（`backup/pre-upstream-sync`、`-2026-10-26`、`-2026-10-26-2`）已在 2026-11-05 刪除，對應的同步都已完成。上游改為雙授權，AGPL 或商用（09f1a5de、00da96cb），屬於 g3「授權改變」的觸發項；指揮官預設繼續跟隨上游，待 user 拍板（D-8）。MCP 工具清單總長上限從 180,000 改為 190,000（9992bbda；55 個工具共 182,311 bytes，上游這段沒有新增工具，與我們的 10 個不重複；每工具 72,000 不動；結構縮減見 concat-egy.16）。測試（scratch HOME）：workspace 1496 passed、0 failed、14 ignored（含新增的 markers version 2 round-trip 測試）；concat-api `--features schema` 95 passed；`concat --schema` 涵蓋我們的 9 個方法，journey 的實際回覆對 schema 驗證無誤；doctor 與 14 個 journey（transcription-tiny 跑 fetching 與 running 兩種）通過。baseline spec 依上游改寫：transcription（e2b20c27）、time-mapping（e2b20c27、f2a26081、9ce13fff）、effect-layers 新增 transition clip requirement、clip-mask、clip-timing Known Gap（concat-egy.18）、export-pipeline（32945bca、5284cbb3、9e69bbcf、75919f5e）、preview-rendering（75919f5e #472）、export-queue Known Gap（b5e19da2，concat-egy.19）、timeline-markers 新增 version 2 文件 requirement（0ddc8214）。golden（prores-4444，對 base-c88e845a）：S1、S3–S6 畫面逐格相同；S2、S7 畫面不同（S2 180 格 min PSNR 66.29、max diff 803；S7 t=2.0–2.97 的 30 格 min PSNR 63.86、max diff 1161），以上游建置二分：2b29732e 逐格相同、0b1f125d 與 HEAD 數字一致，歸因 0b1f125d（shape 改為可編輯的圖形）；7 個場景的音訊 md5 都不同，3c5ffe8d 與基準相同、536a416d（AAC 改用 AudioToolbox 編碼）起不同、c415037f（AAC 改用 Apple 解碼）後與 HEAD 七個場景逐一相同。已用 84a4eb8b 重拍基準 `golden/sync-20261105`，同一 binary 自比 7 個場景 PASS。concat-3l1 與 scratch HOME 的結論沿用前一個 agent |

## 變更紀錄

- 2026-12-17：使用者同意 B＋雙軌。CL1（`concat-31r.51`）單案依本機 `93584702` 加已整合成果開發，§g1 提案前同步 **WAIVED**。上游已取回至 `6c13a304`，只另做隔離遷移研究（`concat-ddt`），未整合。CL1 限離線詞義及角色消歧，保留 §e、TDD、獨立審查與交接門檻。不改 D-8、幀格或對外契約，不解凍 M0–M5。
- 2026-12-17：CL1 完成並歸檔（`2026-12-17-creative-intent-vocabulary`），新增 `creative-intents` 2 條需求。純語義、唯讀；未接命令、MCP、權限或時間映射。

- 2026-12-17：使用者核准 S3、B1 歸檔交接。`2026-12-17-editing-strategies`、`2026-12-17-audio-beat-map` 各套用一次，分別新增 3、6 條需求。M0 僅評估，仍暫存。CL1 的 §g1 決策獨立於歷次同步豁免。

- 2026-12-17：使用者核准專業創作語言四角色研究、架構與本機規劃整合。登記 CL1、MC1、VC1、DS1、BC1、AC1 與九項下游驗收；不授權新 proposal、實作、解除暫存、歸檔、同步或發布。

- 2026-12-17：S2、S5a 已獲准歸檔關單，各套用兩條新增需求，引用無遺失。使用者另核准 S3（`concat-31r.13`）單案依本機 `93584702cdde32da9c85698a786191c74b996437` 提案、實作與測試；§g1 提案前同步 **WAIVED**，未同步。直接引用 S1，經 S2 重新驗證；保留 §e、隔離、TDD 及獨立審查。只比較合成案例，不寫入時間軸、不操作帳號、不發布、不提交推送、不解凍 M0–M5。
- 2026-12-17：使用者核准 S2（`concat-31r.11`）、S5a（`concat-31r.12`）依本機 `93584702cdde32da9c85698a786191c74b996437` 提案、實作與測試，兩案 §g1 提案前同步 **WAIVED**，未同步。保留 §e、隔離、TDD 與獨立審查。純本機合成資料，不授權帳號操作、發布、寫入時間軸、提交、推送或解凍 M0–M5。
- 2026-12-17：I2 前置交接。S0、RC1、E2、Q1 分別歸檔為 `2026-12-17-social-editing-profile`、`2026-12-17-executable-editing-recipes`、`2026-12-17-fine-cut-planning`、`2026-12-17-render-quality-checks`。各套用一次，新增 14 條需求；未變更幀格、時間軸或交付權限，非 I2 整體驗收。
- 2026-12-17：使用者續准方案 B，限 Q1（`concat-31r.15`）依本機 `93584702cdde32da9c85698a786191c74b996437` 提案、實作及測試；§g1 提案前同步 **WAIVED**，未同步。唯讀診斷與本機合成素材，保留 §e、TDD、獨立審查。不改幀格、不接觸私人影音、不授權交付、提交、推送或解凍 M0–M5。
- 2026-12-17：使用者續准方案 B，限 E2（`concat-31r.38`）依本機 `93584702cdde32da9c85698a786191c74b996437` 提案、實作與測試；§g1 提案前同步 **WAIVED**，未同步。只讀取本次限制及配方，不修改其契約或硬依賴，保留 §e、TDD、獨立審查。不寫入時間軸、不提交、推送、解凍 M0–M5 或改幀格政策。
- 2026-12-17：S1、E0 以 `2026-12-17-video-evidence-index`、`2026-12-17-editing-knowledge-rules` 歸檔交接。使用者同意方案 B，限 RC1（`concat-31r.48`）基於本機 `93584702cdde32da9c85698a786191c74b996437` 提案、實作及測試；§g1 提案前同步 **WAIVED**，未同步。保留 §e、TDD 與獨立審查。只展開宣告式候選，不授權寫入時間軸、提交、遠端操作或解凍 M0–M5。
- 2026-12-16：`concat-31r.44`–`.50` 登記能力內化七項與 15 項既有驗收增補。R2–R19 為研究證據，不增加同步豁免、解凍或實作授權。
- 2026-12-16：使用者選 B，本輪 `concat-31r` 的 S0、S1、B1、E0 依本機 `93584702cdde32da9c85698a786191c74b996437` 提案、實作與測試，§g1 提案前上游同步 **WAIVED**，未執行同步。保留 §e 的 ownership、drift、審查、測試與依賴交接；不涉及共用熱點，不延用 §e9、不解凍 M0–M5，不授權遠端操作或自動套用剪輯。

- 2026-12-15：`concat-31r.37`–`.43` 登記專業剪輯七項、17 項既有驗收增補與 15 個研究來源。沿用原有依賴與凍結範圍。

- 2026-12-15：`concat-31r.26`–`.36` 登記 Threads First；增補 S0、S1、S2、S3、S4a、S5a、S5b、S6、S7，不以平台登入阻擋本機剪輯。

- 2026-12-15：`concat-31r` 登記社群剪輯 17 個工作包、依賴與八項模組驗收增補。沒有新同步豁免、實作、帳號存取或發布授權；不覆寫已審快照。

- 2026-11-24：user 拍板 concat-e0w 採 **D-13 (`1 + 2A + 3`)** 進行 `#35 jev-band-rules`（Owns `asset-search` ④）：在 `concat-host/src/jev/search.rs` 分離 `candidate_rule(winner_matches, other_matches)` 與 `no_match_rule(any_matches, ascii)`，0 筆子字串命中不再視為反證而改判 `Unsure`（他項候選有子字串命中始為 `No`）；明定非 ASCII 0 命中誠實維持 `Unsure→review`，不把同次呼叫的 Noul `exists` 當獨立規則訊號，亦不改共用 `BandThresholds` 與 `0.2 / 0.5` 門檻、不發真實 API 請求。

- 2026-11-23：user 拍板 concat-egy.3.15 採 **D-12 `(c-1)`** 雙域方案：保留 `engine_clip` 與 `audio_pieces` 的微秒／原始時間給音訊、轉錄、波形、`linked_retime` 與 `timeline.mapSourceTime`，並將影片幀格量化抽出至 `concat_project::source_map` 與 `concat-export` 共用，讓 GUI 影片讀幀（`source_at_playhead`、`freeze_still`）依活動時間軸 `FrameRate` 對齊輸出畫格；暫不擴張 `timeline.mapSourceTime` RPC/MCP 參數。新增 `#36 video-grid-time-mapping`（Owns `time-mapping` ⑥）；沿用 2026-11-15 g1 同步豁免與無 commit/push/auto-archive 限制。

- 2026-11-21：user選擇完整視覺模組改速而非M3拒絕例外。核可planning amendment A-20261121-module-retime及contract-v2：固定正倍速、正速度曲線、父子module clock同步驅動影片/字卡/遮罩/動畫。M2需重開3Plan/主審/freshcritic，M3依新版修訂再審；M0/M1既有身份/定義契約不變。未擴充音訊保音高、倒放、凍結、光流、shutter blur或非module時間政策；仍只規劃，不授權實作或外部服務。

- 2026-11-20：user核可M0–M5規劃專用例外：glossary/owner/references登記、本輪免上游同步、可提前逐次propose並park，apply仍等待前置archive/owner交接。每change三Plan候選→主審整合→fresh critic→修訂複查→validate→park。無實作、fetch/rebase/merge/commit/push或外部服務授權；Jev維持10/12。

- 2026-11-18：user 同意歸檔 keyframe-time-precision，core archive 完成於 `2026-11-18-keyframe-time-precision`，keyframes delta 套用一次；半幀與 f64 導航成為正式規格。自動 trace 誤含整個 dirty tree，移除不可信的生成清單，實作歸屬改依歸檔中的 `implementation-scope.json`；不重跑 archive、不把其他功能算進此 change。CLI 未套用 requirement 標題更名，保留既有標題及已更新的半幀內容。
- 2026-11-18：user 核可必要規格範圍與 D-11。jev-settings 的有限 Owns 擴及桌面有效政策、status、搜尋失效，jev-band-rules 接續其後；mask-tracking 補 time-mapping reference。只允許所述整合，不授權新外部 API 呼叫、共用分流重訂或 3.15 時間政策。同步豁免與不 commit／push 限制維持。

- 2026-11-17：keyframe-time-precision 實機發現5000秒附近的一幀跳轉在GUI播放頭轉f32後顯示上一幀、Scale199而非200；user同意擴充修正GUI跳轉／播放頭／時間碼／預覽時間精度。keyframes仍為唯一Owns，新增preview-rendering reference，不改儲存/API/FrameSpec格式；已完成任務保留，另加補償任務。

- 2026-11-17：開始 keyframe-time-precision 規劃時核對 concat-egy.6.7，D-4 已由使用者選 (a)：保留 clipFraction、以 timeline FPS 的半幀計 keyEpsilon，不做儲存遷移。更新舊「新決策」標籤；實作與驗證仍依 change 任務，不將決策已定視為功能完成。

- 2026-11-16：preview-auto-quality（concat-egy.4.2）user 選流暢優先：Auto 播放/互動尺寸不超過 Half，再依可用預覽區實體像素降低；靜止300ms後觸發Full exact請求。手動0/1/2保持，Auto追加3並成為未選時預設；300ms不是渲染完成時限，實際cadence/latency仍須量測。

- 2026-11-15：新增 #34 timeline-marker-ui；user 同意保留 M 靜音，新增標記改用未占用快捷鍵。本機 keymap/UI 查核 Shift+M 未設預設綁定；新動作不得搶占既有自訂快捷鍵。不重開已歸檔 timeline-markers-chapters。

- 2026-11-15：user 授權 concat-egy.5.7：主軌連動刪除後章節進度條縮到剩餘影片結尾；主軌影片刪光則移除進度條，與刪片同一步 Undo 還原。新增 #33 chapter-overlay-follow-end，僅 chapter-overlays timing 例外；沿用本輪上游同步豁免。

- 2026-11-15：user 授權下一輪九項工作略過 g1 上游同步：concat-egy.15、concat-egy.5.7、concat-egy.5.3、concat-egy.4.2、concat-egy.6.3、concat-egy.6.6、concat-egy.9.3、concat-egy.3.15、concat-e0w。僅同步豁免，不豁免本機 drift、owner 與產品決策；不授權 fetch、merge、commit、push 或新的對外 API 操作。concat-egy.9.12（proxy）已由 user 取消。

- 2026-11-15：user 同意 whisper-large-v3 依免重測結案歸檔（closure.md 保留驗證限制）；新增 #32 caption-confidence-warning（concat-ps4），以暫定 min_token_p < 0.4 提醒人工檢查，不宣稱校準或正確率。user 同意此變更略過 g1 上游同步；仍無 fetch、merge、commit、push 授權。

- 2026-11-12：新增 #31 whisper-large-v3（concat-39j），user 同意以現有版本加入 Large v3 並測試，本次豁免 g1 的 propose 前上游同步；不授權 fetch、merge 上游、commit 或 push。模型來源只用既有檔案的暫存副本，字幕警示仍由 concat-ps4 另案處理。

- 2026-10-24：併入 G7 Jev 整合（a6、b 表 jev-*／asset-search、c 表 #15–18、D-7）與 export-timeline-and-queue 範圍擴充（2.7、2.8；project-ownership owner 序列、DD-7–DD-9）。依第一輪 fresh review 修正後，取代原本的兩段「追加」。
- 2026-10-25：export-timeline-and-queue 實作完成（17/17），golden 7/7 逐位元相同，GUI 退出確認經隔離環境實測。⌘Q／Dock 結束不在範圍內（→ concat-egy.2.14）。
- 2026-10-25：export-timeline-and-queue 已 archive（docs/spectra/changes/archive/2026-10-25-export-timeline-and-queue）；project-ownership 的下一個 owner project-ownership-handoff 可以開始。
- 2026-10-25：source-time-mapping 實作完成（14/14）。golden 7/7 逐位元相同；verify-concat journey `source-time-captions.json` 通過，改動前的建置在新功能處失敗；GUI 在曲線變速 clip 上的行為經隔離環境實測（5.3）：筆刷記錄的時間與凍結畫格都依引擎映射，凍結畫面與 headless 匯出同一格；Enhance 預覽缺模型，記為 CANNOT-VERIFY。
- 2026-10-25：source-time-mapping 已 archive（docs/spectra/changes/archive/2026-10-25-source-time-mapping）；ocr-redaction 的前置 #3 已完成，仍待 #4、#5、#6 archive 與 D-5。
- 2026-10-26：同步上游到 2429c0ca（merge，見 h 節）；g1.1 補上何時改用 merge、歸檔文件不換算行號、bd 行號的寫回方式。
- 2026-10-26：同步上游到 9e20c562（merge，見 h 節）。D-10 已決 (c)：`chapter-overlay-generator` 更名為 `chapter-overlay-clip`（#14），a4、b 表、#8 non-goal、W3 隨之更新。新增 #19 transcription-api 與 capability transcription（time-mapping 序列加 ③）。D-9 補記上游移除 `strict_agent()`。a3 補上 linkage 的現況。
- 2026-10-27：D-3 已決 (A)（user）：#2 `timeline-wide-ripple` 縮小並更名為 `linked-retime`，只做 linkage 下主軌改速時範圍內 clip 的重映射；作廢 `rippleScope`（e2 詞彙改為 `linkage`）；D-2 依 linkage 改寫；#8 不再等 #2 archive。
- 2026-10-27：#19 transcription-api 的決定（user）：背景 job；轉錄模型表加 whisper large-v3-turbo q8_0，並設為 MCP 轉錄的預設；缺模型時自動下載並顯示在設定頁（#19 的 non-goal「GUI 改動」改為「GUI 的其他改動」，留這個例外）；逐字稿不轉換繁簡。新增 #20 model-location 與 capability model-location（設定頁的模型資料夾、讀 Hugging Face 快取），等 #19 archive。
- 2026-11-02：jev-mcp-tools（#17）、asset-search（#18）、linked-retime（#2）已 archive（docs/spectra/changes/archive/2026-11-02-*）。linked-retime 的預設（user 可改）：`ripple:false` 的加速與平均速度不變的曲線改形不重映射，因 GUI 貼上會先放進主軌空位再以 `ripple:false` 改速；`touchEpsilon` 不合併。asset-search 的真實 Jev 驗收需 user 的 key。Follow-up：concat-egy.9.13（asset-search 真實 Jev 驗收）、concat-egy.3.17（sound-layers spec 的 Known Gap 過期）、concat-egy.3.18（`timeline_read` 摘要回報 linkage）、concat-mw6（archive 後自動檢查 spec 互引行號）。
- 2026-11-05：timeline-markers-chapters（#8）已 archive（docs/spectra/changes/archive/2026-11-05-timeline-markers-chapters），只做 concat-egy.5.2；5.3（ruler UI）另開 change。預設（user 可改）：主軌改速時，舊範圍內的 marker 依 `Retime` 重映射（與 linked-retime 一致，D-2 未涵蓋改速）；章節時間戳 floor(t+1e-6)，不滿一小時 `M:SS`；第一章不在 0:00 時 `timeline.chapters` 回 `invalid`，不自動補；`addMarker` 的 `kind` 預設 `chapter`；移動與刪除走 `edit_apply`（`updateMarker`／`removeMarkers`），因 MCP 工具清單只剩約 104 bytes 預算。templates 的 Known Gap 直接在主 spec 刪除（delta 無法表達，沿用 linked-retime 前例）。
- 2026-11-06：chapter-overlay-clip（#14）已 archive（docs/spectra/changes/archive/2026-11-06-chapter-overlay-clip）。新的 `chapterOverlay` clip kind 依 chapter markers 逐格畫底部進度條與右上徽章，展開為每章兩張 still；concat-export 新增 `ExportClip.sublane` 讓同一條 lane 疊兩張圖（沒有 overlay 的專案路徑不變，golden S1–S7 逐格相同）。沒有新增 MCP 工具，工具清單 185,601／190,000。預設（user 可改）：配色（底 `#00000099`、填 `#3b82f6`、目前章節 `#ffffff40`）、條高 0.05、徽章「前綴 + 補零的 N / 總數」、分段寬度依章節長度；舊版 build（0.2.9 以前）開檔會丟掉 overlay clip，文件版本維持 2，不寫版本 3。Follow-up：concat-egy.5.6（GUI 選取框、多章節成本、duration 算到 overlay 尾端）。
- 2026-11-06：mask-pixel-rect（#4）已 archive（docs/spectra/changes/archive/2026-11-06-mask-pixel-rect）。`edit_apply` 新指令 `setClipMaskRect`：`output-frame`／`clip-picture`／`media-source` 的 px 或 fraction 矩形換算成既有 `ClipMask`，檔案格式不變；只收 Video 與 Image；DD-2 依決定：placement 有 key 而沒帶 `atTime` 時拒絕；完全沒有重疊的框拒絕（DD-4，貼邊算不重疊）。沒有新增 MCP 工具，工具清單 187,808／190,000（concat-egy.16 升 P1，須排在 media-frames-api 之前）。Follow-up：concat-egy.6.9（MIN_SIZE 擋小框）、concat-t3r（verify-concat 的 bbox 讀不到）。
- 2026-11-06：mcp-tool-budget（#21）已 archive（docs/spectra/changes/archive/2026-11-06-mcp-tool-budget）。`edit_apply` 改為只列 59 個指令名稱與一句摘要，新增唯讀工具 `edit_schema {op}` 回傳單一指令的完整欄位；參數錯誤時錯誤訊息指向 `edit_schema`。`tools/list` 187,808 → 131,383 bytes（56 個工具），預算測試上限調低為總長 150,000、每工具 36,000。改了 `tools.rs` 一行既有內容（`edit_apply` 的 description 字面值，e5 例外，理由見 design），下次上游同步時留意衝突。`$ref` 方案只省 1.1%（`edit_apply` 原本就以 `$defs` 放一次），不採用。同日 concat-w11 修好 reanchor.py：部分路徑以唯一後綴解析、OLD 沒有的新檔不換算；本列 :76 的 `commands/mod.rs` 行號因此補換。
- 2026-11-06：effect-layer-mask（#6）已 archive（docs/spectra/changes/archive/2026-11-06-effect-layer-mask）。效果層帶 `layer-mask`，Treatment 只作用在遮罩內；沒有 mask = 全畫面，空遮罩 = 不作用（寫法：完全在畫面外的形狀，`ClipMask::tidy` 不能存寬 0）。DD-5 定案：Layer 的 `clip-picture` 等於 `output-frame`，Layer 的 placement 不影響 mask。a1.4 因此解除。同一 change 讓 `setClipMaskRect` 接受 Layer（output-frame／clip-picture，media-source 拒絕，concat-egy.6.10），clip-mask owner 序列追加 ③。export 與預覽共用 `Treatment::planned_at`。golden S1–S7 逐格相同。本次修正 :61、:103、:147、:200 的 effect-layers spec 行號（archive 後移位，原本就已過期）。
- 2026-11-06：media-frames-api（#5）已 archive（docs/spectra/changes/archive/2026-11-06-media-frames-api）。RPC `media.frames`／MCP `media_frames`（唯讀）依 `sourceTime` 秒從來源素材抽幀寫檔，影格為 `media-source` px（`size` 縮小時回傳 scale），偵測框可直接交給 `setClipMaskRect`（space `media-source`）。DD-6 定案：預設 JPEG，可選 PNG；單次上限 100 張，以 `from`/`next` 分頁；快取在 `<project>/cache/frames/`，重送不解碼，bin 的 `color_range` 改變時另存資料夾；`cache/frames` 被換成 symlink 時拒絕。version capabilities 加 `media-frames`，MCP 對舊版視窗送出前就拒絕。對照 ffmpeg 逐像素相同；60 張 1.6 s，逐張 ffmpeg 10.1 s。工具清單 134,143／150,000。Follow-up：concat-7va（上游 proxy sweep 同型 symlink 問題）。效果層要的是 `output-frame`，影格的 `media-source` 框只在 clip 填滿畫面且未縮放時相同，MCP.md 已寫明。
- 2026-11-06：D-5 由 user 定案為 (A)：OCR 打碼以 `shape-mask` 矩形的 `layer-mask` 時段表示（每段一個 Layer clip，必要時用 key）。因此 region-matte（#11）不存在、vision-analysis 維持凍結、W4 不存在、ocr-redaction（#12）留在 W3；concat-egy.6.4 關閉（不需要）。
- 2026-11-10：ocr-redaction（#12，concat-egy.6.5）完成多輪逐圖審查與獨立驗收後 archive；主驗收以 `gt-private.json` 的私密部分未遮為 0，Layer 時段為半開區間，模型快取在正式入口驗 SHA。
- 2026-11-12：新增 #22 timeline-summary-linkage（concat-egy.3.18），為 time-mapping 的第 ④ 個 owner，只限「MCP timeline summary exposes clip timing and speed curve」加 `linkage`。
- 2026-11-12：新增 g1.3：archive 後以 `docs/spectra/tools/archive_refs.py` 換算 spec 行號（concat-mw6）；原 g1.3 改為 g1.4。首次實跑（timeline-summary-linkage archive）改了 bd 兩筆 `time-mapping/spec.md:115-125` → `120-130`。
- 2026-11-12：新增 #23 linkage-gap-sync（concat-egy.3.17）：user 選「開小變更只改這一句」，sound-layers 其餘仍凍結；順帶修 clip-timing 的 3.16 Known Gap（timeline-summary-linkage 已讓 `timeline_read` 回報 linkage，當時漏改）。
- 2026-11-12：新增 #24 jev-key-rejected（concat-bqh），jev-mcp-tools 的第 ② 個 owner：key 被 TypeSafe 拒絕後，`jev_status` 回 `disabled`／`key_rejected`，並寫一行 log。
- 2026-11-12：新增 #25 search-name-first（concat-pw5），asset-search 的第 ② 個 owner：子字串結果先列名稱命中，再列只有說明命中的。
- 2026-11-12：新增 #26 captions-across-cuts（concat-egy.3.11），time-mapping 的第 ⑤ 個 owner：命中帶「接續的 clip」，素材時間的字幕跨過看不出來的剪點時延伸到接續的 clip。
- 2026-11-12：新增 #27 shared-transcriber（concat-jfk），transcription 的第 ② 個 owner：視窗模式下 API 與字幕面板共用一個轉錄器，一次只跑一個 whisper；各自的取消只停自己的。#19 當時「API 另建轉錄器、不改 GUI」的例外到此結束：本 change 改字幕面板的取消判斷（GUI 改動，限於此）。
- 2026-11-12：新增 #28 mac-quit-asks（concat-egy.2.16），export-queue 的第 ② 個 owner：Mac 的 ⌘Q、Dock 結束、登出也先問輸出（依 docs/research/2026-11-12-macos-quit-hook.md 方案 A）。
- 2026-11-12：新增 #29 transitions-follow-cut（concat-egy.18），clip-timing 的第 ④ 個 owner：linkage 開啟時跨剪點的轉場依中心跟著剪點走（user 2026-11-12 決定）。
- 2026-11-12：新增 #30 mask-min-widen（concat-egy.6.9），clip-mask 的第 ④ 個 owner：太小的打碼框以原中心放大到 MIN_SIZE，edit 回覆的 `notes` 說明（user 2026-11-12 決定）。

- 2026-12-17：使用者同意「U1＋U2 合成一個 Tier 2 變更」，並確認 §g1 單案豁免（沿用本機基準，提案前不同步上游）。登記 `project-durability` 與 owner `durable-project-save`；U4 僅設計。不改 D-8、格式版本或對外契約。

- 2026-12-18：使用者「S4a go」核准 S4a（`concat-31r.14`）建案與實作，§g1 提案前同步單案 **WAIVED**（沿用本機基準）。登記 `edit-plans` 與 owner `director-edit-plan`；不改 S2／S3 規則、MCP／API 或時間映射。

- 2026-12-18：`director-edit-plan` 歸檔（`2026-12-18-director-edit-plan`），新增 `edit-plans` 5 條需求；11/11 情境有測試。主樹 concat-project 532 通過。

- 2026-12-18：使用者指示續做 S4b（`concat-31r.18`），§g1 提案前同步單案 **WAIVED**（沿用本機基準）。登記 `alternate-edits` 與 owner `alternate-edit-versions`；隔離版、核准一版、Q1 阻擋、失敗版保留。不改 Q1 門檻、D-8 或對外契約。

- 2026-12-18：`alternate-edit-versions` 歸檔（`2026-12-18-alternate-edit-versions`），新增 `alternate-edits` 5 條需求；7/7 情境有測試。主樹 concat-project 540 通過。

- 2026-12-18：使用者同意先做 B2。§g1 提案前同步單案 **WAIVED**（沿用本機基準）。登記 `beat-cuts` 與 owner `beat-cut-mapping`；P0（`concat-31r.26`）同時交由 t1gq 整理為研究文件。不改 B1／E2 規則、幀格或對外契約。

- 2026-12-18：`beat-cut-mapping` 歸檔（`2026-12-18-beat-cut-mapping`），新增 `beat-cuts` 5 條需求；8/8 情境有測試。主樹 concat-project 559 通過。

- 2026-12-18：使用者同意開始 E9 與 VC1。§g1 單案 **WAIVED**（本機基準）。登記 `editorial-reviews`（owner `editorial-quality-review`）與 `continuity-candidates`（owner `visual-continuity-planning`）；不改 Q1 門檻、敘事或時間映射。

- 2026-12-18：`visual-continuity-planning` 歸檔（`2026-12-18-visual-continuity-planning`），新增 `continuity-candidates` 4 條需求；8/8 情境有測試。主樹 concat-project 571 通過。後續見 `concat-fqm`。

- 2026-12-18：`editorial-quality-review` 歸檔（`2026-12-18-editorial-quality-review`），新增 `editorial-reviews` 4 條需求；7/7 情境有測試。主樹 concat-project 578 通過。非阻擋發現見 `concat-7rt`。

- 2026-12-18：使用者同意開始 DS1。§g1 單案 **WAIVED**（本機基準）。登記 `design-constraints`（owner `scene-role-constraints`）；不改 S3 策略、M4 文字或鏡頭服務。

- 2026-12-18：使用者同意後續工作。§g1 單案 **WAIVED**（本機基準）。登記 `mix-proposals`（owner `audio-direction-planning`）；不改 Q1 量測、不合成音樂。

- 2026-12-18：`scene-role-constraints` 歸檔（`2026-12-18-scene-role-constraints`），新增 `design-constraints` 5 條需求；6/6 情境有測試。主樹 concat-project 591 通過。

- 2026-12-19：`audio-direction-planning` 歸檔（`2026-12-19-audio-direction-planning`），新增 `mix-proposals` 5 條需求；9/9 情境有測試。主樹 concat-project 606 通過。

- 2026-12-19：使用者同意依序做 E14／C1／AU1 並指定代理模型。§g1 單案 **WAIVED**（本機基準）。登記 `operation-cues`（owner `tutorial-operation-cues`）；不改 S1 觀測或 S3 策略。

- 2026-12-19：`tutorial-operation-cues` 歸檔（`2026-12-19-tutorial-operation-cues`），新增 `operation-cues` 5 條需求；6/6 情境有測試。主樹 concat-project 620 通過。

- 2026-12-19：使用者同意依序做 C1。§g1 單案 **WAIVED**（本機基準）。登記 `ui-targets`（owner `ui-target-identity`）；不改 S1 觀測或 OCR 規則。

- 2026-12-19：`ui-target-identity` 歸檔（`2026-12-19-ui-target-identity`），新增 `ui-targets` 5 條需求；6/6 情境有測試。主樹 concat-project 628 通過。

- 2026-12-19：使用者同意依序做 AU1。§g1 單案 **WAIVED**（本機基準）。登記 `soundtrack-assets`（owner `procedural-soundtrack`）；不解凍 sound-layers。

- 2026-12-19：`procedural-soundtrack` 歸檔（`2026-12-19-procedural-soundtrack`），新增 `soundtrack-assets` 4 條需求；6/6 情境有測試。主樹 concat-project 636 通過。

- 2026-12-19：使用者同意依序建案。§g1 單案 **WAIVED**（本機基準）。登記 `bounded-repairs`（owner `repair-and-reverify`）；不改 Q1 門檻或 S4b 核准。

- 2026-12-19：`repair-and-reverify` 歸檔（`2026-12-19-repair-and-reverify`），新增 `bounded-repairs` 5 條需求；7/7 情境有測試。主樹 concat-project 647 通過。

- 2026-12-19：使用者同意依序建案。§g1 單案 **WAIVED**（本機基準）。登記 `camera-candidates`（owner `virtual-camera-planning`）；不改 C1／S3／VC1。

- 2026-12-19：`virtual-camera-planning` 歸檔（`2026-12-19-virtual-camera-planning`），新增 `camera-candidates` 5 條需求；9/9 情境有測試。主樹 concat-project 660 通過。

- 2026-12-19：使用者同意依序建案。§g1 單案 **WAIVED**（本機基準）。登記 `revision-intents`（owner `scoped-creative-revisions`）；不改 S4b 核准或 M2 求值。

- 2026-12-19：`scoped-creative-revisions` 歸檔（`2026-12-19-scoped-creative-revisions`），新增 `revision-intents` 5 條需求；8/8 情境有測試。主樹 concat-project 673 通過。

- 2026-12-19：使用者同意下一批。§g1 單案 **WAIVED**（本機基準）。登記 `edit-stage-comparisons`（owner `stage-comparison`）；不改 Q1 或 E9 判定。

- 2026-12-19：`stage-comparison` 歸檔（`2026-12-19-stage-comparison`），新增 `edit-stage-comparisons` 4 條需求；6/6 情境有測試。主樹 concat-project 682 通過。

- 2026-12-19：使用者同意下一批。§g1 單案 **WAIVED**（本機基準）。登記 `reference-style-profiles`（owner `reference-style-analysis`）；不改 S1／S3，不複製參考時間軸。

- 2026-12-19：`reference-style-analysis` 歸檔（`2026-12-19-reference-style-analysis`），新增 `reference-style-profiles` 5 條需求；6/6 情境有測試。主樹 concat-project 700 通過。

- 2026-12-19：使用者同意下一批。§g1 單案 **WAIVED**（本機基準）。登記 `variant-sets`（owner `bounded-creative-variants`）；不改 M2、S4b 或對外契約。

- 2026-12-19：`bounded-creative-variants` 歸檔（`2026-12-19-bounded-creative-variants`），新增 `variant-sets` 5 條需求；7/7 情境有測試。主樹 concat-project 710 通過。

- 2026-12-19：使用者同意 P8 建案。§g1 單案 **WAIVED**（本機基準）。登記 `data-governance`（owner `local-data-governance`）；撤銷與刪除分開，不改鎖或身份語意。

- 2026-12-19：`local-data-governance` 歸檔（`2026-12-19-local-data-governance`），新增 `data-governance` 5 條需求；6/6 情境有測試。主樹 concat-project 721 通過。

- 2026-12-19：使用者同意 P10 建案。§g1 單案 **WAIVED**（本機基準）。登記 `evidence-splits`（owner `topic-evidence-routing`）；不改 S1／S3。

- 2026-12-19：`topic-evidence-routing` 歸檔（`2026-12-20-topic-evidence-routing`），新增 `evidence-splits` 4 條需求；5/5 情境有測試。主樹 concat-project 733 通過。

- 2026-12-19：使用者同意 U3 建案。§g1 單案 **WAIVED**（本機基準）。登記 `import-records`（owner `import-loss-records`）；補齊匯入遺失紀錄，不改格式版本。

- 2026-12-20：`import-loss-records` 歸檔（`2026-12-20-import-loss-records`），新增 `import-records` 6 條需求；6/6 情境有測試。主樹 concat-project 745 通過。

- 2026-12-19：使用者同意 S7 建案。§g1 單案 **WAIVED**（本機基準）。登記 `experiment-plans`（owner `pre-registered-experiments`）；不改身份或診斷。

- 2026-12-20：`pre-registered-experiments` 歸檔（`2026-12-20-pre-registered-experiments`），新增 `experiment-plans` 4 條需求；7/7 情境有測試。主樹 concat-project 755 通過。

- 2026-12-19：使用者同意 P9 建案。§g1 單案 **WAIVED**（本機基準）。登記 `metric-history`（owner `ak-history-corrections`）；不改 AK 原始檔或身份。

- 2026-12-20：`ak-history-corrections` 歸檔（`2026-12-20-ak-history-corrections`），新增 `metric-history` 6 條需求；8/8 情境有測試。主樹 concat-project 766 通過。

- 2026-12-20：`release-metric-import` 歸檔（`2026-12-20-release-metric-import`），新增 `release-metrics` 7 條需求；9/9 情境有測試。主樹 concat-project 782 通過。

- 2026-12-19：使用者同意 AC1 建案。§g1 單案 **WAIVED**（本機基準）。登記 `creative-discovery`（owner `agent-creative-discovery`）；不改工具清單預算或既有語義。

- 2026-12-20：`agent-creative-discovery` 歸檔（`2026-12-20-agent-creative-discovery`），新增 `creative-discovery` 5 條需求；7/7 情境有測試。主樹 concat-project 805 通過。

- 2026-12-20：`editing-outcome-review` 歸檔（`2026-12-20-editing-outcome-review`），新增 `outcome-reviews` 7 條需求；8/8 情境有測試。主樹 concat-project 829 通過。

- 2026-12-19：使用者要求把 transport principal 寫成完整變更並做 Threat Model。§g1 單案 **WAIVED**（本機基準）。登記 `request-identity`（owner `transport-principal`）；不改 M0 prepared diff、GUI 或工具預算。

- 2026-12-22：`creation-module-kernel` 歸檔（`2026-12-22-creation-module-kernel`），新增 creation-modules 與 module-authoring 需求。主樹四 crate 1,532 passed；MCP tools/list 139,910 bytes。

- 2026-12-22：user 同意續作 M2，並同意兩項範圍：不實作歷史 pure-time-v1 evaluator；`creation-modules` 追加 `surfaceRef` 參數（amendment `A-20261222-surface-parameter.md`，fresh critic 兩輪後 READY WITH EDITS，修訂已納入）。`composition-visual-runtime` 因此取得 `creation-modules` 的有限 owner。
