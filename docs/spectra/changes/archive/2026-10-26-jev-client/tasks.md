## 1. key 的存放與來源

- [x] 1.1 key 只能是可見 ASCII，印出時是星號，做到 A key is visible ASCII and is never printed。
  - 開始前：
    - 依 BOUNDARIES e4 執行 `spectra drift jev-client`。若指向本 change 不擁有的 capability，或指向其他 change 改過的熱點檔案，先 rebase 並更新 design。
    - 記下 `cargo test -p concat-host` 的通過數，當作基準。
  - 實作：
    - 依「新模組放在 concat-host：secrets 與 jev」，新增 `concat-host/src/secrets.rs`，`lib.rs` 加 `pub mod secrets;`。
    - `Secret::new(&str) -> Result<Secret, KeyError>`：去掉前後空白，非空，最多 512 字元，只能是 U+0021–U+007E。
    - 手寫 `Debug`、`Display`，都輸出 `***`；不 derive 任何 trait。原文只經由 `pub(crate) fn expose(&self) -> &str` 取出。
  - 驗證：
    - 單元測試逐列對上 spec「Key validation」的範例表，含換行、內部空白、非 ASCII、513 字元。
    - `format!("{}")` 與 `format!("{:?}")` 都等於 `***`。
    - 審閱確認 `Secret` 沒有 `Clone`、`Serialize`。

- [x] 1.2 [after: 1.1] key 存在設定資料夾的 secrets.json（0600），做到 Jev key is stored in one private file。
  - 實作：在 `secrets.rs` 加 `load_jev_key`、`save_jev_key`、`forget_jev_key`。
    - 私有寫入照 `concat-server/src/discovery.rs` 的 `write`：暫存檔 `secrets.json.<pid>.part`，Unix 上以 0600 建立，已存在就用 `set_permissions` 收窄；`sync_all` 後 `rename`；失敗時刪除暫存檔。
    - 只改 `jevApiKey`，其他項目照原樣寫回；`jevApiKey` 是最後一項時刪除檔案。
    - 錯誤（`SecretsError`）只帶路徑和錯誤種類，不帶檔案內容。
  - 驗證：用 `tempfile` 的暫存資料夾配 `AppDirs::under`，spec 的 6 個 scenario 各一個測試。
    - 權限測試用 `#[cfg(unix)]`：讀回的 mode 是 0600；事先建立 0644 的檔案，存入後變成 0600。
    - `{"other": 1}` 在存入再刪除後原樣保留；只剩 `jevApiKey` 時刪除會移除檔案。
    - 沒有檔案時回 `Ok(None)`。
    - 內容是 `not json ts_secret_value` 時，錯誤含 `secrets.json`、不含 `ts_secret_value`。
    - 內容是 `{"jevApiKey": "bad key"}`（含空白，不合格）時，回錯誤，錯誤文字不含 `bad key`。
    - 內容是 `not json` 時，存入與刪除都回錯誤（含 `secrets.json`），檔案的 bytes 不變（scenario「A damaged file is left alone」）。

- [x] 1.3 [after: 1.2] 環境變數來源只讀 CONCAT_JEV_API_KEY，做到 The environment source reads only CONCAT_JEV_API_KEY。
  - 實作：`jev_key_from_env() -> Option<Secret>` 呼叫一個可注入查詢函式的內部版本。不合格的值記一行 warning，只寫原因，不寫值。
  - 驗證：透過注入的查詢函式測試，不改真正的行程環境。
    - 檔案有 `ts_file`、變數是 `ts_env`：回 `ts_env`。
    - 檔案有 `ts_file`、變數未設：回 `None`。
    - 變數是空字串或含換行：回 `None`，warning 文字不含該值。
    - 審閱確認這個來源不呼叫 `load_jev_key`，也不開啟任何檔案。

## 2. 請求與回覆的格式

