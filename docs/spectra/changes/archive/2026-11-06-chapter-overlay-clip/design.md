## Context

- 章節來源已在文件中：`Timeline.markers`，每個 marker 有 `time`（`timelineTime` 秒）、`label`、`kind`（`chapter`／`note`），隨主軌 `linkage` 移動（timeline-markers spec）。`commands/markers.rs` 的 `chapters()` 是 YouTube 章節文字用的，會在「沒有章節」「第一章不在 0:00」時回錯，overlay 不能直接用它。
- 沒有媒體的畫面 clip 怎麼畫：flatten 刻意跳過 Text／Shape（`concat-export/src/flatten.rs` 的 `flatten_timeline_in`），由 concat-host 的 `Titles` 把每個 Text／Shape 畫成一張整格透明 still，以 `ExportClip { kind: Image }` 重新加入。視窗預覽（`concat/src/studio/monitor.rs`）、RPC／MCP 的 `preview.frame` 與輸出（`concat-api/src/lib.rs` 的 `title_clips` 與 `Snapshot::build`）都經由 `Titles::clips`／`clips_live`。所以只要新 kind 走這條路，預覽與輸出就是同一份 render 輸入。
- still 上的 `shape-mask` 與它的 key 在預覽與輸出都生效（concat-egy.3.10，titles.rs 的 `a_mask_on_a_title_or_a_shape_reaches_its_still`）。`ExportKey` 的 `maskX` 是絕對值，線性 ease 時逐格線性內插，`at` 是 `clipFraction`。
- 上游新增 clip kind 的先例：9ce13fff／f2a26081 的 `ClipKind::Transition`（model、`doc.rs settle_clip`、flatten、commands、GUI 的窮舉 match）。
- 文件版本：`DOCUMENT_VERSION` 是 2（上游 0ddc8214），0.2.8 拒開 v2 文件。0.2.9（含 0ddc8214）與本 change 之前的建置讀得了 v2，但不認得新 kind：`wire::clip_kind` 把它讀成 Video。
- 字型：`Fonts::new()` 先載入機器的系統字型，再載入內建 Hanken Grotesk 與 41 個基本字型，最後是 `SCRIPT_FALLBACKS`，其中 `NOTO_SANS_CJK_SC` 是 Noto Sans CJK SC 的子集（GB 2312、Big5 一級字、JIS X 0208、韓文、假名），逐字找得到字形的字型來畫（concat-text/src/lib.rs 的 `Fonts`）。Hanken Grotesk 本身沒有 CJK，但中文字會落到系統字型或 Noto CJK 子集。
- MCP 工具清單有上限：`the_tool_list_fits_an_agents_context` 要求總長 < 190,000、每個工具 < 72,000。改動前實測總長 182,311、`edit_apply` 62,694、`clip_update` 26,611（以 `tools/list` 的精簡 JSON 位元組計，與該測試的量法相同）。
- 輸出速度：修正 B（concat-egy.1.6，still 貼圖重用）之後 23 個 still 的真實切片是 52 fps（docs/research/2026-10-24-ai-ops/bench/BASELINE.md）。
- 熱點檔（BOUNDARIES e5）：`concat-mcp/src/tools.rs`、`concat-project/src/commands/mod.rs`、`concat-api/src/message.rs` 只能新增。

## Goals / Non-Goals

**Goals:**

- 時間軸上放 1 個章節 overlay clip，就在它的時間範圍內畫出底部分段進度條與右上徽章。
- 增刪移 marker、剪接、ripple 之後，同一個 `timelineTime` 畫出的章節狀態自動跟著變，不需要任何重新生成的指令。
- 預覽與輸出逐格一致；既有場景的輸出不變。
- 中英文標籤都畫得出來。
- 外觀可調：顏色、條高、徽章開關、徽章前綴；預設值合理。
- 舊文件讀寫不變；新 kind 能 round-trip；舊版建置的影響有測試與說明。

**Non-Goals:**

