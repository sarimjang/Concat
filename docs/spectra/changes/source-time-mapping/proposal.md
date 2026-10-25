## Why

AI 透過 MCP 幫剪接過、變速過的影片上字幕時，手上只有素材時間，例如轉錄結果或 SRT 的時間碼。Concat 卻只提供「時間軸 → 素材」單向的換算（`Clip::source_time_at`），AI 只能自己套 `start + (src − sourceStart) / speed`，於是：

- 曲線變速時會算錯。
- 同一段素材在時間軸上出現兩次，或被剪掉時，無從判斷。
- 每個呼叫端各寫一套數學，彼此對不上。

GUI 也欠著同樣的債：轉錄字幕、`source_at_playhead` 和 Freeze frame 的凍結畫格，都用平均速度換算。在曲線變速的 clip 上會有兩個後果：

- 字幕會偏離語音。clip 的兩端剛好對齊，越靠近中段偏得越多。
- `cutout-matte` 筆刷修正、空白提示、穩定化校正、Enhance 預覽與凍結畫格取到的素材格，會和輸出對不上。

BOUNDARIES a2.1 規定「素材 → 時間軸」只能有一個定義，由本 change 建立；之後的 OCR 打碼時段、用素材時間建章節標記，都要呼叫它。W0 前置 3.3 已完成並同步 spec，現在可以開始。

## What Changes

### 引擎的反向映射

在 `concat-core` 的 `Clip` 上，緊鄰 `source_time_at` 加入它的反函式。

- **常速**：用精確的 Rational 解析式反解，沒有取整。
- **曲線**：對 `consumed` 做二分搜尋，結果取整到微秒，並保證落在 clip 內。`consumed` 嚴格遞增，所以解唯一，原因有兩個：
  - 每個點的速度不低於 0.0625；
  - 平滑段經單調限制器處理，速度落在兩端點之間。
- **區間**：與正向一致，都是半開的 `[source_start, source_start + source_duration)`。
- **定格（hold，輸出為轉場 pre-roll 補的 clip）**：沒有反向結果。它和 GUI 的 Freeze frame 是兩回事。

### 專案層的查詢

`concat-project` 新增模組 `source_map`，提供 `map_source_times(timeline, media_id, source_times)`。它逐一檢查時間軸上播放這個素材的 clip，回傳每個時間的全部命中（0 個或多個），依時間排序；同一時間時，上層的 lane 在前。

- 「播放這個素材」也包括增強版副本（`enhanced.original` 是這個素材），因為增強副本與原檔逐格對應。
- 只有影片與音訊 clip 有素材時間。
- 每個命中都標示所在 lane 的畫面是否隱藏。
- 專案 clip 先組成引擎的 `Clip`，再呼叫上面的反函式，不另寫第二套換算。

### RPC `timeline.mapSourceTime`（唯讀）

- 參數是 `{path, mediaId, sourceTimes[], timelineId?}`，一次最多換算 10000 個時間。
- 每個時間回傳全部命中 `{clipId, trackId, timelineTime, clipStart, clipEnd, hidden}`；沒有命中就回空清單（DD-4）。
- 錯誤：
  - 專案沒開，回 `NotOpen`；
  - 未知的 `mediaId` 或 `timelineId`，回 `NotFound`；
  - `sourceTimes` 是空的或超過 10000 個，或有負數、非有限值，回 `Invalid`。
- 超過任何 clip 能到達範圍的時間不算錯，只是沒有命中。
- MCP 新工具 `timeline_map_source` 包裝這個 RPC。

### MCP `captions_add` 接受素材時間

每筆字幕可以用兩種時間之一：

- `{start, end}`：時間軸秒數，與現在相同；
- `{sourceStart, sourceEnd}`：素材秒數，搭配最上層的 `mediaId`，由引擎換算。

素材時間的放法：

- 起點：取第一個不在隱藏 lane 上的命中。
- 終點：在同一個 clip 內換算，超出這個 clip 就截在 clip 結尾；長度至少 0.2 s。
- 有任何一筆沒有命中，整批拒絕，錯誤訊息指出是第幾筆，什麼都不加入（DD-4）。
- 字幕很多時，MCP 會分批查詢映射，查完才一次加入。

每筆字幕只能帶這兩組時間之一和 `text`。帶了其他鍵（例如 `sourceTime`）會被拒絕；原本會被靜默忽略，這是行為變更。值為 `null` 的鍵視同沒給。

### GUI 改用同一個映射

- 轉錄字幕的位置改由反向映射決定，修正 concat-egy.3.6 的漂移。
- `source_at_playhead` 與凍結畫格改經由引擎的 `source_time_at`。在曲線變速的 clip 上，`cutout-matte` 筆刷修正、空白提示、穩定化、Enhance 預覽與凍結畫格，都會和輸出一樣依曲線計算（clip 對齊幀格時取同一格）。

### 版本辨識

`version` 的 `capabilities` 新增 `source-time`。MCP 連到較舊的視窗、又用到素材時間時，會事先以 `Invalid` 拒絕，並說明原因。否則舊視窗只會回一個 AI 難以看懂的「unknown variant」錯誤。

