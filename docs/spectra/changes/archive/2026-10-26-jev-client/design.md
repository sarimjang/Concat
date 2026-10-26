## Context

- G7 讓 Concat 內建 Jev（TypeSafe 的分類模型，回傳機率、不生成文字），使用者自備 API key。v1 的範圍由 D-7 決定：jev-client、jev-settings、jev-mcp-tools（只限 `jev_status` 和 `jevBand` 型別）、asset-search。本 change 是第一個，只做連線基礎，只改 `concat-host`（BOUNDARIES d 節 W1）。
- 現況：
  - 網路：`concat-host` 已有 ureq 2（同步）、rustls、webpki-roots。`net::strict_agent(connect, read)` 只信任隨附根憑證，目前用在更新 manifest 和音效清單（`concat-host/src/net.rs`）。D-9 決定 Jev 用它。
  - 祕密：唯一的先例是 Automation token，明文存在 `settings.json`。私有檔寫法有兩份，都不在 `concat-host`：`concat/src/prefs.rs` 的 `write_private`，以及 `concat-server/src/discovery.rs` 的 `write`；後者在檔案已存在時也會收窄權限。`concat-host` 位於依賴圖的下層，不能呼叫這兩者。
  - 日期：`concat-host/src/logs.rs` 有 `civil(days)`，把 Unix 日數換成 UTC 年月日（Howard Hinnant 演算法），目前是私有函式。
  - 測試先例：`concat-host/src/models.rs` 的 `a_partial_download_is_finished_from_a_range` 用 `127.0.0.1:0` 的 `TcpListener` 當假伺服器。
  - JSON：workspace 的 `serde_json` 沒開 `preserve_order`（`Cargo.lock` 裡 serde_json 不依賴 indexmap），所以 `serde_json::Value` 的物件會依鍵名的字母排序寫出。
- spike 的實測（`docs/research/2026-10-24-ai-ops/spike-9.5/REPORT.md`，concat-egy.9.5.1）：
  - 一次分頁搜尋約 2,600 input tokens（約 US$0.0001），延遲 0.2–0.35 秒。
  - Jev 偏好排在前面的選項，所以呼叫端必須能控制順序。
  - 回應的 `model` 欄位是實際作答的版本。
- TypeSafe 文件（docs.typesafe.ai，2026-10-26 讀取）：
  - 價格是每百萬 input tokens US$0.042，output 免費。
  - 429 是超過速率限制，529 是過載；兩者都應退避後重試，可以依 `Retry-After`。
  - 請求的 body 上限是 32 MiB。
- 熱點：本 change 不碰 `tools.rs`、`commands/mod.rs`、`message.rs`（e5）。

## Goals / Non-Goals

**Goals:**

- 一個執行緒安全、可共用的 Jev 客戶端：嵌入功能可以放在背景執行緒呼叫，失敗時拿到固定的原因代碼，退回自己原本的做法。
- key 的兩個來源（私有檔、環境變數）及其存放規則；key 不出現在其他檔案、回覆或 log。
- 連線只信任隨附根憑證，端點不能被導到本機以外的地方。
- 每月預算和不含內容的用量帳本，讓失控的呼叫迴圈有硬上限。
- 全部用本機假伺服器測試，CI 不需要網路或 key。

**Non-Goals:**

- 任何功能的提問設計、要送哪些資料、隱私過濾（各個嵌入功能自己負責）。
- 設定頁、啟用開關、預算設定的保存（jev-settings）；MCP 和 RPC、`jev_status`、`jevBand`、把 headless 接到環境變數來源（jev-mcp-tools）；效果庫搜尋（asset-search）。
- 系統鑰匙圈、手機版、`jev_ask`（D-7）；圖片、Box、Score 問題；長 context 標頭；串流。
- 本機計算 token 數、擋下過大的請求、顯示 key 的片段。
- 讓 Concat 的任何既有流程呼叫客戶端。

## Decisions

