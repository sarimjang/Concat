## Why

G7 要讓 Concat 內建 Jev（TypeSafe 的分類模型），使用者自備 API key，AI 經由 Concat 使用。現在 Concat 沒有任何雲端判斷能力，也沒有地方安全地存 key。repo 裡唯一的祕密先例是 Automation 的 token，它以明文寫在 settings.json，靠 0600 權限保護。

中文搜尋效果庫的 spike（concat-egy.9.5.1，2026-10-26）證明這件事值得做：在分頁內搜尋時，Jev 對 30 個中文查詢的前 5 名全部命中，現行子字串搜尋是 0/30。Jev 的設定頁、MCP 狀態工具、效果庫搜尋都要先有一個共用的連線基礎，這個 change 就是那個基礎（BOUNDARIES c 表 #15，W1）。

## What Changes

本 change 只改 `concat-host`，加兩個新模組，沒有任何既有功能呼叫它們，所以 Concat 的行為不變。

### 存放 key（`secrets` 模組）

- key 存在設定資料夾的 `secrets.json`：Unix 上權限 0600，先寫暫存檔再改名；檔案已存在且權限較寬時，寫入時收窄。檔裡其他項目原樣保留。
- key 的型別只在送出請求時取出原文。印出、除錯輸出都只顯示 `***`，也不能被序列化。
- 存入前檢查：去掉前後空白後不能是空的，只能是可見的 ASCII 字元。這也擋掉夾帶換行、偽造 HTTP 標頭的 key。
- 另一個來源只讀環境變數 `CONCAT_JEV_API_KEY`，不碰檔案。headless 模式要用這一個（D-7）；把它接到 headless 屬於 jev-mcp-tools。

### 連線（`jev` 模組）

- 請求只送到 `https://api.typesafe.ai`。連線只信任 Concat 隨附的根憑證，和 `net::strict_agent()` 用同一套設定（D-9），而且不跟隨重新導向：轉址回應算是讀不懂的回覆。每個客戶端只建一個連線代理，重複使用。
- 會攔截 TLS 的網路下，結果是「憑證不受信任」，不重試，呼叫端照原本的做法繼續。
- 端點只能改到本機回送位址，給測試的假伺服器用。沒有任何環境變數能改端點。
- 送出固定版本的模型，預設 `jev-1.14.0`；回覆帶回實際作答的模型版本。
- 提問支援 Noul 與 Choice。state 的頂層欄位、問題、選項，都照呼叫端給的順序送出。Jev 會偏好排在前面的選項，而這個 workspace 的 `serde_json` 會把物件的鍵依字母重排。
- 429、529 依 `Retry-After` 重試，總時間有上限。逾時、離線、401、其他 4xx 與 5xx 都轉成明確的「不可用原因」，不會 panic，原因文字裡也不會出現 key。伺服器回傳的模型名稱也先把 key 換成 `***`、限制長度，才寫進用量帳本、log 或回覆。
- 同時進行的請求有上限，預設 4 個。超過時排隊等待，等太久回「忙碌」。
- 每月預算預設 US$1，可由呼叫端調整。每次請求前先查本月花費，達到預算就不送出，回報已花和預算。用量帳本放在資料資料夾，每月一個只附加的檔案，只記時間、模型和 input tokens，不記內容。
- 「測試連線」查詢可用模型清單（`GET /v1/models`），不計費。

## Owns

- `jev-client`

## References

（無）

## Non-Goals

- 各功能要問 Jev 什麼、送哪些資料、怎麼過濾隱私，由各個嵌入 Jev 的功能自己決定（例：asset-search）。
- 設定頁、啟用開關、預算設定的保存（→ jev-settings）。
- MCP 與 RPC 的暴露、`jev_status`、`jevBand` 型別，以及把 headless 接到環境變數（→ jev-mcp-tools）。
- 效果庫搜尋（→ asset-search）。
- 系統鑰匙圈（D-7：自行 build 的 App 簽章常變）、手機版（D-7）。
- 通用提問工具 `jev_ask`（D-7 已排除）。
- 圖片與 Box 問題、Score 問題、長 context 標頭。
- 在本機計算 token 數，或擋下過大的請求。API 自己的上限（400、413）照常回報為「請求被拒」。
- 顯示 key 的任何片段，例如末 4 碼。
- 跨行程精確控管預算：還在進行中的請求不預先扣額，超出量最多是同時進行的那幾個請求的費用。

## Capabilities

### New Capabilities

- `jev-client`：Jev 的連線基礎，包含 key 的存放與讀取來源、只信任隨附根憑證的連線、固定模型版本、照順序送出的提問、重試與期限、併發上限、每月預算與用量帳本，以及不可用時的明確原因。

### Modified Capabilities

（無）

## Impact

### 程式碼

- 新增 `src/crates/concat-host/src/secrets.rs`：key 型別、私有檔讀寫、環境變數來源。
- 新增 `src/crates/concat-host/src/jev/`：客戶端、請求與回覆型別、用量帳本。
- `src/crates/concat-host/src/lib.rs`：新增 `pub mod jev;`、`pub mod secrets;` 兩行。
- `src/crates/concat-host/src/logs.rs`：日期換算 `civil` 改成 crate 內可見，給帳本算 UTC 月份，演算法不變。
- `src/crates/concat-host/src/net.rs`：新增一個只信任隨附根憑證、不跟隨重新導向的 agent 函式；`strict_agent` 與其呼叫端不變（2026-10-26 review 後補上）。
- 不新增任何依賴：沿用已有的 ureq 2、rustls、serde、serde_json、log。

### 執行時

- 沒有任何既有程式呼叫新模組。Concat 啟動時不讀 `secrets.json`、不讀 `CONCAT_JEV_API_KEY`、不連網，也不建立用量帳本。

### 測試

- `concat-host` 的單元測試，加上本機回送位址的假伺服器（沿用 `models.rs` 的 `TcpListener` 寫法），不打真正的 TypeSafe API。
- 涵蓋：key 的存放與權限、遮蔽、環境變數來源、照順序送出、重試與期限、各種不可用原因、預算、併發上限、不受信任的憑證、不跟隨轉址、伺服器回顯 key 時的遮蔽。
- 另有兩項外洩檢查：key 只出現在 `secrets.json` 一個檔案裡；log 的每一行（含 ureq 自己的 debug 輸出）都不含 key。
- 預估 diff：約 900–1,200 行，含測試。這是估計，apply 結束時用 `git diff --stat` 確認。

### 文件與規範

- 新 spec `docs/spectra/specs/jev-client/spec.md`（archive 時由 delta 建立）。
- BOUNDARIES 不需要改：c 表 #15、D-7、D-9 已經寫好。
