## Why

輸出進行中時關視窗會先問「要停掉輸出嗎？」，但在 Mac 上按 ⌘Q 或從 Dock 結束不會問，輸出直接被停掉（concat-egy.2.16；上游 issue #437）。原因是 ⌘Q 走系統的 terminate，winit 的 app delegate 沒有實作 `applicationShouldTerminate:`，系統就當成「可以結束」。2026-11-12 的 spike（docs/research/2026-11-12-macos-quit-hook.md）建議方案 A：啟動後在 winit 的 delegate 類別補上這個方法。

## What Changes

- Mac 啟動後，在 winit 的 `WinitApplicationDelegate` 類別補上 `applicationShouldTerminate:`（類別沒有這個方法時才補），再把同一個 delegate 重設一次，讓 AppKit 重新讀它有哪些方法。
- 系統要結束時（⌘Q、Dock 的結束、登出）：有輸出在跑或排隊 → 顯示既有的「輸出中要離開嗎」確認、回答「先不要結束」；確認後走既有的關視窗流程（存檔、釋放專案、結束）。沒有輸出 → 照舊立即結束（既有的 loop 結束 hook 存檔）。視窗正忙（studio 被借用中）→ 照舊立即結束。
- 找不到 winit 的類別（之後的 winit 改名）→ 記一行 log，維持現狀。
- 登出遇到輸出中時，macOS 會顯示「Concat 中斷了登出」，這是 Mac app 有未完成工作時的標準行為。

## Non-Goals

- Mac 以外的平台。
- 作業系統強制結束（kill）。
- 改 winit 或 Slint 上游（方案 E，之後再提）。
- 新的確認文字：沿用既有的關視窗確認。

## Owns

- `export-queue`：只限 MODIFIED requirement「Window asks before quitting while exports run」（BOUNDARIES b 表 ②）。

## References

- 無。

## Capabilities

### New Capabilities

（無）

### Modified Capabilities

- `export-queue`：Mac 的系統結束也先問輸出。

## Impact

- 程式：src/crates/concat/src/quit_mac.rs（新，只在 macOS 編譯）、src/crates/concat/src/lib.rs（啟動時安裝）、src/crates/concat/Cargo.toml（macOS 依賴 objc2 0.6，Cargo.lock 已有此版本，不需下載新 crate）。
- 規格：docs/spectra/specs/export-queue/spec.md。
- 驗證：AppKit 的接線無法在 cargo test 跑，以 human-verify 在 scratch HOME 的視窗實測。
