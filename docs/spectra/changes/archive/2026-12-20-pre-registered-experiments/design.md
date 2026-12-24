## Context

P0 已整理 Threads 欄位與可信度；S5a 提供發行身份；S2／S3 提供剪輯診斷與策略。S7 只登記與檢查，不抓資料、不操作帳號。

## Goals / Non-Goals

**Goals:** 事前登記、單一變因、明確成功／失敗、相同觀察窗、不可得指標誠實標示、因果語氣受限、身份綁定、決定性。

**Non-Goals:** 不改 S5a／S2／S3、不改 MCP／API／時間映射／幀格、不新增依賴、不連網、不操作帳號、不做統計檢定或顯著性宣告。

## Decisions

1. **登記型別**：`Experiment { hypothesis, variable, control, success, failure, sample, window, registered_at, release, artifact }`；缺任一即拒絕。
2. **單一變因**：登記時固定一個變因；後續若改動其他面向（開場、配樂、長度），視為新實驗，需重新登記。
3. **不可得指標**：以 `NotEvaluable { field, why }` 表示；不得填 0，也不得把 `views` 當完播。
4. **觀察窗**：只接受窗內資料；lifetime 累計不得回推窗口。
5. **因果語言**：只有已登記且有分派的比較可標 `Causal`；其他標 `Descriptive`。
6. **身份**：綁 S5a release 與 artifact digest；不同 project 拒絕。
7. **決定性與版本**：固定排序，同輸入相等；舊版拒絕。

## Implementation Contract

只新增 `concat-project` 模組與匯出；不改熱點語意、不新增 MCP／API。不得 `unsafe`、`allow` 或新依賴。

## Risks / Trade-offs

- 過度嚴格會讓小型實驗難登記；以最小欄位處理。
- 平台欄位不可得時只能標不可評估；不以代理指標冒充。
- 樣本太小不能做結論；本版不宣稱顯著性。

## Migration Plan

純加法，無格式遷移；移除模組即回舊行為。

## Open Questions

- 樣本數與檢定方法由誰定？本版只記錄，不判斷顯著性。
