## Context

現況（2026-11-02，main 1b908317）：

- jev-client（#15，已 archive）在 `concat-host` 的 `jev` 模組提供 `JevClient`（`ask`、`check`、`spend`）、`JevConfig`（預設模型 `jev-1.14.0`、每月預算 US$1）、`Unavailable` 的原因碼，以及 `secrets` 模組的 `load_jev_key`（`secrets.json`）與 `jev_key_from_env`（只讀 `CONCAT_JEV_API_KEY`）。用量檔在資料夾的 `jev-usage/<YYYY-MM>.tsv`；檔案不存在時用量是 0，讀用量不建立任何檔案或資料夾。
- 目前沒有任何程式使用 jev 模組；沒有 Jev 的開關設定（`JevConfig` 沒有 on/off 欄位，設定頁屬 jev-settings #16）。所以「Jev 關閉」在本 change 只能是「沒有 key」或「這個月不會送出」。
- `concat-api` 依賴 `concat-host`，所以 API 可以直接讀 key 來源與用量檔。視窗模式的 MCP 只是轉接器：請求經 JSON-RPC 送到視窗行程裡的 API（`concat-mcp/src/backend.rs` 的 `Window`），由那個 API 回答；headless 的 API 在 agent 啟動的行程裡。
- API 是單執行緒：所有請求在同一條執行緒上依序處理，會讓大家等的方法要做成 job。
- 視窗的 API server 在 `concat/src/panes/settings.rs` 的建構閉包裡建立 API，並在那裡注入匯出槽、開啟中的專案與轉錄服務。

限制：

- BOUNDARIES b 表：本 change 只擁有 `jev_status` 與共用的 `jevBand` 回傳型別；其他工具的 Jev 參數屬擁有該功能的 change（嵌入規則）。D-7：不做 `jev_ask`；key 不經 MCP 回傳；headless 只讀 `CONCAT_JEV_API_KEY`。
- a6 的名詞：`jevConfidence`、`jevBand ∈ {auto, review, reject}`；MUST NOT 使用 `needs_review` 或其他同義欄位；門檻 MUST 依各功能的資料校準。
- e5：`src/crates/concat-mcp/src/tools.rs`、`src/crates/concat-api/src/message.rs` 只能新增；`src/crates/concat-api/src/lib.rs` 也是熱點，只新增，不重排、不改名。
- asset-search（#18）會 import 共用型別，所以它要放在 `concat-api` 與 `concat` 都能用的地方。

## Goals / Non-Goals

**Goals:**

- AI 用一次 MCP 呼叫知道 Jev 能不能用、為什麼不能、用哪個模型、這個月花了多少，回覆不含 key。
- `jev_status` 不連網、不寫檔、不阻塞 API 的執行緒。
- 嵌入 Jev 的工具有同一個回傳格式 `{decision, jevConfidence, jevBand}`，分段由程式碼依各功能傳入的門檻決定。

**Non-Goals:**

- `jev_ask` 或任何通用的 Jev 問答工具（D-7）。
- 其他工具的 Jev 參數或欄位（例如 `effects_list.query` 屬 asset-search）。
- Jev 的開關、key 的輸入與預算設定 UI（jev-settings #16）。
- 任何功能的門檻值與 state 版型的校準。
- 連線檢查（`JevClient::check` 會連網，不放進 `jev_status`）。

## Decisions

### 資料形狀

`jev.status` 的回覆（camelCase JSON）：

```json
{
  "state": "disabled",
  "reason": "no_key",
  "keySource": "environment",
  "model": "jev-1.14.0",
  "usage": { "month": "2026-11", "inputTokens": 0, "usd": 0.0, "budgetUsd": 1.0 }
}
```

