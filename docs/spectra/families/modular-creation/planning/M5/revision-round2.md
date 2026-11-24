# M5 repair round2 — final recheck pending

原2C已解，剩3W已修：
- Host publish依明示receipt policy接受committed或允許的noEffect，兩者都重新驗definition rights。
- needsReplan只終止受影響branch/descendants；獨立branch可繼續，Run等所有required tasks，reconciling不等於全局fence，restart/cancel fences另保留。
- Terminal保留unknownOperationEffects，與billing/resource settlement分開；late verified receipt只追加effects，不改原execution outcome、不接受fenced output或重開dependency/dispatch。

第二輪額度已用；仍有實質問題則停。所有runtime/provider/performance測試仍未執行。
