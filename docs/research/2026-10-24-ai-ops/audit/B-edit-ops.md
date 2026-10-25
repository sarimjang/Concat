# B 編輯指令層盤點：F3 ripple／F4 mask 座標／F7 source→timeline 時間

Repo：`/Users/slc_javi/My Projects/app_develop/repo-study/Concat`（HEAD `1d04d147`，2026-10-22；最近 tag `v0.2.8`，HEAD 領先 81 commits）
以下路徑皆相對 `src/crates/`。只讀分析，未改任何檔案。

## 0. 總覽

| Friction | 現況 | 一句話 |
|---|---|---|
| F3 setClipSpeed 無 ripple | HEAD 已有 `ripple: bool`（2026-10-14 `80561bd2`），**但尚未進任何 release tag** | 多半是 agent 用的 binary 太舊；HEAD 剩的缺口是「只 ripple 同一條 lane」與 MCP 說明沒提 |
| F4 mask 座標 | 資料模型/shader/UI 三端一致，語意是「相對**畫面本身(picture)**」不是 frame；API 無像素入口 | agent 的換算式只在「來源剛好 fit 滿 frame、scale=1、無 crop」時才對 |
| F7 source→timeline | repo 內**沒有**對外的 source→timeline 映射；captions 是無綁定的普通 Text clip；轉錄只在 GUI | 需新增查詢/轉換；「綁素材」要動資料模型，不建議 |

---

## F3. setClipSpeed 之後同 lane 後面片段不 ripple

### 現況（file:line）
- 指令定義：`concat-project/src/commands/mod.rs:686-697`（`SetClipSpeed { clip_id, speed, ripple }`，`#[serde(default)] ripple: bool`）。曲線版 `mod.rs:420-431`（`SetClipSpeedCurve` 同樣有 `ripple`）。
- handler：`concat-project/src/commands/properties.rs:95-123`。保持 `source_covered = duration*speed` 不變，改 `speed`、`duration`，清 `speed_curve`，最後呼叫 `make_room(timeline, clip_id, old_end, ripple)`。
- ripple 核心：`properties.rs:444-460` `make_room`。
  - `moved = 新end - old_end`；`ripple && moved != 0` → lane 後面所有 `start >= old_end - TOUCH` 的 clip 位移 `moved`（前移後推皆可，`max(0)`）。
  - 另有**不需要 ripple 的保護**：clip 變長且蓋到後面（`pushed`）時，後面的 clip 也被推開（同一段邏輯）。所以「慢速」不用 ripple 也不會疊，「加速」才會留 gap。
  - 只動「同 `track_id`」的 clip；不動其他 lane。
- 曲線版 handler：`properties.rs:300-325` 同樣呼叫 `make_room`。
- 「magnet」概念：GUI 偏好 `concat/src/prefs.rs:89-98,282`（`magnetic`、`magnetic_chosen`、手機預設 true）；GUI 改速度時把 `prefs.magnetic` 當 `ripple` 傳：`concat/src/studio.rs:1557-1608`（`clip_commands`，呼叫處 `studio.rs:5709`）。刪除的 ripple：`commands/clips.rs:718-800`（`RemoveClips{ripple}`＋`close_gaps`），UI 判斷 `studio.rs:7897-7913` `closes_gap`（commit `c631c459`：只有主畫面 lane 刪除才預設閉合）。
- 結論：**magnet/ripple 概念早已存在且已被 setClipSpeed 重用**。magnetic 是 GUI 偏好、不存進 concat.json；API 呼叫端要每次明示 `ripple: true`。
- MCP 暴露：`concat-mcp/src/tools.rs:354-358` `clip_speed` 是 `Action::Command{op:"setClipSpeed"}`，input schema 由 `concat-api` 型別自動產生（`concat-mcp/src/schema.rs` 檔頭說明），所以 `ripple` 會出現在 schema（欄位 doc 見 `mod.rs:691-697`），但**tool description 沒提 ripple**（對照 `clip_add/clip_trim/clips_remove` 的 description 都有寫，`tools.rs:280,292,310`）。`docs/MCP.md` 也沒寫。
- 版本落差證據：`git log -S"sped up closes up behind it"` → 只有 `80561bd2`(2026-10-14)；`git tag --contains 80561bd2` 為空 → 不在 v0.2.8。agent 看到的舊版 schema 沒有 `ripple` 是合理的。[UNVERIFIED：agent 實際連的 binary 版本，建議先 `concat_version` 確認]

