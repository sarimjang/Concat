## Context

- 時間軸沒有 marker：`Timeline` 只有 `id`、`name`、`video`、`background`、`tracks`、`clips`、`linkage` 與 `extra`（`concat-project/src/model.rs` 的 `Timeline`）。舊檔裡若有 `markers`，只會落進 `extra` 原樣寫回（templates spec「Timeline data model carries no markers」）。
- D-2 已決 (a)（BOUNDARIES f1）：marker 用 `timelineTime` 絕對時間，跟著主軌的 `linkage` 移動，規則與其他 lane 的 clip 相同。插入點之後的順移；被移除範圍之後的回移；落在範圍內的落到剪點，不刪除；其他 lane 的 ripple 或 `linkage` 關閉時不動。
- 上游的 linkage 規則都在 `commands/clips.rs` 的 `follow_main`，用 `Ripple::Inserted{at,length}` 與 `Ripple::Removed(spans)` 兩種位移描述主軌的變化。呼叫點有 ripple delete、rippled trim、freeze、加 clip 讓位（`ripple_room_for`），以及改速的 `make_room`。改速另由 linked-retime 的 `linked_retime::carry` 與 `Retime` 重映射範圍內的 clip。
- undo 是快照式：`Editor::apply_within` 在每個 applied 的指令前複製整個 `Project`，所以新指令只要正確回報 `applied` 就能 undo/redo。
- 下游：`chapter-overlay-clip`（concat-egy.5.4）會在渲染時讀 `Timeline.markers` 裡 `kind == chapter` 的項目。

## Goals / Non-Goals

**Goals:**

- `Timeline.markers` 的資料形狀，讓 5.4 直接讀（不經 API）。
- 新增、移動、刪除 marker 都是一步 undo。
- D-2 的四條規則，加上改速時的重映射（見決策）。
- 唯讀的章節文字（`timeline.chapters`／`timeline_chapters`），由呼叫者寫檔。
- 舊檔相容：沒有 marker 的文件讀寫與以前相同；壞 marker 只丟那一項。

**Non-Goals:**

- `export.run` 產生章節檔、章節 overlay（→ 5.4）、GUI 尺規顯示或拖曳 marker（→ 5.3）。
- marker 錨定到 clip；marker 的顏色、長度（範圍型 marker）。
- 改變 `follow_main` 或 `linked_retime.rs` 既有分支的行為；改變 clip-timing 的 requirement。
- 檢查 YouTube 的其他章節規則（至少 3 章、每章至少 10 s）。章節文字照實輸出，交給呼叫者判斷。
- 由 `sourceTime` 建 marker 的專用參數。呼叫者先用 `timeline_map_source` 換算，再呼叫 `marker_add`。

## Decisions

### 資料形狀：`Timeline.markers` 與 `Marker`

`Marker { id, time, label, kind, extra }`，`kind` 是 `MarkerKind::{Chapter, Note}`（小寫序列化），`extra` 是 `#[serde(flatten)]` 的未知欄位。`Timeline.markers: Vec<Marker>` 依插入順序存放，讀者要排序時自己排，與 `clips` 的慣例相同。

- 不用 `Arc<Marker>`：marker 很小，快照時整個複製的成本可忽略。
- 不存成依時間排序的列表：位移時要維持排序會讓 `follow_main` 的掛點變複雜，而章節與 overlay 讀的時候本來就要依 `kind` 篩選。
- id 前綴 `mk`，用 `IdMint` 發號，並在 `IdMint::adopt_project` 收養文件中的 marker id。
- 替代方案：存成 `extra` 裡的 JSON（不改型別）。被否決：5.4 要在渲染端讀，強型別才讓它好讀，而且 ripple 位移需要型別。

### 讀檔相容：`skip_serializing_if` 與只丟壞項目

`markers` 用 `#[serde(default, skip_serializing_if = "Vec::is_empty", deserialize_with = "wire::markers")]`。`wire::markers` 先用 `wire::list` 留下能解析的項目，再丟掉 `time` 為負的項目。不認得的 `kind` 讀成 `note`（`wire` 模組的一貫做法：不認得的種類退回最樸素的那一種）。

