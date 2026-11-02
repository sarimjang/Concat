## Context

現況（2026-11-02，main 4156f5d4）：

- UI：`concat/src/studio.rs` 的 `shelves()` 在每次 UI 同步時對 manifest 的英文 name/description 做小寫子字串比對；有查詢時跨該分頁所有分類。`publish` 由 `ShelfStamp` 把關，只有 stamp 變了才重建。濾鏡分頁不含 `concat.adjust` 與 LUT 套件（`is_lut`）。
- API：`catalogue.list` 只能依 `kind` 篩選，回覆是 `PackageInfo` 陣列（依 id 排序）。`Request` 沒有 `deny_unknown_fields`。API 單執行緒：`concat-server/src/hub.rs` 在一條執行緒上依序 `dispatch`，每個請求的 `respond` 是 `Box<dyn FnOnce(Response) + Send>`，可以交給別的執行緒呼叫。
- jev-client：`JevClient::ask` 會阻塞，最長約 deadline 加一個 read timeout（預設 30 秒），文件明說不可在 UI 同步路徑或 hub 執行緒呼叫。`with_endpoint` 只接受 loopback，給測試用。
- spike（`docs/research/2026-10-24-ai-ops/spike-9.5/`，`jev-1.14.0`）：分頁內正例的勝出選項機率 0.50–1.00，30/30 是正解；負例 4/4 的 `no_match` 排第一（0.535–1.0），正例的 `no_match` ≤ 0.045；全目錄時 Noul 不可靠。延遲 p50 0.22 s、最慢 0.35 s。

## Goals / Non-Goals

**Goals:**

- 中文查詢在 UI 與 MCP 都找得到對的效果（例：「馬賽克」→ Pixelate），英文查詢至少保有原本的子字串結果。
- Jev 只在 UI 同步路徑與 hub 執行緒之外被呼叫；沒有 Jev 時行為與現在相同。
- MCP 回覆帶共用的 `{decision, jevConfidence, jevBand}`。

**Non-Goals:**

- 範本、字型、音效素材搜尋；改目錄內容或說明文字；改 `catalogue.list` 既有欄位。
- Jev 開關與設定 UI（jev-settings）；指向假伺服器的正式設定。

## Decisions

### 資料形狀

共用核心在 `concat_host::jev::search`：

- `SearchKey { kind: Option<Kind>, query: String }`：`query` 是去掉前後空白的原文（不轉小寫：中文不受影響，英文大小寫不同算不同鍵，只是多一次快取未命中）。UI 的鍵一定有 `kind`；API 沒給 `kind` 時是 `None`。
- `Candidate { id, name, kind, category, description }`：Jev 的一個選項。
- `Ranking { model, ranked: Vec<(id, probability)>, no_match }`：`ranked` 依機率由高到低，同分依目錄順序。
- `SearchCache<W>`：`HashMap<SearchKey, Entry<W>>`，`Entry::Asking(Vec<W>)`（請求中，`W` 是等待者）或 `Entry::Ranked(Ranking)`；`version: u64` 在每次存入排名時加一；排名最多留 64 筆，超過時丟最舊的。UI 用 `SearchCache<()>`（等待者沒有內容），API 用 `Arc<Mutex<SearchCache<Waiter>>>`。同一份程式，兩種容器。
- Jev 失敗不存入快取（之後的搜尋會再問）。

`catalogue.list` 帶 `query` 的回覆（`Reply::Search`）：

```json
{
  "packages": [ { "id": "concat.pixelate", "name": "Pixelate", ... } ],
  "jev": {
    "state": "ranked",
    "model": "jev-1.14.0",
    "judgement": { "decision": "concat.pixelate", "jevConfidence": 0.99, "jevBand": "review" }
  }
}
```

沒有用到 Jev 時 `"jev": {"state": "fallback", "reason": "no_key"}`。`reason` 是 `Unavailable::reason()` 的原因碼（`no_key`、`budget_exceeded`、`timeout`、`offline`、`busy`…），加上 `key_unreadable`（key 檔讀不出來）、`enough_matches`（子字串命中夠多，沒問）與 `no_candidates`（這個 kind 沒有分頁候選）。Rust 端 `Searched` 是 `#[serde(tag = "state")]` 的 enum，所以「ranked 卻沒有判斷」寫不出來。`PackageInfo` 不變。

