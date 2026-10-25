# J1：Concat 內建 Jev（TypeSafe System One）整合架構方案

範圍：`/Users/slc_javi/My Projects/app_develop/repo-study/Concat`，全程唯讀；未改程式碼、未呼叫 TypeSafe API、未寫 bd。
路徑除另註明外，皆相對 `src/crates/`。證據格式 `檔案:行`。推測標 [UNVERIFIED]。

---

## 0. 結論（先講重點）

1. **最關鍵的架構事實**：`concat --mcp`（auto）在視窗開著時，只是一個 stdio 轉接器，真正的 `Api` 跑在視窗行程裡（`concat-mcp/src/backend.rs:128-153` Window 走 JSON-RPC；`:172-221` Headless 才在本行程內跑 Api）。所以只要「Jev 呼叫在視窗行程內發出、key 只在視窗行程記憶體」，AI agent 的 MCP 行程**從結構上就拿不到 key**，不需要任何「遮罩」技巧。這是整個方案的安全骨幹。
2. **Headless 是例外**：headless 的 Api 在 agent 啟動的行程裡，環境（含 HOME）由 agent 掌控，預設應「Jev 不可用」，僅在顯式 `CONCAT_JEV_API_KEY` 時啟用（等同 agent 自己提供 key，沒有新增洩漏面）。
3. **現況零基礎**：repo 沒有 keychain、沒有 keyring crate、沒有 reqwest；唯一存放秘密的先例是 `prefs.token` 明文 + 0600。HTTP 已有 `ureq 2` + rustls（`concat-host/src/net.rs`），同步、無 async runtime，直接重用即可。
4. **建議**：新增 `concat-host` 內模組（不開新 crate）：`secrets`（keyring 優先、0600 檔案 fallback）+ `jev`（client、用量帳本、外送守門）；Api 以 `share_jev(Arc<JevService>)` 注入（沿用 `share_exporter` 先例）；MCP 只暴露**高階、窄範圍**工具為主，低階 `jev_ask` 僅在使用者另開「進階」開關時出現；預設全關、明確 opt-in。
5. 拆 4 個 spectra change，依序 C1 → C2 → C3，C4（本機 OCR + 隱私過濾 + 高階偵測工具）獨立排後。總預估 ≈ 2,300–2,900 行（含測試與 locale）。

---

## 1. Key 儲存

### 1.1 現況（證據）

| 項目 | 現況 | 證據 |
| --- | --- | --- |
| 偏好檔 | `settings.json`，JSON，整檔序列化 `Preferences` | `concat/src/prefs.rs:14`（FILE）、`:360-372`（save） |
| 現有「秘密」 | 只有 Automation 的 `ServerPrefs.token`（明文，存在 settings.json） | `prefs.rs:240-262` |
| 檔案權限 | 寫入走 `write_private`：Unix `0o600`，先寫 `.part` 再 rename；Windows 靠 `%APPDATA%` 的 per-user ACL | `prefs.rs:392-404`；測試 `:448-455` |
| automation.json | 內含 server token，0600，視窗開 Automation 時寫入 | `concat-server/src/discovery.rs:76-111`；`concat/src/panes/settings.rs:653`（`discovery: Some(path_in(&dirs.config))`） |
| OS keychain | **沒有**。`rg keychain\|keyring\|credential` 在 `src/crates` 的 .rs/.toml 只命中 `concat-host/src/net.rs`（註解：讀系統根憑證） | 指令見 §證據 |
| Cargo.lock | 有 `security-framework 3.7.0`（@5887，rustls-native-certs / native-tls 間接）；**無** `keyring`、`reqwest` | `Cargo.lock:5887`；搜尋無 keyring |
| app 目錄 | 依平台慣例；macOS 只由 `$HOME` 推導；有 `portable/` 資料夾時全放該處 | `concat-host/src/dirs.rs:40-46`、`:192`（HOME） |
| 手機 | iOS 的 HOME 是 app sandbox；Android 由 activity 預先提供 XDG base；`platform::phone()` 判斷手機殼 | `dirs.rs:151-153`、`:58-60`；`concat/src/platform.rs:412` |

### 1.2 方案比較

