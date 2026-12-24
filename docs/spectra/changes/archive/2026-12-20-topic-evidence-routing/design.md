## Context

S1 的 `EvidenceSpan` 提供 occurrence、來源與時間、可見性、`transcript_refs`、`ui_refs` 與訊號；S5b 處理平台成效；S3／S2 只使用已標記的證據。P10 只做分流，不新增觀測。

## Goals / Non-Goals

**Goals:** 三類來源分開、文字不升級為證據、缺拍明列、缺聲道不抹正證據、來源與版本可追、決定性。

**Non-Goals:** 不改 S1／S2／S3／E8；不改 MCP／API／時間映射／幀格；不新增依賴；不連網；不操作帳號；不剪輯或發布。

## Decisions

1. **三類封閉標籤**：`Claim`（貼文、回覆、AK 文字）、`Observation`（video-evidence span、UI 區域、transcript refs）、`Stat`（平台欄位）。一個項目只有一個標籤。
2. **不得升級**：`Claim` 永不轉成 `Observation`；互動數永不轉成留存或理解。
3. **缺拍清單**：主張若無對應觀測，列入 `missing`，不得補造 span。
4. **缺聲道**：`channel_speech` 未知只讓覆蓋標不完整，既有正證據保留。
5. **來源與版本**：每項記貼文 id、span occurrence、統計欄位與版本；舊版拒絕。
6. **決定性**：固定排序，同輸入相等。

## Implementation Contract

只新增 `concat-project` 模組與匯出；不改熱點語意、不新增 MCP／API。不得 `unsafe`、`allow` 或新依賴。

## Risks / Trade-offs

- 貼文與影片可能無法自動對應；寧可列缺拍。
- 統計是 lifetime 累計；不推時間窗。
- 分流後仍可能被誤用；以標籤與反例限制。

## Migration Plan

純加法，無格式遷移；移除模組即回舊行為。

## Open Questions

- 主張與觀測的對應是否需人工確認？本版只列缺拍，不自動配對。