### 根因
1. 若 agent 的 Concat < 含 `80561bd2` 的版本：功能根本沒有（版本落差）。
2. HEAD 仍殘留的缺口：
   - (a) tool description/文件沒提 `ripple`，agent 不會主動用。
   - (b) ripple 僅限同 lane；detached 音訊（`Clip.detached_from`，`model.rs:1863`）、字幕/標題 lane、BGM lane 不會跟著移。agent 若要整條時間軸一起縮，仍需自行算。
   - (c) 沒有「一次改多個 clip 速度且統一 ripple」的原語；但 `batch` 內逐個 `setClipSpeed{ripple:true}` 可行（每個都以當下 end 計算位移，順序無關，`Batch` 是 staged copy＋單一 undo：`mod.rs:1195-1214`）。
   - (d) `timeline_read` 摘要不含 `speedCurve`（`concat-mcp/src/summary.rs:95-135` 只輸出 speed）。

### 方案比較

| | 方案 A：只修說明（description+docs+範例） | 方案 B：`ripple` 擴成 scope（`rippleScope: "lane"\|"all"`，預設 lane） | 方案 C：新指令 `RippleLane{track_id, from}` / `CloseGaps` |
|---|---|---|---|
| 改動 | `concat-mcp/src/tools.rs:354-358` description；`docs/MCP.md`；tools.rs 測試範例（約 `:980` 附近） | `commands/mod.rs`（SetClipSpeed/SetClipSpeedCurve 欄位）、`properties.rs:444 make_room`、`studio.rs` 兩處建構子、既有測試建構子補欄位 | 新 Command 變體＋handler（clips.rs）＋`mod.rs` `has_non_finite`/分派/`studio.rs:1325` label |
| 預估 diff | ~15 行 | ~60-90 行（含測試）；建構子補欄位 ~25 處 | ~120-160 行 |
| 向後相容 | 完全 | 新欄位 `#[serde(default)]`，舊 JSON 可讀；concat.json 不含指令，無影響 | 加性新 op；舊 binary 不認得 |
| undo | 不變 | 同一 undo step | 單獨 step，除非包在 batch |
| 風險 | 無 | 「all」語意（是否含 locked/不相關 BGM lane）需定義；與 GUI 行為不一致 | 與 `ripple` 並存造成雙重權威 |

### 建議
1. 先做 A（立刻解掉 agent 不知道的問題）。
2. 要求「整條時間軸一起縮」才做 B，並以「只移動 `start >= old_end` 的所有 lane」為語意；不建議 C（違反「ripple 是修飾而非獨立指令」的既有設計，且 `AddClip/TrimClip/RemoveClips` 都已用 `ripple` 修飾）。
3. 同時在 `summary.rs:clip_of` 補 `speedCurve`（~6 行）。

### 改動檔案
- A：`concat-mcp/src/tools.rs`（description）、`docs/MCP.md`。
- B：`concat-project/src/commands/mod.rs:686,420`、`commands/properties.rs:95,300,444`、`concat/src/studio.rs:1557-1608,2173-2183`（建構子補欄位或用 `..Default`）、`concat-project/src/lib.rs` 內 `Command::SetClipSpeed{..}` 測試呼叫（`:848,2024,2184,2883,2912,2920,3737,4203,4818`）、`concat-host/tests/export.rs:1464,1485,1495,1937,2037`。
- 版本：發版前確認 `80561bd2` 進 release。

### 測試
- 既有：`concat-project/src/lib.rs:1996` `a_magnetic_speed_up_closes_the_lane_behind_it_and_a_plain_one_leaves_the_gap`（ripple true/false、含 curve、undo 還原）；ripple delete 系列 `lib.rs:857-1010`；GUI echo 在 `concat/src/studio.rs`（tests 內 `Command::SetClipSpeed` 於 `:12635`）。
- 新增：B 的跨 lane 測試放 `concat-project/src/lib.rs`（同一 mod tests，緊接 `:1996` 之後）；MCP 層 description/schema 斷言放 `concat-mcp/src/tools.rs` 的 `mod tests`（`:941+`，並有 `:1194` 類似案例）；端到端 `concat-mcp/tests/e2e.rs`（目前只有 `clip_speed` 的錯誤案例 `:231`，可補一個 `ripple:true` 的 happy path）。