- [x] 2.1 [after: 1.1] 請求照呼叫端的順序寫出，並固定模型版本，做到 Requests pin a model and keep the caller's order。
  - 實作：
    - 新增 `concat-host/src/jev/`（`mod.rs`、`wire.rs`），`lib.rs` 加 `pub mod jev;`。
    - `JevConfig` 和它的 `Default`：`jev-1.14.0`、US$1、連線 5 秒、讀取 10 秒、期限 20 秒、併發 4、等待 10 秒。
    - `JevRequest`、`Question::Noul`／`Question::Choice`、`NoulCriteria` 手寫 `Serialize`：用 `serialize_map` 依清單順序寫出，直接 `serde_json::to_vec`，不經過 `serde_json::Value`。
  - 驗證：序列化的原始 bytes 測試。
    - state 欄位 `context`、`search`、`catalogue` 與選項 `zoom`、`blur`、`fade` 照給定順序出現（故意選了和字母序不同的順序）。
    - body 的 `model` 是 `jev-1.14.0`。
    - Noul 的 criteria 寫成 `{"true": …, "false": …}`；沒有說明的選項寫成 `null`。
    - 用 `serde_json::from_slice` 讀回時，欄位完整。

- [x] 2.2 [after: 2.1] Answers are read as Noul and Choice，並依「jevConfidence 與 API 的 confidence 分開」提供 `Answer::jev_confidence()`。
  - 實作：在 `wire.rs` 把回應解析成 `JevReply { model, answers, input_tokens, seconds }`；answers 依請求的問題順序排列。
  - 驗證：
    - 逐列對上 spec 範例表：Choice `warm`（probabilities `warm` 0.7、`cool` 0.3，API confidence 0.4）的 `jev_confidence()` 是 0.7；Noul 0.22 是 0.22。
    - 缺一個問題的答案、答案型別不符（問 Noul 卻回 choice）、`noul` 不是數字、`usage.input_tokens` 缺少：都回 `malformed`。
    - 回應的 `model` 是 `jev-1.14.1` 時，`JevReply.model` 是 `jev-1.14.1`。

## 3. 用量帳本與預算

- [x] 3.1 [after: 2.2] 每月預算與只附加的用量帳本，做到 A monthly budget refuses requests before they are sent 的帳本部分。
  - 實作：
    - 新增 `concat-host/src/jev/ledger.rs`。
    - `concat-host/src/logs.rs` 的 `civil` 改成 `pub(crate)`，演算法不變。
    - 月份檔 `AppDirs.data/jev-usage/<YYYY-MM>.tsv`；用 append 模式，一次 `write_all` 寫入一行 `<unix 秒>\t<model>\t<input tokens>\n`。
    - 花費以整數奈美元計算：每 token 42。預算是 `monthly_budget_usd × 1e9` 四捨五入；非有限值或負值視為 0。
    - 讀取時跳過壞行；檔案存在但讀不到，回對應 `budget_unknown` 的錯誤。
    - 帳本的函式接受「現在時間」參數，客戶端傳 `SystemTime::now()`，測試傳固定時間，跨月時執行測試也不會不穩定。
  - 驗證：
    - 月份換算：1793491199（2026-10-31 23:59:59 UTC）→ `2026-10`；1793491200 → `2026-11`；1798761599 → `2026-12`；1798761600 → `2027-01`；1835438400（2028-02-29）→ `2028-02`。
    - 1,000,000 tokens 的花費是 42,000,000 奈美元，也就是 US$0.042；預算 0.04、0.042、0.05 換成 40,000,000、42,000,000、50,000,000。
    - 上個月檔案有 30,000,000 tokens、本月沒有檔案：本月花費是 0。
    - 一行壞資料夾在兩行好資料中間：只加總好的兩行。
    - 每次附加後，檔案多一行、剛好三個欄位。
    - `logs.rs` 的既有測試不改，而且通過。

## 4. 客戶端

- [x] 4.1 [after: 3.1] 連線只用 strict_agent，端點只能改到本機回送位址，做到 Requests go only to TypeSafe through the shipped roots 和 No request is made without a key。
  - 實作：
    - `JevClient::new(Option<Secret>, JevConfig, &AppDirs)`：用 `net::strict_agent(connect, read)` 建一個 agent 並重複使用。
    - `with_endpoint`：以 URL 解析取得主機（例如 ureq 的 `Request::request_url().host()`），只接受 `localhost`、`::1`、`127.0.0.0/8`，不比對字串開頭。
    - `ask`：沒有 key 時回 `no_key`、不連網；有 key 時送出 `POST /v1/systemone`，帶 `Authorization: Bearer <key>`，解析回覆。
    - 加一個 `JevClient: Send + Sync` 的編譯期斷言。
  - 驗證：用 `models.rs` 那種 `127.0.0.1:0` 的 `TcpListener` 假伺服器，記錄連線數和收到的請求。
    - spec 的端點範例表逐列通過，含 `http://127.0.0.1.example.com` 被拒絕。
    - 沒有 key 的客戶端：`ask` 回 `no_key`，伺服器 0 個連線。
    - 伺服器收到的請求路徑是 `/v1/systemone`，`Authorization` 標頭正好是 `Bearer <key>`。
    - 回應的 `model` 是 `jev-1.14.1` 時，回覆的 model 也是它。

