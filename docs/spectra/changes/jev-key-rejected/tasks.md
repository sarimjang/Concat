## 1. 被拒的 key

- [x] 1.1 先寫測試（應失敗）：concat-host 的 jev status 測試 `a_refused_key_is_reported_until_it_works_again`，用 fake 伺服器依序回 401 與 200，照「A refused key」情境斷言三次狀態，並確認 log 文字不含 key（以 `log` 擷取或直接檢查 warn 訊息的組成函式）。驗證：`cargo test -p concat-host jev` 中此測試在實作前失敗。
- [x] 1.2 實作 requirement「The reason a status is disabled」的 `key_rejected`：jev-client 在 401 時以 key 指紋記錄被拒並寫一行不含 key 的 warn；同一 key 的請求成功時清掉；`status` 在 `no_key` 之後回 `key_rejected`（`Disabled::KeyRejected`，序列化為 `key_rejected`）。驗證：1.1 通過、`cargo test -p concat-host` 全過。 [after: 1.1]

## 2. 收尾

- [x] 2.1 workspace 測試全過；規格的 Evidence 指向新程式範圍。驗證：`cargo test --workspace` 0 failed，`spectra validate jev-key-rejected` 通過。 [after: 1.2]
