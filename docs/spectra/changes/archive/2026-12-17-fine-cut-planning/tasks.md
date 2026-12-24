## 1. 細剪候選

- [x] 1.1 在 concat-project 匯出 fine_cut，用窗口與兩側事實取代呼叫端指定倍率（Compare guarded wait speeds），比較保留過程的候選而非強制最快（Preserve the evidence and overlap boundary），把重錄比對與可採用剪法分開（Review retakes without rewriting speech）。依序對選速、拒絕及重疊、重錄審閱做行為紅綠測試；cargo test --offline --locked -p concat-project fine_cut 通過，逐項核對規格數值、否決原因、未變動的輸入和 spectra coverage fine-cut-planning --json 零缺漏。

## 2. 交接

- [x] 2.1 [after: 1.1] 獨立唯讀審查與主樹比對，驗證 S1、E0、RC1 真實輸出沒有手補，審閱選項不授權剪輯，執行 core/project 離線全測、project fmt、全目標 Clippy -D warnings、Spectra validate 與 coverage，無阻擋才交接。