---

## F4. Mask 座標語意

### 現況（file:line）
- 資料：`concat-project/src/model.rs:882-906` `ClipMask { shape, x, y, width, height, rotation, roundness, feather, invert }`。
  - `x,y`：中心相對**畫面(picture)**中心，單位為畫面寬/高比例（右/下為正）。
  - `width,height`：單位為**畫面短邊**（讓圓在任何比例都是圓）。
  - 範圍 `MIN_SIZE 0.01 / MAX_SIZE 4.0 / MAX_OFFSET 2.0`（`model.rs:914-921`）；`tidy`/`clamp` 於 `:946-993`。
  - 關鍵影格 `maskX/maskY/maskWidth/maskHeight…` 用同一組單位（`KeyProperty::Mask*`，`model.rs:947-956`）。
- 指令：`UpdateClip{ patch.mask }`，處理 `commands/properties.rs:64-66`（`mask.map(ClipMask::tidy)`）；非有限數檢查 `commands/mod.rs:1111-1119`。
- MCP：`concat-mcp/src/tools.rs:320-328`（`clip_mask` 說明已寫「x/y 為畫面寬高比例，width/height 為畫面短邊比例」）；schema 組裝 `:613-627`；轉成 `updateClip` 的 `fn mask` `:730-751`。純轉送、無換算（`tools.rs` 檔頭明言 "None decides what an edit means"）。
- 渲染：
  - 真正定義 `concat-core/src/mask.rs:168-190`（`ShapeMask::uniform`）、`:204-217`（`coverage`：`dx=(u-0.5-x)*width/short`、`dy=(v-0.5-y)*height/short`，距離以短邊為單位）。
  - GPU 為逐行拷貝：`concat-render/src/gpu.rs:87-172`（`MASK_WGSL`，`mask_coverage` `:158`）。
  - 「畫面」的寬高＝`Geometry.fitted`（crop 後 fit 進 frame 的大小，**未乘 scale**）：`concat-render/src/plan.rs:342-352`（`shape_uniform`）、`plan.rs:603-640`（`Geometry::of`）。因為 `pic` uv 是跟著畫面走，所以 scale/offset/rotation 都帶著 mask 一起動。
- GUI 的反向換算（拖曳抓點）：`concat/src/studio/masking.rs:1-18,59-150`（`MaskFrame::new(mask, footprint, frame, stretch)`，檔頭同樣註明 stretch 不等時的已知不準）。`Studio::footprint` 在 `concat/src/studio.rs:5746`。
- API 無像素入口：`rg "x0|rect" ` 於 concat-api/mcp 無相關。

### 根因
單位「相對畫面、短邊為尺」是刻意設計（圓保持圓、feather 與解析度無關），但 API 沒提供換算入口；且 agent 手算式 `x=((x0+x1)/2-960)/1920 …` **隱含 picture == 1920x1080 frame**：
- 來源比例≠frame（例如 4:3 在 16:9 frame）→ 畫面寬是 1440 非 1920。
- clip `scale≠1`、有 `offsetX/Y`、`rotation`、`cropped`、`stretchX/Y`（stretch 不等時連 GUI 都不準，`masking.rs:15`）→ frame 像素與畫面像素不同。
- 若 agent 的像素取自 `preview_frame`（合成後 frame 座標）或來源影片座標，要的是不同的轉換。

### 方案比較

