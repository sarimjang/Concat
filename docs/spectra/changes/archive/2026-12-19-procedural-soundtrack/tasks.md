## 1. 可重製合成

- [x] 1.1 對應「The same description gives the same sound」：以種子與參數產生 PCM，輸出位元組與摘要。以同種子重播、不同種子兩個紅測驗證。

## 2. 權利與界限

- [x] 2.1 [after: 1.1] 對應「Only owned synthesis, with recorded rights」與「Bounded and without clipping」：外部樣本拒絕、長度上限、保留餘裕不削波、回報峰值。以外部樣本、超長、大聲混合三個測例驗證。

## 3. 只回資產

- [x] 3.1 [after: 2.1] 對應「Assets are returned, never placed」：不建時間軸項目、不改 SoundLayer。以一個測例驗證，並核對 `spectra coverage procedural-soundtrack` 無缺漏。
