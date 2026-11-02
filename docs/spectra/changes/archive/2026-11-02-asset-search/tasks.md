<!--
每條任務都寫明完成時可觀察到的行為，以及用什麼驗證。測試一律用 scratch HOME 並釘 CARGO_HOME（在 src/ 下執行）：
CARGO_HOME="$HOME/.cargo" HOME=<scratch>/test-home nice -n 19 cargo test -p <crate> -j 4
-->

## 1. concat-host：共用搜尋核心

- [x] 1.1 依 design「資料形狀」、「候選 = 該分頁顯示的套件」、「請求照 spike 的形狀」與「搜尋用的 JevConfig：快速失敗」，實作 spec「Jev is asked about one tab's packages with a fixed model」與「Jev is asked only when the substring search cannot answer」：新檔 `src/crates/concat-host/src/jev/search.rs` 提供 `SearchKey`、`Candidate`、`candidates`、`substring`、`wants_jev`、`request`、`config`。驗證：`cargo test -p concat-host jev::search` 斷言濾鏡候選不含 `adjust`、沒有 kind 時涵蓋四個分頁 kind；用假伺服器收到的請求 body 斷言 `model` 是 `jev-1.14.0`、state 鍵序、選項只含該分頁 id 且最後是 `no_match`；spec 的「whether Jev is asked」表格逐列斷言。
- [x] 1.2 依 design「什麼時候問 Jev、顯示什麼」與「判斷與門檻」，實作 spec「Jev's picks come first and substring matches stay」的核心與 `catalogue.list` 判斷：`Ranking`（讀 Jev 回覆、`picks`、`judgement`）、`ask`、`rule`、`thresholds`。驗證：單元測試照 spec 的兩個 scenario（馬賽克 → 只有 pixelate；`no_match` 最高 → 沒有 pick），並逐列斷言 design 的規則判斷（效果勝出與 `no_match` 勝出，各三種情況）。 [after: 1.1]
- [x] 1.3 依 design「資料形狀」實作 `SearchCache<W>`：`ranking`、`wait`（同一鍵第二個等待者不再開始）、`arrived`（成功存入並加版本，失敗移除且不加版本）、超過 64 筆丟最舊。驗證：單元測試逐一斷言上述轉移與版本值。 [after: 1.2]

## 2. UI：效果目錄搜尋框

- [x] 2.1 依 design「UI：防抖、自己的執行緒、只讀快取」實作 spec「The library tab never waits for Jev」：新檔 `src/crates/concat/src/studio/shelf_search.rs`（400 ms 單次計時器、`search_now`、`concat search` 執行緒、`search_arrived`、lazy client）；`studio.rs` 的 `library_query` 重新啟動計時器、`shelves()` 多一個 `Option<&Ranking>` 參數並共用 `search::substring`、`ShelfStamp` 多 `searches` 版本、`Studio` 多一個欄位。驗證：`cargo test -p concat` 新測試：沒有排名時 `shelves()` 的結果與子字串規則相同；有「馬賽克」排名時 Pixelate 在最前面；`no_match` 排名不加結果；`shelves()` 不帶查詢時列出的 id 與 `search::candidates` 相同（四個分頁）；兩個只差 `searches` 的 `ShelfStamp` 不相等。 [after: 1.3]

## 3. API：catalogue.list 的 query