### 候選 = 該分頁顯示的套件

候選是 `Catalogue::builtin()` 依目錄順序、該 kind 的套件，去掉 `concat.adjust` 與 LUT 濾鏡；沒給 kind 時是四個分頁 kind 的全部（不含 generator）。這與 UI 分頁的內容一致，也與 spike 的 `pool()` 一致（spike 的目錄沒有 LUT）。UI 與 API 共用 `search::candidates`；UI 的 `shelves()` 另有測試斷言兩者列出相同的 id。

- 不採「API 也把 adjust 給 Jev」：bead 9.5 的實作沿用第 1 點；adjust 只在 spike 的 `also` 出現。adjust 仍會出現在子字串命中裡（原本行為）。

### 請求照 spike 的形狀

`search::request` 照 `spike.py` 的 `request()`：state 依序是 `context`、`library_tab`、`search`、`catalogue`（每個候選的描述）；問題 `best` 是 Choice，選項是候選 id（去掉 `concat.` 前綴）並附「名稱（分類）：說明」（全目錄時是「名稱（kind, 分類）：說明」），最後是 `no_match`；同一個請求另問 `exists` Noul。模型用 `JevConfig` 的固定版本 `jev-1.14.0`，不用 `jev-latest`。

- 選項依目錄順序，只送一次：spike 送兩種順序是為了量測順序影響；只看一次呼叫時分頁內前 5 名就是 60/60。
- Noul 保留在請求裡、不拿來做決定：a6 說 state 與問題的形狀會位移機率，保留 spike 量過的形狀；「沒有符合」只看 `no_match`（REPORT：全目錄時 Noul 有 4/30 正例 < 0.5）。

### 什麼時候問 Jev、顯示什麼

- 問：查詢含非 ASCII 字元，或子字串命中少於 3 個（bead 9.1 決策「結果過少或非 ASCII 查詢時啟用」）。其他情況與現在完全相同，不送請求。
- Jev 選中的效果 = 機率高於 `no_match` 的效果，由高到低，最多 5 個（spike 量的是前 5 名）。`no_match` 排第一時，Jev 一個都不加（spike：負例 `no_match` ≥ 0.535，正例 ≤ 0.045）。
- 顯示順序：Jev 選中的效果在前，其餘子字串命中照原本順序在後。子字串命中從不被 Jev 拿掉：搜尋只排序候選，不執行動作。

### 判斷與門檻

`judgement` 是這次 Choice 的勝出選項：效果的 id，或 `"no_match"`；`jevConfidence` 是它的機率（a6：Choice 為勝出選項的機率）。規則判斷（`RuleVerdict`）：

- 勝出的是效果：它的名稱或說明含查詢 → `Yes`；不含且查詢全是 ASCII → `No`；不含且有非 ASCII → `Unsure`（子字串規則讀不懂這種語言）。
- 勝出的是 `no_match`：候選沒有子字串命中且查詢全是 ASCII → `Yes`；有命中 → `No`；沒有命中且有非 ASCII → `Unsure`。

門檻 `BandThresholds::new(0.2, 0.5)`：spike 分頁內 34 個勝出選項（30 正例、4 負例）的機率都 ≥ 0.5 且全對，所以 `autoAtLeast` 取 0.5；沒有任何錯的勝出選項可校準 `rejectAtMost`，取 0.2（勝出選項只有兩成機率時，機率已分散到其他選項）。中文查詢的規則一定是 `Unsure`，所以一律 `review`，與門檻無關；門檻只影響英文查詢，而 spike 沒有英文資料（記在 Risks）。

- 不採「每個效果各給一個判斷」：Choice 的機率加總為 1，第二名的機率不是「這個效果符合」的機率，不符合 a6 的 `jevConfidence` 定義。

### 搜尋用的 JevConfig：快速失敗

`search::config()`：連線 1 秒、讀取 2 秒、deadline 1 秒、同時最多 4 個、等待名額 0.5 秒，其他同預設。最長約 deadline 加一個讀取逾時，3 秒；spike 最慢 0.35 秒。搜尋是互動操作，等太久不如退回子字串結果。

### UI：防抖、自己的執行緒、只讀快取

