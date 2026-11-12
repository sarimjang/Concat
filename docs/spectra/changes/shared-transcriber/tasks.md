## 1. 取消只停自己的

- [x] 1.1 先寫測試（應失敗）：`concat_speech::is_cancelled` 對 "transcription cancelled"、"speech generation cancelled" 為 true，對 "a transcription is already running - wait for it or cancel it first" 為 false；`concat` 的 `Turn` 測試 `a_turn_cancels_only_its_own_run`：未拿到時取消不呼叫停止、拿到時取消立即停止、先取消後拿到則拿到時停止。驗證：實作前失敗或不能編譯為缺少符號。
- [x] 1.2 實作 requirement「In a window the API and the captions panel share one transcriber」的取消部分：`is_cancelled`、`Turn`；字幕面板與語音面板改用 `is_cancelled`；字幕面板的「取消」經它自己的 `Turn`。驗證：1.1 通過，`cargo test -p concat-speech -p concat` 相關測試全過。 [after: 1.1]

## 2. 共用轉錄器

- [x] 2.1 實作共用：`window_transcriber` 收 `Arc<Transcriber>`，`Window` 以 `Turn` 包住進度與取消；`settings.rs` 啟動 server 時傳入 `studio.host.transcriber`。測試 `the_window_lends_the_panels_transcriber`：交給 `window_transcriber` 的轉錄器被它持有、沒有另建（`Arc::strong_count` 隨它增減）；`settings.rs` 的接線屬 GUI，只靠編譯與程式閱讀。驗證：`cargo test -p concat transcription` 全過。 [after: 1.2]

## 3. 收尾

- [x] 3.1 workspace 測試全過，規格 Evidence 指向新程式；在 Done 報告中註明 GUI 未經視窗實測。驗證：`cargo test --workspace` 0 failed，`spectra validate shared-transcriber`。 [after: 2.1]

## 4. review 修正（2026-11-12）

- [x] 4.1 以每次轉錄自己的停止旗標取代 `Turn`：`SingleFlight::begin_with`（只新增）、`Transcriber::transcribe_until`；`Window` 只舉起 API 自己進行中轉錄的旗標；字幕面板用自己的旗標，取消後丟棄那次轉錄的結果。測試 `a_job_begun_with_its_own_flag_answers_only_to_it`（被拒的旗標舉起不影響持有者；開始前舉起的旗標在開始時就在）。驗證：該測試實作前不能編譯（缺 `begin_with`），之後 `cargo test --workspace` 0 failed。 [after: 2.1]