- `state`：`enabled` 或 `disabled`。`reason` 只在 `disabled` 時出現，值是 `no_key`、`key_unreadable`、`budget_exceeded`、`budget_unknown` 之一。Rust 端是一個 enum（`JevState::Enabled`／`JevState::Disabled { reason }`），所以「啟用卻有原因」或「停用卻沒有原因」寫不出來。
- `keySource`：`saved`（Concat 存的 `secrets.json`）或 `environment`（`CONCAT_JEV_API_KEY`）。
- `model`：要問的模型，`JevConfig` 的預設值。
- `usage`：jev-client 的 `Spend`；用量檔讀不出來時省略。

共用的判斷格式（給嵌入 Jev 的工具）：

```json
{ "decision": "concat.zoom", "jevConfidence": 0.91, "jevBand": "auto" }
```

- `JevJudgement<D> { decision: D, jev_confidence: f64, jev_band: JevBand }`，`decision` 的型別由各功能決定。
- `JevBand { Auto, Review, Reject }`，序列化成 `auto`／`review`／`reject`。
- `BandThresholds { reject_at_most, auto_at_least }`，由各功能建立：兩者都是有限數、`0 ≤ reject_at_most < auto_at_least ≤ 1`，否則建立失敗。
- `RuleVerdict { Yes, No, Unsure }`：功能自己的規則（例如子字串比對）對同一個問題的判斷。

### 共用型別放在 concat-host 的 jev 模組

`JevBand`、`JevJudgement`、`BandThresholds`、`RuleVerdict` 放在 `concat-host/src/jev/band.rs`，由 `concat_host::jev` re-export。`concat-api`（MCP 工具的回覆）與 `concat`（UI 搜尋框）都依賴 `concat-host`，asset-search 兩邊都能 import。

- 不採「放在 `concat-api` 的 `message.rs`」：UI 端的嵌入用不到 API，而且 `message.rs` 是熱點。
- 不採「放在 `concat-mcp`」：視窗模式的 API 在視窗行程，MCP 只轉送，回傳格式要在 API 端產生。

在 asset-search 之前，這組型別的使用者只有它自己的單元測試；它是 `pub`，所以不會有 dead code 警告。第一個執行時的呼叫者是 asset-search（記在 Risks）。

### 分段規則照 a6：規則與 Jev 都有把握且一致

`BandThresholds::band(jev_confidence, rule)`：

- `rule` 是 `Yes`，且 `jevConfidence ≥ auto_at_least` → `auto`。
- `rule` 是 `No`，且 `jevConfidence ≤ reject_at_most` → `reject`。
- 其他一律 `review`：規則與 Jev 不一致、任一方沒把握（`Unsure`，或 Jev 落在兩個門檻之間）、`jevConfidence` 不是 0..1 的有限數。

兩個門檻都含等號（剛好等於門檻算有把握）。不合法的機率算 `review` 而不是錯誤：嵌入的功能拿到的是要交給 LLM 的一筆判斷，交給呼叫者複核是安全的方向（a6 `safeDirection`）。`BandThresholds::judge(decision, jev_confidence, rule)` 直接產生 `JevJudgement`，讓 `jevBand` 一定由這條規則算出。

- 不採「只看 Jev 的機率、不看規則」：a6 定義 `auto` 是規則與 Jev 都有把握且一致；沒有規則的功能傳 `Unsure`，結果只會是 `review`，這是 a6 的定義，不是本 change 的選擇。
- 不採「門檻寫死在型別裡」：a6 要求每個功能、每種 state 版型分別校準。

### 停用原因的判斷順序

先看 key，再看預算：

1. key 來源讀不出來（`secrets.json` 壞掉）→ `key_unreadable`。
2. 沒有 key → `no_key`。
3. 用量檔讀不出來 → `budget_unknown`。
4. 這個月的花費 ≥ 預算 → `budget_exceeded`（與 `JevClient` 送出前的檢查同一個比較，用同一個函式算）。
5. 其他 → `enabled`。