- [x] 3.1 依 design「資料形狀」與「熱點檔案只新增」，實作 spec「catalogue.list takes a query」：`message.rs` 只在尾端新增 `CatalogueList.query`、`Reply::Search`、`Search`、`Searched`；新檔 `src/crates/concat-api/src/search.rs` 的同步路徑與 `Api::ask_jev_at`；`lib.rs` 只新增模組、欄位與 `run` 的分支。驗證：`cargo test -p concat-api`：沒有 key 時「馬賽克」回 `fallback`/`no_key`、`blur` 回 `enough_matches` 與 7 個子字串結果；用本機替身時「馬賽克」回 `concat.pixelate` 在前與 `review` 判斷、替身回 `no_match` 時 `packages` 為空、替身不回應時回 `fallback`/`timeout`；沒有 `query` 的回覆與改動前相同；`rpc.rs` 加線上形狀測試。 [after: 1.3]
- [x] 3.2 依 design「API：要問 Jev 的搜尋從自己的執行緒回覆」實作 spec「A search waiting on Jev holds up no other request」：`Api::search_later` 與等待同一鍵的合併；`src/crates/concat-server/src/hub.rs` 先交給它。驗證：`cargo test -p concat-server` 新測試：替身接受連線但不回應，一個執行緒送「馬賽克」搜尋，另一個送 `version`，`version` 在搜尋回覆前回來，搜尋在 4 秒內回 `fallback`/`timeout`。 [after: 3.1]
- [x] 3.4 依 design「API：要問 Jev 的搜尋從自己的執行緒回覆」的上限一條，實作 spec「A search waiting on Jev holds up no other request」的上限：`search::Asking`／`MOST_ASKING`（4）在開執行緒前取得名額，用完時回 `fallback`/`busy`，名額在執行緒結束前歸還（drop，含 panic）；API 的 `Searches` 與 UI 的 `ShelfSearch` 各持一份。驗證：`cargo test -p concat-host jev::search::tests::at_most_four_searches_ask_at_once`（含 panic 的執行緒歸還名額）；`cargo test -p concat-api search::tests::past_four_searches_asking_at_once_the_rest_fall_back_as_busy`（替身不回應，6 個不同查詢：2 個 200 ms 內回 `busy`、4 個回 `timeout`，之後新的搜尋再問 Jev；拿掉上限時此測試失敗，busy 要 641 ms）。 [after: 3.2]
- [x] 3.3 MCP 與文件：`tools.rs` 的 `effects_list` 說明尾端加 `query` 的一句（不改名稱、位置、分派）；`docs/MCP.md` 同步。驗證：`cargo test -p concat-mcp` 既有 schema 與 sample 測試通過，`effects_list` 的 input schema 含 `query`。 [after: 3.1]

- [x] 3.5 依 design「API：要問 Jev 的搜尋從自己的執行緒回覆」的 panic 一條，實作 spec「A search waiting on Jev holds up no other request」的 panic 行為：`search::caught` 包住 API 與 UI 的 `ask`，panic 時回 `busy` 並交還等待者；API 的 `Searches` 的 ask 可替換（測試用）。驗證：`cargo test -p concat-api search::tests::a_search_whose_ask_panics_falls_back_and_is_asked_again`（修前 5 秒逾時失敗、修後通過）；`cargo test -p concat-api search::tests::past_the_budget_a_chinese_search_falls_back_and_sends_nothing`（替身的回答用掉 US$1.26 後，「畫面晃動」回 `fallback`/`budget_exceeded`、`packages` 為空，替身只收到第一個搜尋的連線）。 [after: 3.4]

## 4. 驗證與收尾

- [x] 4.1 真機驗證（verify-concat）：新增 journey `.claude/skills/verify-concat/features/journeys/asset-search.json`，在 `concat --mcp headless`（scratch HOME、沒有 key）呼叫 `effects_list`：`query` 「馬賽克」回 `jev.state` `fallback`、`reason` `no_key`、`packages` 為空；`query` 「blur」回 `enough_matches` 與含 `concat.gaussian-blur` 的結果。驗證：helper 印 `PASS`，evidence 留存。 [after: 3.2, 3.3]
- [x] 4.2 行號：用 `python3 docs/spectra/tools/reanchor.py 4156f5d4 HEAD --write` 更新因本 change 偏移的主 spec 與 BOUNDARIES 引用，並在本 change 的 spec 補 Evidence 行。驗證：`python3 docs/spectra/tools/refcheck.py . 4156f5d4 docs/spectra/BOUNDARIES.md docs/spectra/specs/*/spec.md` 回報 differ 0。 [after: 2.1, 3.2, 3.3]
- [x] 4.3 收尾：`cargo test --workspace`（scratch HOME、`-j 4`）全部通過；對 concat-host、concat-api、concat-mcp、concat-server、concat 跑 `cargo clippy --all-targets`，警告清單與改動前相同；`spectra validate asset-search` 通過；實際 diff 行數記在本任務下。 [after: 2.1, 3.2, 3.3, 4.1, 4.2]
  - 測試紀錄（2026-11-02，scratch HOME、`CARGO_HOME="$HOME/.cargo"`、`nice -n 19`、`-j 4`）：`cargo test --workspace` 37 次測試執行，1,416 passed、0 failed、10 ignored。
  - clippy 紀錄：concat-host、concat-api、concat-mcp、concat-server、concat 各跑 `cargo clippy -p <crate> --all-targets --message-format short`，改動前後警告數 26、25、25、25、28，去掉行號後清單逐行相同。
  - 實際 diff（`git diff --shortstat 4156f5d4`，含本任務紀錄前）：30 個檔案 +1,999／−64；Rust +1,589／−4（其中測試約 640 行），文件與 journey +410／−60。超出 900–1,500 的估計，主因是測試與 rustfmt 展開的請求建構；未超過 2,200。