- [x] 4.2 [after: 4.1] 送出前的預算檢查與成功後記帳，做到 A monthly budget refuses requests before they are sent。
  - 實作：
    - `ask` 送出前讀本月花費：花費 ≥ 預算回 `budget_exceeded`（帶花費與預算）；帳本存在但讀不到回 `budget_unknown`；兩者都不連網。
    - 回覆帶 `usage.input_tokens` 時附加一行帳本。帳本寫入失敗只記 warning（含路徑、不含內容），回覆照常回傳。
  - 驗證：
    - spec 的預算範例表：本月 1,000,000 tokens；預算 0.04、0.042 → `budget_exceeded`、0 連線；0.05 → 送出、1 連線。
    - Unix 上把本月帳本設成讀不到（mode 000）：回 `budget_unknown`，0 連線。
    - 假伺服器回報 2,563 tokens 時，本月帳本多一行 `<unix 秒>\tjev-1.14.0\t2563`。
    - 帳本資料夾不能寫入時，回覆照常回傳。

- [x] 4.3 [after: 4.2] 429 與 529 在期限內重試，依「不可用原因是固定的一組代碼」對應失敗，做到 Rate limits are retried within a deadline 和 Failures are reasons that never carry the key。
  - 實作：
    - 重試：最多 3 次；`Retry-After` 是整數秒時用它，上限 10 秒，否則等 0.5 秒、1 秒；等完會超過期限就不等。
    - 狀態碼對應：401 → `unauthorized`；其他 4xx → `rejected`（狀態碼，加上最多 300 字元的 body，key 換成 `***`）；529 以外的 5xx → `server_error`。
    - 傳輸錯誤：連不上 → `offline`；`TimedOut`／`WouldBlock` → `timeout`。
    - `Unavailable::reason()` 回 13 個固定代碼；`Display` 不含 key。
  - 驗證：假伺服器依序回應，計算收到的請求數。
    - spec 的重試範例表 5 列逐列通過。
    - 429（`Retry-After: 0`）後回 200：拿到答案，伺服器收到 2 個請求，帳本多 1 行。
    - 422 的 body 回顯收到的 `Authorization` 標頭：結果是 `rejected` 422，detail 含 `***`、不含 key。
    - 讀取逾時設 0.2 秒、伺服器接受連線但不回應：1 秒內回 `timeout`。
    - 綁定後立刻關閉的 port：回 `offline`。
    - 13 個 `reason()` 代碼與 spec 的清單一致，每個變體的 `Display` 都不含測試用的 key。

- [x] 4.4 [after: 4.3] 憑證不受信任用錯誤型別判斷，做到 Requests go only to TypeSafe through the shipped roots 的 untrusted certificate scenario。
  - 實作：沿著錯誤來源鏈，對 `io::Error` 用 `get_ref()` 取出內層，`downcast_ref::<rustls::Error>()` 得到 `InvalidCertificate(_)` 時回 `untrusted_certificate`；這個原因不重試。
  - 驗證：
    - 單元測試：自己組出包著 `InvalidCertificate(UnknownIssuer)` 的 `io::Error` → `untrusted_certificate`；`TimedOut` → `timeout`；`ConnectionRefused` → `offline`。
    - 端到端測試：測試憑證用 openssl 產生自簽、有效期 100 年，存成 DER 二進位檔，放在 `concat-host/src/jev/testdata/`，用 `include_bytes!` 讀入。本機 rustls 伺服器出示它；結果是 `untrusted_certificate`，伺服器只看到 1 次連線嘗試。

