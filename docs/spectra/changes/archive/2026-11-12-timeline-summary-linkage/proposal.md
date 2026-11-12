## Why

Agent 透過 MCP 改速、ripple 刪除或 trim 主軌之前，會先用 `timeline_read` 看時間軸。目前摘要不回報時間軸的 linkage 開關（`Timeline.linkage`，預設開，由 `setTimelineLinkage`／MCP `timeline_linkage` 設定），所以 agent 無法事先知道：這次編輯會不會讓其他 lane（字幕、標題、疊圖、聲音）跟著主軌移動或重映射。它只能編輯之後再讀一次摘要比對，或照 `timeline_linkage` 說明假設預設值。concat-egy.3.16 的 agent 影響之一，記於 concat-egy.3.18。

## What Changes

- `timeline_read` 回傳的摘要，在 `timeline` 層新增布林欄位 `linkage`：作用中時間軸的 `Timeline.linkage`。文件裡沒寫（預設開）時為 `true`。
- `timeline_read` 的工具說明新增一句，說明 `linkage` 的意思（BOUNDARIES e5：只新增，不改既有文字的順序與名稱）。
- 其他回傳摘要的工具（每個編輯工具都回傳完整摘要）也因此帶出 `linkage`，不需另外改。

## Owns

- `time-mapping`：只限 requirement「MCP timeline summary exposes clip timing and speed curve」（BOUNDARIES b 表 ④）。

## References

- `clip-timing`：`linkage` 的語意與 `setTimelineLinkage` 指令（由 linked-retime 與上游 1385c36b 定義，本 change 只讀取）。

## Non-goals

- 改變 linkage 的行為或預設值。
- 每個指令各自的 rippleScope。
- GUI 的任何改動。
- 摘要的其他欄位。

## Capabilities

### New Capabilities

（無）

### Modified Capabilities

- `time-mapping`：requirement「MCP timeline summary exposes clip timing and speed curve」加上摘要的 `timeline.linkage`。

## Impact

- 程式：src/crates/concat-mcp/src/summary.rs（`view` 的 timeline 層）、src/crates/concat-mcp/src/tools.rs（`timeline_read` 說明加一句與一個測試）。
- 規格：docs/spectra/specs/time-mapping/spec.md。
- 文件：docs/spectra/BOUNDARIES.md（b 表 time-mapping 第 ④ 段、c 表 #22，已在本 change 建立前加入）。
- API 相容性：只新增欄位；讀摘要的舊呼叫者不受影響。預估 diff 30–60 行（含測試，估計值，以實作後的 git diff --stat 確認）。
