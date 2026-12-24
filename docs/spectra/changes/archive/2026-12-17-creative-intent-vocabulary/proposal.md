## Why

「鎖鏡，物件繞著瓶子轉」不等於「攝影機繞瓶子轉」。代理需要能跨中英文保留這個差異的分鏡意圖，且不能把參考片觀測當成新作品的執行許可。

## What Changes

- 以受審核的離線雙語小詞庫解析概念，保留版本、詞系、反例與角色要求。歧義、未知與只能回讀的版本分開處理。
- 依呼叫方提供的可見實例及角色檢查動作者、參照、空間、動態層級、時段、鎖鏡與保留項；只回傳完整的語義候選或不含目標的原因。

## Non-goals

不執行文字、不判讀影片、不判定素材可用性、不授權、不展開配方或登錄節點、不轉換時間、不寫入時間軸或渲染。不移植上游、不解凍 M 系列。

## Owns

- `creative-intents`

## References

- `editing-rules`（選用；只參考舊版回讀與重用分離的原則）。

## Capabilities

### New Capabilities

- `creative-intents`: 離線辨識版本化的中英創作概念，消解角色與保留限制，形成不依賴專案格式的唯讀分鏡要求。

### Modified Capabilities

無。

## Impact

新增 src/crates/concat-project/src/creative_intents.rs 與 src/crates/concat-project/src/creative_intents/tests.rs。在 src/crates/concat-project/src/lib.rs 追加模組匯出。無外部 API、MCP、持久化格式或依賴異動。
