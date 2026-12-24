## 1. 計畫與兩案

- [x] 1.1 對應「A plan is read-only and cites the evidence of every shot」：實作 `EditPlan` 與逐鏡 `Shot`，由既有 S0/S1/S2/S3 結果產生原序與成果先行兩案，不寫專案。以 `edit_plans` 定向測試驗證兩案步驟集合相同、順序不同、無專案副作用，以及同輸入逐欄相等。

## 2. 不代推與整案拒絕

- [x] 2.1 [after: 1.1] 對應「Never infer what the evidence does not say」：無聲操作受保護、框位只作焦點不留視線、貼文主張與證據分欄、缺拍另列。以靜音 3 秒、框位 (10,20)、無影片證據的修正主張三個測例驗證。
- [x] 2.2 [after: 2.1] 對應「Refuse the whole plan when evidence is incomplete」：跨 occurrence、越界、倒置、版本不符或缺關鍵步驟時整案拒絕且不回傳部分步驟。以兩個有效加一個越界步驟、舊 comparison 對新 index 兩個測例驗證。

## 3. 替代與版本

- [x] 3.1 [after: 2.2] 對應「Alternatives survive with their verdicts」與「The same evidence gives the same plan」：保留被否決與無效果的替代，不得升為必要步驟；證據改一幀時計畫必須不同或拒絕。以 Tighten 被 veto、span 18.0→17.999 兩個測例驗證，並核對 `spectra coverage director-edit-plan` 無缺漏。