## Owns

- `time-mapping`

## References

- `clip-timing`：只讀，不改。
  - clip 欄位：`start`、`duration`、`source_start`、`speed`、`speed_curve`。
  - 變速語意：素材範圍不變，時間軸長度改變。

## Non-Goals

- 轉錄、SRT 匯入／匯出進 API 或 MCP。這兩者維持只在 GUI 提供。
- 字幕綁定素材（報告方案 C）：字幕仍是一般的 Text clip，之後的剪接不會移動它（spec time-mapping「Captions are plain text clips」不變）。
- 倒轉副本的映射：倒轉的 clip 播放的是另一個檔案，時間也反過來，用原素材的 id 查不到它；呼叫端可以用副本的 id 查。
- 改變 `Clip::source_time_at` 的算法。這是輸出與 monitor 預覽用的正向映射，golden 輸出應逐位元相同。
- 圖片、文字、形狀、效果層、聲音層 clip：沒有素材時間，不參與映射。
- 章節標記與 OCR 打碼時段（→ timeline-markers-chapters、ocr-redaction，它們會呼叫本 change 的映射）。
- 其他既有的「時間軸 ↔ 素材」算式：
  - clip-timing 的 trim／split／freeze／merge 規則；
  - 輸出聲音的分段；
  - GUI 拖曳 head trim 時的即時回饋（concat-egy.3.12）；
  - GUI 時間軸的波形與濾鏡條（concat-egy.3.13）；
  - 輸出轉場定格的曲線（concat-egy.3.14）。
- 字幕跨過看不出來的剪點時延伸到下一段，以及相鄰 clip 交界的相接容差（concat-egy.3.11）。

## Capabilities

### New Capabilities

（無）

### Modified Capabilities

- `time-mapping`：新增引擎的素材 → 時間軸反向映射、RPC `timeline.mapSourceTime` 與 MCP `timeline_map_source`、`captions_add` 的素材時間模式與逐筆欄位檢查、`version` 的 `source-time` 能力；GUI 轉錄、playhead 與凍結畫格的換算改用引擎映射；取代三條 requirement（兩條 GUI 的常速換算，以及 `captions_add` 的時間軸秒數版本）；「Timeline-to-source map is defined once」改寫已知繞道的說明，並把 GUI 讀 playhead 納入。

## Impact

### 程式碼

- `src/crates/concat-core/src/timeline.rs`（`Clip` 的反向映射）
- `src/crates/concat-core/src/retime.rs`（`consumed` 的反解）
- `src/crates/concat-project/src/source_map.rs`（新模組：專案 clip → 引擎 `Clip`、`map_source_times`）；`src/crates/concat-project/src/model.rs` 只更正 `Timeline.tracks` 的文件註解
- `src/crates/concat-api/src/message.rs`、`src/crates/concat-api/src/lib.rs`：新 request／reply、`CAPABILITIES`，只新增，依 BOUNDARIES e5；`VersionInfo.capabilities` 的文件註解就地補上 `source-time`。
- `src/crates/concat-mcp/src/tools.rs`、`src/crates/concat-mcp/src/backend.rs`、`src/crates/concat-mcp/src/protocol.rs`：
  - `timeline_map_source`；
  - `captions_add` 的素材時間與欄位檢查；
  - 辨識舊版視窗；
  - server 說明。
- `tools.rs` 會就地修改 `captions_add` 自己的函式、schema 與描述，不改名、不重排其他項目（見 design 的 Risks）。
- `src/crates/concat/src/panes/captions.rs`、`src/crates/concat/src/studio.rs`：轉錄位置、`source_at_playhead`、凍結畫格。

### API

- RPC 只新增，MCP 新增一個工具。
- 行為變更：
  - `captions_add` 每筆字幕帶了其他鍵會被拒絕；
  - GUI 在曲線變速 clip 上的字幕位置，以及 playhead 下取用的素材時間，改成依曲線計算，clip 對齊幀格時與輸出一致；
  - GUI 轉錄：起點落在 clip 素材區間外的片段會被略過，終點超出區間時截在 clip 結尾，常速 clip 也適用。

### 測試

- `concat-core` 反向映射：含往返誤差、幀格長度，以及單調性的 property test（固定種子，不新增依賴）。
- `concat-project` 映射。
- `concat-api`：含 `version` 測試裡寫死的 capabilities 清單。
- `concat-mcp` 單元測試與 `tests/e2e.rs`。
- GUI 轉錄位置與 playhead 夾限的純函式測試。
- GUI 人工檢查。
- verify-concat 新 journey。
- golden 比對。

### 文件與規範

- `docs/MCP.md`：字幕與時間對應的段落。
- MCP server 說明：目前寫「Times and durations are seconds on the timeline」。
- `VersionInfo.capabilities` 的說明。
- BOUNDARIES：本 change 的狀態、a2.1 的繞道清單與「素材 → 時間軸」的現況、DD-4 的落實方式。屬 human-verify，由 user 核准後才寫入。