| | 方案 A：MCP 層轉換（`clip_mask` 加 `rect`+`space`） | 方案 B：命令層新增（`UpdateClip.patch` 之外的）`SetClipMaskRect` 指令 | 方案 C：改資料模型，`ClipMask` 加 `unit` | 方案 D：只回報/文件（`timeline_read` 加 `pictureSize`，說明公式） |
|---|---|---|---|---|
| 做法 | `tools.rs fn mask` 先 `project.get` 取 clip/media/video 再換算，轉 `updateClip` | `commands/properties.rs` 新 handler，有 clip＋media(`width/height`,`model.rs:145-147`)＋`VideoSettings`(`:2483`)＋`Crop`，算出 `ClipMask` 後存入同一欄位 | `ClipMask` 新欄位＋`ShapeMask::uniform`、GPU、UI grips、關鍵影格全要分支 | summary 加 `picture:[w,h]`，MCP description 補公式 |
| 預估 diff | ~100-140 行 | ~150-220 行（含純函式 `ClipMask::from_rect`、測試） | 400+ 行，觸及 shader parity | ~30 行 |
| 向後相容 | 完全（輸出仍是舊 `ClipMask`） | 加性新 op；concat.json 格式不變 | 舊檔需 `#[serde(default)]` 預設 unit=舊語意；舊 binary 讀新檔會丟失欄位（存在 `extra`？`ClipMask` 非 flatten extra，會被丟棄）→ 需升 `DOCUMENT_VERSION`（`doc.rs:41`） | 完全 |
| undo | 單 step（沿用 updateClip） | 單 step | 同 | n/a |
| 風險 | 破壞 `tools.rs` 「不決定語意」分層；JSON-RPC `edit.apply` 使用者拿不到 | 新 Command 要補 `has_non_finite`(`mod.rs:1031-1119`)、分派(`:1225-1250`)、`studio.rs:1325` label；需決定 frame 座標下 scale/rotate/offset 的反算範圍 | 高：shader/CPU 參考實作/關鍵影格/UI 全動 | 低，但 agent 仍得自己算 |

### 建議
- **B 為主**（命令層、保持 MCP 純轉送）＋ **D 輔**。
- 介面草案：`setClipMaskRect { clipId, shape, rect:{x0,y0,x1,y1}, space: "picture"|"source"|"frame", rotation?, roundness?, feather?, invert? }`
  - `source`：像素為來源影片座標（agent 最常用，與 crop 後畫面對應）；先扣掉 `crop`，再用 fit 比例算出畫面像素。
  - `picture`（預設）：像素為 fit 後、`scale=1` 的畫面像素，公式 `x=(cx-fw/2)/fw, y=(cy-fh/2)/fh, w=(x1-x0)/min(fw,fh), h=(y1-y0)/min(fw,fh)`。
  - `frame`：僅在 `rotation==0`、無 stretch 差時精確反算 scale/offset，否則回報「refused」並說明。
  - 純函式放 `concat-project/src/model.rs`（`impl ClipMask`），好測。
- MCP 側 `clip_mask` 工具再接一個 `rect` 欄位轉成這個指令（或另開 `clip_mask_rect` 工具，名稱只增不改，見 `tools.rs` 檔頭）。

### 改動檔案
`concat-project/src/model.rs`（`ClipMask::from_rect`）、`commands/mod.rs`（變體＋`has_non_finite`＋分派）、`commands/properties.rs`（handler）、`concat/src/studio.rs:1325`（label 窮舉）、`concat-mcp/src/tools.rs`（工具）、`docs/MCP.md`。

### 測試
- 純數學：`concat-project/src/lib.rs`（鄰近 `a_mask_and_its_keys_round_trip` `:3233`、`a_mask_reads_from_its_wire_spelling` `:3323`）。
- 與渲染一致性（取同一 rect 渲染，覆蓋像素在 rect 內）：`concat-core/src/mask.rs:316` tests 或 `concat-render/src/gpu/tests.rs`。
- API 往返：`concat-api/src/lib.rs:1379` `a_mask_is_set_and_keyed_through_the_api` 旁邊。
- MCP 參數/schema：`concat-mcp/src/tools.rs` `mod tests`（範例表 `:1036`）。

---

## F7. 剪接/變速後字幕時間換算

### 現況（file:line）
- 時間映射的唯一定義在引擎 core：`concat-core/src/timeline.rs:306-326` `Clip::source_time_at`（timeline→source；`hold`、`retime`(speed curve)皆處理）、`:329` `source_duration`；曲線積分 `concat-core/src/retime.rs:200` `SpeedCurve::consumed`、`:222 mean`。
  - **只有 timeline→source 方向**；沒有 source→timeline（曲線時需反函數，`consumed` 單調遞增可二分）。
  - 專案層 `Clip`（`concat-project/src/model.rs:1752+`）有 `start, duration, source_start, speed, speed_curve`，經 `concat-export/src/flatten.rs:102-110` 轉成 core clip。
