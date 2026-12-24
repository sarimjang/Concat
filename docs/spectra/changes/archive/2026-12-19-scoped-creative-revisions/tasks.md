## 1. 輸入與空差異

- [x] 1.1 對應「A revision names one instance, what changes and what is preserved」與「A repeated request has an empty difference」：缺欄位拒絕、重複要求回空差異。以缺保留項、重複兩個紅測驗證。

## 2. 整批拒絕與歧義

- [x] 2.1 [after: 1.1] 對應「Stale, mismatched, ambiguous or conflicting requests are refused whole」：任一項失敗即全拒、同名不取第一筆且與順序無關。以版本不符、同名兩個測例驗證。

## 3. 保留與依賴

- [x] 3.1 [after: 2.1] 對應「Preserved items do not change」與「An unauthorised instance is not disclosed」與「The same request gives the same difference」：保留項不得改變、只列受影響依賴、未授權不洩漏、同輸入相等。以保留字幕被移動、隱藏實例、重播三個測例驗證，並核對 `spectra coverage scoped-creative-revisions` 無缺漏。
