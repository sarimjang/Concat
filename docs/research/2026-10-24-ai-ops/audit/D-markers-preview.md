# Concat 審計 D：時間軸 marker/章節（F6）與預覽品質（F8）

範圍：`/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/*`（排除 `src/patches/`）。純唯讀分析，未改任何檔案。
路徑縮寫：`C=src/crates`。

---------------------------------------------------------------------

## 一、F6 — Marker / 章節

### 1.1 現況：資料模型沒有 marker/chapter/bookmark 欄位

實際搜過：

- `rg -n -i 'marker|chapter|bookmark|\bcue' C --glob '!patches/**' -g '*.rs' -g '*.slint' -g '*.toml'`
- 另以 `rg -il 'marker|chapter|bookmark|cue' C` 列檔（含 locales、json）
- 另搜 `template`、`srt`、`sidecar`、`captions.`、`chapters`、`0:00`（docs/MCP.md）

命中皆為無關項，沒有任何 timeline 層級的 marker 資料：

| 命中 | 實際意義 |
| --- | --- |
| `concat-project/src/srt.rs:14` `struct Cue` | SRT 字幕 cue（title clip 轉出），不是 marker |
| `concat/text-presets/concat.marker/preset.toml:1` | 「Marker」只是一個手寫字型文字預設（Permanent Marker 字型），不是標記功能 |
| `concat/ui/timeline/model.slint:107` | 註解中的 "marker at the clip's head"，無關 |
| `concat-host/src/projects.rs:760` | 測試用 JSON 的 "marker" 字串 |
| `concat/ui/timeline/lanes.slint:1150-1153` | 「ruler diamond」= keyframe 菱形（`key-mark-moved`/`key-mark-opened`），只畫 keyframe，不是使用者 marker，但**證明尺規（ruler）已有可畫/可拖曳的符號基礎設施** |

結論：**沒有原生 marker/chapter**。F6 的需求屬 feature gap（非 bug），依規則應走 `/spectra:propose`（若 repo 有 openspec/；本次未檢查，標 [UNVERIFIED]）。

### 1.2 資料模型現況（新增欄位的落點與相容性）

- `concat-project/src/model.rs:2392-2430` `Timeline`：欄位 id/name/video/background/tracks/clips/`extra`。
  - `#[serde(rename_all="camelCase", default)]`（2391）且有 `#[serde(flatten)] extra: Map`（約 2425）→ **舊版讀到未知欄位會保留（round-trip）**，新版讀舊檔 `markers` 缺省為空。
  - `Timeline::default`（約 2430 起）與 `commands/timelines.rs:42-49` 的 struct literal 需補 `markers` 欄位（後者 `AddTimeline` 建 Timeline 時，建議不複製 markers）。
- `model.rs:2599-2616` `Project`：`timelines: Vec<Arc<Timeline>>`，另有 `wire::list`（model.rs:1602）容錯反序列化（壞項目被丟棄而非整檔失敗）。
- 文件版本：`concat-project/src/doc.rs:321` 寫 `DOCUMENT_VERSION`；新增可選欄位不需升版。
- 相容性結論：新增 `Timeline.markers: Vec<Marker>`（`#[serde(default, skip_serializing_if="Vec::is_empty", deserialize_with="wire::list")]`）
  - 新版開舊 concat.json：OK（空）。
  - 舊版開新 concat.json：markers 進 `extra` 保留不丟，但**舊版在剪接時不會移動 marker**（僅在舊版編輯後再回新版時 marker 會錯位）→ 風險 R1。

### 1.3 「可隨剪接移動」— 既有的 ripple 機制

marker 要跟著剪接移動，必須掛進既有的時間位移路徑：

- `concat-project/src/commands/clips.rs:764` `close_gaps()`：刪除後把後方 clip 左移（magnetic ripple，issue #106）。
- `clips.rs:274-316` TrimClip 的 magnetic 分支（尾端移動 `by`）。
- `commands/mod.rs:557` `MoveClips`、`:565` `TrimClip`、`:587` `SplitClips`、`:662` `RemoveClips`。
- `clips.rs:819` `ripple_room_for`（插入時推開）。