| 方案 | 優點 | 缺點 | 判定 |
| --- | --- | --- | --- |
| A. 放進 `settings.json`（比照 `prefs.token`） | 零新依賴、與現有一致 | `Preferences` 整檔被序列化、被 `salvage` 重讀（`prefs.rs:380-398`）、易被使用者貼進 issue/備份；`portable/` 會隨 U 盤走；任何 prefs dump 工具都會洩漏 | 否（key 的外洩代價 > token） |
| B. 獨立 0600 檔 `secrets.json`（同目錄、同 `write_private`） | 零新依賴、跨平台一致（含 Android/iOS sandbox）、可沿用既有原子寫入與測試手法 | 同使用者的任何行程可讀（但 `prefs.token` 已是同等級） | **fallback / Android 預設** |
| C. OS 憑證庫：macOS Keychain / Windows Credential Manager / Linux Secret Service（`keyring` crate） | 對「其他應用」有 ACL（macOS 對非本 app 的讀取會跳窗）；使用者備份/截圖/貼 prefs 不洩漏 | 新增依賴；Linux 需要 D-Bus Secret Service（無桌面/容器/AppImage 可能沒有）；headless 的 `--mcp headless` 是同一個 binary → 在 macOS 上可無提示讀同一筆 Keychain 項目（見 §1.4） | **桌面預設（可用時）** |
| D. 自行加密檔 | — | 金鑰放哪？等同明文；增加複雜度與「假安全感」 | 否 |

**建議**：`SecretStore` trait（`get/set/delete`）兩個實作：`Keychain`（keyring crate，`apple-native` + `windows-native` + Linux `sync-secret-service` 或 `dbus-secret-service`）與 `PrivateFile`（B）。啟動時探測：keychain 可寫讀 round-trip 成功就用，否則落到 B，並在設定頁顯示「儲存位置：系統鑰匙圈 / 本機私有檔」。Android 一律 B（Android Keystore 需 JNI，成本不成比例 [UNVERIFIED：未評估 Rust 側可用 crate]）；iOS 用 keyring 的 apple-native（iOS Keychain，sandbox 內）[UNVERIFIED：未在本 repo 的 iOS 目標建置驗證]。

key 在記憶體中用 newtype `Secret(String)`：`Debug`/`Display`/`Serialize` 一律輸出 `***`，沒有 `Clone` 到 prefs。**不進 `Preferences`、不進 `concat.json`、不進 `automation.json`、不進 log**。

### 1.3 key 與 prefs 的分工

- 秘密（key）→ SecretStore。
- 非秘密（`enabled`、`allowAgents`、`model`、`monthlyBudgetUsd`、`scope`）→ 新增 `JevPrefs`（`prefs.rs`，`#[serde(default)]` 沿用 `ServerPrefs` 模式，舊檔自動補預設，`salvage` 不受影響）。

### 1.4 Headless（臨時 HOME）如何取得 key

事實：`verify-concat` 與 e2e 都以臨時 HOME 啟動 headless（`concat-mcp/tests/e2e.rs:28-48`），headless Api 在 agent 啟動的行程內（`backend.rs:172-221`）。agent 能控制該行程的 env / HOME。

設計：

| 模式 | key 來源 | 理由 |
| --- | --- | --- |
| window（視窗行程內的 Api） | 視窗讀 SecretStore，只存在視窗行程記憶體 | agent 的 MCP 行程拿不到 |
| headless | **只認 `CONCAT_JEV_API_KEY` 環境變數**，**不讀 SecretStore** | 若 headless 讀 Keychain：同一個簽章 binary 在 macOS 可免提示讀出使用者存的 key，等於讓「agent 啟動 `concat --mcp headless` 即用 key」，繞過「允許 AI 使用」開關。只認 env = agent 自帶 key，無新增權限 |
| 臨時 HOME 驗證 | 設 env 即可；無 env 時 Jev 工具回 `unavailable`（不是 error） | 不污染 verify-concat 的隔離保證 |

注意殘餘風險（要寫進文件）：同一使用者下，任何能執行 shell 的 agent 本來就能 `cat settings.json`/讀 Keychain（macOS 非本 app 讀取會跳授權窗）。本方案防的是「經由 Concat 的 MCP/RPC 表面洩漏」與「log/專案檔/備份洩漏」，不是對抗已取得同使用者 shell 的惡意行程。

---

## 2. 設定 UI

