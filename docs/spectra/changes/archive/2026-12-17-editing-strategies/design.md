## Context

本機 Tier 2。S0 的 editingProfile 是當次要求，S2 回傳借用的 S1 觀測或棄答。診斷不是可套用命令，熱門貼文也不是留存資料。這一層只負責策略比較，S4a 才組分鏡。

## Goals / Non-Goals

**Goals:** 同組教學步驟可比較敘事與構圖；核實畫面、保留選項、標示重排或示意，對缺測明確說明。

**Non-Goals:** 不寫入專案、不自動取字或判定語義、不推論真人成效，不讀私人資料或整合未實作的 P10/E8。

## Decisions

### 依現行證據比較開場

採用單一 compare 入口而非讓呼叫端拼接可自行改寫的 Diagnostic。每步用原 Probe 呼叫 diagnose，沿用 timelineTime、sourceTime、output-frame 及規則版本。問題取自缺前情，成果取自首次結果；對照須有明確核實的前提與成果配對，不能因時間先後推斷因果。將開場提示與維持原序的正片分開；所有證據都保留，不刪段。

### 先保護資訊再組合樣式

每步附本機覆核資料，作用域限同一 Probe；封裝在該觀測內，不接收任意新時間或區域。原貌永遠是保留選項，遮蔽不解除。跨窗示意只列實證步驟，不合成新點擊或結論。先看能否讀，再看是否漏看，最後才選動態。短邊 360 像素（含）是本版可反證的小螢幕假設，不是人眼通用門檻。冷暖是可混搭角色，不是唯一勝者。

## Implementation Contract

- `editing_strategies::compare(profile, index, privacy_resolved, brief, steps) -> Result<Comparison, Block>`，借用 Profile、VideoEvidenceIndex。Brief 指定偏好開場、可選對照配對與經授權的歷史摘要。Step 包含 S2 Probe、已確認的細節、重要性、選項與閱讀餘裕。這些是合成或人工觀測，非 S3 產生的辨識結果。
- 輸出策略版本、三種開場的證據索引或拒絕理由、選擇、原序逐步診斷與保護、呈現標示、引導、可混合角色、可選歷史的格式來源樣本限制。僅 ExcessWait 比較保留過程的加速，不給倍率。缺 E8 不影響規劃；不支援的參考版只列版本與拒絕理由。
- 隱私、缺測、綁定、位置、畫面錯誤整批拒絕；無步驟或順序重疊拒絕。Rule 或 Unsupported 原貌保留，附原因，不能當開場證據。文字、跨窗及選項核實不足待確認；保護原版不代表可公開。
- 依 spec 實跑 cargo test --offline --locked -p concat-project editing_strategies、比對相同時間、音訊與字幕的合成教學控制組。核對 coverage、審查、主樹品質門檻。不增加外部存取、寫入、格式或依賴。

## Risks / Trade-offs

- 覆核來源可能本身有誤 → 僅接受同一步驟的受信觀測，無法驗證時不提供重建；技術驗片及人工確認仍獨立。
- 每步重驗 S2 有重複掃描 → 這是少量教學步驟比較，不逐幀呼叫。長片效能尚未驗證。