設計選擇（兩案）：

- **案 A（建議，最小）**：marker 存絕對時間 `at: f64`（秒）；只在「磁吸 ripple 位移」（close_gaps、magnetic trim、插入推開）時，以同一個位移函式一併平移 `at >= 被刪區段起點` 的 marker。非磁吸的自由拖曳不動 marker。符合現行「時間軸秒」語意，diff 最小。
- 案 B：marker 錨定 `clip_id + offset`，clip 刪除時 marker 自動移除或吸附。語意更準（跟著素材走），但要處理 split/merge/replace、clip 刪除的 orphan，diff 約 2 倍。

agent 的實際用法（剪完才標章節）案 A 已足夠；案 B 列為後續。

### 1.4 範本系統（template）能否承載「依章節自動生成進度條/章節面板」

資料格式（`concat-host/src/templates.rs`）：

- `templates.rs:1-18` 文件說明：範本 = `templates/<name>/` 資料夾，內含 `template.json`（一個**普通專案文件**，placeholder media 路徑留空）、`assets/`、`poster.jpg`。
- `templates.rs:36-60`：`TemplateInfo`（name/size/rate/`slots: Vec<SlotInfo>`/has_poster）；`SlotInfo{media_id,name,kind,seconds}`；`SlotFill{media_id,item}`。
- 實例化：在引擎 `Command::FillSlot`（`commands/mod.rs:289`，`media_id`+`item: NewMedia`）以 Batch 套用；「保留範本的 start/duration/speed，換掉 in-point、kind、name」。
- MCP：`concat-mcp/src/tools.rs:414-425` `template_list`/`template_instantiate`；RPC `concat-api/src/message.rs:172-189` `template.list/instantiate/save`。`fills` 只有 `[{mediaId, file}]`。

判斷：**不能**。範本是「固定結構的專案快照 + 媒體槽位替換」：

1. 參數只有「媒體檔」，沒有文字參數、沒有數量參數（N 個章節要 N 個面板/N 段進度條）。
2. 沒有表達式/迴圈/時間綁定；slot 持續時間是範本寫死的。
3. 因此「依章節自動生成」必須新做**生成器（generator）**，不應硬塞進 template。

可行的生成路徑（沿用既有 Command，不新增渲染能力）：

- 章節面板：每章一個 `Command::AddTextClip`（`mod.rs:349`），start/duration 取自 marker 區間，使用 `concat.marker`/任一文字預設樣式。
- 進度條：底軌一個 `Command::AddShapeClip`（`mod.rs:379`）矩形，用 `ClipMask` 的 `MaskWidth` 關鍵影格（`KeyProperty::MaskWidth`，`model.rs:1054-1055`，`SetClipKey` `mod.rs:456`）從 0 → 1 掛滿全長；章節分隔線為多個細 shape clip 或同一 mask 的位置。注意 `KeyProperty`（model.rs:1037-1064）**沒有 stretchX**，所以寬度動畫要走 mask 寬度或 offset+scale；實測可行性 [UNVERIFIED]。
- 全部包在一個 `Command::Batch`（`mod.rs:298`）→ 一次 undo。
- 與 `captions_add`（`tools.rs:366`）同型：已有「一批 title 一次加入」的先例（`tools.rs:753`）。

### 1.5 提案（F6）

資料與引擎（concat-project）：

1. `model.rs`：新增 `pub struct Marker { id: String, at: f64, name: String, kind: MarkerKind(Marker|Chapter), color: Option<String> }` + `Timeline.markers`。~+60 行。
2. 新檔 `commands/markers.rs`：`AddMarker/MoveMarker/RenameMarker/RemoveMarker`（走 `Command` 與 undo）。`commands/mod.rs` 登記 variant 與分派 ~+40；markers.rs ~+120。
3. ripple 連動：`clips.rs` 的 `close_gaps`/magnetic trim/插入處呼叫共用 `shift_markers(timeline, from, by)`。~+50。
4. `timelines.rs:42` 補欄位 +2；`Timeline::default` +1。
5. 新檔 `chapters.rs`（仿 `srt.rs:156 title_cues` 的寫法）：`chapter_text(timeline) -> String`，輸出 `m:ss 標題` / 超過 1 小時 `h:mm:ss`；YouTube 規則：第一章必須 `0:00`、至少 3 章、每章 ≥10 秒——生成時自動補 `0:00` 並回報違規 warning。~+90；`overlay_commands(timeline, style) -> Vec<Command>` 生成進度條/章節面板 ~+150。