### 新模組放在 concat-host：secrets 與 jev

`concat-host/src/secrets.rs` 放 key 型別、私有檔讀寫、環境變數來源；`concat-host/src/jev/` 放客戶端（`mod.rs`）、請求與回覆型別和照順序寫出（`wire.rs`）、用量帳本（`ledger.rs`）。`lib.rs` 只新增兩行 `pub mod`。

- 理由：W1 規定只改 `concat-host`；`concat-api` 已經依賴它，之後 jev-mcp-tools 可以直接注入（J1 §3.2 方案 A）；新模組不改上游既有邏輯（g2）。
- 替代方案：新 crate `concat-jev`。純邏輯可以不編整個 host 就測試，但多一個 crate 和一層注入；J1 建議等 `jev/` 超過約 1,200 行，或 `concat-cli` 需要單獨使用時再抽出。

### key 存在設定資料夾的 secrets.json（0600）

`AppDirs.config/secrets.json` 是一個 JSON 物件，key 放在 `jevApiKey`。寫入照 `discovery.rs` 的做法：

- 先寫 `secrets.json.<pid>.part`，Unix 上以 0600 建立；檔案已存在時用 `set_permissions` 收窄到 0600。
- 寫完 `sync_all`，再 `rename` 成 `secrets.json`；失敗就刪掉暫存檔。
- 只改 `jevApiKey` 一項，其他項目照原樣寫回；`jevApiKey` 是最後一項時，刪除整個檔案。

讀取：

- 沒有檔案，就是沒有 key。
- 讀不到、不是 JSON 物件、`jevApiKey` 不合格：回錯誤。錯誤只寫檔名和錯誤種類，不寫檔案內容。
- 檔案存在但讀不成 JSON 物件時，存入和刪除都回同一個錯誤，不動檔案（fail closed）：讀不到的項目無法保留，直接覆寫可能毀掉使用者放在裡面的東西。設定頁可以請使用者修好或刪掉它。

- 理由：D-7 決定用 0600 私有檔、不用鑰匙圈（自行 build 的 App 簽章常變）。和 `settings.json` 分開，使用者貼設定檔、`salvage` 重讀設定時都碰不到 key（J1 §1.2）。用物件而非純文字，之後有別的祕密也不必換格式。
- 替代方案：放進 `settings.json`（J1 方案 A，被否決：整檔會被序列化、重讀、分享）；系統鑰匙圈（D-7 排除）；自行加密（金鑰無處可放，等於明文）。

### 環境變數來源只讀 CONCAT_JEV_API_KEY

`secrets::jev_key_from_env()` 只讀 `CONCAT_JEV_API_KEY`，套用同樣的檢查，從不讀 `secrets.json`。值不合格時記一行 warning，只寫原因，不寫內容。實作上走一個可注入查詢函式的內部版本，測試就不必改真正的行程環境。

- 理由：headless 的 Api 跑在 agent 啟動的行程裡，HOME 和環境都由 agent 控制。如果 headless 讀使用者存的 key，等於讓任何能啟動 `concat --mcp headless` 的程式免授權用到它（J1 §1.4）。只認環境變數，等於 agent 自帶 key，沒有新增權限。
- 誰用哪個來源由嵌入方決定：視窗用私有檔（jev-settings），headless 用環境變數（jev-mcp-tools）。本 change 只提供兩個來源。

### key 只能是可見 ASCII，印出時是星號

`Secret::new` 去掉前後空白後，要求非空、最多 512 字元、每個字元都在 U+0021–U+007E。`Debug` 和 `Display` 輸出 `***`；不實作 `Serialize`、`Clone`；原文只能用 crate 內的 `expose()` 取出，而且只有組 `Authorization` 標頭時才會用到。

- 理由：換行或空白會讓 HTTP 標頭被偽造，或在複製貼上時悄悄弄壞 key；不能 `Clone`、不能序列化，key 就不會被意外帶進設定或回覆的型別。
- 替代方案：照實存入任何字串（被否決：標頭注入）；只遮蔽 `Display`（被否決：`{:?}` 常出現在 log）。

