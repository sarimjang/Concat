## 1. 可定位診斷

- [x] 1.1 借用觀測，不接受呼叫端自行填入時間結論（Anchor a diagnostic in observed pictures），等待交回現行規則（Explain competing causes without editing）。透過 cargo test --offline --locked -p concat-project social_diagnostics 驗 32 秒定位、五種分流、反例與棄答；逐一核對 spectra coverage social-edit-diagnostics --json 無缺漏。
- [x] 1.2 [after: 1.1] 合成教學片對照獨立答案，驗實際位置及誤報、漏報、棄答，保留 S0/S1/E0 原輸出。確認唯讀審查、主樹 core/project 測試、fmt、Clippy -D warnings、Spectra 驗證及檔案一致性。
