## 1. 映射

- [x] 1.1 對應「Only heard beats are mapped, through the existing time mapping」：以 S1 span 與既有映射定位拍點，半開邊界、多 occurrence、曲線變速皆正確。以端點拍、重用 media、曲線變速三個紅測驗證。

## 2. 保守提示

- [x] 2.1 [after: 1.1] 對應「Weak, absent or unstable beats do not force a cut」與「A conflict is a hint, never a cut」：弱拍降權、無拍／靜音／不穩不加、衝突只提示。以單一弱拍、靜音、語音重疊三個測例驗證。
- [x] 2.2 [after: 2.1] 對應「A section's period stays in the source domain」：週期不得當 timeline 週期或 clipFraction。以兩個 section 週期 24,000 與 19,200 的變速案例驗證。

## 3. 版本與重播

- [x] 3.1 [after: 2.2] 對應「The same evidence gives the same hints」：同輸入逐欄相等、校正後重算、舊版拒絕。以校正前後與舊版本兩個測例驗證，並核對 `spectra coverage beat-cut-mapping` 無缺漏。
