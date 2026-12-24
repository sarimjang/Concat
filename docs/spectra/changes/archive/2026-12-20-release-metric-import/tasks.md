## 1. 快照與去重

- [x] 1.1 對應「Only an authorised report is imported, keyed and deduplicated」：授權檢查、四元鍵去重、修訂保留舊快照。以同快照兩次、後續擷取兩個紅測驗證。

## 2. 口徑與未知

- [x] 2.1 [after: 1.1] 對應「Incomparable numbers are never mixed」與「What was not provided is unknown」：不同分母／自然付費／窗口不得混算；未提供為 Unknown；全片不得推逐秒。以三測例驗證。

## 3. 衝突、移除與身份

- [x] 3.1 [after: 2.1] 對應「Conflicting values in one window keep their sources」與「Account data and derived samples can be removed」與「An unbound post is for choosing a topic, not for measuring an edit」與「The import is deterministic」：衝突並留、移除並回報、未綁成品不計成效、重播相等。以四個測例驗證，並核對 `spectra coverage release-metric-import` 無缺漏。