API / MCP / RPC：
6. `concat-api/src/message.rs`（Request 約 172-215 區）新增 `markers.add/list/move/remove`、`chapters.text`、`chapters.overlay`：+60；`concat-api/src/lib.rs`（dispatch 約 476）+110。
7. `concat-api` `ExportSpec`（message.rs:265）新增 `chapters: Option<String>`（輸出路徑）；`lib.rs:666 export()` 完成後寫檔 +30。
8. `concat-mcp/src/tools.rs`：`markers_add/markers_list/markers_remove/chapters_export/chapters_overlay`（仿 `title_add` tools.rs:360 的宣告）+90；`timeline_read` 回傳 markers +10；`docs/MCP.md` +25。

UI（concat）：
9. `ui/timeline/lanes.slint`：在尺規（`ruler-height` 1135）畫旗標，沿用 `key-mark-moved`（1150）的拖曳模式新增 `marker-moved/marker-renamed/marker-added` callback：+120。
10. `src/studio.rs` / `src/lib.rs` 綁定、`M` 鍵新增、雙擊改名；`locales/en.json` +8 字串（其他語系走 fallback，需確認 [UNVERIFIED]）：+130。
11. Export 面板（`src/panes/export.rs`）新增「同時輸出 YouTube 章節文字」勾選：+40。

預估總 diff：約 +950 ~ +1100 行（含測試約 +200）。分階段：

- Phase 1（模型 + ripple + MCP markers_* + chapters_export）約 +500，足以滿足 agent 工作流，不需 UI。
- Phase 2（UI 旗標）約 +250。
- Phase 3（overlay 生成器）約 +250。

相容性與風險：

- R1 舊版編輯新檔時 marker 不位移（extra 保留，但不 ripple）。緩解：marker 內附 `timelineRevision`？過重；建議接受並於 release note 說明。
- R2 ripple 路徑多（close_gaps / trim / insert / 多軌 / 自由拖曳），漏接會造成 marker 漂移。需針對每條路徑補測試；屬 Fix-then-Audit 範圍。
- R3 多軌語意：Concat 為多 lane，ripple 是「每條 lane 自己」（close_gaps 註解）；marker 屬 timeline 全域，以哪條 lane 的位移為準需決策（建議：只在主圖像軌發生的 ripple 才移動 marker，或用案 B 錨定 clip）。**這是需 user 拍板的設計題**。
- R4 YouTube 章節規則違反（<3 章、<10 秒）：生成時警告而非阻擋。
- R5 overlay 與 marker 雙向不同步：overlay 是一次性生成物（生成後 marker 再移動不會更新 overlay）；需提供 `chapters_overlay` 重新生成（先刪帶標籤的舊 clips）。需給生成 clip 一個可辨識 `name` 前綴。
- 依 CLAUDE.md Spectra Gate：此為跨模組 feature gap，預估 diff 遠超 50 行，應先 `/spectra:propose`，不可當 bug 補丁。

---------------------------------------------------------------------

## 二、F8 — 預覽模糊

### 2.1 關鍵發現：品質選項「已存在」，且預設是 Half（1:2）

