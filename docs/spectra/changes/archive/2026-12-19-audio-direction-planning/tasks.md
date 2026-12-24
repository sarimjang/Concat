## 1. 語音與 ducking

- [x] 1.1 對應「Speech is protected and never ducked」與「Only an independent music part is ducked, and only with rights」：語音樣本不得改變、只 duck 獨立音樂、混合軌回限制、無權利拒絕。以純旁白、語音前後增益、混合軌、未授權音樂四個紅測驗證。

## 2. 音效與量測

- [x] 2.1 [after: 1.1] 對應「Cues land on what is seen」與「Loudness and peak are checked against the actual measurement」：音效對事件並分類；LUFS／峰值引用 Q1，缺量測回 Unmeasured，超限拒絕，外來 meter 不採用。以差一幀、無報告、超峰值、外來 meter 四個測例驗證。

## 3. 只出候選與重播

- [x] 3.1 [after: 2.1] 對應「Only candidates are returned, deterministically」：不套用、不寫時間軸、同輸入相等、版本改變重算。以重播與版本改變兩個測例驗證，並核對 `spectra coverage audio-direction-planning` 無缺漏。