| 項目 | 位置 | 證據 |
| --- | --- | --- |
| 頁面 | Settings sheet 新增「Jev」頁（或併入 Automation 頁下方分區，因為語意相近）；Automation 頁為桌面專屬（`desk: true`） | `concat/ui/dialogs/settings.slint:685`（tab 清單）；手機隱藏 `:663` |
| 遮罩輸入 | 現成 `Field { secret: !shown }`，內部 `input-type: InputType.password`；眼睛鈕 `token-shown` 每次開 sheet 重置 | `concat/ui/primitives/modal.slint:690,768`；`settings.slint:1380-1392`、`:707-714` |
| 回呼鏈 | `settings.slint` callback → `app.slint` 轉發 → `SettingsMsg` | `app.slint:280-281`、`:885-886`；`concat/src/panes/settings.rs:72-73`、`:369-375` |
| 資料欄 | `SettingsData` struct 加 `jev-*` 欄位（key 本身**不進** data：只放 `jev-key-set: bool` 與 `jev-key-hint`（末 4 碼）） | `settings.slint:93`（`server-token: string` 的位置） |
| 測試連線 | 按鈕 → 背景執行緒呼叫 `GET /v1/models`（docs：`Use GET /v1/models to discover available model names`），回報「可用 / 401 / 離線」與模型清單 | docs `api/system-one.md` 的 info.description |
| 模型版本 | 顯示 `jev-latest` 解析結果；`models.md` 目前 Jev 1.14（`jev-1.14.0`）/ 1.13 | docs `models.md` |
| 用量 | 顯示「本月本機累計 input tokens / 估算 US$」。**API 回傳含 token usage**（system-one.md：response 含 model 與 token usage），Concat 本機累計；單價 $0.042/Mtok 會變 → 價目表放可更新常數並標示「估算」 | docs `models.md` |
| 開關 | ①「啟用 Jev」（總開關，預設關）②「允許 AI 透過 Concat 使用 Jev」（預設關）③「進階：允許通用提問工具 jev_ask」（預設關） | 新增 |
| i18n | 所有字串走 key：`src/crates/concat/locales/en.json`（清單的權威，例如 `settings.tokenTooWeak` 在 `:504`）；缺 key 退回英文；CI 跑 `python3 scripts/locales.py --check`（`.github/workflows/ci.yml` checks job）；規則見 `TRANSLATING.md`。預估新增約 25–30 個 `settings.jev*` key，其他語言可先留空（退回英文） | `TRANSLATING.md`；`ci.yml` |
| 平台 | 第一版桌面專屬（與 Automation 一致）；手機殼（`platform::phone()`，`platform.rs:412`）不顯示，等 Android/iOS 的 SecretStore 驗證後再開 | — |

---

## 3. 網路與執行

### 3.1 現況

| 項目 | 結果 | 證據 |
| --- | --- | --- |
| HTTP client | `ureq 2`（同步）。`ureq 3.4.1` 只由 `ort` 帶入，非 Concat 直接使用 | `concat-host/Cargo.toml:30`；`Cargo.lock:7123`（2.12.1）、`:7139`（3.4.1，`ort` 依賴 @4839-4850） |
| reqwest | 無 | Cargo.lock 搜尋 |
| TLS | rustls 0.23 + ring + webpki-roots + rustls-native-certs，**自訂 ClientConfig**，信任出貨根憑證 + 系統根憑證（為了公司閘道/代理，#517） | `concat-host/src/net.rs:23-29`（`agent()`）、`:33-50`（tls）；`Cargo.toml:34-36` |
| 既有用法 | models 下載、sounds、updates 都走 `net::agent(connect, read)`，錯誤用 `ureq::Error::Status(code, resp)` 分流 | `updates.rs:672-682`；`sounds.rs:385-391`；`models.rs:242-254` |
| async runtime | 主路徑沒有。`tokio 1.53` / `hyper 1.11` 只在 `concat-server` 的可選 `grpc` feature | `concat-server/Cargo.toml:11-18,35`；`Cargo.lock:6719,2797` |
| Api 執行緒模型 | `Api` 非 thread-safe，住在單一 hub 執行緒；每個 transport 呼叫是訊息 + 阻塞等待 | `concat-server/src/hub.rs:6-9` |
| ureq 日誌是否洩 key | ureq 2.12.1 在 debug 級別 `debug!("writing prelude: {}")`，但對敏感標頭走 `write_sensitive_header`（Authorization 屬敏感）→ 輸出會被遮蔽 | `~/.cargo/registry/src/.../ureq-2.12.1/src/unit.rs:466-480`（本機 registry）。仍要自己的 `Secret` newtype 做第二道 |

### 3.2 放哪個 crate

| 方案 | 說明 | 取捨 |
| --- | --- | --- |
| **A（建議）`concat-host` 內 `jev/` 模組 + `secrets.rs`** | 直接用 `crate::net::agent`；`concat-api` 已依賴 `concat-host`（`concat-api/Cargo.toml:12`），可注入 | 依 §4 核心紀律「兩案皆可驗收時選新增抽象層較少者」；零新 crate；缺點：concat-host 變胖、純邏輯測試仍得編整個 host |
| B 新 crate `concat-jev` | 純邏輯（請求型別、解析、帳本、守門）可無 GPU/ffmpeg 快速測；HTTP 以 `trait Transport` 注入 | 多一個 crate + 一層注入；若日後要在 CLI/其他 embedder 重用才值得 |