- [x] 4.5 [after: 4.4] 同時進行的請求有上限，做到 At most a set number of calls are in flight。
  - 實作：`Mutex<usize>` 加 `Condvar` 的名額，`ask` 和 `check` 共用；`max_in_flight` 為 0 時視為 1。
  - 驗證：
    - 上限 1，第一個請求卡在 1 秒後才回應的伺服器上；第二個請求的等待設 0.1 秒，結果是 `busy`，伺服器只看到 1 個連線。
    - 第一個請求完成後再呼叫，可以送出。
    - `max_in_flight: 0` 的客戶端可以送出 1 個請求。

- [x] 4.6 [after: 4.5] The connection check lists models，並提供不連網的 `spend()`。
  - 實作：`check()` 呼叫 `GET /v1/models`，取 `models[].name`，不做預算檢查，不記帳；`spend()` 只讀帳本。
  - 驗證：
    - spec「Listing models」的回應得到 `["jev-latest"]`，資料夾裡沒有建立 `jev-usage/`。
    - 沒有 key 時 `check()` 回 `no_key`，伺服器 0 個連線。
    - 預算設 0 時 `check()` 仍然成功。
    - 本月帳本有 1,000,000 tokens 時，`spend()` 回本月的 UTC 年月、1,000,000 tokens、US$0.042，假伺服器 0 個連線。
    - `check()` 遇到 401 回 `unauthorized`。

## 5. 外洩檢查與整體驗證

- [x] 5.1 [after: 1.3, 4.6] The key is written and logged nowhere else：檔案與 log 的外洩檢查。
  - 實作：
    - 只在 debug 等級記錄狀態碼、第幾次嘗試、耗時、input tokens、模型；不記 state、問題、選項、回應 body。
    - 新增整合測試檔 `concat-host/tests/jev_logs.rs`。它是獨立行程，可以安裝 trace 等級的擷取 logger，不會和其他測試衝突。
  - 驗證：
    - 檔案掃描：在一個暫存 app 資料夾裡存 key，再完成一次會記帳的請求；走訪資料夾下所有檔案，key 只出現在 `secrets.json`。
    - log：在 trace 等級擷取一次「429 重試後成功」的請求，所有行（含 ureq 自己的 debug 輸出）都不含 key，也不含 state 裡的測試字串。
    - 確認測試有效：暫時在 debug log 印出 key，測試應該失敗；確認後還原。

- [x] 5.2 [after: 5.1] Nothing uses the client until a feature asks，並依「客戶端是阻塞式，由呼叫端放到背景執行緒」寫好說明。
  - 實作：`JevClient`、`ask`、`check` 的 rustdoc 寫明：會阻塞，最長約為期限加一次讀取逾時；不得在 UI 同步路徑或 Api 的 hub 執行緒上呼叫。
  - 驗證：
    - 搜尋 `src/crates` 中 `jev::`、`secrets::` 的使用處，除了這兩個模組本身和 `lib.rs` 的 `pub mod`，沒有其他命中。
    - 用新 build 執行 verify-concat 的 `project-clip.json` journey，scratch home 裡沒有 `secrets.json`，也沒有 `jev-usage/`。
    - 審閱 rustdoc 的說明。
    - 紀錄（2026-10-26）：verify-concat 執行 `jev-client-5-2`。binary 在 09:56 由 `c829e171` 加上當時未提交的 5.1、5.2 改動 build 而成；journey `project-clip.json` PASS；scratch home 只有 `Library/Application Support/app.concat.editor/recents.json`。這項檢查目前靠人工看清單，自動判定記在 bd concat-egy.9.11。

