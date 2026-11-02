<!--
每條任務都寫明完成時可觀察到的行為，以及用什麼驗證。測試一律用 scratch HOME 並釘 CARGO_HOME（在 src/ 下執行）：
CARGO_HOME="$HOME/.cargo" HOME=<scratch>/test-home nice -n 19 cargo test -p <crate> -j 4
-->

## 1. concat-host：共用判斷型別與狀態

- [x] 1.1 依 design「資料形狀」、「共用型別放在 concat-host 的 jev 模組」與「分段規則照 a6：規則與 Jev 都有把握且一致」，實作 spec「A Jev judgement is returned as decision, jevConfidence and jevBand」：新檔 `src/crates/concat-host/src/jev/band.rs` 定義 `JevBand`（序列化成 `auto`／`review`／`reject`）、`RuleVerdict`、`BandThresholds::new`／`band`／`judge` 與 `JevJudgement<D>`（camelCase 欄位 `decision`、`jevConfidence`、`jevBand`），由 `concat_host::jev` re-export。驗證：`cargo test -p concat-host jev::band` 的單元測試照 spec 的兩張表逐列斷言（門檻上、門檻兩側、0 與 1、NaN 與超出 0..1、規則不一致與 `Unsure`；門檻組合的接受與拒絕），並斷言 `judge` 的 JSON 正好是 `{"decision":"concat.zoom","jevConfidence":0.91,"jevBand":"auto"}`。
- [x] 1.2 依 design「用量計算抽成共用函式」：`JevClient::spend` 的計算抽成 jev 模組內一個函式，`JevClient::spend` 改成呼叫它；`Spend` 加 `Serialize`（camelCase：`month`、`inputTokens`、`usd`、`budgetUsd`）。行為不變。驗證：既有的 jev-client 測試（`cargo test -p concat-host jev::`）不改任何斷言仍全部通過。
- [x] 1.3 依 design「停用原因的判斷順序」與「key 來源由嵌入 API 的程式決定，預設只讀環境變數」，實作 spec「The reason a status is disabled」：新檔 `src/crates/concat-host/src/jev/status.rs` 定義 `KeySource { Saved, Environment }`（`key(dirs)` 分別呼叫 `load_jev_key` 與 `jev_key_from_env`，序列化成 `saved`／`environment`）、`JevState`、`Disabled` 原因碼、`JevStatus`，與 `status(source, config, dirs)`；`secrets.json` 讀不出來時只記 log（不含內容），回 `key_unreadable`。依 design「只讀檔、不連網，直接在 API 執行緒回答」，`status` 不建立 `JevClient`、不呼叫 `net`。驗證：`cargo test -p concat-host jev::status` 照 spec「Each reason」表格的六列逐一斷言 `state`、`reason`、`usage`；斷言序列化後不含 `ts_secret_value` 與 key 的文字；斷言呼叫前後 scratch 目錄的檔案清單相同。 [after: 1.1, 1.2]

## 2. concat-api：jev.status

- [x] 2.1 實作 spec「jev.status reports whether Jev is in use」與 spec「The key source depends on the program that embeds the API」的 API 端：`message.rs` 只在尾端新增 `Request::JevStatus`（`jev.status`，沒有參數）與 `Reply::JevStatus`（e5）；新檔 `src/crates/concat-api/src/jev.rs` 提供 `Api::read_jev_key_from` 與處理函式；`lib.rs` 只新增模組宣告、`Api` 的 key 來源欄位（預設 `Environment`）、`run` 尾端的分支，並依 design「能力名稱 `jev` 與舊版視窗的拒絕」在 `CAPABILITIES` 尾端加 `jev`（既有測試 `version_names_what_the_build_serves` 的預期清單跟著加 `jev`）。驗證：`cargo test -p concat-api` 新測試：預設的 API 在 `secrets.json` 有 key 時回 `no_key`／`environment`；`read_jev_key_from(KeySource::Saved)` 之後回 `enabled`／`saved`，回覆的 JSON 不含 key；`rpc.rs` 新增 `jev.status` 的 JSON-RPC 線上形狀測試；`version` 列出 `jev`。 [after: 1.3]
- [x] 2.2 視窗 API server 讀 Concat 存的 key（spec「The key source depends on the program that embeds the API」的視窗那一句）：`src/crates/concat/src/panes/settings.rs` 的建構閉包在注入轉錄服務旁呼叫 `api.read_jev_key_from(KeySource::Saved)`。驗證：`cargo build -p concat` 成功；內容檢查這是 `concat` crate 裡唯一呼叫 `read_jev_key_from` 的地方（`rg read_jev_key_from src/crates/concat`）。 [after: 2.1]

## 3. concat-mcp：jev_status