### 連線只用 strict_agent，端點只能改到本機回送位址

每個 `JevClient` 建一個 `ureq::Agent` 並重複使用：TLS 設定和 `net::strict_agent(connect, read)` 相同，只信任隨附根憑證，但不跟隨重新導向。這個 agent 由 `net.rs` 新增的 `strict_agent_without_redirects` 提供；`strict_agent` 本身和它的呼叫端（更新 manifest、音效清單）不變。端點預設 `https://api.typesafe.ai`。`with_endpoint` 只接受主機為 `localhost`、`::1` 或 `127.0.0.0/8` 位址的 `http`／`https` URL：解析出主機，再比對字面值或 IP 範圍，不是比對字串開頭，所以 `127.0.0.1.example.com` 會被拒絕。本 change 不讀任何改變端點的環境變數。

- 理由：
  - D-9 = (a)：會攔截 TLS 的網路下，Jev 視同離線，key 和查詢不經中間設備。
  - 能把端點改到任意主機，就能把 `Authorization` 送給任何人（J1 §7.1）；限定本機回送，最壞情況只會送給同一台機器上、本來就讀得到 `secrets.json` 的行程。
  - 不跟隨重新導向（2026-10-26 review 後的決定）：3xx 回應一律回 `malformed`，不讀 body，也不連到它指的位址。導向位址來自伺服器；跟隨的話，ureq 會把它寫進自己的 debug log（ureq 2.12.1 `src/unit.rs:212`），而 spec 不允許任何 log 含 key。被導向的 `check()` 也可能在 key 沒送到 TypeSafe 的情況下成功。不跟隨也不損失功能：ureq 對 POST 的 301–303 只會改成不帶 body 的 GET，307／308 則不跟隨。ureq 2 只能在 agent 上設定導向次數，不能逐一請求關掉，所以要在 `net.rs` 新增函式；agent 的 `redirects` 是 0 時，ureq 把 3xx 原樣交回（`src/unit.rs:165`）。
  - Supersedes：apply 補記（2026-10-26）的「沿用 ureq 預設會跟隨導向，跟隨時不帶 key 和 body，由測試 `a_redirect_carries_neither_the_key_nor_the_state` 驗證」，由上一點取代。
- 替代方案：`net::agent()`（D-9 的 (b)，被否決）；只在 `cfg(test)` 開放端點（被否決：jev-mcp-tools 的端到端測試在別的 crate，需要正式 build 也能指向假伺服器）；照 ureq 預設跟隨導向、只靠 `RedirectAuthHeaders::Never` 擋下 key（apply 時的做法，2026-10-26 review 後被否決，理由見上）。

### 憑證不受信任用錯誤型別判斷

TLS 握手失敗時，ureq 回 `ErrorKind::ConnectionFailed`，來源是 rustls 包在 `io::Error` 裡的錯誤。客戶端沿著來源鏈找：遇到 `io::Error` 就用 `get_ref()` 取出內層，`downcast_ref::<rustls::Error>()` 得到 `InvalidCertificate(_)` 時，回 `untrusted_certificate`；其他連線錯誤回 `offline`。讀取回應時的 `io::ErrorKind::TimedOut` 或 `WouldBlock` 回 `timeout`；連線階段的逾時算連不上，回 `offline`。回應的狀態列或標頭無法解析（ureq 的 `BadStatus`、`BadHeader`）回 `malformed`。