- [x] 5.3 [after: 5.2] 整體驗證並記錄實際改動量。
  - 驗證：
    - `cargo test -p concat-host`：基準的測試全部通過，加上新測試。
    - workspace 的 `cargo test` 全過；`cargo clippy -p concat-host --all-targets -- -D warnings` 與 `cargo fmt --check` 乾淨。
    - 依 `/spectra-verify` 檢查每條 spec scenario 都有對應的測試。
    - `git diff --stat` 記下實際行數，對照 proposal 的估計（900–1,200 行，含測試）；差太多時在 tasks 備註原因。
    - 備註（apply，2026-10-26）：`src/` 實際 +3,213／−1 行，約為估計上限的 2.7 倍。拆開來看：非測試的程式碼 941 行，本身就落在估計範圍內；rustdoc 與註解 362 行（workspace 的 `missing_docs` 要求每個 pub 項目都有文件）；空行 119 行；測試 1,788 行，佔 56%，其中本機假伺服器 291 行（含自簽憑證的 TLS 伺服器）、獨立的 log 外洩測試 238 行，其餘是 57 個單元測試。估計低估的是測試量；沒有為了湊數字刪減測試。
    - clippy 紀錄（2026-10-26）：這台機器只有 Homebrew 的 Rust 1.99.1，沒有 rustup，所以 `src/rust-toolchain.toml` 釘選的 1.93.1 沒有生效；user 決定不另裝 rustup。照寫的 `cargo clippy -p concat-host --all-targets -- -D warnings` 會失敗，原因只有 6 個既有 lint，都在本分支沒動的檔案：concat-core `src/frame.rs:130`、`:298`、`src/shader.rs:162`，concat-text `src/lib.rs:1386`，concat-host `src/media.rs:805`、`src/updates.rs:158`（記在 bd concat-2xf）。改用 `--no-deps -- -D warnings -A clippy::chunks_exact_to_as_chunks -A clippy::unnecessary_sort_by` 時，concat-host 所有 target 都乾淨；新檔案裡沒有這兩條 lint 管得到的寫法。
    - 選做：一個 `#[ignore]` 測試讀 `CONCAT_JEV_API_KEY`，送一個極小的 Noul 到真正的 API。這會送資料到 TypeSafe，只有 user 明確同意後才執行。

## 6. review 後的修正

2026-10-26 的 `/spectra-review` 找到兩件事，user 決定在本 change 處理第一件（遮蔽伺服器字串並且不跟隨轉址）。第二件（用量檔一直寫不進去時預算失效）延後到 jev-settings，記在 bd concat-egy.9.3.1，不在這裡實作。

- [x] 6.1 [after: 5.3] 連線只用 strict_agent，端點只能改到本機回送位址：Jev 的連線不跟隨轉址，做到 Requests go only to TypeSafe through the shipped roots 的 A redirect is not followed。
  - 實作：
    - `concat-host/src/net.rs` 新增 `strict_agent_without_redirects(connect, read)`：和 `strict_agent` 同樣的逾時與隨附根憑證，另加 `redirects(0)`。`strict_agent` 本身和它的呼叫端不改。
    - `JevClient::new` 改用它建 agent。
    - `call` 拿到 3xx 回應時記一行 debug（方法、路徑、狀態碼、第幾次嘗試、耗時），回 `malformed`，不讀 body。
  - 驗證：
    - 新測試取代 `a_redirect_carries_neither_the_key_nor_the_state`：第一台假伺服器對問題和連線檢查都回 302，`Location` 指向第二台；`ask` 和 `check` 都回 `malformed`，第二台 0 個連線。
    - `net.rs` 的既有測試 `the_shipped_roots_are_always_trusted` 不改且通過；審閱 diff，確認 `strict_agent` 與 `agent` 的建法沒變。

- [x] 6.2 [after: 6.1] 不可用原因是固定的一組代碼：伺服器字串遮蔽 key 並限制長度，做到 The key is written and logged nowhere else 的 A key echoed by the server is hidden。
  - 實作：
    - 一個共用的小函式：先把每次出現的 key 換成 `***`，再截到指定的字元數。`detail()` 改用它（300 字元），行為不變。
    - 作答的 `model` 在寫進用量檔、記 debug log、放進 `JevReply.model` 之前先經過它（100 字元）；`check()` 回傳的每個模型名稱也是。
  - 驗證：
    - 單元測試：假伺服器以 key 當 `model` 回答問題、以 key 當模型名稱回答連線檢查；用量檔、`reply.model`、`check()` 的結果都不含 key，而是 `***`。超過 100 字元的 `model` 截到 100 字元。
    - `tests/jev_logs.rs` 新增一個測試：伺服器以 key 當 `model` 回答，trace 等級擷取的每一行都不含 key；同樣先要求看到預期的行（計費的 token 數），避免沒擷取到也算通過。
    - 既有測試 `an_echoed_key_is_hidden_and_a_long_body_cut` 不改且通過。

