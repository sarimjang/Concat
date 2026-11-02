## Why

Concat 會內建 Jev（TypeSafe 的分類模型，user 自備 API key），由各個既有功能在某一步「嵌入」使用（BOUNDARIES a6 `jevEmbedded`）。AI 透過 MCP 操作 Concat 時，需要先知道 Jev 現在能不能用、用哪個模型、這個月花了多少，才能判斷嵌入 Jev 的工具會不會退回原本行為；而且這件事不能讓 key 經 MCP 離開 Concat。另外，第一個嵌入 Jev 的功能 asset-search（concat-egy.9.5）需要一個共用的判斷回傳格式，讓 LLM 只需要複核沒把握的那一段。

BOUNDARIES D-7（已決）把 v1 的 MCP 範圍限定為只新增 `jev_status`、不做 `jev_ask`；b 表與 c 表 #17 把本 change 的範圍限定為 `jev_status` 與共用的 `jevBand` 回傳型別。前置的 jev-client（#15）已 archive。

## What Changes

### `jev.status`（API）與 `jev_status`（MCP）

- 新的 API 方法 `jev.status`：回報 Jev 是否啟用（`state`: `enabled`／`disabled`，停用時附 `reason`）、這個行程從哪裡讀 key（`keySource`）、要問的模型（`model`），以及這個月的用量（`usage`：月份、input tokens、估計花費、每月預算）。
- 回覆**永遠不含 key**；只讀 key 來源與用量檔，**不發任何網路請求**，也不寫任何檔案，所以直接在 API 的執行緒上回答，不做成 job。
- 停用的原因：沒有 key（`no_key`）、存 key 的檔案讀不出來（`key_unreadable`）、這個月的預算已用完（`budget_exceeded`）、用量檔讀不出來（`budget_unknown`）。
- key 從哪裡讀，由嵌入 API 的程式決定：視窗的 API server 讀 Concat 存的 key（`secrets.json`）；其他所有 API（`concat --mcp headless`、獨立的 `concat-mcp`、`concat-cli`）只讀環境變數 `CONCAT_JEV_API_KEY`（D-7）。
- `version` 的 `capabilities` 新增 `jev`。MCP `jev_status` 連到不認得這個方法的舊版視窗時，送出前就拒絕並說明要更新 Concat。

### 共用的 Jev 判斷回傳型別

- 在 `concat-host` 的 jev 模組新增 `JevBand`（`auto`／`review`／`reject`）、`JevJudgement`（`{decision, jevConfidence, jevBand}`，欄位名照 BOUNDARIES a6）與依門檻分段的 `BandThresholds`。門檻由各功能自己傳入（a6：依各功能的資料校準），本 change 不定任何功能的門檻值。
- 分段規則照 a6：規則與 Jev 都有把握且一致才是 `auto` 或 `reject`，其餘（不一致、沒把握、Jev 的值不是 0..1 的機率）一律 `review`。

## Capabilities

### New Capabilities

- `jev-mcp-tools`：`jev.status`／`jev_status` 回報 Jev 的狀態與用量（不含 key、不連網、不寫檔），key 來源依行程而定，舊版視窗的拒絕；以及嵌入 Jev 的工具共用的 `{decision, jevConfidence, jevBand}` 回傳格式與分段規則。

### Modified Capabilities

（無。jev-client 的行為不變：本 change 只讓它回報的用量可以序列化，並把用量計算抽成兩處共用的函式。）

## Impact

### 程式碼