| 項目 | 位置 | 內容 |
| --- | --- | --- |
| 品質分級 | `concat/src/panes/monitor.rs:84-89` | `quality: HashMap<timeline_id, usize>`：0 Full、1 Half、2 Quarter；僅存在視窗記憶，不寫入專案 |
| **預設值** | `monitor.rs:203-210` `quality_of()` | `.unwrap_or(1)` → **未選擇即 Half**；測試 `monitor.rs:335-345` 明文鎖定「Half until chosen」 |
| 縮放倍率 | `monitor.rs:212-224` `frame_size()` | Full=1.0、Half=0.5、Quarter=0.25，乘以 `studio.output_size()`（timeline 輸出尺寸，`studio.rs:2447-2450`），取偶數 |
| 合成尺寸 | `monitor.rs:234-251` `request()` | `FrameSpec{width,height}` = `frame_size(...)`；**完全沒用視窗/窗格實際像素或 scale factor** |
| 選單 UI | `ui/workspace/preview-pane.slint:1256-1265` | 預覽窗格右上 `Select`：Full / Half / Quarter，details "1:1","1:2","1:4"；`on_quality_changed` 綁定於 `concat/src/lib.rs:1406-1408` |
| 顯示 | `preview-pane.slint:1045-1052` | `Image{ width: parent.width; height: parent.height; image-fit: contain }`，把合成後的小圖**拉伸**到窗格；註解寫 "already the stage's shape" |
| 檢視縮放 | `preview-pane.slint:885-890` | 滾輪縮放 `zoom` 範圍 0.02–8（`min-zoom`/`max-zoom`），在 Half 圖上放大只會更糊 |
| proxy 旗標 | `monitor.rs:245-252` | `proxy = prefs.proxies && 播放中 && quality>0`；`prefs.rs:65-70` `proxies` 預設 **false**（「Off by default, as in CapCut」） |
| 解碼 proxy | `concat-host/src/preview.rs:44-49` | 文件說明：Full 時播放讀原檔，因 proxy 放大會糊 |
| proxy 產生 | `concat-host/src/proxy.rs:27-56`、`concat/src/studio.rs:3347-3379` | 大於 HD 的檔才建 proxy；長邊 / 除數 |
| 暫停時 | `monitor.rs` 全檔 | 搜 `refine | settle | sharp` **無命中**：暫停（paused）與 scrub 都用同一個 tier 尺寸，**沒有「暫停後自動升全解析」** |
| 標示 | `preview-pane.slint` | 只有 Select 上的「Half / 1:2」字樣，**畫面本身無降解析度徽章** |
| MCP 對照 | `concat-mcp/src/tools.rs:461-463, 888-934`；`PREVIEW_SIDE=1280`（tools.rs:29） | `preview_frame` 預設長邊 1280（或自訂至 8192）、走 `preview.frame` 全尺寸合成，**不經 monitor 的 tier**，所以 agent 比對「像素與原片一致」成立，且完全不能反映視窗內的畫質 |

### 2.2 根因判斷

最可能根因（有程式證據）：**預覽窗格的預設品質是 Half（輸出尺寸的 50%），合成圖再被 `image-fit: contain` 拉伸到窗格大小；窗格尺寸與 HiDPI scale factor 完全沒有參與解析度決策。**

證據鏈：

1. `monitor.rs:210` 預設 `1` + 測試鎖定（`monitor.rs:335-345`）→ 新開專案/新 timeline 必然是 Half。
2. `monitor.rs:234-235,246` 合成尺寸 = output × 0.5，與窗格像素無關。
3. `preview-pane.slint:1045-1052` 以 `parent.width/height` 拉伸；在 Retina（scale 2）窗格約 1400×800 邏輯像素 = 2800×1600 實體像素，顯示一張 960×540（1080p 專案的 Half）→ 約 2.9 倍放大，必糊。
4. 未發現 proxy 參與：`prefs.proxies` 預設 false（prefs.rs:65-70），所以此次模糊**不是 proxy**（agent 的「proxy」推測不成立，除非使用者在 Settings 開過）。
5. agent 用 `preview.frame` 比對一致 → 合成管線的內容正確，差異僅在尺寸/縮放，吻合上述。

不能下結論（標 [UNVERIFIED]）：

- 使用者當下實際選的 tier、timeline 輸出尺寸、窗格大小與螢幕 scale factor（需 log 或截圖）。若專案輸出尺寸 ≥ 螢幕且 tier = Full，則此根因不成立，需另查 GPU 紋理縮放取樣（`concat-render/src/gpu.rs`）與 Slint `image-rendering`（未設，預設 smooth 即雙線性）。
- `concat-render/src/gpu.rs` 內縮放濾波、紋理上限我只做了關鍵字層級掃描，未逐行審：[UNVERIFIED]。
- 第二個放大來源：webm（VP9）素材若為 4K 螢幕錄影而 timeline 為 1080p，則連 Full 也已是降採樣到 1080p——此為「timeline 輸出尺寸」問題，非預覽問題（agent 的 `project_set_video` 值是關鍵）[UNVERIFIED]。

