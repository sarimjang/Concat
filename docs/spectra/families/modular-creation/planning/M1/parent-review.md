# M1 parent review

三份全文已讀；均沿contract-v1，M0仍為planned且apply須其archive。

- A採用：從空圖以generic ops創作Tile→Pair→第三層，不靠既有clip配方；strict duplicate-key/unknown-field/type驗證；真正cycle與expanded occurrences分開。補足：初始registry須有ordered composition的資料契約，不只是輸出幾個不相干矩形。
- B採用：publish使用已驗證immutable bytes，避免validate後再讀可替換path；ledger-first retry帶canonical intent，不依賴過期handle。拒絕可選mutable workspace alias：v1只使用精確handles，減少不必要CAS表面。
- C採用：definition/blob/font-face身份分離；私有locator不入package；staging→單一可見commit record，讀者只循已commit metadata。外部URL可作非作用性的provenance文字，但不得解參照或fetch；不因含URL文字就錯拒合法來源說明。
- 發布的atomicity限定一個workspace/store authority、可恢復失敗；不宣稱與Project instance或跨crash exactly-once。M5跨authority任務協調不能在M1偷渡。
- 統一epoch失效使用sessionChanged並帶authorityKind，不另造同義workspaceChanged；scoped label衝突名稱在M1固定為labelConflict，不能覆寫不同digest。
- 所有schemas是authorable/structurally-valid，不等於render-ready；M2還未提供evaluation。

來源：既有doc.rs容錯/settle與Editor tidy不適用strict canonical payload；legacy templates逐檔copy不提供M1單點發布。新增核心/host workspace/store，不變更legacy project/template行為。