- `library_query` 只記下文字，並重新啟動一個 400 ms 的單次 `slint::Timer`（spike 延遲 0.2–0.35 秒，適合「打字停下來再搜」）。計時器到了才呼叫 `search_now`。
- `search_now` 對每個有查詢的分頁算 `SearchKey`；已有排名或正在問的鍵跳過（`SearchCache::wait` 回 false）；需要問時開一條 `concat search` 執行緒呼叫 `search::ask`，結果經 `host::on_ui` 回到事件迴圈，`search_arrived` 寫進快取，接著的 publish 因 `ShelfStamp` 的 `searches` 版本變了而重建。
- `shelves()` 多一個 `Option<&Ranking>` 參數，由 `publish` 從快取取出；它的簽章拿不到 client，所以不可能呼叫 Jev。`None` 時行為與現在完全相同。
- client 在第一次需要時用 `secrets::load_jev_key` 建立（視窗讀 user 存的 key，與 jev-mcp-tools 一致）；回 `no_key` 或 key 讀不出來時丟掉，下次再讀，所以之後存的 key 不必重開 App。
- 不採 `host::spawn`（引擎排程器）：網路等待不該占排程器的名額，與卡片繪製相同用自己的執行緒。

### API：要問 Jev 的搜尋從自己的執行緒回覆

- `Api::search_later(request, respond)`：hub 對每個請求先呼叫它。不是「要問 Jev 的搜尋」就把 `(request, respond)` 原樣交回，hub 照舊 `dispatch`。是的話，它在 hub 執行緒上算候選與子字串命中（很快），把等待者登記進快取；第一個登記的人開一條執行緒問 Jev，結果到了就逐一回覆所有等待同一個鍵的請求。hub 立刻處理下一個請求。
- 快取已有排名、或不需要問、或 Jev 不可用（沒有 key）時，直接在 hub 執行緒上回覆，不開執行緒。
- `dispatch`（headless MCP、`concat-cli`、測試用的同步入口）走同一段程式，用 channel 等結果；等的只是那一個行程自己的呼叫，最長同上 3 秒。
- 不採「hub 執行緒上短逾時等待」：逾時期間所有其他 client 都排在後面。
- 不採「回 `pending`、由 MCP 輪詢」：多一個線上狀態、一個 MCP 迴圈、一次多餘的呼叫，JSON-RPC client 也得自己輪詢；從自己的執行緒回覆則每個 client 都是「問一次、得到答案」。
- 同時在問 Jev 的搜尋最多 `MOST_ASKING` = 4 個（`search::Asking`，UI 與 API 各一份）：等於 client 同時能送出的請求數（`max_in_flight`），超過的請求本來也只能排隊後回 `busy`，所以不再開執行緒、立刻回 `fallback`/`busy`。名額在執行緒結束前（含 panic 時的 drop）歸還。UI 雖有 400 ms 防抖，停頓後換個查詢仍會開新的執行緒，所以套同一個上限。
- 問 Jev 的執行緒一律經 `search::caught`（`catch_unwind`）呼叫 `ask`：`ask` panic 時當作 `busy`，照常回覆所有等待者並移除該鍵，之後同鍵會再問。不採 drop guard：API 與 UI 交還結果的方式不同（`answered` 與 `host::on_ui`），guard 得寫兩份，且要在 unwinding 中呼叫 `on_ui`；`catch_unwind` 把 panic 變成一般結果，兩邊原本的交還路徑不必改。原因碼用既有的 `busy`（與執行緒開不起來時相同，意思是「這次沒問成，之後再試」），不新增：jev-client 的原因碼是封閉集合。`app` profile 是 `panic = "abort"`，那裡 panic 仍會結束 App，這條只影響會 unwind 的建置（CLI 的 server、測試）。
- `Api::ask_jev_at(url)` 讓 Api 的搜尋改問本機 loopback 上的替身（經 `JevClient::with_endpoint`，非 loopback 拒絕）。只有測試呼叫；不加任何環境變數。

### 熱點檔案只新增

`message.rs`：`CatalogueList` 尾端加 `query`（`#[serde(default)]`），`Reply` 尾端加 `Search`，型別放在檔案尾端。`lib.rs`：模組宣告、`Api` 的兩個欄位、`run` 中 `CatalogueList` 的既有分支改成只配 `query: None`，並在 match 尾端加 `query: Some(_)` 的分支。`tools.rs`：只在 `effects_list` 的說明文字尾端加一句，不改名稱、位置、分派；`query` 由 `Request` 的 schema 自動出現。

