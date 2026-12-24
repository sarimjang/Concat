## Context

S1 的 `EvidenceSpan` 帶 occurrence、來源與時間 span、可見性與 `ui_refs: Vec<(String, MaskRect)>`；`MaskRect` 在 output-frame 座標。C1 只整理這些觀測，不解碼畫面、不跑 OCR。

## Goals / Non-Goals

**Goals:** 穩定目標鍵、半開可見區間、信心與證據、歧義與缺測明示、未授權不洩漏、可重播。

**Non-Goals:** 不做 OCR／模型、不改 S1、不追蹤像素、不構圖、不寫時間軸、不改 MCP／API／時間映射／幀格、不加依賴。

## Decisions

1. **身份來自多項證據**：文字、外形比例、相對位置與相鄰幀的一致性共同決定；單一 OCR 字串不足以認定同一目標。
2. **可見區間半開**：`[start, end)`；遮擋、離開畫面即結束；不得跨缺口插值成一段。
3. **歧義不猜**：同名多目標回 `Ambiguous { candidates }`，不取第一筆。
3. **文字改變相反對處理**：外形相同而文字大變記 `Conflict` 並列兩種解釋；文件明示不是自動認定新目標。
4. **隱私優先**：未授權目標回 `Unavailable`，不含鍵、文字或位置；不因查詢大小或順序洩漏。
5. **版本與決定性**：綁 S1 版本；同輸入逐欄相同；證據改變即重算或拒絕。

## Implementation Contract

只新增 `concat-project` 模組與匯出；不改熱點語意、不新增 MCP／API。不得 `unsafe`、`allow` 或新依賴。

## Risks / Trade-offs

- 相似按鈕可能被合併或分裂；以 Conflict 而非靜默選擇。
- 文字是主要線索時容易把不同目標當同一；以多項證據與反例測試。
- 只在已知 ui_refs 上工作；沒有 OCR 就無法發現未被 S1 觀測的目標。

## Migration Plan

純加法，無格式遷移；移除模組即回舊行為。

## Open Questions

- 目標身份的相似度門檻由誰提供？本版要求呼叫端宣告，不自設隱藏常數。