- 理由：D-9 要求錯誤訊息說明原因；依型別判斷，不會因為錯誤訊息改了措辭就失效。
- 測試分兩層：
  - 判斷函式的單元測試：自己組出 `io::Error` 包著 `rustls::Error::InvalidCertificate(UnknownIssuer)`、`io::ErrorKind::TimedOut`、`ConnectionRefused` 等錯誤，確認對應到正確的原因代碼，不需要伺服器。
  - 端到端測試：在本機起一個 rustls 伺服器，出示測試用的自簽憑證，確認 ureq 真的把握手錯誤照上面的方式包起來。憑證和私鑰是測試資料，不是祕密：用 openssl 產生，有效期 100 年，存成 DER 二進位檔，用 `include_bytes!` 讀入（PEM 格式的私鑰容易被秘密掃描工具誤報）。就算憑證過期，rustls 回的仍是 `InvalidCertificate`。
- 替代方案：比對錯誤訊息裡的 `certificate` 字樣（被否決：脆弱）。

### 請求照呼叫端的順序寫出

請求型別用有序清單，不用 `serde_json::Value` 的物件：

- `JevRequest.state` 是 `Vec<(String, serde_json::Value)>`。
- `questions` 是 `Vec<(String, Question)>`。
- `Question::Choice.options` 是 `Vec<(String, Option<String>)>`。

序列化時自己實作 `Serialize`，用 `serialize_map` 依清單順序寫出每一項，再用 `serde_json::to_vec` 直接寫成 bytes，中途不轉成 `Value`。頂層欄位內部的巢狀值，仍照 `serde_json` 的寫法。

- 理由：
  - 這個 workspace 的 `Value` 物件會依字母排序。
  - Jev 偏好排在前面的選項（jaggedness 第 8 項）；spike 也特意用兩種順序測試。
  - 之前的 Jev 實驗發現，state 頂層鍵的順序會讓機率整體位移 0.2–0.4（`jev/REPORT.md` 的鍵序效應）。
- 替代方案：開啟 workspace 的 `preserve_order`（被否決：會改變所有 crate 裡 `Map` 的輸出順序，影響既有能力）。

### 固定模型版本

`JevConfig.model` 預設 `jev-1.14.0`，不用 `jev-latest`。`JevReply.model` 取回應的 `model` 欄位。

- 理由：別名換版時答案會變，門檻也要跟著重新校準（`models.md`）；回報實際版本，問題可以追到是哪個版本答的。

### 429 與 529 在期限內重試

- 最多 3 次嘗試。
- 等待時間：`Retry-After` 是整數秒時用它，上限 10 秒；否則第二次前等 0.5 秒、第三次前等 1 秒。
- 每次等待前先算：若等完會超過這次呼叫的期限（預設開始後 20 秒），就不等，直接回 `rate_limited`（429）或 `overloaded`（529）。
- 其他狀態碼和傳輸錯誤都不重試。
- apply 的決定（2026-10-26）：每次嘗試的整體上限就是讀取逾時，同時不超過「期限加讀取逾時」減去已經過的時間。原因：ureq 2.12.1 的請求一旦設了 `Request::timeout`，agent 的 `timeout_read` 就不再生效（`stream.rs` 改用離整體期限的剩餘時間當每次讀取的逾時），兩者不能並用。只用每次讀取的逾時時，一次擠一個位元組的伺服器可以無限拖住呼叫；用整體上限就拖不住。整體上限從這次嘗試開始時起算（ureq 在查 DNS、連線之前就定下），所以連線和 TLS 握手會用掉一部分讀取逾時；spike 實測整個請求只要 0.2–0.35 秒，影響可忽略。連線本身另受 `timeout_connect` 約束，ureq 兩種情況都會套用。

- 理由：TypeSafe 文件建議對 429、529 退避重試；其他錯誤重試也不會成功。期限讓最壞的等待時間有上限，背景執行緒不會被拖住太久。
- 替代方案：J1 提議連線錯誤也重試（被否決：離線時重試只會拖慢退回原行為）。

### 不可用原因是固定的一組代碼

`Unavailable` 是 enum，`reason()` 回固定字串：`no_key`、`budget_exceeded`、`budget_unknown`、`busy`、`offline`、`untrusted_certificate`、`timeout`、`unauthorized`、`rate_limited`、`overloaded`、`rejected`、`server_error`、`malformed`。