建議先 A；若 C1 完成後 `jev/` 超過約 1,200 行或需要被 `concat-cli` 單獨使用，再抽成 B（搬移成本低，因為對外只有 `JevService` 一個型別）。

### 3.3 行為規格

- **端點**：`POST https://api.typesafe.ai/v1/systemone`，`Authorization: Bearer`；body `{model, state, questions}`。圖片/Box 需 `TypeSafe-Danger-Zone-Images: true`（dreamer-ready）——**第一版不送圖片**（隱私 + 不穩定）。
- **逾時**：connect 5 s、read 30 s（`net::agent` 已支援兩段）；比 `Api` 單執行緒阻塞更要緊：見下「阻塞風險」。
- **重試**：只對 `429`、`529`（官方 `api/errors.md`：429 超限、529 Overloaded，皆建議指數退避）與連線層錯誤；最多 3 次，優先採 `Retry-After`（docs 稱 SDK 會遵守 `retry-after`），否則 0.5 s→1 s→2 s 加 jitter；`400/401/413/415/422` 不重試。`401` 立即標記 key 無效並在設定頁顯示。
- **併發上限**：全域 semaphore，預設 4（實驗用 6 併發 80 次請求 6.6 s 無問題，見 `scratchpad/jev/REPORT.md`）；超過排隊，排隊上限 + 超時回 `busy`。
- **成本累計**：解析回傳 usage → 本機月帳本（`<data>/jev-usage.json`，非秘密）；單次請求前用字元數粗估 token，超過 `maxTokensPerCall`（預設 8k）或月預算（預設 US$1，可調）直接拒絕並回 `budget_exceeded`。實驗基準：80 次 ≈ 108k input tokens ≈ US$0.0045，成本極低，預算主要是防 agent 失控迴圈。
- **大小限制**：state ≤ 64k/request、32k/question（`models.md`）；本機先擋，不浪費請求。
- **離線降級**：任何網路錯誤 → 工具回結構化 `{"available": false, "reason": "offline|unauthorized|budget|disabled"}`，**不是 JSON-RPC error**，讓 agent 能退回規則/本機做法；UI 狀態列顯示。任何功能都不得因 Jev 不可用而失敗（Jev 永遠是「第二意見」，與 REPORT 結論一致：Jev 與規則互補而非取代）。
- **阻塞風險（重要）**：`Api::dispatch` 在單一 hub 執行緒（`hub.rs:6-9`），同步 Jev 呼叫最壞 3 次重試 ≈ 40 s 會卡住該 Api 上所有其他請求（包含 export_status）。對策：C3 先採**短 timeout 單次同步**（read 10 s、重試最多 1 次）；若實測不足，再改走既有 job 模式（`concat-api/src/job.rs` 的 Book + `jev.status`/`jev.wait`，仿 `export.start/wait`）。這是 C3 設計時的決策點。

---

## 4. 對 AI agent 的暴露

### 4.1 工具設計比較

| 層級 | 工具 | 優點 | 風險 |
| --- | --- | --- | --- |
| 高階（建議主力） | `jev_check`（單一主題的是非/多選判斷，輸入 = Concat 自己組的、已過濾的 state；question 由 Concat 內建模板決定）例如 `captions_check`（字幕語氣/敏感詞）、`frame_detect_ui`（C4 後：LINE/Codex 視窗偵測） | Concat 決定送什麼、問什麼；使用者可在 UI 看到「會送出的內容範圍」；agent 無法夾帶任意資料外送 | 每新增一種用途要新增工具（成本在 Concat 側，可控） |
| 低階 `jev_ask` | 任意 `state` + `questions` 轉送 | 彈性最大 | **等於雲端外送通道**：agent 可把任何它讀得到的內容（專案、字幕、OCR）送出；也可被拿去當免費推論。必須獨立開關 + 逐次說明 + 預算 |
| 狀態 `jev_status` | 回 `{configured: bool, enabled, agentsAllowed, model, monthSpentUsd, remainingUsd}`，**絕不含 key 或其片段** | agent 能自檢是否可用 | 無 |