- 舊版 Concat 讀新檔時，`markers` 進 `extra` 原樣寫回，但舊版剪接不會移動 marker（風險 R1）。
- `kind` 退回 `note` 的代價：未來新增的種類被舊版存回時會變成 `note`。目前只有兩種，接受。

### 指令：`addMarker`、`updateMarker`、`removeMarkers`

- `addMarker` 帶可選的 `timelineId`（沒給就是作用中的時間軸），因為章節屬於某條時間軸，而 agent 可能為不同平台各剪一條。
- `updateMarker` 一個指令涵蓋移動、改名、改種類，只改有給的欄位。不另開 `moveMarker`：MCP 每多一個工具，agent 的工具清單就多一項，而移動只是改 `time`。
- `removeMarkers` 收 id 列表，與 `removeClips` 同型。
- 以 marker id 找所在的時間軸（id 全專案唯一），所以 `updateMarker`／`removeMarkers` 不需要 `timelineId`。
- 不存在的 id、與現值相同的欄位都是 no-op（`applied: false`），不留 undo 快照。
- `time` 下限為 0；NaN/∞ 由 `Command::has_non_finite` 拒絕。
- 新時間軸（`addTimeline`）不複製 marker：章節是某一剪的內容，不是畫面設定。

### 隨主軌移動：在 `follow_main` 的守門之後加一個呼叫

在 `follow_main` 的 `if !timeline.linkage || main != Some(lane) { return; }` 之後、`match ripple` 之前，加一行 `markers::follow(timeline, &ripple)`。這樣就有幾個好處：

- 所有呼叫點（ripple delete、trim、freeze、`ripple_room_for`、`make_room`）自動涵蓋，不必逐一掛。
- 「其他 lane 的 ripple 不動」與「linkage 關閉不動」直接沿用同一個守門。
- 既有分支一行不改。

`markers::follow` 用與 clip 相同的公式：插入時 `time >= at - JOIN_EPSILON` 的順移 `length`（`length <= 0` 不動）；移除時先濾掉空範圍，`time` 在某範圍起點之後的減去 `removed_before(spans, time)`，下限 0。點落在範圍內時，`removed_before` 只算到 `time` 為止，結果正好是剪點，所以「落到剪點、不刪除」不需要特別分支。clip 規則裡「完全落在範圍內的 Text 刪除」不適用於 marker（D-2 明說不刪）。

為了共用公式，`clips.rs` 的 `removed_before` 與 `JOIN_EPSILON` 由私有改為 `pub(super)`，只改可見性，不改行為。替代方案是在 `markers.rs` 複製一份（約 15 行），被否決：兩份公式日後可能分歧，marker 就會和 clip 落在不同位置。

### 改速：範圍內的 marker 依 `Retime` 重映射

D-2 只寫了插入與移除，但它也說 marker 與其他 lane 的 clip 用同一套規則；而 D-3（linked-retime）已讓其他 lane 上完全落在被改速 clip 舊範圍內的 clip 依舊→新時間對應重映射。marker 是放在某個畫面上的點（「這裡開始講法則 01」），所以採用相同處理：`time` 在 `[start - TOUCH, old_end + TOUCH]` 內的 marker，經 `Retime` 的對應移到新位置。若只套上游的「加速等同移除舊範圍尾端」，加速 ×2 時 2 s 的 marker 會留在 2 s，對不上原本的畫面（應在 1 s）。

- 掛點：`linked_retime::carry` 的守門之後加一行 `markers::carry(timeline, retime)`。`Retime` 新增一個 `pub(super) fn carried_time(&self, t) -> Option<f64>`：`t` 在舊範圍內（含 `TOUCH` 容差）時回傳私有 `at(t)` 的結果，否則 `None`。`at` 本身不改。
- 順序沿用 `make_room`：加速先 `carry` 再 `follow_main`，減速先 `follow_main` 再 `carry`，所以同一個 marker 不會被移兩次（重映射後的 marker 落在新範圍內，不會再被 ripple 的範圍碰到；減速時被 ripple 順移的 marker 已在舊範圍之外）。
- 舊範圍終點上的 marker（也是下一段的起點）：加速時被 `carry` 移到新終點，之後 ripple 的移除範圍從新終點開始（嚴格大於才移），不再移動；減速時先被 ripple 順移到新終點，已在範圍外，`carry` 不碰。兩者都落在新終點。
- 替代方案：改速時 marker 只跟上游的插入／移除走。被否決，理由如上。

