## 1. 三態與真零

- [x] 1.1 對應「Every value has a state, a source and a time」：Observed／Carried／Missing 三態，缺值不補零，真零需來源與時間。以預填 shares=0、平台回 0 兩個紅測驗證。

## 2. 校正與相容

- [x] 2.1 [after: 1.1] 對應「A later capture corrects without erasing」與「Old fields map by name and unknown fields are kept」：保留全部擷取、最新另標；未知欄位保留。以兩次擷取、未知欄位兩個測例驗證。

## 3. 身份與窗口

- [x] 3.1 [after: 2.1] 對應「Identity is the account and the post, not a file or a time」與「A lifetime value does not fill a window」與「The history is deterministic」：同貼文不同帳號分開、lifetime 不填窗口、重播相等。以三個測例驗證，並核對 `spectra coverage ak-history-corrections` 無缺漏。