建議：預設只暴露 `jev_status` + 高階工具；`jev_ask` 在「進階」開關打開時才出現在 `tools/list`（`concat-mcp/src/tools.rs:165` 的 `catalogue()` 需改為依能力動態過濾，或在 Api 層回 `unavailable`）。

對映 API：`concat-api/src/message.rs:52` 的 `Request` 增 `jev.status` / `jev.check`（/ `jev.ask`）；`Reply` 增對應結果；`schema` feature 自動生成 MCP 輸入 schema（`concat-mcp` 依賴 `concat-api` 的 `schema`，見 `concat-mcp/Cargo.toml`）。`Api` 以 `share_jev(Arc<JevService>)` 注入（先例：`concat-api/src/lib.rs:349-358`），視窗在 `settings.rs` 建 server 時一併注入（`:633-665` 的 `Server::start` 閉包）；headless 不注入（除非 env key）。`version.capabilities` 僅在 key 存在且授權開啟時才加入 `"jev"`（`lib.rs:68,317`），agent 可先問能力。

### 4.2 保證 key 不外洩（檢查表）

| 外洩面 | 對策 | 測試 |
| --- | --- | --- |
| 工具回傳 | 回傳型別不含 key 欄位；`jev_status` 不回片段 | 單元：序列化全部 Reply，grep key 字串 = 0 |
| 錯誤訊息 | 上游錯誤只轉成「狀態碼 + 分類碼」，不回傳原 header / URL query / 上游 body 全文（上游 body 可能回顯） | 單元：mock server 回顯 Authorization，斷言工具輸出不含 |
| log | `Secret` newtype `Debug` = `***`；不 log request body 與 header；`CONCAT_LOG=debug` 時 ureq 已遮蔽敏感標頭（§3.1），仍加整合測試 | e2e：開 debug log 跑一次，檢查 `logs/` 檔無 key |
| concat.json / 專案檔 | Jev 結果若要落地（例如標記），只存「結果」不存 key/請求；專案文件序列化型別不引用 `JevService` | 單元：存檔後 grep |
| automation.json | 沿用現有檔案，**不加欄位**（`discovery.rs:46-60` 的 `Listing` 不動） | 既有測試 `discovery.rs:134-` |
| settings.json | key 不在 `Preferences`；`JevPrefs` 只有非秘密欄位 | 單元：`Preferences` 序列化 grep |
| 崩潰報告 | `crash.rs` 若會 dump 環境變數/記憶體 [UNVERIFIED：未讀 crash.rs 內容]；C1 要檢查 | 人工審閱 |
| 環境變數 | 視窗行程不把 key 放進子行程 env（匯出用 ffmpeg 為 library 內連結，非子行程，見 `THIRD_PARTY_NOTICES.md`） | rg 檢查 `Command::new` 呼叫處 |
| JSON-RPC (TCP) | 與 MCP 同一個 `Api`，因此同受 `allowAgents` 控制；token 驗證與節流已存在（`concat-server/src/throttle.rs`） | e2e |

### 4.3 授權 / 同意模型

```
 使用者 ──(Settings: 填 key)──▶ SecretStore
        ──(開關1 啟用 Jev)────▶ JevPrefs.enabled           預設 關
        ──(開關2 允許 AI)─────▶ JevPrefs.allowAgents       預設 關
        ──(開關3 進階 jev_ask)▶ JevPrefs.allowRawAsk       預設 關
 agent ──MCP──▶ Concat(視窗) ──檢查 enabled&allowAgents──▶ 組裝過濾後 state ──▶ api.typesafe.ai
```

- 每個高階工具在設定頁有一行「會送出：xxx 的哪些資料」說明（i18n key），不依賴 agent 的自述。
- 首次 agent 使用某工具時，視窗彈一次確認（沿用 `studio.notify` 一類機制 [UNVERIFIED：細節待 C3 設計]），可選「本次 / 永遠允許此工具」。
- 每次呼叫寫入本機稽核紀錄（時間、工具、字元數、token 數、結果分類；**不含內容**）；設定頁可檢視/清除。
- 預算與併發同為硬限制，agent 無法繞過。

---

## 5. 隱私邊界

| 資料 | 預設可送？ | 條件 |
| --- | --- | --- |
| 結構化中繼資料（片段數、時長、軌道名、效果名） | 可（需 allowAgents） | 無個資 |
| 字幕/逐字稿文字 | **否**（預設） | 工具層級明確 opt-in；送前跑本機遮蔽（電話/Email/長數字/URL） |
| 螢幕/畫面 OCR 版面 | **否**（預設） | 必須經 C4 的「白名單 + 佔位符」過濾；比照實驗：只送介面字詞原文，其餘換成 `[文字]/[時間]/[頁碼]/[數字]` 並保留位置與字級，送出前稽核所有 unique token（`scratchpad/jev/REPORT.md` 設定段、`run.py` 的 `LEGEND`） |
| 影像（圖片/Box） | **永不（第一版）** | dreamer-ready 且需 `Danger-Zone-Images` header（`images.md`）；畫面可能含他人資訊 |
| 檔案路徑、使用者名稱、專案名 | 否 | 佔位符化 |

