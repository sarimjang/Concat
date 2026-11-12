## 1. 安裝與決定

- [ ] 1.1 先寫測試（應失敗）：`quit_mac` 的 `install_without_the_delegate_class_does_nothing`（測試行程沒有 winit 的 delegate 類別，`install_into("WinitApplicationDelegate")` 回報沒安裝）與 `the_reply_cancels_only_when_it_asked`（`reply(Some(true))` = NSTerminateCancel 0，`reply(Some(false))`、`reply(None)` = NSTerminateNow 1）。驗證：實作前不能編譯（缺模組）。
- [ ] 1.2 實作 requirement「Window asks before quitting while exports run」的 Mac 部分：`src/crates/concat/src/quit_mac.rs`（只在 macOS 編譯）以 objc2 0.6 的 runtime 在類別缺方法時加上 `applicationShouldTerminate:`（型別編碼 `Q@:@`），重設同一個 delegate；方法內用 `Shell::with` + `try_borrow_mut`，借不到回 Now；`ask_before_leaving(PendingExit::Close)` 有問時發布畫面並回 Cancel；整段包在 `catch_unwind` 裡，panic 時回 Now。`lib.rs` 在 `App::new()` 之後呼叫 `quit_mac::install()`。驗證：1.1 通過，`cargo test -p concat` 全過。 [after: 1.1]

## 2. 收尾

- [ ] 2.1 workspace 測試全過，規格 Evidence 指向新程式。驗證：`cargo test --workspace` 0 failed，`spectra validate mac-quit-asks`。 [after: 1.2]

## checkpoint human-verify: Mac 的 ⌘Q／Dock 結束在輸出中先問

**context:**
- AppKit 的接線無法在 cargo test 跑；只能在視窗實測。
- 以 `verify-concat window start` 開 scratch HOME 的視窗與 scratch 專案，開始一個輸出。

**action:** 按 ⌘Q → 看到「輸出中要離開嗎」並取消 → 輸出繼續 → 從 Dock 結束 → 確認 → app 存檔並結束；再開一次、不輸出時按 ⌘Q → 立即結束。結果記入本 change 的 verification.md 後勾選 2.2。

- [ ] 2.2 human-verify 結果記入 `docs/spectra/changes/mac-quit-asks/verification.md`。驗證：檔案記下上面五個步驟各自的結果。 [after: 2.1]
