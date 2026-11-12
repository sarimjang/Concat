## Why

真實 Jev 驗收（concat-egy.9.13）用錯誤的 key 時，素材搜尋回 fallback／unauthorized，但 `jev_status` 前後都顯示 `enabled`，引擎 log 也沒有記錄。agent 或使用者沒有辦法從狀態看出 key 是錯的（concat-bqh）。

## What Changes

- jev-client 收到 TypeSafe 對某個 key 的 401 時，在行程記憶體記下這個 key 被拒（只存不可逆的指紋，不存 key），並寫一行 warn log（不含 key）。同一個 key 之後有請求成功，就清掉這筆記錄。
- `jev.status` 的判定順序在 `no_key` 之後、`budget_unknown` 之前加一項：key 在本行程被拒過且之後沒有成功 → `disabled`、`key_rejected`。
- 換一個 key（不同指紋）就不受影響。重新啟動行程後記錄消失。

## Non-Goals

- 被拒後不再送 Jev 請求：搜尋照舊送，照舊收到拒絕、退回原本行為。
- 設定頁的 UI（屬 jev-settings）。
- 把拒絕記錄寫到磁碟。

## Owns

- `jev-mcp-tools`：只限 requirement「The reason a status is disabled」（BOUNDARIES b 表 ②）。

## References

- `jev-client`：401 的判定（`Unavailable::Unauthorized`）與 `Secret`。

## Capabilities

### New Capabilities

（無）

### Modified Capabilities

- `jev-mcp-tools`：「The reason a status is disabled」加上 `key_rejected`。

## Impact

- 程式：src/crates/concat-host/src/jev/mod.rs（記錄被拒的 key）、src/crates/concat-host/src/jev/status.rs（`Disabled::KeyRejected` 與判定順序）。
- 規格：docs/spectra/specs/jev-mcp-tools/spec.md。
- API：`reason` 多一個值 `key_rejected`；舊呼叫者看到的只是多一種停用原因。
