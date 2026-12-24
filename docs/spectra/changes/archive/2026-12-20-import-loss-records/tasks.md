## 1. 具名遺失

- [x] 1.1 對應「Every loss is recorded」與「Unreadable records are kept in their own words」：每個丟棄或縮短各一筆，附種類、timeline、id、原因、是否留原文、下一步；不可讀紀錄保留原文。以重複 track id、未知 clip kind 兩個紅測驗證。

## 2. 衝突與版本

- [x] 2.1 [after: 1.1] 對應「Field conflicts keep the old value and say so」與「A newer version is refused whole, with the file unchanged」：futureKnob 7 對 9 保留 7 並記衝突；version 3 拒絕且位元不變。以兩個測例驗證。

## 3. 回傳與重播

- [x] 3.1 [after: 2.1] 對應「The records reach the caller」與「The records are deterministic」：呼叫端取得 losses、不只在 log；排序固定、重播相等。以呼叫端回傳、重播兩個測例驗證，並核對 `spectra coverage import-loss-records` 無缺漏。
