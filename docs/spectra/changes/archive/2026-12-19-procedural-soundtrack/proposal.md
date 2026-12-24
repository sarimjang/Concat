## Why

教學影片需要可重製、無外部素材的本機配樂。現在只有節拍與混音候選，沒有產生音樂素材的能力；若直接引入外部音檔，又會帶來授權與不可重現的問題。

## What Changes

- 新增 `soundtrack-assets`：以種子、速度、拍號、段落與樂器參數產生本機合成音樂，輸出音檔與描述。
- 相同參數與種子必須產生相同結果；每個素材記錄來源、版本與授權。
- 有界長度與成本；不得削波；不自動放上時間軸。
- 只使用專案自有合成，不抓外部樣本或連網。

## Non-goals

不解凍 `sound-layers`；不改 MCP／API 熱點、時間映射或幀格；不新增依賴；不連網；不套用素材到專案；不判斷聽感或觀眾喜好；不取代 E6 的混音安排或 Q1 的量測。

## Owns

- `soundtrack-assets`

## References

- `editing-strategies`；下游 `mix-proposals`。

## Capabilities

### New Capabilities

- `soundtrack-assets`: 可重製、有來源紀錄的本機程序化配樂素材。

### Modified Capabilities

無。

## Impact

新增 `src/crates/concat-project/src/soundtrack_assets.rs` 與 `soundtrack_assets/tests.rs`；`src/crates/concat-project/src/lib.rs` 僅追加模組匯出。純 Rust、本機離線，無新依賴、無對外 API／MCP／專案格式異動。