- `rejected`（401、429 以外的 4xx）帶狀態碼，以及最多 300 字元的回應 body，其中每次出現的 key 都換成 `***`。
- 伺服器回傳、會離開客戶端的字串（作答的 `model`、連線檢查列出的模型名稱）照同樣方式處理：先把每次出現的 key 換成 `***`，再截到最多 100 字元，才寫進用量檔、log 或回給呼叫端（2026-10-26 review 後補上）。
  - 遮蔽一定是離開前的最後一步（2026-10-26 獨立驗收後補上）。用量檔會把可見 ASCII 以外的字元寫成 `_`；先遮蔽再改寫的話，伺服器只要把 key 裡的 `_` 換成空白回傳，用量檔就會拼回完整的 key。所以寫進用量檔和 log 的模型名稱，先照用量檔的寫法改好，再遮蔽、截斷；寫入時再改一次也不會變。
  - log 直接印出這個名稱，不用 `{:?}` 逸出：它只剩可見 ASCII，無法斷行或偽造 log 行，而逸出本身也是遮蔽之後的改寫，key 含反斜線時會拼回 key。
  - 遮蔽、截斷後若仍看得到 key，整段只留 `***`。只有 key 本身含 `*` 時才可能發生：`***` 和前後的字拼回了 key。
- `server_error`（529 以外的 5xx）只帶狀態碼。
- `Display` 是英文說明，不含 key；介面上的在地化文字由 jev-settings 依代碼提供。

- 理由：嵌入功能和 MCP 需要穩定的代碼才能分流（J1 §3.3 的離線降級）。保留部分 body，開發者看得到 422 的驗證訊息；替換 key，防止伺服器回顯標頭。伺服器可能回顯 key 的地方不只錯誤 body，`model` 這類字串也一樣；長度上限讓異常的名稱撐不大用量檔。
- 替代方案：完全丟掉 body（J1 §4.2，被否決：除錯時看不到哪個欄位錯）。

### 每月預算與只附加的用量帳本

- **帳本位置**：`AppDirs.data/jev-usage/<YYYY-MM>.tsv`，月份是 UTC，用 `logs::civil` 計算（改成 `pub(crate)`，演算法不變）。
- **寫入**：每個帶 `usage.input_tokens` 的回覆，用 append 模式一次寫入一行：`<unix 秒>\t<model>\t<input tokens>\n`，不記任何內容。
- **計價**：每個 token 42 奈美元（US$0.042 ÷ 1,000,000）。花費和預算都換成整數奈美元比較，邊界精確；預算由 `monthly_budget_usd × 1e9` 四捨五入，非有限值或負值視為 0。
- **送出前檢查**：本月花費 ≥ 預算回 `budget_exceeded`（帶花費與預算）；本月檔案存在但讀不到，回 `budget_unknown`（fail closed）；不能解析的行跳過。這兩種情況都不連網。
- **查詢花費**：`spend()` 不連網，回月份、tokens、美元、預算。
- **不計費的呼叫**：連線檢查不檢查預算，也不記帳。

- 理由：
  - 每月一個只附加的檔案，不必上鎖：每行一次 `write_all`，長度遠小於一個區塊，同一台機器上多個行程同時附加也不會互蓋。
  - 換月時自然歸零。
  - 檔案本身就是不含內容的用量紀錄，jev-settings 可以直接顯示。
- 替代方案：
  - JSON 帳本整檔讀改寫（被否決：兩個行程同時寫會遺失更新，要上鎖）。
  - 在記憶體累計（被否決：重啟就歸零，擋不住跨行程的失控迴圈）。
  - 在本機估算請求大小再預扣（被否決：一次請求最多約 US$0.003，帶來的複雜度不值得）。

### 同時進行的請求有上限

用 `Mutex<usize>` 加 `Condvar` 做名額：

