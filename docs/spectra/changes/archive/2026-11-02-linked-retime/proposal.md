## Why

AI 經 MCP 依轉錄把字幕放在主軌影片上，接著用 `clip_speed` 加速，字幕會被靜默刪除或錯位（concat-egy.3.16，2026-10-26 實測）：主軌 4 s 片段上有字幕 0.5–1.5、2.5–3.5、4.5–5 s，`clip_speed ×2, ripple:true` 之後，第一條留在 0.5 s（對不上語音），第二條被刪除，第三條移到 2.5 s。上游 linkage（1385c36b）只用「插入／移除」描述主軌的變化，改速被當成「移除舊範圍尾端」；改速其實是把片段內的畫面壓縮或拉長，片段上方的字幕、馬賽克、徽章應該跟著畫面走。D-3 已決 6（user 2026-10-27）：完全落在被改速 clip 舊範圍內的其他 lane clip，依舊→新的時間對應重映射。

## What Changes

- linkage 開啟、改速的是主軌（`Timeline::background_lane`）上的 clip、且改速讓其他 lane 跟著動（`ripple` 且長度有變，或變長推開後面的 clip，與上游 linkage 的觸發條件相同）時：其他 lane 上**完全落在該 clip 舊範圍內**的 clip，起點與終點依被改速 clip 舊→新的時間對應移動（等速為比例縮放，曲線用引擎的 `source_time_at` 與 `timeline_time_of`），**不刪除**。
- 被重映射的 clip：`fadeIn`／`fadeOut` 依長度比例縮放並以新長度夾限；長度不低於 `MIN_CLIP_DURATION`；曲線對應下 keyframe 的 `at` 依同一對應換算（仍是 clip 長度的比例，不改語意）；`Video`／`Audio` 另把 `speed`（與自己的曲線）乘上同一倍率，保持素材範圍不變，倍率超出 0.0625–16 時改走上游規則。
- 跨越變更點的 clip、在被改速 clip 之後的 clip、其他 lane 改速、linkage 關閉：行為與改動前相同。
- MCP `clip_speed` 的說明補一句：linkage 開啟時，主軌改速會讓其他 lane 上範圍內的 clip 跟著畫面重映射。
- 改速與重映射是同一個 edit，一步 undo。

## Non-Goals (optional)

見 design.md 的 Goals / Non-Goals。

## Capabilities

### New Capabilities

（無）

### Modified Capabilities

- `clip-timing`：「Lane follows a retimed clip (make_room)」與「Linked lanes follow the main lane」加入範圍內 clip 的重映射；「MCP clip_speed forwards to setClipSpeed」的說明改為提及 linkage；Known Gaps 移除 concat-egy.3.2 與 3.16 的刪除條目，3.16 的 agent 可見性條目縮小為 `timeline_read` 未回報 linkage。

## Impact

- `src/crates/concat-project/src/commands/linked_retime.rs`（新）：時間對應 `Retime`、範圍內 clip 的選取與重映射。
- `src/crates/concat-project/src/commands/properties.rs`：`make_room` 改收被改速 clip 改動前的快照，並在上游 linkage 前後各一個呼叫點；`SetClipSpeed`／`SetClipSpeedCurve` 傳入快照。
- `src/crates/concat-project/src/commands/mod.rs`：只新增一行模組宣告（e5）。
- `src/crates/concat-project/src/lib.rs`：新測試（不改既有測試）。
- `src/crates/concat-mcp/src/tools.rs`：只在 `clip_speed` 說明字串尾端加一句（不改名稱、位置、分派，e5）；`docs/MCP.md` 同步。
- `follow_main`（`concat-project/src/commands/clips.rs`）不改；ripple delete、trim、freeze、加 clip 的 linkage 規則不變。
- 新增 journey `.claude/skills/verify-concat/features/journeys/linked-retime.json`。
- 預估 diff 600–1,100 行（含 spec 文件；估計值，收尾時以 `git diff --shortstat 94cbae17` 實測記入 tasks）。
