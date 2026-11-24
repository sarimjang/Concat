## 1. 設定與解析基礎

- [x] 1.1 落實 Speech model folders share a persisted policy 與「共用設定不改 AppDirs」：在 src/crates/concat-speech/src/locations.rs 新增嚴格 version=1 設定讀寫、獨立 transcription/tts 預設與絕對路徑驗證；於 src/crates/concat-speech/src/lib.rs 暴露最小介面。先以 scratch 測試缺檔、未知版本、相對路徑、讀取／原子保存失敗不覆蓋舊狀態、取消與重設，再實作至通過；不接入下載與 GUI，保留既有行為可建置。
- [x] 1.2 [after: 1.1] 落實 Verified Hugging Face models are borrowed read-only 的「以來源區分擁有模型與借用模型」：新增可注入 manifest/環境的純 resolver，依固定優先序及 revision 排序驗證實體路徑、精確大小與 SHA。先核對現有模型 metadata 的大小依據，不足則回報阻礙。合成 abc／abcd／abd 與 snapshot-to-blob、逃逸、跨 repo、斷鏈測試通過；不讀使用者真實快取、不下載。
- [x] 1.3 [after: 1.2] 落實「借用模型不允許修改」：ModelStore 為 managed 寫入／刪除提供受控目的路徑、拒絕 HF 重疊與 symlink 逃逸，borrowed 無刪除能力。以假 downloader 與 scratch 檔案前後摘要測試借用刪除拒絕、不複製、不動 HF、不可用指定根不寫預設根。

## 2. 作業一致性與引擎接線

- [x] 2.1 [after: 1.3] 落實 Model operations retain a consistent location snapshot 與「工作期間保持路徑快照」：新增 ModelStore 快照／generation 與接納到結束的作業租用；Apply 與接納互斥、忙碌不改設定、不取消工作。以確定性執行緒同步測試 admission 先贏／Apply 先贏、保存失敗、舊結果被拒與其他程序重啟語意。每階段保持可編譯，不先修改公開 RPC。
- [x] 2.2 [after: 2.1] 在 src/crates/concat-speech/src/transcribe.rs 與 src/crates/concat/src/transcription.rs 接上同一位置快照及 resolver，涵蓋 status、download、delete、模型推論與 API 工作接納間隙；模型快取加入實際位置／generation／檔案 identity。驗證相同 id 切路徑不重用舊引擎、headless/GUI 讀同設定、借用前驗證、不變更公開回覆。使用假引擎／假下載器與合成模型作回歸；需真實模型時僅使用獲准 scratch 副本。
- [x] 2.3 [after: 2.2] 在 src/crates/concat-speech/src/tts.rs 及必要的 Chatterbox 呼叫處接入獨立 TTS 根與租用，保持 bundle 結構、錄音／複製聲音位置不變；更新已載入引擎與 accelerator-failure 的位置識別。測試轉錄根／TTS 根獨立、同 id 換根、進行中 TTS 拒絕切換及預設路徑相容。

## 3. 設定頁與整合驗證

- [x] 3.1 [after: 2.3] 落實 Model source checks do not block the settings UI 與「非同步探索與共用狀態」：在 src/crates/concat/src/panes/settings.rs 接上背景探索、generation 標記結果及來源狀態；在 src/crates/concat/ui/dialogs/settings.slint 與既有 locale 資源提供兩類資料夾選取／重設、檢查進度、busy／保存錯誤與其他程序需重啟說明，borrowed 列禁刪。實作前說明保守切換規則；用 worker 測試確認 UI 不同步雜湊、舊結果不覆蓋新設定、取消不變，並完成 Slint 編譯及 locale 檢查。
- [x] 3.2 [after: 3.1] 在 scratch HOME 完成 cargo test --offline --locked --workspace --no-fail-fast -j 4、cargo check --offline --locked -p concat -j 4，並以隔離 GUI/headless 實測位置一致、選取／重設、busy 拒絕、來源顯示與借用模型不刪除；保留命令、退出碼及檔案前後證據。無法驗證之處明列，不宣告可用；執行 Spectra verify/review，檢查逐檔歸屬，不 commit／push。