- **外送守門（Outbound Guard）**：所有請求只能由 `JevService::send(Payload)` 發出，`Payload` 只能由「已過濾型別」（例如 `RedactedLayout`、`CaptionStats`）建構，沒有 `From<String>`；`jev_ask` 例外路徑要求 `allowRawAsk` 並在稽核紀錄標記 `raw`。這是把「隱私一級需求」落到型別系統。
- **本機 OCR 要不要內建**：實驗用的版面來自外部 OCR（`build.py`）。repo 內 `rg -il ocr` 僅命中無關檔案（`concat-vision` 沒有 OCR；見 `scratchpad/audit/C-vision-redact.md` 結論 1：「Concat 內建沒有 OCR、文字偵測」）。建議：**C4 獨立 change**，macOS 先用 Vision framework（`VNRecognizeTextRequest`，系統內建，免模型下載），Windows 用 `Windows.Media.Ocr`，Linux 暫不支援 [UNVERIFIED：兩個系統 API 的 Rust 綁定成熟度未評估]；Jev 僅作「第二意見」，本機規則為主（REPORT 下一步：「本機 OCR + 規則為主，Jev 為選用的第二意見（雲端、預設關閉）」）。
- 實驗證據支持價值但不支持取代：40 格樣本 Codex 偵測規則 33/40、Jev-B 36/40、聯集召回 11/12；n 小、偏向規則觸發區（`REPORT.md` 限制段），故文案不得宣稱「準確」。
- Jev 本身限制要寫進工具描述：不產生文字、不擅長數值/計數/日期運算（`model-jaggedness/jev-1.13.md`）——工具只開「判斷類」問題。

---

## 6. 授權 / 相依 / 開源發行

| 項目 | 評估 |
| --- | --- |
| 專案授權 | AGPL-3.0-or-later（`src/Cargo.toml` workspace.package.license）；Slint 以 GPL-3.0-only 使用（`THIRD_PARTY_NOTICES.md`） |
| 新增 crate | 方案 A 僅可能新增 `keyring`（廣為人知為 MIT OR Apache-2.0 [UNVERIFIED：需在實作時 `cargo metadata`/`cargo license` 確認其傳遞依賴，特別是 Linux 的 `dbus-secret-service`/`zbus` 系；CI 目前沒有 `deny.toml`，`ls deny.toml` 皆不存在，所以要手動審]）；MIT/Apache-2.0 皆與 AGPL-3.0 單向相容 |
| 不新增 | HTTP（ureq 已有）、JSON（serde_json 已有）、TLS（rustls 已有）、sha2（已有） |
| Linux 打包風險 | Secret Service 需要 D-Bus；AppImage/最小容器環境可能無 → 必須有 B（0600 檔）fallback，且啟動不得因 keyring 失敗而報錯 |
| 雲端依賴對開源發行 | Jev 是第三方商業 API：①功能預設關、無 key 時 UI 只顯示說明與連結，不發任何請求（含不 ping）②不內建任何 key③`THIRD_PARTY_NOTICES.md` 與設定頁加一段「資料會送到 api.typesafe.ai，受其條款約束」④README/MCP 文件註明為選用 ⑤不得有「Concat 代付/共用 key」設計（避免濫用與責任）⑥不加遙測 |
| 商標/中立 | 文案使用「Jev (TypeSafe)」描述性稱呼；避免暗示官方背書（見 `TRADEMARK.md`，僅為提醒，未逐條審閱） |

---

## 7. 測試策略

### 7.1 無網路 CI