### 章節文字：`timeline.chapters`

- 只取 `kind == chapter`，依 `time` 穩定排序（同時間保留插入順序）。
- 時間戳：`floor(time + 1e-6)` 秒。用 floor 而不是四捨五入，章節才不會比內容晚開始；加 1e-6 是因為位移後的浮點數（例如 5.9999999999）不該掉一秒。
- 格式選 YouTube 慣例：不滿一小時寫 `M:SS`（`0:00`、`12:34`），一小時以上寫 `H:MM:SS`（`1:02:05`），逐行判斷。YouTube 接受同一份說明裡混用兩種寫法，而且這樣第一行一定是 `0:00`。
- 標題中的空白（含換行）壓成單一空格並去頭尾，避免一個 label 拆成兩行章節。
- 第一個章節不在 `0:00`（例如主軌開頭插入片頭後，0 s 的章節被順移）或沒有任何章節時，拒絕並說明原因與第一章的時間戳。不自動補「0:00 Intro」，也不把第一章硬改成 0:00：前者是替使用者決定內容，後者會讓章節對不上畫面。agent 收到錯誤後，可以加一個 0 s 的章節，或把第一章移到 0。
- 回傳 `{text, chapters: [{markerId, time, stamp, label}]}`：`text` 給人貼上，`chapters` 給 agent 對照。
- 檔案由呼叫者寫；`export.run` 不動（BOUNDARIES c 表 #8 的 non-goal）。
- 放在 concat-project（`markers::chapters`），API 只負責找專案與時間軸，所以格式可以不經 API 直接測試。

### MCP 工具與摘要

- `marker_add` 是 `command(...)` 工具，`timeline_chapters` 是 `method(..., Raw).reading()`，都加在 `catalogue()` 的最後（e5：熱點檔只新增）。
- 移動與刪除不另開工具，走 `edit_apply` 的 `updateMarker`／`removeMarkers`，並在 `marker_add` 的說明中寫明。原因：既有測試 `the_tool_list_fits_an_agents_context` 把所有工具 schema 的總長限制在 170,000 bytes 以下。四個工具時總長 171,659（實測），超出上限；拿掉 `marker_update` 與 `markers_remove`、縮短指令說明後通過。這個上限是保護 agent 的 context，不改它的斷言。代價：agent 移動 marker 時要用 `edit_apply` 的 op 名稱，而不是專用工具。
- `summary::view` 在作用中的時間軸有 marker 時，於 `timeline.markers` 列出 `{id, time, label, kind}`（依時間排序，`time` 取 4 位小數，與 clip 相同）；沒有時不出現，既有摘要不變。agent 才看得到剛加的 marker，journey 也才能斷言位置。
- 不新增 `version` 的 capability 名稱：舊視窗會以「未知的 method／op」拒絕，訊息已足夠；改 `CAPABILITIES` 常數會改到既有行，且既有測試 `version_names_what_the_build_serves` 斷言整個列表。

### 熱點檔只新增

`commands/mod.rs`：新 `mod markers;`、`Command` 尾端三個 variant、`apply` 的一個路由分支、`has_non_finite` 的一個分支、`adopt_project` 的一個迴圈。`message.rs`：`Request` 與 `Reply` 尾端各一個 variant、新的回覆型別。`tools.rs`：`catalogue()` 尾端兩個工具、測試樣本兩筆、一個新測試，`run` 不需改（走既有的 `Method`／`Command` 分支）。收尾以 `git diff main -- <三個熱點檔>` 檢查沒有 `-` 行。

## Implementation Contract

**Behavior：**

- agent 呼叫 `marker_add { path, time, label, kind?, timelineId? }` 得到 `createdId`，`timeline_read` 的摘要多出 `markers`。`edit_apply` 的 `updateMarker` 移動／改名，`removeMarkers` 刪除；`edit_undo`／`edit_redo` 各一步。
- linkage 開時，主軌的 ripple delete、rippled trim、freeze、加 clip 讓位、改速會移動 marker（規則見 spec）；其他情況 marker 不動。
- `timeline_chapters { path, timelineId? }` 回 `{text, chapters}`；不改專案、不改 undo、不改未存狀態。