`usage` 在 1、2 也照樣回報（只要用量檔讀得出來）。`budget_exceeded` 與 `budget_unknown` 算 `disabled`：這時嵌入 Jev 的工具不會送出任何請求、會退回原本行為，對 AI 來說和沒有 key 一樣。原因碼 `no_key`、`budget_exceeded`、`budget_unknown` 與 jev-client 的 `Unavailable::reason` 同名；`key_unreadable` 是本 change 新增的，jev-client 沒有對應的原因（`JevClient` 不讀 key）。

- 不採「`secrets.json` 壞掉時整個呼叫回錯誤」：AI 要的是「現在能不能用」，壞掉的檔案就是不能用，而且 `SecretsError` 的訊息只寫進 log，不回傳，避免把檔案位置以外的東西帶出去。

### key 來源由嵌入 API 的程式決定，預設只讀環境變數

`concat-host` 的 `KeySource { Saved, Environment }` 與 `KeySource::key(dirs)`。`Api` 多一個欄位，預設 `Environment`；`Api::read_jev_key_from(KeySource::Saved)` 由視窗 API server 的建構閉包呼叫（`concat/src/panes/settings.rs`，與注入轉錄服務同一處）。

- 預設 `Environment`：`concat --mcp headless`、獨立的 `concat-mcp`、`concat-cli` 都不用改，也都符合 D-7「headless 只讀 `CONCAT_JEV_API_KEY`」：能啟動這些行程的程式，不應該因此用到 user 存在 Concat 裡的 key。
- 視窗讀 `Saved`：視窗由 user 自己開，key 是 user 存的；從 Finder 開的 App 也沒有 agent 的環境變數。
- 不採「API 自己判斷是不是視窗」：API 不知道自己被誰嵌入，與轉錄服務同樣交給嵌入程式決定。
- 不採「留到 jev-settings 再接視窗」：只差一行，留下來會讓視窗模式在 user 存了 key 之後仍回 `no_key`。

### 只讀檔、不連網，直接在 API 執行緒回答

`jev::status(source, config, dirs)` 只讀 key 來源與這個月的用量檔，不建立 `JevClient`（建立它會準備 TLS 連線設定），也不呼叫 `check`。所以它在 API 的執行緒上回答，不做成 job；回答時間取決於兩次小檔案讀取。

- 不採「`jev_status` 順便做連線檢查」：連網最長要等 30 秒（jev-client 的逾時加重試），會卡住所有 API 呼叫；只有做成 job 才行，超出本 change 的範圍。

### 用量計算抽成共用函式

`JevClient::spend` 的計算（讀用量檔、算花費、帶上預算）抽成模組內的一個函式，`JevClient::spend` 與 `status()` 都呼叫它；`Spend` 加 `Serialize`（camelCase）。`JevClient` 的行為不變，jev-client 的測試不改。

### 能力名稱 `jev` 與舊版視窗的拒絕

`CAPABILITIES` 尾端加 `jev`（每個 API 都能回答 `jev.status`，不需要嵌入程式提供什麼）。`concat-mcp` 的 `jev_status` 先問 backend 是否列出 `jev`：舊版視窗沒有就回 `Invalid`、說要更新 Concat，不送出請求。headless 的 `serves` 對 `jev` 已經回 true（只有 `transcription` 例外），不用改。

### MCP 工具只新增在尾端

`tools.rs` 新增 `Action::JevStatus`（enum 尾端）、`catalogue()` 尾端的 `jev_status`（`.reading()`）、`input_schema` 與 `run` 尾端各一個分支、`samples()` 一筆；不改既有的分支。

## Implementation Contract

#### 行為

- `jev.status`（JSON-RPC）與 MCP `jev_status`（沒有參數）回覆上面的狀態物件。沒有 key 時 `state` 是 `disabled`、`reason` 是 `no_key`；有 key、用量檔讀得出來、花費低於預算時是 `enabled`。
- 回覆、log 與任何檔案都不含 key 的文字。
- 呼叫前後，app 資料夾裡的檔案不變：不會出現 `secrets.json`，也不會出現 `jev-usage/`。
- 視窗的 API 讀 `secrets.json`；其他 API 只讀 `CONCAT_JEV_API_KEY`，即使 `secrets.json` 有 key 也回 `no_key`。
- `version` 的 `capabilities` 包含 `jev`。

