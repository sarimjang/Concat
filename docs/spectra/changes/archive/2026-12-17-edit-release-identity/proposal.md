## Why

同名輸出可能來自不同剪法，同一檔案也可能有多篇貼文。後續改剪與觀察成效前，需要先保留當時使用的素材、逐字稿及成品身份，避免把舊確認套到新計畫。

## What Changes

新增本機不可變版本登記及獨立的人工發布對應，分開比對剪輯輸入與成品內容，拒絕不明或衝突的歸因。

## Owns

- `release-identities`

## References

- `editing-profiles`、`export-pipeline`（目標與輸出設定摘要來源）。

## Non-goals

不連網、不使用真實帳號、不發布、不收集成效或憑證，不改專案格式、匯出器或時間軸。不以檔名、時間或暫時工作階段版本當內容身份。

## Capabilities

### New Capabilities

- `release-identities`: 保留父版本、輸入證據、輸出及貼文的可核實連結。

### Modified Capabilities

無。

## Impact

在 src/crates/concat-project/src/lib.rs 匯出 src/crates/concat-project/src/release_identity.rs，測試在 src/crates/concat-project/src/release_identity/tests.rs。限記憶體，不新增依賴或外部介面。