| 層 | 做法 | 先例 |
| --- | --- | --- |
| 單元（client） | `JevService` 的 base URL 可注入（`with_base_url`），測試起一個 `127.0.0.1:0` 的 `TcpListener` 假伺服器，回罐頭 JSON / 429+`Retry-After` / 401 / 529 / 回顯 Authorization | `concat-host/src/models.rs:436-446` 已有同款手寫 Range 伺服器測試 |
| 錄製 fixture | 用 `scratchpad/jev/results.json`/`full.jsonl` 的真實回應形狀（先去識別）做為解析 fixture；**不在 CI 打真 API** | — |
| 外洩測試 | 假伺服器回顯 header/body；斷言：工具輸出、log 檔、`settings.json`、`concat.json`、`automation.json` 皆不含測試 key | — |
| UI | 沿用 settings 既有測試風格 [UNVERIFIED：未逐一檢視 settings.rs 測試]；locale 由 `scripts/locales.py --check` 守住 |
| MCP e2e | 仿 `concat-mcp/tests/e2e.rs`：臨時 HOME + `CONCAT_JEV_API_KEY=test` + `CONCAT_JEV_BASE_URL=http://127.0.0.1:port`（**僅 `cfg(test)`/debug 或隱藏 env，release 禁用 base URL 覆寫，避免 agent 把流量導到自己的伺服器偷 key**）；斷言 `jev_status` 與高階工具 |

重要安全細節：base URL 覆寫若在 release 可用，agent 可設 `CONCAT_JEV_BASE_URL` 讓 headless 把 `Authorization` 送到任意主機。→ 覆寫僅 `#[cfg(any(test, debug_assertions))]` 或 `CONCAT_JEV_ALLOW_TEST_URL=1` 且 host 必須是 loopback。

### 7.2 用 `verify-concat` 實跑

依 `.claude/skills/verify-concat/SKILL.md`：

- 面：MCP stdio `concat --mcp headless`，臨時 HOME，禁止用 session 的 `mcp__concat__*`（SKILL 硬規則），禁碰使用者的 `automation.json`（helper 前後比對 mtime）。
- 做法：新增 journey `features/journeys/jev-status.json`，步驟：`concat_version`（斷言 capabilities 不含 `jev`；設 env 後含）→ `jev_status`（斷言 `configured` 與無 key 字串）→ 假伺服器（loopback）下的 `jev_check`。journey 的 `expect` 支援 `eq/contains`；要驗「不含 key」需新增一種 `notContains` 或用 `evidence` 後處理 grep [UNVERIFIED：helper 目前無 notContains，需小改 `concat-verify.py`，約 +15 行]。
- 視窗路徑（key 存 Keychain、window 模式）屬 GUI 最後手段，需人工；建議交付時由使用者在本機驗一次，並以 `ps`/`lsof` 證明 MCP 轉接行程環境中沒有 key。
- 不得呼叫真實 TypeSafe API（本任務限制；實作期若要真打，需使用者明確授權並用極小請求）。

---

## 8. 交付：capability 與 spectra change 拆分

專案已有 `.spectra.yaml`，`spec_dir: docs/spectra`（`.spectra.yaml:6`）；repo 內無 `openspec/` 目錄，spectra change 在 `docs/spectra/changes/`。（該目錄另有 agent 在寫，**本次未碰**；以下僅為建議名稱，開 change 前請先看 `docs/spectra/BOUNDARIES.md` 避免撞名。）

| # | change / capability | 內容 | 改動檔案 | 預估 diff（含測試） | 依賴 |
| --- | --- | --- | --- | --- | --- |
| C1 | `jev-client` | `Secret` newtype、`SecretStore`（keyring + 0600 檔）、`JevService`（請求/回應型別、重試、併發、逾時、用量帳本、外送守門、base URL 測試注入）、假伺服器測試 | 新：`concat-host/src/secrets.rs`、`concat-host/src/jev/{mod,client,ledger,guard}.rs`；改：`concat-host/src/lib.rs`、`concat-host/Cargo.toml`（+keyring）、`src/Cargo.lock`、`THIRD_PARTY_NOTICES.md` | **≈ 1,000–1,300**（程式 ~650、測試 ~400、lock 不計） | 無 |
| C2 | `jev-settings` | `JevPrefs`、設定頁（key 欄位、眼睛、測試連線、模型/用量、三個開關、儲存位置顯示）、稽核紀錄檢視、i18n | 改：`concat/src/prefs.rs`、`concat/src/panes/settings.rs`、`concat/ui/dialogs/settings.slint`、`concat/ui/app.slint`、`concat/locales/en.json`（+其他語言可延後）、`concat/src/host.rs`（持有 `JevService`）[UNVERIFIED：host.rs 是否為 Studio host 持有處] | **≈ 500–700**（Rust ~250、slint ~180、locale ~30 行×N） | C1 |
| C3 | `jev-mcp-tools` | `Request::JevStatus/JevCheck(/JevAsk)`、`Api::share_jev`、`version.capabilities` 動態加 `jev`、`catalogue()` 條件式暴露、headless env key、外洩測試、e2e、verify-concat journey、`docs/MCP.md` 段落 | 改：`concat-api/src/{message,lib}.rs`、`concat-mcp/src/{tools,summary}.rs`、`concat-mcp/src/backend.rs`（headless env）、`concat/src/panes/settings.rs`（注入閉包 `:633-665`）、`docs/MCP.md`；新：`concat-mcp/tests/jev.rs`、`.claude/skills/verify-concat/features/journeys/jev-status.json` | **≈ 550–750** | C1（C2 可平行，只差 UI 開關來源；先用 prefs 檔） |
| C4（可選、獨立） | `jev-screen-detect` | 本機 OCR（macOS Vision 起步）、隱私白名單/佔位符過濾（把 `scratchpad/jev/build.py` 的邏輯產品化）、高階工具 `frame_detect_ui` 之類 | 新 crate 或 `concat-vision` 擴充；平台綁定 | **≈ 1,200–2,000+**，風險最高 | C1–C3；並與 `scratchpad/audit/C-vision-redact.md` 的 Region 遮罩方案協調 |