- 擴充範本引擎、新增 `KeyProperty`、在文件中生成 text／shape 片段（D-10 的 (a)、(b)）。
- 左側章節面板等其他版型；標籤字型、徽章位置、分段方式（等寬）的選項。
- 新增 MCP 工具；調高文件版本號。
- GUI inspector 的專屬面板、時間軸尺規上的 marker（concat-egy.5.3）。
- 改變 clip-timing、timeline-markers 的任何 requirement，或 `follow_main`、`linked_retime.rs`、`markers.rs` 的既有行為。

## Decisions

### 資料形狀：一個 clip kind，外觀存在 clip 上

`ClipKind::ChapterOverlay`，線上名稱 `chapterOverlay`（與 `soundLayer` 一樣用 camelCase）。沒有媒體；外觀是 `Clip.chapter_overlay: Option<ChapterOverlayStyle>`（線上 `chapterOverlay`，`wire::maybe` 讀、`None` 時不寫）。`ChapterOverlayStyle` 的欄位與預設：

| 欄位 | 預設 | 意思 |
| --- | --- | --- |
| `barColor` | `#00000099` | 每段的底色 |
| `currentColor` | `#ffffff40` | 目前章節那一段疊上的高亮 |
| `fillColor` | `#3b82f6` | 已過章節與目前章節已過部分的填色（藍） |
| `textColor` | `#ffffff` | 標籤與徽章文字；非目前章節的標籤以 70% 透明度畫 |
| `badgeColor` | `#000000a6` | 徽章底板 |
| `height` | `0.05` | 條高，`output-frame` 高的比例，限制在 0.02–0.2 |
| `badge` | `true` | 是否畫徽章 |
| `badgePrefix` | `""` | 徽章前綴，原樣接在數字前，例如 `"法則 "`、`"Chapter "` |

- 為什麼外觀放在 clip 而不是時間軸：同一條時間軸可能放兩個 overlay（例如前半段和後半段不同配色），而且 clip 本來就是 agent 修改外觀的單位（`updateClip`）。
- 一個 struct 整份替換（與 `shape` 相同），不做逐欄 patch：MCP schema 只多一個型別定義，`clip_update` 也只多一個欄位。
- 顏色是 `#rrggbb[aa]` 字串，與 `TextStyle` 相同；無法解析的顏色畫成透明（concat-text 一貫的做法），不拒絕。
- 替代方案：用 `video_effects` 存外觀（transition 的做法）。被否決：外觀不是效果鏈，放進去會讓 effect UI 和 flatten 誤把它當效果。

### 章節區間與目前章節

章節取自 clip 所在時間軸 `kind == chapter` 的 marker，依 `time` 排序（同時間保留插入順序），標籤的空白壓成單一空格（與 `chapters()` 相同）。note 不算章節。

- 「結束點」`end` = min(overlay clip 的尾端, 時間軸上**其他** clip 的最晚尾端)。其他 clip 包含所有非章節 overlay 的 clip；沒有其他 clip 時 `end` 就是 clip 的尾端。
- 第 i 章是 `[t_i, t_{i+1})`，最後一章是 `[t_last, end)`。`time >= end` 的 marker 不算；長度 ≤ 0 的區間（兩個 marker 同時間）丟掉，只留後面那一個。編號與總數依丟掉後的列表算。
- 時間 `t` 的目前章節是 `t_i <= t < t_{i+1}` 的那一章，所以 `t` 剛好在 marker 上時屬於新的一章，章內進度 0。章內進度 = `(t - t_i) / (t_{i+1} - t_i)`。
- `t` 在第一章之前、在 `end` 之後、或在 clip 範圍外：不畫。沒有章節 marker：整個 clip 不畫，也不報錯（與 link 被移除的 transition clip 相同）。
- 分段位置：條覆蓋整個 `output-frame` 寬，第 i 段占 `[(t_i - t_0)/(end - t_0), (t_{i+1} - t_0)/(end - t_0)]`，也就是依章節長度比例，整條的填色進度就是 `[t_0, end)` 的進度。
- 為什麼取「其他 clip 的最晚尾端」：linkage 下主軌 ripple 刪除時，跨越剪點的 clip 不動（clip-timing「Linked lanes follow the main lane」），一個從頭蓋到尾的 overlay 就會比內容長。若最後一章結束在 clip 尾端，刪掉 10 s 之後最後一章會多出 10 s，進度條比例全錯。取內容尾端，剪接後比例自動正確；clip 多出來的尾巴什麼都不畫。
- 為什麼不直接用 `markers::chapters()`：它是 YouTube 規則（第一章必須 0:00）的檢查；overlay 要能畫「第一章在 3 s」或「只有一章」。這裡只共用它的篩選與排序規則，不呼叫、不修改 `markers.rs`。
- 替代方案：等寬分段。被否決為預設：等寬時每段填色速度不同，條不再代表影片進度；而且 overlay.py 的範例是依時間的進度條。等寬可以日後以新欄位加入（Non-Goal）。

