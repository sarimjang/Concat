## 1. 次數與可修性

- [x] 1.1 對應「At most one repair per verification flow」與「Only a certain, authorised technical problem is repaired」：第二次拒絕、不因審查或版本重置、隱私優先、蓋住成果不接受。以第二次請求、隱私 Blocked 加字幕問題、修完遮住成果三個紅測驗證。

## 2. 重驗

- [x] 2.1 [after: 1.1] 對應「Re-verification uses the same plan and thresholds」：同計畫同門檻、原問題消失且無新非通過才接受、舊報告不重算。以仍失敗、出現第二問題兩個測例驗證。

## 3. 版本與重播

- [x] 3.1 [after: 2.1] 對應「Every version is kept」與「A changed version is refused and a replay changes nothing」：Before／Failed／單一 Accepted；版本改變拒絕；重播無變更。以兩個接受、版本改變、重播三個測例驗證，並核對 `spectra coverage repair-and-reverify` 無缺漏。