- 預設 4 個，等待上限預設 10 秒；設定值 0 視為 1。
- 拿不到名額就回 `busy`，不連網。
- 請求和連線檢查共用名額。

- 理由：擋住呼叫端的爆量。4 是 J1 的建議；spike 用 6 個併發跑完 140 個請求，全部成功（腳本會自動重試 429，所以不能斷定期間完全沒被限速）。
- 替代方案：無上限、全靠伺服器的 429（被否決：失控迴圈會先燒完速率限制，拖累使用者其他的 Jev 用量）。

### jevConfidence 與 API 的 confidence 分開

`Answer::jev_confidence()` 依 BOUNDARIES a6 定義：Noul 是「是」的機率，Choice 是勝出選項的機率。API 回的 `confidence` 是機率分布有多集中，兩者不同，在 `Answer::Choice` 裡保留原名 `confidence`。

- 理由：e2 規定用 a6 的標準名稱；把兩者混為一談，之後 jevBand 的門檻會校準錯。

### 客戶端是阻塞式，由呼叫端放到背景執行緒

`ask`、`check` 會阻塞，最長約為期限（20 秒）加一次讀取逾時。`JevClient` 是 `Send + Sync`，用 `Arc` 共用。

- 理由：沿用 ureq 2，不引入 async runtime。BOUNDARIES 的非同步規則和 J1 §3.3 都要求：嵌入方不得在 UI 同步路徑或 Api 的 hub 執行緒上呼叫。
- 替代方案：內建執行緒池或 job 模型（被否決：要怎麼排程，屬於嵌入方的設計，例如 asset-search 的防抖與快取）。

## Implementation Contract

#### 行為

- 本 change 之後，沒有任何既有流程呼叫新模組。Concat 啟動時不讀 `secrets.json`、不讀 `CONCAT_JEV_API_KEY`、不連網、不建 `jev-usage/`。
- 嵌入方可以這樣使用：
  1. 用 `secrets::load_jev_key(&dirs)`（視窗）或 `secrets::jev_key_from_env()`（headless）取得 `Option<Secret>`。
  2. 用 `JevClient::new(key, JevConfig::default(), &dirs)` 建立客戶端，放進 `Arc`。
  3. 在背景執行緒呼叫 `ask(&request)`；拿到 `Err(Unavailable)` 就退回原本的做法。

#### 介面

`concat_host::secrets`：

- `Secret`：`Secret::new(&str) -> Result<Secret, KeyError>`；`Debug`／`Display` 為 `***`；沒有 `Clone`、`Serialize`；`pub(crate) fn expose(&self) -> &str`。
- `load_jev_key(&AppDirs) -> Result<Option<Secret>, SecretsError>`、`save_jev_key(&AppDirs, &Secret) -> Result<(), SecretsError>`、`forget_jev_key(&AppDirs) -> Result<(), SecretsError>`。`SecretsError` 的文字含檔案路徑與錯誤種類，不含檔案內容。
- `jev_key_from_env() -> Option<Secret>`。

`concat_host::jev`：

