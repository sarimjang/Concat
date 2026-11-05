## Why

AI 經 MCP 剪 YouTube 時，章節時間目前由外部腳本從 editmap 重算，每剪一次就要重跑（concat-egy.5.2）。時間軸本身沒有 marker（templates spec「Timeline data model carries no markers」），所以章節無法存在專案裡、也不會跟著剪接移動。D-2 已決 (a)：marker 用 `timelineTime` 絕對時間，跟著主軌的 `linkage` 移動。之後的 `chapter-overlay-clip`（concat-egy.5.4）也要讀這些 marker。

## What Changes

- `Timeline` 新增 `markers`：每個 marker 是 `{id, time, label, kind}`，`time` 是 `timelineTime` 秒，`kind` 是 `chapter` 或 `note`。沒有 marker 的時間軸在文件中不寫這個欄位；壞的項目讀檔時只丟掉那一項。
- 三個可 undo 的編輯指令：`addMarker`、`updateMarker`（移動、改名、改種類）、`removeMarkers`。
- marker 依 D-2 跟著主軌的 `linkage` 移動：主軌插入時，插入點之後的順移；主軌移除時，範圍之後的回移，落在範圍內的落到剪點，不刪除；其他 lane 的 ripple 或 `linkage` 關閉時不動。主軌改速時，落在被改速 clip 舊範圍內的 marker 跟 linked-retime 的 clip 一樣，依舊→新時間對應重映射。
- 唯讀 RPC `timeline.chapters`（MCP `timeline_chapters`）：回傳 YouTube 章節文字，每行 `時間 標題`，第一行是 `0:00`。檔案由呼叫者寫。
- MCP 新增 `marker_add` 與 `timeline_chapters`；移動與刪除走 `edit_apply` 的 `updateMarker`／`removeMarkers`（工具清單有大小上限，見 design）。`timeline_read` 的摘要在有 marker 時列出 marker。
- templates 的「Timeline data model carries no markers」移除，改由新 capability `timeline-markers` 定義。

## Owns

- `timeline-markers`（新 capability）
- `templates`：只限「Timeline data model carries no markers」這一條 requirement，以及 Known Gaps 中 concat-egy.5.2／5.1 的那一條

## References

- `clip-timing`：ripple 的觸發點與「Linked lanes follow the main lane」的規則（marker 套用同一套位移，clip-timing 本身不改）
- `time-mapping`：改速時的舊→新時間對應（linked-retime 的 `Retime`）
- `export-pipeline`：`timelineId` 的命名與「不存在的 timeline 要拒絕」的慣例

## Non-goals

- `export.run` 產生章節檔（章節文字只走唯讀 RPC/MCP，檔案由呼叫者寫）
- 章節 overlay／進度條（→ `chapter-overlay-clip`，concat-egy.5.4）
- GUI 尺規上顯示或拖曳 marker（→ concat-egy.5.3）
- marker 錨定到 clip（D-2 的 (b)、(c)）
- 修改 clip-timing 的 ripple 規則或 `follow_main` 既有分支的行為
- 其餘見 design.md 的 Goals / Non-Goals

## Capabilities

### New Capabilities

- `timeline-markers`: 時間軸 marker 的資料模型、讀檔相容、編輯指令與 undo、依 `linkage` 隨主軌剪接移動、唯讀的 YouTube 章節文字

### Modified Capabilities

- `templates`: 移除「Timeline data model carries no markers」（由 `timeline-markers` 取代）；Known Gaps 移除 concat-egy.5.2／5.1 的條目

## Impact

- `src/crates/concat-project/src/model.rs`：`Marker`、`MarkerKind`、`Timeline.markers`
- `src/crates/concat-project/src/commands/markers.rs`（新）：指令、隨 ripple 與改速移動、章節文字
- `src/crates/concat-project/src/commands/mod.rs`：只新增（模組宣告、variant、路由、`has_non_finite` 分支、id 收養）
- `src/crates/concat-project/src/commands/clips.rs`：`follow_main` 只加一個呼叫；`removed_before` 與 `JOIN_EPSILON` 改為 `pub(super)`
- `src/crates/concat-project/src/commands/linked_retime.rs`：`carry` 只加一個呼叫，`Retime` 加一個 `pub(super)` 存取
- `src/crates/concat-project/src/commands/timelines.rs`：`AddTimeline` 的 struct literal 補 `markers`（新時間軸不複製 marker）
- `src/crates/concat-api/src/message.rs`、`src/crates/concat-api/src/lib.rs`：`timeline.chapters`（只新增）
- `src/crates/concat-mcp/src/tools.rs`（只新增）、`src/crates/concat-mcp/src/summary.rs`
- `docs/MCP.md`、`docs/spectra/specs/templates/spec.md` 的 Known Gaps
- 新 journey `.claude/skills/verify-concat/features/journeys/markers-chapters.json`
- 預估 diff 900–1,400 行（含 spec 文件與測試；估計值，收尾時以 `git diff --shortstat main` 實測記入 tasks）