- 字幕資料模型：**無綁定**。caption 就是 `ClipKind::Text` 的 clip，只有 `start/duration/text`；沒有 media_id/source 時間欄位（`model.rs:1752-1895` 全欄位無 caption 關聯；`extra` 只是未知欄位透傳 `:1893`）。`srt::title_cues` 把 Text clip 轉 cue（`concat-project/src/srt.rs:159-175`）。
- `captions_add`（MCP）：`concat-mcp/src/tools.rs:365-375` 工具、`:754-808` `fn captions`：輸入 `{start,end,text}`（**時間軸秒**），組成 `batch` of `addTextClip{above:true,...}`，一個 undo step。沒有任何 source 時間概念。
- 轉錄（concat-speech）：`concat-speech/src/transcribe.rs:258-265` `Segment{start,end,text}`（相對 window 起點）、`:409` `transcribe()`。只在 GUI 使用：`concat/src/panes/captions.rs:495-496`（window=`clip.duration*clip.speed`, `source_start`）→ 完成後 `:204-217`：`start = clip.start + seg.start / clip.speed`、`dur = (seg.end-seg.start)/clip.speed`（`Subject{start,speed}` `:79-90`）→ 一個 `Batch`。
  - 這就是 agent 要自己算的公式，GUI 內部也只算一次、之後 clip 剪接/變速字幕**不會跟著動**。
  - 對 speed curve 的 clip 只用 `clip.speed`（=曲線平均值），**位置有誤差**（`captions.rs:211`）。
  - 轉錄、SRT 匯入（`captions.rs:264,587-601` `srt_commands`，把 cue 當時間軸時間）**都不在 API/MCP**（`rg -i transcri concat-api concat-mcp concat-server` 無結果）。
- 搜尋範圍：`rg -i "caption|subtitle|srt|transcri"` 命中 concat-text/speech/project/mcp/host/concat 等（見上），concat-text 僅是文字渲染（`concat-text/src/lib.rs`）。

### 根因
1. 字幕與素材無關聯；剪接/變速只能由呼叫端重算。
2. API 只暴露 timeline→(clip) 的 `timeline_read`（有 `start,duration,sourceStart,speed`，`summary.rs:95-135`）但**沒有 speedCurve**，agent 對曲線 clip 無法換算。
3. 一個 source 時間可能出現在 0、1 或多個 clip（被剪掉/重複使用），換算不是單值函數。

### 方案比較

| | 方案 A：新 RPC/MCP 查詢 `timeline.mapSourceTime`（純讀取） | 方案 B：`captions_add` 增加 `source` 模式（`mediaId`/`clipId` + 來源秒數，後端換算後放置） | 方案 C：字幕綁素材（Text clip 加 `anchor{mediaId, srcStart, srcEnd}`，剪接時自動重算） |
|---|---|---|---|
| 做法 | 新 `Request::TimelineMapSource{path, mediaId?, clipId?, times[] or ranges[]}` → 每個 source 時間回傳 `[{clipId,time}]`（可多筆/空）；範圍版回傳被切成的 timeline 片段 | `fn captions` 取得 project 後逐筆 source→timeline，再沿用現有 batch | `Clip` 新欄位＋每個改變 `start/duration/source_start/speed` 的 handler（trim/split/merge/move/speed/remove，`commands/clips.rs`、`properties.rs`）都要重算；undo/ripple/magnet 互動 |
| 純函式落點 | `concat-project`（`Clip::timeline_time_of(src)`，常速閉式；曲線用 `SpeedCurve::consumed` 二分） | 同 A | 同 |
| 預估 diff | ~120-180 行（含 `message.rs` 變體、`concat-api/src/lib.rs` 分派、MCP 工具＋schema、測試） | ~80-120 行（若有 A 的純函式） | 500+ 行，高 |
| 向後相容 | 加性 method（`API_VERSION` 規則：加 method/可選欄位不必升版，`message.rs:40`）；concat.json 不變 | 可選欄位；concat.json 不變 | 新欄位 serde default；舊檔可讀，但舊 binary 開新檔會把欄位落入 `extra`（Clip 有 flatten extra）所以不丟；然而舊 binary 編輯後字幕不再自動跟隨 |
| undo | 無（唯讀） | 單 step（batch） | 每個剪接指令的 undo 要一併還原重算 |
| 風險 | 低；要定義「多 clip 命中」與「落在被剪掉區間」回傳 | 低；模式切換多一組欄位 | 高：分歧語意（誰是權威：字幕時間或綁定？）、與手動調整字幕衝突；與「Text clip 就是普通 clip」設計相悖 |