依賴順序：`C1 → (C2 ∥ C3) → C4`。C1–C3 合計 ≈ 2,050–2,750 行；每個 change 都超過「<50 行豁免」，必須先 `/spectra:propose`。建議每個 change 附 `design.md`，把 §1.4（headless 不讀 SecretStore）、§3.3（阻塞風險）、§4.2（外洩檢查表）列為必過驗收條款。

---

## 9. 風險與未解事項

| 風險 | 嚴重度 | 緩解 |
| --- | --- | --- |
| Api 單執行緒被同步 Jev 呼叫卡住 | 中 | 短 timeout；必要時改 job 模式（§3.3） |
| `jev_ask` 變成資料外送通道 | 高 | 預設不暴露；獨立開關；稽核；預算（§4） |
| macOS 同 binary 免提示讀 Keychain 被 headless 利用 | 中 | headless 不讀 SecretStore（§1.4） |
| base URL 覆寫被 agent 利用偷 key | 高 | 覆寫僅測試/loopback（§7.1） |
| Linux 無 Secret Service | 低 | 0600 fallback + UI 顯示儲存位置 |
| keyring 傳遞依賴授權/體積未驗 | 中 | C1 開頭先 `cargo tree`/`cargo license` 審；無 deny.toml 故需手動 |
| Jev 準確度樣本小（n=40、偏規則區） | 中 | 文案定位為第二意見；C4 前先跑全片 5115 幀對照（REPORT 下一步） |
| 價目/模型變動（Jev 1.14 於 2026-10-14 釋出） | 低 | 價目可更新常數，標示估算；模型用 `jev-latest` 並顯示解析版本 |
| Android/iOS 的 SecretStore 未驗證 | 中 | 第一版桌面專屬；手機殼不顯示 |
| 與他人同時進行的 `docs/spectra/` 規劃撞名 | 低 | 開 change 前讀 `BOUNDARIES.md` |
| 使用者「key 只存在 Concat」的假設只在視窗模式成立 | 中 | 文件明講；headless 要自備 env |

未解事項（需使用者決策）：

1. 第一版是否只做高階工具（建議），或必須同時提供 `jev_ask`？
2. 預算預設值（建議 US$1/月）與是否需要「每次呼叫逐次確認」模式。
3. C4（OCR）是否納入此產品線，或維持實驗/外部腳本。
4. 是否接受新增 `keyring` 依賴，或先走 0600 檔（零依賴）上線，之後再升級 Keychain。

---

## 附：實際讀過的主要來源

`concat/src/prefs.rs`、`concat/src/panes/settings.rs`、`concat/ui/dialogs/settings.slint`、`concat/ui/primitives/modal.slint`、`concat-host/src/{net,dirs,updates,models,logs}.rs`、`concat-host/Cargo.toml`、`concat-mcp/src/{backend,tools}.rs`、`concat-mcp/tests/e2e.rs`、`concat-api/src/{lib,message,job}.rs`、`concat-server/src/{discovery,hub,throttle}.rs`、`src/Cargo.lock`、`docs/MCP.md`、`TRANSLATING.md`、`THIRD_PARTY_NOTICES.md`、`.claude/skills/verify-concat/SKILL.md`、`scratchpad/jev/{REPORT.md,run.py}`、`scratchpad/audit/C-vision-redact.md`；Jev 官方 `api/system-one.md`、`primitives.md`、`confidence.md`、`models.md`、`images.md`、`api/errors.md`（curl 唯讀）。
