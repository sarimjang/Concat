## 1. 逐尺寸條件

- [x] 1.1 對應「Each declared size gets its own conditions」：四個尺寸各自求條件，最小可讀高度由呼叫端宣告。以橫式設計放到直式、四尺寸文字高度兩個紅測驗證。

## 2. 必要項與衝突

- [x] 2.1 [after: 1.1] 對應「Essential information is never shrunk or cropped」與「Conflicts are explicit and only affected conditions change」：無解即拒絕並點名必要項；衝突全列；改一角色只動相關條件。以授權選項放不下、改冷暖不動剪點兩個測例驗證。

## 3. 綁定與版本

- [x] 3.1 [after: 2.1] 對應「Only existing owners are bound」與「The same input gives the same constraints」：缺能力回 NeedsCapability、不另建服務；同輸入相等、改尺寸即重算。以缺文字能力、改尺寸兩個測例驗證，並核對 `spectra coverage scene-role-constraints` 無缺漏。
