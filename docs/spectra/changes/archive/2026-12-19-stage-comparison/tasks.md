## 1. 階段身份

- [x] 1.1 對應「Stages are identified before they are compared」：以發行身份與成品摘要識別；同摘要回空比較；不同專案拒絕。以同摘要、不同專案兩個紅測驗證。

## 2. 四份報告

- [x] 2.1 [after: 1.1] 對應「Four reports stay separate」：偏好、技術、成本、失敗各自欄位，不合併；缺量測為 Unknown。以技術阻塞但偏好較高、成本 10.0 對 8.0 兩個測例驗證。

## 3. 歸因與保留

- [x] 3.1 [after: 2.1] 對應「A difference is attributed only with causal evidence」與「Every report is kept and the result is deterministic」：無因果證據只標觀察；失敗報告保留；同輸入相等。以順序與長度同時不同、重播兩個測例驗證，並核對 `spectra coverage stage-comparison` 無缺漏。
