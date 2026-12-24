## 1. 離線教學剪輯建議

- [x] 1.1 在 concat-project 匯出 editing_rules，先寫失敗行為測試再實作「用內建唯讀目錄取代可載入的自由文字規則」（Traceable offline rule selection），逐項給出理由（Explain every requested candidate），並依「新判斷與重播分開」落實 Withdrawal and replay。驗證當前版本的等待、無聲操作、結果、鎖定、隱私衝突與缺測，並以歷史重播、撤回及未知版本測例確認不會重新授權；執行 cargo test --offline --locked -p concat-project editing_rules，逐一對應情境和範例，確認 spectra coverage editing-knowledge-rules --json 無缺項。

## 2. 相容性與獨立審查

- [x] 2.1 [after: 1.1] 確認新介面不會更改文件與命令路徑，且撤回不影響其他規則。執行 concat-project 全套離線測試、fmt、clippy 和 Spectra validate，獨立唯讀比對需求、實作、測試與影響範圍，重驗修正後確認無未解缺陷。
