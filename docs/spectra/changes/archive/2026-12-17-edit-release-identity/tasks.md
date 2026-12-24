## 1. 本機身份

- [x] 1.1 將版本與內容分離（Retain immutable local release lineage），人工對應獨立於版本（Bind only verified publications）。以 cargo test --offline --locked -p concat-project release_identity 驗人工版、重剪、逐欄重驗、衝突拒絕與多貼；逐一核對 spectra coverage edit-release-identity --json 無缺漏。
- [x] 1.2 [after: 1.1] 以同名同大小合成成品與更正逐字稿確認舊身份不能替新內容背書，驗未發布零樣本、跨平台各一筆，確認唯讀審查、主樹 core/project 測試、fmt、Clippy -D warnings、Spectra 驗證及檔案一致性。