**Interface / data shape：**

- 文件：`timelines[].markers: [{id: "mk7", time: 65.4, label: "法則 01", kind: "chapter"}]`，空時不寫。
- 指令（`edit.apply` 的 `command`）：`{"op":"addMarker","timelineId"?,"time","label","kind"?}`、`{"op":"updateMarker","markerId","time"?,"label"?,"kind"?}`、`{"op":"removeMarkers","markerIds":[...]}`。
- RPC：`{"method":"timeline.chapters","path","timelineId"?}` → `{"text": "0:00 Intro\n1:05 法則 01", "chapters": [{"markerId","time","stamp","label"}]}`。
- Rust：`concat_project::model::{Marker, MarkerKind}`；`concat_project::commands::chapters(&Timeline) -> Result<Chapters, ChaptersError>`。

**Failure modes：**

- 不存在的 timeline／marker id：編輯指令是 no-op（`applied: false`）；`timeline.chapters` 回 `not_found`。
- 沒有章節、第一章不在 0:00：`timeline.chapters` 回 `invalid`，訊息說明原因與時間戳。
- NaN/∞ 的 `time`：編輯被拒絕（`NotANumber`）。
- 壞的 marker 項目：讀檔時靜默丟棄該項，整檔照常開啟。

**Acceptance criteria：**

- `cargo test -p concat-project` 的新測試：三種編輯的 undo/redo、no-op 不留 undo、D-2 四條、改速兩向、舊檔三項相容、章節格式／排序／拒絕。
- `cargo test -p concat-api`、`-p concat-mcp` 的新測試：`timeline.chapters` 的回覆與錯誤、工具樣本符合 schema、摘要列出 marker。
- `cargo test --workspace`（scratch HOME）全綠，既有測試不改斷言。
- `git diff main -- src/crates/concat-mcp/src/tools.rs src/crates/concat-project/src/commands/mod.rs src/crates/concat-api/src/message.rs` 沒有刪除行。
- verify-concat journey `markers-chapters.json` 在 headless 實跑 PASS；把 `follow_main` 的掛點拿掉重建後同一個 journey FAIL。

**Scope：**

- In：`model.rs` 的型別與欄位、`commands/markers.rs`（新）、`follow_main` 與 `carry` 各一個呼叫、`removed_before`／`JOIN_EPSILON` 的可見性、`Retime::carried_time`、`AddTimeline`、`timeline.chapters`、兩個 MCP 工具、摘要、`docs/MCP.md`、templates spec 的 Known Gaps、新 journey。
- Out：GUI（slint、尺規、`concat/src`）、`export.run`、clip-timing spec、BOUNDARIES、5.4 的 overlay。

## Risks / Trade-offs

- [R1 舊版剪接不移動 marker] 舊版 Concat 會把 `markers` 留在 `extra` 原樣寫回，但剪接時不移動，回到新版時章節會錯位 → 記入 spec Known Gaps；使用者的主要操作者是本 fork 的 agent，舊版少見。
- [改速重映射是 D-2 之外的推論] D-2 只寫插入與移除 → design 寫明理由並有測試；若使用者想要上游行為，只要拿掉 `carry` 裡的一行。
- [floor 時間戳] 0.9 s 的章節寫成 `0:00`，與 0 s 的章節同一戳記 → 不合併、不報錯，照實輸出；呼叫者從 `chapters[].time` 看得到原值。
- [第一章不在 0:00 就拒絕] 開頭插入片頭後，agent 會先拿到錯誤 → 訊息說明怎麼修（在 0 s 加章節或移動第一章）。
- [上游未同步] 本分支落後 `origin/main`，BOUNDARIES g1 要求 propose 前同步 → 由指揮官決定何時合併；本 change 的掛點都在 `follow_main` 與 `carry` 的守門之後，上游若改這兩處需重新檢查。
- [熱點檔衝突] 三個熱點檔只在尾端新增 → 與其他 change 合併時只會有尾端的鄰接衝突。
