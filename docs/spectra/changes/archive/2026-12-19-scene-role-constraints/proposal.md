## Why

S3 會選角色與策略，但同一個設計在 1920×1080、1080×1920、720×1280 與 1080×1080 上，主體、字幕與保護區的可用空間不同。沒有能力把「想換哪個角色」轉成各尺寸的相容條件，代理只能反覆猜座標。

## What Changes

- 新增唯讀 `design-constraints`：把 S3 已選角色與實際播放尺寸轉成主體、文字、留白、保護區、色彩、光影、動態與聲音的相容條件。
- 明列衝突與需重驗項；提供可替換綁定，但不建立第二套風格儲存、字型、排版或鏡頭服務。
- 無解時拒絕並說明哪個必要資訊放不下，不縮小必要文字或裁掉授權選項。

## Non-goals

不改 S3 策略或排序；不改 M4 文字求值、D1 鏡頭、MC1 群組或 V1 光層；不新增 MCP／API 工具；不改時間映射或幀格；不新增依賴；不渲染。

## Owns

- `design-constraints`

## References

- `creative-intents`、`editing-strategies`；選用 `creation-typography`、`lighting-scenes`。

## Capabilities

### New Capabilities

- `design-constraints`: 把角色與策略轉成跨尺寸的版面、可讀性與保護條件，並在無解時明確拒絕。

### Modified Capabilities

無。

## Impact

新增 `src/crates/concat-project/src/design_constraints.rs` 與 `design_constraints/tests.rs`；`src/crates/concat-project/src/lib.rs` 僅追加模組匯出。純 Rust、本機唯讀，無新依賴、無對外 API／MCP／專案格式異動。