### 渲染：在 titles 展開成每章兩張 still，填色用 `maskX` key 揭露

concat-host 的 `Titles::clips_with` 遇到章節 overlay clip 時，依上一節算出章節區間，對每一章 i，在 `[max(t_i, clip.start), min(t_{i+1}, end, clip.end))` 這段（非空才有）放兩個 `ExportClip { kind: Image }`：

1. **A_i**：整格透明 still，畫出整條進度條：已過章節填滿 `fillColor`，第 i 段是 `barColor` 疊 `currentColor`，之後的章節是 `barColor`，所有標籤（第 i 章的標籤全不透明、粗一點），右上徽章「前綴 N / 總數」。
2. **B_i**：同一張圖，但第 i 段也填滿 `fillColor`。它帶一個 `shape-mask`：`linear`、旋轉 270°（留下線的左側）、羽化 0，`maskX` 在 `at = 0` 與 `at = 1` 各一個線性 key，值是這段開始與結束時的填色邊緣：`x = (左緣 + 進度 × 段寬) / 寬 - 0.5`（`mask-units` 的 x 是 `clip-picture` 寬的比例，整格 still 的 `clip-picture` 就是 `output-frame`）。

B_i 疊在 A_i 上（同一條 lane；見下一節「同一條 lane 上疊兩張圖」），兩者除了第 i 段完全相同，所以 mask 只是把第 i 段從左揭露到目前進度；標籤畫在兩張圖的填色之上，被填到的標籤仍看得見。兩張圖靜態、依內容雜湊快取（與 title 相同），任何一格同時只有 2 張 still。

- 預覽與輸出逐格一致：兩邊用的是同一份 `ExportClip` 列表與同一個 compositor，章內進度由 compositor 依 `clipFraction` 內插 key 算出，不是由 host 逐格算。
- 剪接後自動正確：展開在每次 flatten 時從文件重算（monitor 每個 revision 重算一次，輸出在 job 開始時算一次），沒有任何存在文件裡的生成物。
- 這不是 D-10 排除的 (a)、(b)：D-10 排除的是**在文件中**生成一般 text／shape 片段（時間軸多出章節數的 4 倍片段、MCP 摘要膨脹、剪接後要重新生成）。這裡文件與 `timeline_read` 只有 1 個 clip，展開只存在於 render 輸入，和 title 變成 Image still 是同一種步驟。
- 替代方案一：每格畫一張 still。被否決：每格一張整格 PNG（或記憶體圖），輸出 1800 格就要畫 1800 次。
- 替代方案二：在 concat-render 加一種 GPU 繪製（矩形加字形貼圖）。被否決：要動 gpu.rs 與 plan.rs 的熱路徑，既有 golden 風險高；而 still 加 mask 已能逐格精確。
- 替代方案三：A_i 加一張只有填色矩形的 still 疊在上面。被否決：填色會蓋掉目前章節的標籤。
- 時間格對齊：輸出把每個 clip 的 `start`／`duration` 對齊幀格（BOUNDARIES a2.1）。A_i／B_i 的邊界是 marker 時間，對齊後與 marker 的差小於一格，與一般 clip 相同；half-open 規則讓剛好落在 marker 上的那一格屬於新的一章。

### 同一條 lane 上疊兩張圖：`ExportClip.sublane`