- `src/crates/concat-host/src/jev/band.rs`（新）：`JevBand`、`JevJudgement`、`BandThresholds`、`RuleVerdict` 與單元測試。
- `src/crates/concat-host/src/jev/status.rs`（新）：`KeySource`、`JevStatus` 與 `status()`，只讀 key 來源與用量檔。
- `src/crates/concat-host/src/jev/mod.rs`：宣告兩個新模組並 re-export；`Spend` 加 `Serialize`；用量計算抽成 `JevClient::spend` 與 `status()` 共用的函式，行為不變。
- `src/crates/concat-api/src/jev.rs`（新）：`Api::read_jev_key_from` 與 `jev.status` 的處理。`src/crates/concat-api/src/message.rs`（只新增，e5）：`Request::JevStatus`、`Reply::JevStatus`。`src/crates/concat-api/src/lib.rs`（熱點，只新增）：模組宣告、`Api` 的 key 來源欄位、`CAPABILITIES` 尾端加 `jev`、`run` 尾端一個分支；既有測試 `version_names_what_the_build_serves` 的預期清單加 `jev`。`src/crates/concat-api/src/rpc.rs`：`jev.status` 的線上形狀測試。
- `src/crates/concat-mcp/src/tools.rs`（只新增，e5）：`jev_status` 工具與舊版視窗的拒絕。`src/crates/concat-mcp/src/backend.rs`：`JEV` 能力常數。`src/crates/concat-mcp/tests/e2e.rs`：獨立 `concat-mcp` 沒有 key 時回 disabled、不留下 `secrets.json` 與 `jev-usage/`；有 `CONCAT_JEV_API_KEY` 時回 enabled 且回覆不含 key。
- `src/crates/concat/src/panes/settings.rs`：視窗 API server 的建構閉包加一行，讓它讀 Concat 存的 key。
- 不新增 crate 依賴。

### 執行時

- 呼叫 `jev_status` 只讀 `secrets.json`（視窗）或 `CONCAT_JEV_API_KEY`（其他），以及這個月的用量檔；不連網、不建 Jev 連線、不寫檔。沒有人呼叫時什麼都不讀（jev-client「Nothing uses the client until a feature asks」不變）。
- 視窗模式要從 MCP 使用 `jev_status`，需要安裝本 change 之後的新版 Concat；舊版視窗會被事先拒絕。

### 測試

- `concat-host`：分段規則的門檻與邊界值（剛好等於門檻、門檻兩側、0 與 1、非機率的值、規則與 Jev 不一致、規則沒把握）、門檻本身的檢查、`JevJudgement` 的 JSON 欄位名；狀態的每個停用原因、回覆不含 key、呼叫後沒有新增檔案。
- `concat-api`：key 來源依嵌入程式而定、`version` 列出 `jev`、JSON-RPC 線上形狀。
- `concat-mcp`：工具清單與 schema、舊版視窗不送出請求；e2e 如上。
- verify-concat：新增 journey，在 `concat --mcp headless`（scratch HOME、沒有 key）實際呼叫 `jev_status`，確認回 disabled，且 scratch home 沒有 `secrets.json` 與 `jev-usage/`。
- 實際 diff（2026-11-02 量，`git diff --numstat 1b908317`，含尚未 commit 的收尾檔案）：37 個檔案 +1,334／−80 行，原估計 600–900 行。
  - Rust 11 個檔案 +790／−20 行，其中測試約 470 行（三個新檔 `#[cfg(test)]` 之後的 315 行、`rpc.rs` 55 行、`tests/e2e.rs` 62 行、`tools.rs` 測試模組 29 行、`lib.rs` 既有測試的預期清單 10 行），程式約 320 行。
  - 本 change 的 artifact（proposal、design、spec delta、tasks）約 420 行；行號更新（主 spec 13 份與 BOUNDARIES）+63／−63 行；verify-concat 5 個檔案 +57／−3 行；`docs/MCP.md` +10 行。
  - 超出估計的主因是測試與文件；程式本身約 320 行。

### 文件與規範

- `docs/MCP.md`：工具表加 `jev_status`。
- 新 spec `docs/spectra/specs/jev-mcp-tools/spec.md`（archive 時由 delta 建立）。
- 在共用檔案中間新增程式造成 spec 與 BOUNDARIES 引用的行號偏移時，用 `docs/spectra/tools/reanchor.py` 更新。