- [x] 3.1 依 design「MCP 工具只新增在尾端」與「能力名稱 `jev` 與舊版視窗的拒絕」，實作 spec「An older window is not asked for jev.status」與 MCP 端的 spec「jev.status reports whether Jev is in use」：`backend.rs` 新增 `JEV` 常數；`tools.rs` 只在尾端新增 `Action::JevStatus`、`catalogue()` 的 `jev_status`（`.reading()`，說明列出每個原因碼、寫明不含 key、不連網、不檢查連線）、`input_schema` 與 `run` 的分支、`samples()` 一筆。驗證：`cargo test -p concat-mcp`：既有的 `every_tool_has_a_schema_and_a_sample_and_names_are_unique` 與 `every_sample_fits_its_schema_and_reads_as_its_request` 通過；新測試用舊版視窗 stub 斷言回 `Invalid`、訊息含 `jev`，且 stub 沒收到 `jev.status`；headless 呼叫回 `disabled`／`no_key`。 [after: 2.1]
- [x] 3.2 端對端驗證 spec「jev.status never returns the key and leaves no trace」與「The standalone server takes the agent's key from the environment」：`tests/e2e.rs` 的 `Agent::spawn` 移除 `CONCAT_JEV_API_KEY`；新增測試：沒有 key 時 `jev_status` 回 `disabled`／`no_key`／`environment`，scratch home 下找不到 `secrets.json` 與 `jev-usage`；`CONCAT_JEV_API_KEY=ts_status_secret` 時回 `enabled`／`environment`，tool 的整個回覆不含 `ts_status_secret`，scratch home 仍沒有這兩者。驗證：`cargo test -p concat-mcp --test e2e` 通過。 [after: 3.1]
- [x] 3.3 文件：`docs/MCP.md` 的工具表加 `jev_status`，說明各欄位、原因碼、key 從哪裡讀（視窗讀 Concat 存的 key，headless 只讀 `CONCAT_JEV_API_KEY`）、不含 key、不連網。驗證：內容檢查，欄位與原因碼和 spec 一致。 [after: 3.1]

## 4. 驗證與收尾

- [x] 4.1 真機驗證（verify-concat）：新增 journey `.claude/skills/verify-concat/features/journeys/jev-status.json`，在 `concat --mcp headless`（scratch HOME、沒有 `CONCAT_JEV_API_KEY`）呼叫 `concat_version`（`capabilities` 含 `jev`）與 `jev_status`（`state` `disabled`、`reason` `no_key`、`keySource` `environment`、`model` `jev-1.14.0`）。驗證：helper 印 `PASS`；cleanup 之前列出該次 run 的 home，確認沒有 `secrets.json` 也沒有 `jev-usage`；evidence 留存。 [after: 2.2, 3.1]
- [x] 4.2 行號：在 `src/crates/concat-api/src/lib.rs`、`message.rs`、`concat-host/src/jev/mod.rs` 等共用檔案中間新增程式，會讓 `docs/spectra/specs/*/spec.md` 與 BOUNDARIES 的 Evidence 行號偏移；用 `python3 docs/spectra/tools/reanchor.py` 依每個改動過的檔案更新，並在本 change 的 spec 補上 Evidence 行。驗證：`python3 docs/spectra/tools/refcheck.py` 對動過的檔案沒有新的失準引用（與改動前的結果比較）。 [after: 2.2, 3.1]
- [x] 4.3 收尾：`cargo test --workspace`（scratch HOME、釘 CARGO_HOME、`-j 4`）全部通過；對 concat-host、concat-api、concat-mcp、concat 跑 `cargo clippy --all-targets`，警告清單與改動前相同（concat-2xf 的既有警告照舊）；`spectra validate jev-mcp-tools` 通過；`git diff --numstat main` 的實際行數記進 proposal 的 Impact，取代估計值。 [after: 1.3, 2.2, 3.2, 3.3, 4.1, 4.2]
  - 測試紀錄（2026-11-02，scratch HOME、`CARGO_HOME="$HOME/.cargo"`、`nice -n 19`、`-j 4`）：`cargo test --workspace` 跑了 37 次測試（測試執行檔與 doc-tests），1,400 passed、0 failed、10 ignored。
  - clippy 紀錄（2026-11-02）：`cargo clippy -p <crate> --all-targets --message-format short` 對 concat-host、concat-api、concat-mcp、concat 各跑一次，改動前後的警告清單逐行相同（26、25、25、28 行，都是 concat-2xf 記的既有 lint 與 concat-media 的 deprecation）。
  - verify-concat：`jev-status` journey 印 `PASS`；該次 run 的 scratch home 在 cleanup 前是空資料夾，沒有 `secrets.json` 與 `jev-usage`。