引擎的每條 track 在同一時間只畫一個 clip（concat-render 的 `plan_frame` 每條 track 取 `clip_on_track_at` 一個），而 export 的 `build_timeline` 是一條文件 lane 一條引擎 track。所以 A_i 與 B_i 不能都放在 overlay 的 lane 上。做法：`ExportClip` 新增 `sublane: u8`（`serde(skip)`，預設 0），`build_timeline` 對每條 lane 建 `1 + 該 lane 最大 sublane` 條引擎 track，依 (lane, sublane) 由下而上排列，畫面堆疊順序因此是「本 lane 的下層 → 本 lane 的上層 → 上一條 lane」；clip 的 `tracks_of`（effect layer 與 transition 用來判斷上下關係的 lane 編號）仍是文件 lane。沒有任何 clip 的 sublane 大於 0 時，引擎 timeline 與改動前完全相同（track 數、順序、名稱），所以既有場景的輸出不變。

- 替代方案：B_i 放在所有 lane 之上的新 track，用 `stack_at` 標成 overlay 的 lane（transition 替身的做法）。被否決：一般合成不依 `stack_at` 重排，B_i 會蓋在更上層 lane 的字幕上。
- 替代方案：B_i 放在 overlay 的上一條 lane。被否決：那條 lane 在同一時間可能有別的 clip。

### 外觀：版面與徽章格式

- 條：貼齊畫面底部，全寬，高 `height × 畫面高`。段與段之間留 `max(1, round(0.0015 × 寬))` px 的間隙（透明）。
- 標籤：段內置中，字級為條高的 0.5、字重 600（目前章節 700），內建字族 Hanken Grotesk；比段寬（扣兩側各 4% 條高的留白）長時，字級等比縮小到放得下，最小為條高的 0.3，仍放不下就在段的邊界裁切。
- 徽章：右上角，距上緣與右緣各 `0.03 × 畫面高`；字級 `0.04 × 畫面高`、字重 700；底板 `badgeColor`、圓角 `0.008 × 畫面高`、左右留白 `0.012 × 畫面高`、上下 `0.006 × 畫面高`。
- 徽章文字：`前綴 + N + " / " + 總數`，N 依總數的位數補零：10 章時「法則 01 / 10」，8 章時「Chapter 3 / 8」，前綴空字串時「3 / 8」。前綴預設空字串，因為它與影片語言有關，由 agent 設定。
- 這些都是給 user 看的預設，不是事實；回報時逐項列出。

### 文字與缺字 fallback

標籤與徽章經 concat-text 既有的排版（rustybuzz 塑形、逐字找字型），新檔 `concat-text/src/chapters.rs` 在 crate 內呼叫私有的 `paint`，把每個標籤畫在小畫布上再合成到整格畫布，所以文字的字型選擇與 title 完全相同：

1. 字族 Hanken Grotesk（拉丁字母）。
2. 它沒有的字，依 `Fonts` 的順序找：系統字型（macOS 有 PingFang 等中文字型）→ 內建基本字型（Kosugi Maru 有日文漢字）→ `NOTO_SANS_CJK_SC` 子集（GB 2312、Big5 一級字）。
3. 都沒有的字畫成該字型的缺字框。已知缺口：在沒有系統中文字型的機器（例如部分 Linux、Android），Big5 一級字以外的罕用繁體字會是缺字框。v1 不新增字型（字型檔大、而且 title 有同樣的缺口），在 spec 的 Known Gaps 記錄。

### 指令與 MCP：不新增工具

- `addChapterOverlayClip { trackId?, start?, duration?, style?, name? }`（`commands/mod.rs` 只新增 variant；邏輯在新檔 `commands/chapter_overlay.rs`）。`start` 預設 0；`duration` 預設為「時間軸上其他 clip 的最晚尾端 − start」，時間軸是空的或結果小於 1 s 時為 5 s。lane 預設與 `addLayerClip` 相同：該範圍內最高的已占用 lane 之上的第一條空 lane，都占了就在頂端新增一條。`name` 預設 `"Chapters"`。`style` 預設 `ChapterOverlayStyle::default()`。
- `updateClip` 的 `patch.chapterOverlay`：整份替換、經 `tidy`；只有章節 overlay clip 接受，其他 kind 忽略（與 `shape` 相同）。
- 為了重用 `first_free_track_above` 與 `fresh_track`，`commands/clips.rs` 把它們由私有改為 `pub(super)`，只改可見性。
- MCP：`edit_apply` 的 schema 由 `Command` 自動產生，`addChapterOverlayClip` 會出現在 op 清單；`clip_update` 的 patch schema 自動多出 `chapterOverlay`。不改既有工具的說明字串（熱點檔只新增），說明放在 schema 的 doc comment（每欄一句）與 `docs/MCP.md`。
- 預算：`ChapterOverlayStyle` 的定義會同時出現在 `edit_apply` 與 `clip_update` 的 schema。實作後量測並記在 tasks；超過上限就停下回報，不改上限、不刪既有說明（結構性縮減屬 concat-egy.16）。
- 替代方案：新增 `chapter_overlay_add` 工具。被否決：使用者明令不新增工具，而且 `edit_apply` 已能表達。