- `JevConfig { model: String, monthly_budget_usd: f64, connect_timeout: Duration, read_timeout: Duration, deadline: Duration, max_in_flight: usize, queue_wait: Duration }`，`Default` 依序為 `jev-1.14.0`、1.0、5 秒、10 秒、20 秒、4、10 秒。
- `JevClient::new(key: Option<Secret>, config: JevConfig, dirs: &AppDirs) -> JevClient`。
- `JevClient::with_endpoint(self, url: &str) -> Result<JevClient, EndpointRefused>`。
- `JevClient::ask(&self, request: &JevRequest) -> Result<JevReply, Unavailable>`、`JevClient::check(&self) -> Result<Vec<String>, Unavailable>`、`JevClient::spend(&self) -> Result<Spend, Unavailable>`。
- `JevRequest { state: Vec<(String, serde_json::Value)>, questions: Vec<(String, Question)> }`。
- `Question::Noul { instructions: String, criteria: Option<NoulCriteria> }`，`NoulCriteria { yes: String, no: String }`，寫成 `{"true": …, "false": …}`。
- `Question::Choice { instructions: String, options: Vec<(String, Option<String>)> }`，寫成 `"criteria": {<option>: <description or null>, …}`。
- `JevReply { model: String, answers: Vec<(String, Answer)>, input_tokens: u64, seconds: f64 }`；answers 依請求的問題順序排列。
- `Answer::Noul { yes: f64 }`、`Answer::Choice { choice: String, confidence: f64, probabilities: Vec<(String, f64)> }`；`Answer::jev_confidence(&self) -> f64`。
- `Unavailable`：13 個變體，對應上面的原因代碼；`reason(&self) -> &'static str`；`BudgetExceeded { spent_usd: f64, budget_usd: f64 }`、`Rejected { status: u16, detail: String }`、`ServerError { status: u16 }`。
- `Spend { month: String, input_tokens: u64, usd: f64, budget_usd: f64 }`。

`concat_host::net`：

- 新增 `strict_agent_without_redirects(connect: Duration, read: Duration) -> ureq::Agent`：和 `strict_agent` 同樣的逾時與隨附根憑證，另加 `redirects(0)`。

#### 線上格式

- `POST <endpoint>/v1/systemone`，標頭 `Authorization: Bearer <key>`、`Content-Type: application/json`。
  - body：`{"model": …, "state": {<照順序>}, "questions": {<id>: {"type": "noul"|"choice", "instructions": …, "criteria": …}, …}}`。
  - 回應讀 `model`、`answers.<id>.type`、`noul`、`choice`、`confidence`、`probabilities`、`usage.input_tokens`。
- `GET <endpoint>/v1/models`，讀 `models[].name`。
- 帳本：`AppDirs.data/jev-usage/<YYYY-MM>.tsv`，每行 `<unix 秒>\t<model>\t<input tokens>\n`。
- `secrets.json`：`{"jevApiKey": "<key>", …其他項目}`。

#### 失敗對照

| 情況 | 結果 | 會連網嗎 |
| --- | --- | --- |
| 沒有 key | `no_key` | 否 |
| 本月花費 ≥ 預算 | `budget_exceeded` | 否 |
| 本月帳本存在但讀不到 | `budget_unknown` | 否 |
| 等不到名額 | `busy` | 否 |
| 連不上（含連線逾時）、DNS 失敗、連線被拒 | `offline` | 是 |
| 憑證不鏈到隨附根憑證 | `untrusted_certificate` | 是，不重試 |
| 讀取逾時 | `timeout` | 是 |
| 401 | `unauthorized` | 是 |
| 429／529 用完次數或期限 | `rate_limited`／`overloaded` | 是 |
| 其他 4xx | `rejected`（狀態碼與遮蔽後的 body，最多 300 字元） | 是 |
| 其他 5xx | `server_error`（狀態碼） | 是 |
| 3xx 轉址 | `malformed`（不跟隨） | 是 |
| 回應的狀態列或標頭無法解析 | `malformed` | 是 |
| 200 但缺答案、型別不符、不是數字 | `malformed` | 是 |

帳本寫入失敗只記一行 warning（含路徑、不含內容），回覆照常回傳。

#### 驗收

- 每條 spec scenario 都有對應的 `concat-host` 測試，全部用本機假伺服器，不打真正的 API。
- `cargo test -p concat-host` 全過，既有測試一個都不改。
- 外洩：
  - 檔案掃描：key 只出現在 `secrets.json`。
  - 獨立的整合測試檔 `concat-host/tests/jev_logs.rs` 安裝 trace 等級的擷取 logger（獨立測試檔就是獨立行程，logger 不會和其他測試衝突），確認 log 不含 key 和 state 文字。