### 2.3 提案（F8）

預估 diff 小，建議分三步：

1. **預設與自動模式（核心，~+80 行）**
   - `monitor.rs`：tier 增為 `Auto`（新增 index 或 enum `Quality{Auto,Full,Half,Quarter}`）。Auto = 以「窗格實體像素」(`stage.width/height × window scale_factor`) 與輸出尺寸取較小者，再依播放狀態降級：播放時上限 Half 或依實測幀時間（沿用 `Cadence`，monitor.rs:99+），暫停時 = min(輸出, 窗格實體像素)。
   - 取得 scale factor：`concat/src/platform.rs:65-90`（`winit.scale_factor()`、`window.scale_factor()`）已有現成取法；窗格像素需由 Slint 傳入新 property（`stage.width` → Rust）。
   - 預設值從 `unwrap_or(1)` 改 Auto（Auto 時不低於窗格實體像素的 ~1×）；更新測試 `monitor.rs:335-345`。
2. **暫停後升全解析（~+40 行）**
   - `monitor.rs`：`request()` 在 `!moving` 且 tier≠Full 時，靜止 ~150 ms 後補一張「min(輸出, 窗格實體像素)」的 refine 請求（防抖 timer；沿用 `busy/wanted` 機制）。
   - 注意 scrub 期間不升（避免卡頓）；`FrameSpec.proxy` 在暫停時本就 false（monitor.rs:245-252）。
3. **畫面標示（~+50 行）**
   - `preview-pane.slint:1045` 旁加徽章：「預覽 960×540（Half）」/「Auto 1:1」，點擊切換 tier；`locales/en.json` +3 字串。
   - Select 的 `details` 改顯示實際像素（例如 "960×540"）。

合計約 +170 ~ +220 行（含測試），皆在 `concat`（App/UI）一個 crate，無資料模型改動，**不影響 concat.json**（tier 仍是視窗層級、不存檔，符合 monitor.rs:84-89 的設計意圖）。

風險：

- Auto + 高解析度窗格在大型/HDR 專案會拖慢 scrub：以 Cadence 回饋降級（monitor.rs:99 以後）。
- `FrameSpec` 變動需同步 `concat-host/src/preview.rs:44-49`、`concat/src/studio.rs:7743` 與測試 `concat-host/tests/stabilize.rs:297` 的結構字面量。
- 標題編輯中的 `echo` 路徑（`studio.rs:2960-2985`）自行以 `frame_size(self.quality_of(), ...)` 回推縮放，Auto 後需改用同一個尺寸來源，否則標題 overlay 與畫面對不齊（Fix-then-Audit 要掃 `quality_of(` / `frame_size(` 所有呼叫點：monitor.rs:235,239；studio.rs:2454,2972）。
- 最小替代：僅把預設改為 Full（1 行 + 測試），風險最低，但 4K 專案在筆電上 scrub 可能卡；可作為 hotfix。

---------------------------------------------------------------------

## 三、搜尋紀錄

目錄：`src/crates/{concat,concat-api,concat-cli,concat-core,concat-effects,concat-export,concat-host,concat-mcp,concat-media,concat-project,concat-render,concat-server,concat-text,concat-vision,concat-android,concat-speech}`；排除 `src/patches/`。
pattern：`marker|chapter|bookmark|\bcue`、`proxy|preview_scale|preview_quality|scale_factor|half_res|downscale|low_res|max_preview`、`Quarter|quality`、`refine|settle|sharp`、`ruler`、`template`、`PREVIEW|preview_size|frame_size`、`KeyProperty`、`ExportSpec`。
未逐行審：`concat-render/src/gpu.rs`（紋理上限/取樣）、`concat-server`（gRPC 側 markers 轉接）、`concat-export` 內部章節 metadata（mp4 chapter atom）寫入能力——後者可作為「輸出時順便寫 MP4 章節」的加分項 [UNVERIFIED]。
