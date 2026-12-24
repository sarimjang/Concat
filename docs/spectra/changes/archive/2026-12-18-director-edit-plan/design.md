## Context

S3 的 `Comparison` 已有多種開場、呈現、引導與風格建議，但沒有逐鏡分鏡。S4a 要把證據整理成可比較的計畫，讓 S4b 在明確核准後才建立隔離版。本機時間域由 `source_map::engine_clip`、`Clip::source_time_at`、`Clip::timeline_time_of` 負責；S4a 不另造映射。

## Goals / Non-Goals

**Goals:** 同一組證據產生至少原序與成果先行兩案；每鏡可追溯到 occurrence、span 與診斷；缺證據時整案拒絕而不是補造；替代剪法（含被否決與無效果）完整保留。

**Non-Goals:** 不寫入專案、不預覽、不輸出、不跑 Q1、不選倍率、不改 S2／S3、不判斷因果、眼動、觀眾理解或成效。

## Decisions

1. **唯讀資料型別**：`EditPlan` 只含版本、開場種類、開場、逐鏡、步驟、理由、替代與拒絕。步驟引用既有 `editing_recipes::{Plan, Request}` 與 `fine_cut::Candidate` 的已審查結果，不複製規則。
2. **兩案並列**：成果先行只在有成果證據時成立；否則拒絕並附 `Reason`。兩案的步驟集合相同，只有順序與開場不同，不得為湊兩案而新增步驟。
3. **拒絕優先於風格**：依序檢查隱私與授權、證據版本與 occurrence、span 越界或倒置、必要步驟、E2 veto；任何一項失敗即整案拒絕，不回傳部分分鏡。
4. **逐鏡欄位**：`Shot` 記錄 occurrence、來源與時間 span、`focus: Option<TargetRef>`、`motion: Guide`、`dwell`、`transition`、`evidence`、`locked`、`provenance`。`locked` 是構圖鎖定，不是相機鎖定；兩者不得互相代填。
5. **不代推**：無聲不等於可刪或加速；先後不是因果；框位、遮擋或幾何不是視線；文字主張不是實測。無觀測時欄位為 `None` 或 `Missing`，不得填零或預設。
6. **替代必須保留**：`AlternativeCut` 含名稱、步驟、預期差異、可選 veto 或 reason、`no_effect`；被否決者不得升為必要步驟。
7. **文字轉分鏡**：`claims`、`evidence`、`missing` 三個獨立欄位；貼文原文只作主張，不得寫進 evidence。
8. **決定性**：輸出以固定順序排列（occurrence、時間、步驟名），不依 HashMap 迭代；同一輸入逐欄相等。

## Implementation Contract

範圍只在 `concat-project` 的新模組與匯出。不新增公開 MCP／API。錯誤以既有 `Reason`／`Refusal` 樣式表達；不得 `unsafe`、`allow` 或新增依賴。

## Risks / Trade-offs

- 過度保守會少提案；錯剪與誤導代價更高，接受少而可反證。
- 上游 S2 摘要可能掩蓋單段衝突，必須逐 span 核對。
- f64 微秒與半開端點必須走既有引擎映射，不能自行相加。
- 文字轉分鏡容易把主張當證據；以欄位分離與反例測試。

## Migration Plan

純加法：新增模組與匯出。移除匯出與模組即回舊行為，無資料格式遷移。

## Open Questions

- 原序與成果先行之外，是否還要「問題先行」作為第三案？本版先以兩案驗結構，第三案另案。