- `cargo clippy -p concat-host --all-targets -- -D warnings`、`cargo fmt --check` 乾淨。
- verify-concat：用新 build 跑一個不用 Jev 的 journey，scratch home 裡沒有 `secrets.json` 和 `jev-usage/`。
- 選做：一個 `#[ignore]` 測試讀 `CONCAT_JEV_API_KEY`，送一個極小的 Noul 到真正的 API。這會送資料到 TypeSafe，執行前要 user 明確同意。

#### 範圍

- 在範圍內：`concat-host/src/secrets.rs`、`concat-host/src/jev/`、`concat-host/src/lib.rs` 的兩行 `pub mod`、`concat-host/src/logs.rs` 的 `civil` 改為 `pub(crate)`、`concat-host/src/net.rs` 新增 `strict_agent_without_redirects`（`strict_agent` 與其呼叫端不變），以及上述測試與測試資料。
- 不在範圍內：`concat`、`concat-api`、`concat-mcp`、`concat-server` 的任何檔案；`settings.json`、`automation.json` 的格式；任何 UI、MCP 工具、locale 字串；`Cargo.toml` 的依賴。

## Risks / Trade-offs

- [TypeSafe 調價] → 價格是常數，註明來源與日期；花費一律標為「估算」，由 jev-settings 顯示。調價時改常數和 spec 的金額。
- [同時進行的請求不預扣，預算會略微超出] → 超出量最多是同時進行的請求數（預設 4）乘一次請求的費用；spike 中最大的全目錄請求約 US$0.0004，所以超出量小於 US$0.002。
- [portable 資料夾會帶著 key 走] → 和 Automation token 一樣；jev-settings 可以在 portable 模式下提醒。
- [同一使用者的其他行程讀得到 secrets.json] → 和 `settings.json` 的 token 同等級；鑰匙圈已被 D-7 排除。防的是經由 Concat 介面、log、專案檔外洩，不是對抗已經拿到同一使用者 shell 的程式（J1 §1.4）。
- [在 Api 的 hub 執行緒上呼叫會卡住其他請求] → 契約要求嵌入方放到背景執行緒；最長阻塞約 30 秒（期限加一次讀取逾時）。
- [API 回應格式改變] → 回 `malformed`，嵌入方退回原行為；固定模型版本降低意外。
- [系統時鐘錯誤] → 花費記到錯的月份；可接受，不影響正確性。
- [巢狀 state 的鍵順序仍是字母序] → 頂層順序可控，已足以涵蓋目前觀察到的鍵序效應；嵌入方需要控制巢狀順序時，改用陣列表示。
- [用量檔一直寫不進去時，預算擋不住呼叫] → 送出前只讀用量檔，寫入失敗只記 warning。`jev-usage/` 一直不可寫時（例如曾用 sudo 跑過、資料夾在唯讀磁碟），本月花費永遠讀成 0，失控的呼叫迴圈不受預算限制；讀不到時則會回 `budget_unknown`，兩邊不一致。2026-10-26 review 提出，user 決定延後到 jev-settings 處理（bd concat-egy.9.3.1）。建議做法：送出前先用 append 模式打開本月用量檔（需要時建立），打不開就回 `budget_unknown`、不連網，回答的那一行用同一個 handle 寫入。
- [遮蔽只認得原樣的 key] → 伺服器若把 key 換個寫法回傳（JSON 跳脫、換掉或拆開其中的字元），比對不到，換過寫法的 key 會留在 `rejected` 的說明、回覆的 `model` 或連線檢查列出的名稱裡。能保證的是客戶端自己的處理不會把它拼回原樣的 key。呼叫端拿到這些字串後若再轉義（例如用 `{:?}` 或 JSON 印出回覆與原因），key 含反斜線或雙引號時仍可能拼回；jev-mcp-tools、jev-settings 顯示或記錄它們時要留意。只由 `*` 組成的 key（`*`、`**`、`***`）無法用 `***` 遮住，`Secret` 印出的 `***` 也一樣；全是數字的 key 可能被伺服器放在 token 數裡回顯。這兩種不在處理範圍。