### 剪接規則：與一般 clip 相同

- 章節 overlay clip 照一般 clip 移動、修剪、分割、刪除、ripple（clip-timing）。它不是主軌候選（`is_visual()` 為 false，與 Layer 相同），所以 linkage 下它是「其他 lane」上的 clip：剪點之後的跟著移，跨越剪點的不動。「完全落在被移除範圍內的字幕／標題被刪除」只限 Text，不適用它。
- 分割一個 overlay clip 會得到兩個外觀相同的 clip，各自在自己的範圍內畫同一份章節結構（章節屬於時間軸，不屬於 clip），所以畫面連續。
- clip-timing 的 requirement 不改，只在 chapter-overlays spec 寫明這個 kind 依循它。

### 檔案相容：不調高版本號

- 沒有這種 kind 的文件：`chapterOverlay` 欄位是 `None` 時不寫，kind 也不出現，所以舊文件讀寫與以前逐位元組相同（以 round-trip 測試證明）。
- 新 kind round-trip：`kind: "chapterOverlay"` 與 `chapterOverlay` 外觀存檔再讀回相等。`settle_clip` 對這個 kind 清空 `media_id`，並在 kind 不是它時清掉 `chapter_overlay`（與 `text`／`shape` 相同）。
- 舊版建置的影響（以本建置的同一段程式重現）：
  - 0.2.8 以前：拒開 v2 文件，沒有影響。
  - 0.2.9 與本 change 之前的建置：讀得了 v2，但 `wire::clip_kind` 把 `chapterOverlay` 讀成 Video；Video 的 `media_id` 是空的，`settle_clip` 找不到媒體就丟掉這個 clip。結果：只少這 1 個 overlay clip，其他 clip、marker、文件其他部分都在；下次存檔後這個 clip 就沒了。重新加回只要一個 `addChapterOverlayClip`，marker 不受影響，所以章節結構不會遺失。
  - 測試：把存好的文件裡的 `"chapterOverlay"` kind 改成本建置不認得的名字再讀，斷言 overlay clip 被丟掉、其他 clip 與 marker 都在、文件可以再存。這用的是同一個 `wire::clip_kind` 與 `settle_clip`，等同舊版建置的讀法（推論：這兩段程式從 0.2.9 到本 change 之前沒有改過這部分行為）。
- 為什麼不調高到 3：`DOCUMENT_VERSION` 的註解要求只在無法以預設吸收時才調；SoundLayer 的註解（model.rs 的 `ClipKind::SoundLayer`）也接受「舊版把它當成無法播放的 clip 丟掉」。而且既有測試釘住了版本：`commands/markers.rs` 斷言有 marker 的文件存成 2，`lib.rs` 斷言新文件存成 `DOCUMENT_VERSION`、`DOCUMENT_VERSION + 1` 被拒；「只有含 overlay 的文件寫 3」會同時違反後兩者。要做就得改既有斷言，不在本 change 的權限內（見 Risks）。

### GUI：用 layer 的外觀

時間軸上畫成 layer（`ClipKind::Filter` 的顏色與圖示，名稱條高度），可以拖曳、修剪、複製貼上（貼上時以 `addChapterOverlayClip` 帶原外觀重建）；inspector 自成一族（不與其他 kind 一起批次編輯）。不新增 Slint 型別或語系字串。

### 效能

每格最多多 2 張整格 still 的合成；圖在第一次出現時畫一次並快取（輸出時每章 2 張 PNG）。預期與 23 個 still 的 52 fps 相比影響小。以 BASELINE.md 的 bench 方法量測有無 overlay 的 fps 並記在 tasks。