## Implementation Contract

#### 行為

- UI：在任一分頁打「馬賽克」並停 400 ms，有 key 時 Pixelate 出現在最前面；沒有 key、離線、逾時時顯示與現在相同（中文是空的）。打字過程中不送請求。同一分頁同一查詢只問一次。
- MCP `effects_list {kind?, query}` 與 RPC `catalogue.list {kind?, query}` 回 `{packages, jev}`；沒有 `query` 時回覆與現在相同。
- 要問 Jev 的搜尋在 hub 上不擋其他請求；它本身最晚約 3 秒回覆。

#### 介面

- `concat_host::jev::search::{SearchKey, Candidate, Ranking, SearchCache, candidates, substring, wants_jev, request, ask, config, thresholds, rule}`。
- `concat_api::{Search, Searched, Respond}`；`Request::CatalogueList { kind, query }`；`Reply::Search(Search)`；`Api::search_later(&mut self, Request, Respond) -> Option<(Request, Respond)>`；`Api::ask_jev_at(&mut self, url: &str) -> Result<(), EndpointRefused>`。

#### 失敗模式

- Jev 任何失敗：`fallback` 加原因碼、子字串結果，不是錯誤。未知的 `kind` 仍是 `Invalid`（與現在相同）。
- 回覆執行緒開不起來，或已有 4 個搜尋在問 Jev：回 `fallback`/`busy` 與子字串結果，其他請求不受影響。

#### 驗收

- concat-host：請求形狀（只含該分頁候選、濾鏡不含 adjust、`no_match` 最後、模型 `jev-1.14.0`）、排名讀取、`no_match` 第一時不加結果、快取狀態轉移與版本、判斷規則表。
- concat-api：用本機替身：中文查詢回 Pixelate 與 `review`；`no_match` 時不加結果；沒有 key 回 `fallback`/`no_key`；替身不回應時回 `fallback`/`timeout`。
- concat-server：替身不回應時，另一個 client 的 `version` 在搜尋回覆前就回來。
- concat：`shelves()` 有排名與沒有排名的結果、與 `search::candidates` 相同的 id、`ShelfStamp` 版本。
- verify-concat：headless 沒有 key，`effects_list` 帶「馬賽克」回 `fallback`/`no_key` 不報錯，帶「blur」回子字串結果。

#### 範圍

- 在範圍內：上述核心、UI 搜尋框、`catalogue.list`/`effects_list` 的 `query`、hub 的轉交、測試、journey、`docs/MCP.md`、因此偏移的 spec 行號。
- 不在範圍內：設定 UI、Jev 開關、範本與音效搜尋、改目錄內容、用真的 Jev 驗收。

## Risks / Trade-offs

- [門檻沒有英文資料] → 英文查詢的 `auto`／`reject` 只靠 spike 的中文分布推定；搜尋不執行動作，錯的 band 只影響 AI 要不要複核。
- [查詢與正解是同一作者寫的] → 「非作者寫的查詢與更多負例」需要真的 key，留在 Open Questions。
- [舊版視窗不認得 `query`] → 它會忽略 `query`、回整份陣列（原本行為，符合 `jevEmbedded`），但形狀是陣列而不是 `{packages, jev}`；工具說明寫明。
- [UI 沒有 key 時每個新查詢仍開一條執行緒] → `JevClient` 沒有 key 時立即回 `no_key`、不連網，代價只是一條短命的執行緒。
- [API 的 client 建好後不會察覺 key 換了] → 回 `no_key` 或 key 讀不出來時會丟掉重建；換成另一把 key 要等 jev-settings 提供通知。

## Migration Plan

不需要遷移：新增的參數與回覆只在帶 `query` 時出現；舊版視窗退回原本的列表。

## Open Questions

- 用真的 Jev 跑一組非作者寫的查詢（由沒看過目錄的人或拿不到目錄的全新 agent 寫）與更多負例，校準 `no_match` 規則與門檻（bead 9.5 實作沿用第 5 點）。需要 user 的 key 與送出核准。
