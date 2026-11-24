## 1. 註冊模型與保持相容

- [x] 1.1 落實 Listing transcription models 與 Large v3 in the transcription model table，沿用模型清單與檔案供應流程：先新增八項順序、Large v3 大小/摘要、多語、未知 id 拒絕與錯誤摘要測試並記錄預期失敗，再於 src/crates/concat-speech/src/transcribe.rs 註冊 large-v3；Turbo 留在表尾，更新資源說明。驗證 concat-speech 單元測試通過，錯誤供應不安裝且不連網。
- [x] 1.2 [after: 1.1] 同步 src/crates/concat-api/src/transcription.rs 測試替身與 Invalid 模型列舉預期，並同步 src/crates/concat/src/transcription.rs 的 a_fresh_folder_lists_the_table_with_nothing_installed 真實清單測試為八項；於 src/crates/concat/src/panes/settings.rs 的星等測試加入 large-v3；不改 DEFAULT_MODEL 或星等 helper。驗證 API 模型清單八項、明確指定 Large v3 被接受、未指定仍選 Turbo，settings 的 Large v3 得五顆星，且新增/安裝該模型不改既有選擇 ID。

## 2. 正式路徑與安全驗證

- [x] 2.1 [after: 1.1] 實作隔離的真實 Rust 轉錄測試：在 concat-speech 加 ignored test，依 design 的三個環境變數與暫存路徑防護提供模型，經 AppDirs::under、既有摘要驗證、Transcriber::transcribe，輸出 Segment JSON。以非 ignored 測試驗證缺變數、越界路徑、symlink 逃逸與直接使用系統暫存根被拒；真實測試獨立執行且 runtime 阻擋網路，確認 VAD 資產不需下載，先15秒再120秒並各按實際解碼時長驗證上界；確認來源模型未變、非空段落、合法 sourceTime 與兩個信心值、釋放模型後 exit0。未提供素材時明確失敗，不自動下載。
- [ ] 2.2 [after: 1.2, 2.1] 從 src 在 scratch HOME 跑 cargo test --offline --locked --workspace --no-fail-fast -j 4、cargo check --offline --locked -p concat -j 4，以及隔離模型的 ignored test；保存命令、退出碼、JSON 與 log，檢查 git diff 僅涉及授權範圍。報告模型清單/供應/正式轉錄結果，明列遠端下載、GUI 手動確認、字幕正確率與門檻未驗證；不可將原生診斷當 Rust 整合測試證據。