## Implementation Contract

- **行為**：時間軸上有章節 overlay clip 且有章節 marker 時，clip 範圍內每一格的底部畫分段進度條、右上畫徽章；預覽（視窗、`preview_frame`）與輸出相同。沒有章節 marker、或在第一章之前、或在內容尾端之後，不畫。改 marker 或剪接後下一次預覽或輸出就反映新狀態。
- **介面**：`ClipKind::ChapterOverlay`（線上 `"chapterOverlay"`）；`Clip.chapter_overlay: Option<ChapterOverlayStyle>`（線上 `chapterOverlay`）；`Command::AddChapterOverlayClip { track_id: Option<String>, start: Option<f64>, duration: Option<f64>, style: Option<ChapterOverlayStyle>, name: Option<String> }`（線上 op `addChapterOverlayClip`）；`ClipPatch.chapter_overlay: Option<ChapterOverlayStyle>`；concat-project 的純函式 `chapter_overlay::Chapters::of(timeline, clip)`、`Chapters::at(t) -> Option<ChapterState { index, total, progress }>`、`Chapters::segment(index)`、`badge_text(prefix, number, total)`；concat-text 的 `ChapterBar`、`render_chapter_bar`／`render_chapter_bar_frame`；concat-export 的 `ExportClip.sublane`。
- **失敗模式**：不存在的 `trackId` → `TrackGone`；NaN／∞ 的 `start`／`duration` → 不是有限數拒絕；無法解析的顏色畫成透明；畫不出來的 overlay（字型問題）與 title 一樣記一次 warn、其餘照畫。
- **驗收**：concat-project 的區間／目前章節／進度／徽章／沒有章節／note 不算的測試；改 marker 與 ripple 之後同一時間的狀態改變；round-trip 與舊版讀法的測試；concat-text 的像素測試；concat-host 的展開測試；新 journey `chapter-overlay.json` 在 headless 實跑 PASS（預覽與輸出逐格一致、中英文標籤），拿掉 titles 的接線後 FAIL；既有 golden 7 個場景對 sync-20261105 PASS；`the_tool_list_fits_an_agents_context` 通過且上限不動；熱點檔 `git diff main` 只有新增行。
- **範圍**：只動 proposal Impact 列出的檔案；不改 BOUNDARIES、其他 spec 主檔、既有測試斷言、工具清單上限。

## Risks / Trade-offs

- [舊版建置丟掉 overlay clip] → 影響限 1 個 clip，marker 不受影響，重加一個指令；在 spec Known Gaps 記錄。若要讓舊版拒開，需「含 overlay 時寫版本 3」並修改 `lib.rs` 與 `markers.rs` 的既有版本斷言，要指揮官／user 核可。
- [overlay clip 比內容長] → 多出的尾巴不畫，也不讓輸出變長：輸出長度取 render 輸入中最晚的 clip 尾端（concat-export 的 `timeline_extent`），而展開出的 still 止於其他 clip 的尾端。但時間軸本身的長度（`Timeline::duration`、`timeline_read`、視窗）仍算到 overlay 尾端；MCP.md 建議修剪。
- [大量章節時第一次預覽變慢] → 每章 2 張圖、每張畫 N 個標籤；10 章約 20 張整格圖。只在外觀、章節結構或畫面大小改變時重畫；拖曳 marker 時 monitor 會重畫全部（v1 接受）。
- [罕用繁體字缺字] → 見「文字與缺字 fallback」，與 title 相同的缺口。
- [MCP schema 變大] → 量測後回報；超過上限即停下。
- [transition 選錯剪點] → concat-export 的 `cut_under` 在 transition 下方的 lane 找「最接近中點」的兩張圖相接處，同樣近時取較高的 lane。overlay 的 still 在每個 marker 相接，而 overlay 在主軌之上；所以主軌剪點剛好在章節 marker 上、transition 置中於該點時，transition 會作用在兩張進度條之間，主軌變硬切（推論自程式碼，未實跑）。上方 lane 連續的 title 今天就有同樣行為。transition 解析屬 export-pipeline，本 change 只 reference，留給後續 change。