#### 介面

- `concat_host::jev::{JevBand, JevJudgement, BandThresholds, RuleVerdict}`：`BandThresholds::new(reject_at_most, auto_at_least) -> Option<BandThresholds>`、`band(&self, jev_confidence: f64, rule: RuleVerdict) -> JevBand`、`judge<D>(&self, decision: D, jev_confidence: f64, rule: RuleVerdict) -> JevJudgement<D>`。
- `concat_host::jev::{KeySource, JevStatus, JevState, Disabled, status}`：`status(source: KeySource, config: &JevConfig, dirs: &AppDirs) -> JevStatus`。
- `concat_api::Api::read_jev_key_from(&mut self, source: KeySource)`；`Request::JevStatus`（`method: "jev.status"`，沒有參數）；`Reply::JevStatus(JevStatus)`。
- `concat_mcp::backend::JEV = "jev"`；MCP 工具 `jev_status`，`readOnlyHint` 與 `idempotentHint` 為 true。

#### 失敗模式

- `secrets.json` 讀不出來：不是錯誤，回 `disabled`／`key_unreadable`；原因寫進 log（只有檔名與原因，不含內容）。
- 用量檔讀不出來：回 `usage` 省略；有 key 時 `disabled`／`budget_unknown`。
- 舊版視窗：MCP 回 `Invalid`，訊息含 `jev` 與「更新 Concat」，不送出 `jev.status`。
- 不合法的門檻：`BandThresholds::new` 回 `None`。不合法的機率：`review`。

#### 驗收

- `cargo test -p concat-host` 的 `jev::band` 與 `jev::status` 測試、`cargo test -p concat-api`、`cargo test -p concat-mcp`（含 e2e）通過；完整指令與 scratch HOME 見 tasks。
- verify-concat 的 `jev-status.json` journey 印 `PASS`，該次 run 的 scratch home 裡沒有 `secrets.json` 與 `jev-usage`。
- 動到的 crate 跑 clippy，警告與改動前相同。

#### 範圍

- 在範圍內：上述型別與函式、`jev.status` 方法與能力名稱、MCP `jev_status`、視窗 API server 的一行接線、e2e、journey、`docs/MCP.md`，以及因此偏移的 spec／BOUNDARIES 行號。
- 不在範圍內：`jev_ask`、其他工具的 Jev 參數、設定 UI、連線檢查、任何功能的門檻值、改 jev-client 的行為。

## Risks / Trade-offs

- [共用型別在 asset-search 之前沒有執行時的呼叫者] → 它是 `pub`、有覆蓋每段門檻與邊界值的單元測試；asset-search（concat-egy.9.5）是第一個呼叫者，在 BOUNDARIES c 表 #18 已列為依賴本 change。若 asset-search 放棄嵌入 Jev，這組型別要一併刪除。
- [`budget_exceeded` 算 `disabled`，可能讓 AI 以為 user 沒設定 key] → `reason` 分得出兩者，工具說明寫明每個原因的意思。
- [`jev_status` 說 `enabled` 不代表 Jev 連得上] → 不連網是刻意的（API 單執行緒）；工具說明寫明它不檢查連線，連不上時嵌入 Jev 的工具照樣退回原本行為。
- [沒有測試直接觀察「沒有連網」] → 由結構保證：`status()` 不建立 `JevClient`、不呼叫 `net`；e2e 在有 key 的情況下呼叫，回覆在一般的請求時間內回來。
- [Jev 開關出現之後（jev-settings），`state` 的判斷要多一個原因] → 新增原因碼不改既有的值，屬向後相容；由 jev-settings 擁有。

## Migration Plan

不需要遷移：新方法、新工具、新能力名稱都是新增；舊版視窗由能力檢查事先拒絕。回退就是移除這些新增。

## Open Questions

（無。jev-settings 加入開關後的原因碼由 jev-settings 決定。）