- [x] 6.3 [after: 6.2] 整體驗證 review 後的修正。
  - 驗證：
    - `cargo test -p concat-host --no-fail-fast`：基準（lib 185、export 17、stabilize 1、jev_logs 2、doctest 2）全部通過，加上新測試。
    - `cargo check --workspace --all-targets` 通過：`net.rs` 是共用模組，確認其他 crate 照常編譯。
    - clippy 照 5.3 的紀錄方式：`--no-deps -- -D warnings`，只放行那兩條既有 lint，concat-host 所有 target 都乾淨。
    - `cargo fmt --check` 乾淨。
    - 新增的兩個 scenario（A redirect is not followed、A key echoed by the server is hidden）各有對應的測試。

補記（2026-10-26 獨立驗收）：未參與實作的驗收者重現了一個遮蔽的漏洞。用量檔會把可見 ASCII 以外的字元寫成 `_`，而這一步發生在遮蔽之後；伺服器只要把 key 裡的 `_` 換成空白當作 `model` 回傳，完整的 key 就會寫進用量檔。另有兩個同類情況，需要 key 本身含 `*` 或反斜線：`***` 和前後的字拼回 key，以及 log 的 `{:?}` 逸出拼回 key。三者都在 user 已決定的「遮蔽」範圍內，由 6.4、6.5 修正。

- [x] 6.4 [after: 6.3] 不可用原因是固定的一組代碼：遮蔽是伺服器字串離開客戶端前的最後一步，做到 The key is written and logged nowhere else（伺服器把 key 換個寫法回傳時，客戶端不會自己拼回 key）。
  - 實作：
    - `jev/ledger.rs` 的 `field` 開放給 `jev` 模組使用。`ask` 先用它改寫作答的 `model`，再交給遮蔽函式；log 和用量檔都用這個結果，`record` 照舊再套一次 `field`，對這個結果不會有任何改變。
    - 記錄作答模型的那行 debug log 直接印出名稱，不用 `{:?}` 逸出。
    - 遮蔽函式在截斷後再檢查一次：結果仍含 key 時，整段只回 `***`。
    - `tests/jev_logs.rs` 的假伺服器在每個回應的標頭裡回傳 key（`Set-Cookie` 與 `X-Echo`），所有 log 測試因此也涵蓋標頭的回顯；ureq 的 `cookies` 功能日後若被打開、開始記錄 `Set-Cookie`，這些測試會失敗。
  - 驗證：
    - 單元測試：伺服器把 key 的 `_` 換成空白、或換成 `é` 當作 `model` 回答；用量檔和 `reply.model` 都不含 key。
    - 單元測試：key 是 `a**`、文字是 `aa**` 時，遮蔽結果是 `***`。
    - `tests/jev_logs.rs`：伺服器把 key 的 `_` 換成空白當作 `model` 回答；擷取的每一行 log、資料夾裡的每個檔案都不含 key。
    - `tests/jev_logs.rs`：key 含兩個相連的反斜線，伺服器回答的 `model` 在同一處只有一個反斜線；擷取的每一行 log 都不含 key。
    - 每個新測試都先在拿掉對應修正時失敗，放回修正後通過。

- [x] 6.5 [after: 6.4] 整體驗證遮蔽順序的修正。
  - 驗證：
    - `cargo test -p concat-host --no-fail-fast`：6.3 的結果（lib 187 通過、1 略過，export 17，jev_logs 3，stabilize 1，doctest 2）全部仍通過，再加上 6.4 的新測試。
    - clippy 照 5.3 的紀錄方式，concat-host 所有 target 都乾淨；`cargo fmt --all -- --check` 乾淨。
    - 請未參與實作的驗收者用新的 commit 重跑它的重現（key 的 `_` 換成空白或非 ASCII 字元、key 含 `**`、key 含反斜線），用量檔、回覆與 log 都不含 key。
    - 紀錄（2026-10-26）：驗收者第二輪以 HEAD `9b82b827` 判定，測試、遮蔽的套用點、伺服器字串的出口盤點、clippy 與格式全部 PASS。同一份重現程式在 `6bde5ffb` 漏出 key，在 `9b82b827` 不含 key。另以 15,862,700 組窮舉直接檢查遮蔽函式與用量檔的寫法，除了 key 本身是 `***` 一部分的情況，結果都不含 key。殘餘風險記在 design 的「遮蔽只認得原樣的 key」。
