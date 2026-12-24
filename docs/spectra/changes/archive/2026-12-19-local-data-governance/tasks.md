## 1. 撤銷與分區刪除

- [x] 1.1 對應「Revocation and deletion are different」與「Deletion is scoped to one account」：關閉只釋放 claim、刪除只限指定帳號、不刪成品。以關閉後仍在、A 刪 B 不變兩個紅測驗證。

## 2. 刪後不得命中

- [x] 2.1 [after: 1.1] 對應「Nothing is served after a deletion」：快取命中拒絕、晚到結果丟棄。以兩個測例驗證。

## 3. 保留、冪等與回報

- [x] 3.1 [after: 2.1] 對應「Retention and exceptions are named」與「Deletion is idempotent and reports everything」：例外具名、重複刪除無新增、回報完整且不復活。以保留例外、二次刪除兩個測例驗證，並核對 `spectra coverage local-data-governance` 無缺漏。
