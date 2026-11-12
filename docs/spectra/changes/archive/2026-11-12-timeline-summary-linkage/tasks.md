## 1. 摘要回報 linkage

- [x] 1.1 先寫測試（應失敗）：在 src/crates/concat-mcp/src/summary.rs 的 tests 新增 `the_summary_says_whether_the_lanes_follow_the_main_lane`，用 `view` 讀兩份文件：timeline 沒有 `linkage` 欄位時 `summary["timeline"]["linkage"]` 為 `true`，`"linkage": false` 時為 `false`。驗證：`cargo test -p concat-mcp summary` 在實作前此測試失敗。
- [x] 1.2 實作 requirement「MCP timeline summary exposes clip timing and speed curve」的 linkage 部分：`view` 在 `timeline` 層寫入 `linkage`（文件欄位缺少時為 `true`）。驗證：1.1 的測試通過，`cargo test -p concat-mcp` 全過。 [after: 1.1]
- [x] 1.3 `timeline_read` 的工具說明在既有文字之後新增一句，說明 `linkage` 為 true 時，主軌的 ripple、trim 與改速會帶動其他 lane（BOUNDARIES e5：只新增）。在 src/crates/concat-mcp/src/tools.rs 的 tests 新增 `timeline_read_mentions_linkage` 斷言說明含 `linkage`。驗證：`cargo test -p concat-mcp tools` 通過。 [after: 1.2]

## 2. 收尾

- [x] 2.1 `cargo test --workspace`（scratch HOME）全過，rustfmt 對修改的檔案無差異。驗證：測試輸出 0 failed。 [after: 1.3]
- [x] 2.2 `spectra validate timeline-summary-linkage` 與 `spectra analyze timeline-summary-linkage` 無 Critical/Warning。驗證：CLI 輸出。 [after: 2.1]