### 建議
- **A + B**：先做 A（純函式＋唯讀 RPC/MCP 工具 `timeline_map_source`），再讓 B 重用它（`captions_add` 的 `captions[].start/end` 增加選用 `space:"source"` + `mediaId`/`clipId`，一次完成並排除落在剪掉區間的字幕）。不建議 C。
- 同時補：`summary.rs:clip_of` 輸出 `speedCurve`（否則 agent 對曲線 clip 無從驗證）。
- 順手修正 GUI：`captions.rs:211` 改用同一純函式，曲線 clip 才準（~10 行，屬 bug fix，<50 行豁免 Spectra）。
- 另需決定：轉錄/SRT 匯入是否也要進 API（目前 GUI 專屬）；屬 feature gap、跨模組，依 CLAUDE.md 應先 `/spectra:propose`（但本 repo 是否有 `openspec/` 未檢查 [UNVERIFIED]）。

### 改動檔案
`concat-project/src/model.rs`（或新檔）加純函式；`concat-api/src/message.rs`（`Request` 變體＋`Reply`）；`concat-api/src/lib.rs`（`run()` 分派 `:432` 起）；`concat-mcp/src/tools.rs`（新工具；`fn captions` `:754` 擴充）；`concat-mcp/src/summary.rs:95-135`；`concat-server`（`json.rs`/`grpc.rs` 若有 method 表需同步，**待確認** [UNVERIFIED]）；`concat/src/panes/captions.rs:204-217`；`docs/MCP.md`。

### 測試
- 純函式：`concat-core/src/timeline.rs:553-632`（現有 `source_time_at` 測試群）旁新增互逆性測試（`timeline_time_of(source_time_at(t)) == t`，含 speed curve 與 hold）。
- API：`concat-api/src/lib.rs` 的 `mod tests`（`:1180+`，可仿 `:1379`）。
- MCP：`concat-mcp/src/tools.rs` `mod tests`；端到端 `concat-mcp/tests/e2e.rs:190-215`（現有 `captions_add` 案例）旁新增 source 模式。
- SRT 往返既有：`concat/src/panes/captions.rs:872-930`、`concat-project/src/srt.rs`（內部測試）。

---

## 其他共通觀察
- `moveClips` 不是「照座標放」：`concat-project/src/placement.rs:74` `resolve_moves` 會把落在其他 clip 上的搬移挪到最近空位，互相覆蓋則整批 no-op（`commands/clips.rs:240-262`），所以 agent 手算幾十個 `moveClips` 時順序與重疊會被吞掉——這是 F3 手動 workaround 脆弱的另一個原因。
- `tools.rs` 檔頭規定工具名稱只增不改、且工具「不決定編輯語意」；所有新功能優先放命令層/API 層。
- 搜尋模式（實際執行）：`setClipSpeed|SetClipSpeed`、`magnet|ripple`（-i）、`mask`（-i）、`source_time|map_source|timeline_time`、`caption|subtitle|srt|transcri`（-i）、`close_gaps|CloseGap|closes_gap`；目錄：`concat-core concat-project concat-api concat-mcp concat-server concat-text concat-speech concat concat-render concat-export concat-host`（排除 `src/patches/`）。concat-text 只是文字渲染，與字幕時間無關。
- 未驗證：沒有實際編譯或執行測試（唯讀）；agent 當時連的 binary 版本；`openspec/` 是否存在；concat-server 是否有需同步的 method 表。
