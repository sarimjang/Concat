## 1. 用量檔寫不進去時在連線前拒絕

- [x] 1.1 先改測試：把 `src/crates/concat-host/src/jev/mod.rs` 的 `an_answer_outlives_a_usage_file_that_cannot_be_written` 改為驗證 spec 情境「A usage folder that cannot be written refuses the request」：唯讀 `jev-usage/`（0o555，root 可寫時照舊略過）下 `ask` 回 `Unavailable::BudgetUnknown`，且 `Untouched` 測試埠未被連線；測試名稱改成描述新行為。驗證：`cargo test -p concat-host jev` 中此測試在修正前失敗（修正前會連線並回傳答案）。
- [x] 1.2 實作 requirement「A monthly budget refuses requests before they are sent」的新拒絕條件，落實設計決策「預算檢查之後、送出之前以 append 開啟本月用量檔，並用同一個 handle 寫回覆那一行」：`Ledger` 新增開啟本月用量檔供 append 的方法（需要時建立資料夾），回傳的寫入器以一次 `write_all` 寫一行，格式與現行 `Ledger::record` 相同；`JevClient::ask` 在 `within_budget` 之後呼叫，開啟失敗回 `BudgetUnknown` 並記不含 key 的 warning；回覆計費時經寫入器寫入，寫入失敗只記 warning、照常回傳答案；`JevClient::check` 不開檔。驗證：1.1 的測試通過；`a_reply_appends_one_content_free_line`、`the_budget_is_checked_before_sending`、`a_new_month_starts_from_zero`、`a_check_lists_the_models_and_records_nothing`、`a_check_is_not_held_to_the_budget`、`a_billed_reply_counts_even_when_it_cannot_be_read` 照舊通過。[after: 1.1]
- [x] 1.3 清理：`Ledger::record` 若不再有呼叫端則移除（或改為呼叫新寫入器），更新 `src/crates/concat-host/src/jev/mod.rs` 中 `ask` 與 `record` 的說明註解，使其描述「送出前開檔、開不了即拒絕」。驗證：`cargo build -p concat-host` 無 dead_code 警告；註解與 delta spec 的 requirement 文字一致（人工核對）。[after: 1.2]

## 2. 收尾驗證

- [x] 2.1 `cargo test --workspace`（暫存 HOME）全數通過，`rustfmt --check` 對改動檔案無差異。驗證：指令輸出 0 failed。[after: 1.3]
- [x] 2.2 `spectra validate jev-budget-fail-closed` 與 `spectra analyze jev-budget-fail-closed` 無 Critical／Warning。驗證：指令輸出。[after: 2.1]
