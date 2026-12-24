## 1. 本機單片要求

- [x] 1.1 依「本次輸入與推導值分離」實作 editing_profile 與唯讀查詢，匯出到 concat-project。以先失敗後通過的測例驗證 A profile keeps only this session's explicit intents and verified measurements、Unknown shares stay unknown and a verified zero stays zero、Preserve the creative brief and evaluate metric eligibility 及 Check public guidance without inferring platform policy。依「指標資格與公開規定各自判斷」驗證真零表格每列、兩集切換、裝置及播放尺寸、隱私限制、日期兩端、缺漏、錯平台與過期；每例標註 spectra-scenario，執行 cargo test --locked --offline -p concat-project editing_profile 與 spectra coverage social-editing-profile --json，確認零缺項。

## 2. 相容性

- [x] 2.1 [after: 1.1] 獨立審查意圖及來源不會跨集繼承、公開介面無任意改寫推導值路徑，無專案格式變動；執行完整 concat-project 離線測試、cargo fmt -p concat-project -- --check、clippy 與 Spectra validate，逐項記錄結果，失敗不視為通過。

原草稿未執行的 1.1–1.4 之行為斷言合併到新版 1.1；由「本次輸入與推導值分離」替代位置參數及錯誤互斥命名，並未完成或移除任一案例。
