# jev-settings 實作驗證

最新 follow-up（2026-11-22）：計畫12/12；959個不重複Rust測試通過、7 ignored，app check/build與15個locale測試通過。40 scenarios +1完整example已41 annotated／0 missing，依實際跨測試組合追蹤；14張英／繁中軟體渲染已檢視，真 App callbacks與非同步 completion bridge已執行。詳見 `verify-report.md`、`scenario-coverage.md`、`verification-results.json`。

原生 Settings focus／modal／OS輸入仍 CANNOT-VERIFY，主issue與follow-up都保持in_progress，未archive。下方全部是各階段歷史紀錄（包括944/955、14/24 annotated與27/17 missing），不是最新結果；不能把舊 native/window journey 升格為最終binary的本輪驗證。

## 開始狀態

- 已依明確 apply 指示還原暫存；spec-driven，12 項任務。
- preflight clean；analyze：0 Critical、0 Warning、24 項例子建議。
- drift 為 light：USD1 是文字金額而非遺失 symbol；scripts/locales.py 的 --check 在原始碼明確支援（以 sys.argv 判斷）。無實際來源缺失，依 CLI 建議繼續 apply。
- 前置 jev-client、jev-mcp-tools、jev-key-rejected、search-name-first archive 均存在；D-11 與有限 Owns 已核可。
- .spectra.yaml 未明確開啟 tdd/audit，仍採行為測試先行及安全預設／型別混淆／靜默失敗檢查。尚未執行任何新功能測試，不宣稱功能通過。
- Cargo 僅於 src、scratch HOME、固定原 CARGO_HOME、offline/locked、nice19、j4、test-threads=1 執行；清除 CONCAT_JEV_API_KEY，僅假 key／loopback，禁止讀真實 secrets 或呼叫 TypeSafe。

## Scenario／example 對照

這是規格驗證對照，不替代 tasks.md 或 Beads 任務追蹤。下列測試名稱為實作目標；除下方已執行紀錄外仍為 **not-run**，沒有排除任何行為／錯誤分支。

| Spec | Scenario／example | 測試目標 |
| --- | --- | --- |
| jev-settings | Upgrade with a saved key | desktop_missing_policy_defaults_off_without_reading_secrets |
| jev-settings | Budget validation and restart | desktop_policy_roundtrip_and_invalid_budget |
| jev-settings | Corrupt policy is not a default allowance | desktop_corrupt_policy_fails_closed |
| jev-settings | Distinct saves and restart warning | desktop_distinct_mutations_and_restart |
| jev-settings | Replace without revealing | settings_saved_key_never_returned_to_ui |
| jev-settings | Damaged storage | settings_damaged_secrets_preserved |
| jev-settings | Clear and close | settings_clear_preserves_other_entries_and_drops_draft |
| jev-settings | Explicit check while off | settings_explicit_check_while_disabled |
| jev-settings | No automatic transmission | settings_mutations_do_not_infer |
| jev-settings | Late check result | settings_obsolete_check_not_published |
| jev-settings | Unknown usage | settings_unreadable_usage_is_unknown |
| jev-settings | Disclosure in both supported test locales | settings_english_traditional_chinese_disclosure |
| jev-client | One policy for both consumers | desktop_effective_budget_shared_004 |
| jev-client | Mutation failure | desktop_write_failure_latches_disabled |
| jev-client | Update wins the admission race | desktop_generation_update_before_admission |
| jev-client | Admission wins the update race | desktop_admitted_response_billed_not_published |
| jev-client | Retry loses admission | desktop_retry_revoked_after_429 |
| jev-client | Rotation cannot multiply work slots | desktop_slots_survive_generation_and_sheet_changes |
| jev-client | Queue and explicit check | desktop_queued_check_revoked |
| jev-mcp-tools | Nothing set up | jev_status_environment_no_key_no_files |
| jev-mcp-tools | A key and spend below the budget | jev_status_1000000_tokens_0042_usd |
| jev-mcp-tools | The capability is listed | version_lists_jev |
| jev-mcp-tools | Desktop effective budget | desktop_status_budget_004_below_spend_0042 |
| jev-mcp-tools | Each reason | jev_status_reason_precedence |
| jev-mcp-tools | Example: states and reasons | six literal table rows: malformed secrets, no-key absent/unreadable ledger, valid-key unreadable/30000000-token/absent ledger |
| jev-mcp-tools | A refused key | jev_status_refused_key_fingerprint_and_recovery |
| jev-mcp-tools | Desktop disabled reason precedes key reasons | desktop_status_user_disabled_first |
| jev-mcp-tools | Explicit check does not enable desktop use | desktop_check_does_not_enable |
| jev-mcp-tools | A headless API ignores a saved key | headless_ignores_saved_key |
| jev-mcp-tools | The window's API reads the saved key | desktop_saved_key_only_with_enabled_policy |
| jev-mcp-tools | The standalone server takes the agent's key from the environment | standalone_fake_environment_key |
| jev-mcp-tools | Headless ignores desktop switch | headless_ignores_desktop_policy |
| asset-search | A ranking arrives | desktop_current_ranking_updates_shelf_stamp |
| asset-search | Without a ranking | desktop_without_ranking_uses_substrings |
| asset-search | Existing non-ASCII query waits for fresh intent | desktop_existing_query_needs_new_edit |
| asset-search | Disabling removes a held ranking | desktop_disable_drops_ranking |
| asset-search | No key | headless_chinese_query_without_key |
| asset-search | A Chinese query with Jev | chinese_pixelate_099_preserves_review_band |
| asset-search | Window API cannot bypass desktop opt-in | desktop_api_policy_before_cache |
| asset-search | Replacement with the same query in flight | desktop_old_completion_cannot_remove_new_waiter |
| asset-search | Budget and clear invalidate both consumers | desktop_both_consumers_invalidate |

40 個 scenario 與 1 個六列 example 均已列出。既有測試只在確認名稱／斷言及相應來源版本後才算復用；新增名稱不代表已存在或已通過。

## 任務 1.2：桌面政策基礎

- 實作：`src/crates/concat-host/src/jev/desktop.rs`，加上 jev/mod.rs 的唯一 module export；舊 client／headless 呼叫尚未接線，沒有宣稱桌面功能已上線。
- 實際測試包含 `desktop_default_off_*`、`desktop_policy_roundtrip_*`、`desktop_invalid_budget_edit_preserves_saved_zero`、`desktop_key_failure_latches_key_success_cannot_unlock_restart_can`、`desktop_policy_write_failure_reports_and_requires_explicit_recovery`、`desktop_key_save_only_writes_secrets_not_unsaved_policy` 及 pending-I/O、panic、世代耗盡、Unix 0600 權限。
- 缺檔／缺欄 false+1、損壞／讀取錯誤 disabled+0、獨立政策檔、失敗鎖定與明確復原、原子保存及一般 settings/secrets sentinel 不變已有 host 行為驗證。兩個消費者、UI、HTTP admission、完整 client/cache 失效仍未驗證。
- RED：`/private/tmp/concat-jev-settings.Bz6L9r/policy-red.log`，可編譯，1 passed / 9 行為失敗，exit 101。另 `policy-permission-red.log` 證明原 writer 產生 0644 而非要求的 0600。
- GREEN：`policy-host-green.log`，`cargo test --offline --locked -p concat-host -j 4 -- --test-threads=1` 共 **315 passed / 0 failed / 5 ignored**，exit 0，含 15 個新 desktop tests。未把額外新增的四個防禦性測試宣稱為先前 RED 的九項。
- Cargo HOME=`/private/tmp/concat-jev-settings.Bz6L9r/home`，TMPDIR 在同 scratch，固定原 CARGO_HOME，清除 CONCAT_JEV_API_KEY；network sandbox 只允許 loopback／Unix socket。
- 併發測試以 channel 保持第一筆 I/O、驗證 snapshot 可讀及後續完成順序；其中未完成的負向檢查有 bounded timeout，不能當成窮舉排程證明。程式檢查確認共用 mutation mutex 與獨立短 state mutex。

## 任務 1.3：請求權限與跨世代名額

- 新增 `desktop_generation_tests.rs`；在 desktop.rs 提供不可重新捕捉的 capture、單次且不可複製的 work reservation；mod.rs 加入 optional desktop binding、每個 HTTP attempt 的短鎖 admission 與付費後過期結果丟棄。未注入的舊 client 方法保持原行為。
- 第一次 RED 有 models fixture 格式錯誤（錯用 data/id）；這部分不是行為 RED。依既有 wire::models 修正為 models/name 後，`admission-red-corrected.log` 為 1 passed / 16 行為失敗。
- 父層另驗出 capture 把失敗鎖定前的 saved enabled=true 當作有效政策；`admission-green-review.log` 為 21 passed / 1 failed。已使 capture 對 failure latch 提供有效的 disabled，同時保留明確 check 的許可。
- GREEN：`admission-host-green.log`，完整 concat-host **337 passed / 0 failed / 5 ignored**，含 22 個 admission 測試；`admission-workspace-check.log` 的 workspace cargo check exit 0。退出碼見 `admission-exits.log`。
- 目前證據涵蓋更新／admission 順序、429 retry、舊回覆仍記帳但不發布、每個 GUI/API 四名額跨世代保留、單一 check、permit 單次與並發使用、錯 control／generation／purpose 拒絕，以及 headless 不受影響。
- queue 測試控制點在 slot 取得前；不能單靠此測試聲稱一定已進入 Condvar wait。程式順序另確認 transport slot 在 per-attempt admission 之前取得。名額測試主要使用實際 owned permits，不冒稱跑了八條長時間 HTTP 工作。
- API／GUI 消費者仍待後續任務接線，不能把此階段視為完整開關功能。
- 獨立唯讀 reviewer `3ba2c433-ac1b-482` 檢查政策、authority、世代、名額生命週期及過期計費路徑，未提出具體問題；沒有代替實際測試，亦未審查尚未接線的 UI／API 消費者。

## 任務 2.1：視窗 API 的有效狀態

- Host 新增 shared control，視窗 API factory 使用同一個 host 目錄及 Arc 注入；Api 的桌面狀態固定 Saved，未注入的 API 沿用既有來源與預設。
- RED：`status-red.log` 的 API 測試 0 passed / 1 failed；`status-host-red.log` 1 passed / 3 failed，均為實際狀態／budget／來源不符。
- GREEN：`status-green.log`，host+api（含 concat-api/schema）**463 passed / 0 failed / 7 ignored**；`status-workspace-check.log` exit 0；退出碼見 `status-exits.log`。
- 六列 reasons 表、USD 0.04 對 USD 0.042、1,000,000／30,000,000 tokens、停用／寫入中／failure latch 優先、兩個 API 共享更新、固定模型與 key 不外流都有斷言。
- headless 以隔離子測試行程驗證 fake environment key 與 unset 兩種狀態，env_clear 且 HOME 為暫存目錄；未讀取或修改真實環境金鑰。
- 搜尋與 UI 仍未遷移，不把 status 接線當作整個功能完成。

## 任務 2.2：API 搜尋世代隔離

- `concat-api/src/search.rs` 新增 desktop-only orchestration；每個 control identity／generation 各持有 cache Arc 與 client，舊 worker 不會碰新世代的同名查詢。headless 路徑保留。
- `concat-host/src/jev/search.rs` 僅新增 ask_with_work adapter，沿用原 request、Ranking::read、picks、rule、thresholds。
- RED：`api-search-red.log`，1 passed / 9 failed；已先成功 prime ranking 再驗證停用、換 key、舊結果與同 query 等失敗，不把 timeout 當成任意環境失敗。
- GREEN：`api-search-green.log`，concat-api/schema **132 passed / 0 failed / 2 ignored**；`api-search-workspace-check.log` exit 0。
- 實際 loopback 驗證 Saved-only（含 hermetic Env override）、停用先於 cache/shortcut、budget 0／clear 移除舊排名、A→B Authorization、無新 query 時的舊 completion fallback、舊 completion 不移除新 waiter、四個 HTTP 工作跨 mutation 仍占名額、無 query／無效 kind 維持原形狀。
- 舊 waiter 在原 worker 完成時回覆；不宣稱 mutation 當下就中斷 DNS／HTTP。每次發布以有效 snapshot 為決策點，callback 在鎖外執行。hot binding 的文件前提仍是 before-use；此輪測試核對後續查詢的 identity 隔離，不宣稱支援任意進行中 API rebind。
- 新的 DesktopFake 以 wake／join 回收 listener 與 reader，沒有留下長駐測試服務。

## 任務 2.3：GUI 搜尋政策與意圖

- Production `ShelfSearch` 已使用 timer-free State，並由 Host 注入同一 control；ShelfStamp 使用精確的 generation／effective-enabled／ranking version 結構，不使用可能碰撞的合併 hash。
- policy/key mutation 後舊 intent／排名不可見；新意圖只由實際變更查詢文字授予。舊 timer token 不可提早送出新查詢，group/category/favourites 清掉查詢時亦不送出舊意圖。
- Saved-key 讀取與 client 建構移至 worker；client cache 依世代隔離，owned work 由新增的 on_ui_retained 保留到 UI publish 之後。舊 waiter／排名不能影響新同名 query。
- RED：`shelf-red.log`，2 passed / 11 行為失敗。新增 loopback integration 首次因 fake reply 缺完整 Choice probabilities 與 exists 而失敗（`shelf-green.log`）；已修 fixture，不把該失敗當作產品錯誤。
- GREEN：`shelf-full-green.log`，concat **326 passed / 0 failed**，包含 17 個 shelf 模型／worker 測試；`shelf-workspace-check.log` exit 0，退出碼見 `shelf-exits.log`。
- Loopback integration 經實際 GUI worker helper 與 window API，用同一 control 與 A/B 假 key 驗證兩世代各自排名與共同停用。尚未驗證原生 Slint 的實際輸入／timer／publish 操作，留待整合驗收。
- queued timer 以 token／generation 撤銷效力，不宣稱物理上同步移除已排入事件列的 callback。
- 獨立唯讀 reviewer `30495a7e-decf-434` 對 2.1／2.2 API、status、cache／waiter／publication／reservation 路徑未提出可行動問題；未代替測試或 GUI 驗收。

## 任務 3.1：進行中，尚未完成

- Owned mutation 基礎：同步短鎖接受操作並關閉 admission，再把 Send、不可複製的 ticket 移到 worker；放棄／啟動失敗／panic 鎖定停用，blocking 舊介面與 owned 介面共用 state/Condvar gate。預算保存保留有效 permission，不能把失敗鎖定前的 saved true 偷偷恢復。
- `owned-mutation-red.log`：1 passed / 12 行為失敗；`owned-mutation-green.log`：15 passed；完整 `owned-full-host-green.log`：**356 passed / 0 failed / 5 ignored**。
- 純 GUI state 模型：operation ID 與 sheet epoch 分離、舊結果不蓋新草稿、唯讀 presence 未知／失敗不改政策、Direct accept_key 不把 raw key 放進訊息。`settings-state-red.log`：0 passed / 10 failed；`settings-state-green.log`：13 passed。
- 以上不等於 Slint 實機通過。Adapter／page 8／callback 已寫入；UI worker 曾因 WebSocket error 留下部分 adapter，已續接。第一輪 check 因 Field 沒有 enabled 失敗；修正後另有 RefCell borrow E0502，父層在借用 adapter 前 clone control／dirs，`settings-ui-check3.log` 成功。後續仍未完成整項驗收。
- 父層新增 `presence_refresh_does_not_erase_new_input_error`，`presence-feedback-red.log` 重現唯讀 presence 刷新清掉新輸入錯誤；已修正為不覆蓋非讀取錯誤，但尚無該修正後的測試通過結果。
- 父層補正密碼輸入長文字捲動、Home/End 游標、policy busy 期間保留但禁編輯 key 草稿，並移除 model-driven changed handlers 的反向 Rust callback，避免 publication 借用期間重入。這些最新變更仍待驗證。

### 環境阻擋

`settings-ui-tests.log` 的 rustc 因 SIGABRT 中止，測試沒有執行：LLVM 23.1.5 所需 `/opt/homebrew/opt/z3/lib/libz3.5.3.dylib` 不存在於目前 opt（已指向 z3/5.4.1）。舊 5.3.3 keg 仍存在，但檢查期間 Rust opt 又從原快取的 1.99.1 切到 1.100.0，1.99.1/bin/rustc 已不存在。這是工具鏈變動，不是預期 RED 或產品碼測試失敗。

未修改 Homebrew 連結、建立跨 ABI 假連結或下載套件。僅嘗試一次 process-local DYLD 路徑查版本，但舊 rustc 已不存在，沒有成功執行；未經驗證不得勾選 task 3.1。

使用者允許續行後，已確認 Rust/Cargo 1.100.0、LLVM 23.1.6 可啟動。舊 scratch Skia archive 已不在，改從 target 的既有同版／同 target／feature 快取複製至 `/private/tmp/concat-jev-settings.Bz6L9r/skia-cache.tar.gz`，未下載。

`resume-settings-tests.log` 的新工具鏈離線重建隨後停在 ort-sys 2.0.0-rc.13：找不到既有 ONNX Runtime 1.28.0/CoreML 原生套件，下載嘗試被 sandbox 拒絕，仍未執行測試。已查的舊連結目錄、target 及已知 ORT cache 沒有可用包。需使用者允許下載，或提供本機包；不是 AI 模型，也不需要傳送 key／專案資料。

鎖定依賴 dist.tsv 指定 URL：`https://cdn.pyke.io/0/pyke:ort-rs/ms@1.28.0/aarch64-apple-darwin+coreml.tar.lzma2`；SHA256：`6934874e2e953576d9c1db47ff1af39c62c4f4220dbe6f988e131f72879674c7`。未自行解除網路限制。

### 授權下載後恢復驗證（2026-11-18）

- 使用者明確同意僅下載上列鎖定 ORT 套件；9,239,743 bytes 的 archive SHA256 完全符合 dist.tsv。安全解壓至 scratch `native-deps/ort-cache/dfbin/aarch64-apple-darwin/<SHA256>`，保留正常 Pyke/CoreML linking。`libonnxruntime.a` 80,425,592 bytes，SHA256 `d68759bf6c644dd5c6cb4e735699fba89e431b49ca588f73c11ee1c48ba838b3`；清單 `native-deps/ort-manifest.json`。沒有模型下載或真實 Jev 呼叫。
- Rust 1.100.0 下 `resume-settings-tests2.log`：設定 state/adapter **19 passed / 0 failed**，包含 presence 錯誤保留修正。`resume-ui-build.log` 建置成功；全程 scratch HOME、offline/locked、network-denied sandbox。此次 binary SHA256 `0e9ddc44f2c19131e96473297cdf0a26124cf67daaaf9665b4432e1288ca4945`。
- 隔離原生 GUI `gui/save-1/evidence/save-controls-acceptance.json`：假 key A 保存、B 替換、只 reveal B 草稿、保存後空白且 Undo 不恢復、關閉重開捨棄未存草稿、Clear 移除 Jev entry；key 保存保留未存預算 19 且不寫政策，明確 Save budget 才寫入；負預算不覆蓋已存 19，英文錯誤可見。日誌沒有假 key 字串。第一次重開自動化未開啟設定，確認 modal 已關後重試才驗證成功，不當作 Escape 行為通過。
- 上述 `save-controls-acceptance.json` 是人工彙整，不是獨立測試產物：原生 AX 原始觀察分別留在 `saved-key-A.json`、`enabled.json`、`invalid-budget.json`、`reveal-B.json`、`saved-B.json`、`after-key-undo.json`、`reopened.json`、`cleared.json`；初始視窗截圖 `jev-initial.png`。磁碟內容斷言於各步直接執行，最終 scratch 檔案只保留最後狀態；預算錯誤文字出現在後續 scroll 觀察 `gui-scroll.log`，不是初次未捲動 AX 快照。範圍不含長文字捲動、所有鍵盤捷徑或完整失敗情境的原生 GUI 覆蓋。
- 同一視窗的 `jev_status` journey 通過：Clear 後 disabled/no_key、Saved source、固定 model、budget 19。前兩次 harness setup 分別缺 fixtures、sandbox 無法啟動 setuid `/bin/ps`；修正為 metadata harness 在 sandbox 外，MCP child 及 GUI 仍以相同 network sandbox 執行。未放寬 provider 網路權限。Owned 視窗 PID 1359 已停止。
- 未讀寫 OS 剪貼簿內容，也未在已有內容的剪貼簿上嘗試 Copy/Cut。新增真實 Slint 元件的 software-platform／記憶體剪貼簿測試；第一輪可編譯，但 Undo 正控制失敗（`widget-test.log`），尚不能當作安全行為通過，後續確認 native macOS backend 會把 Command 正規化為 Slint Control，直接 dispatch 必須用 Control；第二輪 raw Meta+A 又把選取字串替換成 `a`，因此改為只用正規化 Control 選取，仍同時測 Control/Meta 的 Copy/Cut 防護。兩次均為測試事件模擬問題，未修改 production 邏輯。
- 補入普通 TextInput 的 Copy 正控制，證明同一記憶體平台確實收到完整假字串，再重設 sentinel/counters。`widget-test3.log`：設定 state/adapter/真實 widget **20 passed / 0 failed**；包含遮罩與 reveal、Copy/Cut 不讀寫剪貼簿、Save payload、submit/reset/close-reopen 後 Undo 不恢復等斷言。這是 software-platform 元件測試，不宣稱 OS 原生剪貼簿或全部 SettingsData projection 已由它覆蓋。**3.1 仍未勾選，待整項收斂；整體維持 6/12。**

## Task 3.1 驗收對照（本輪核可的契約）

使用者明確同意 SecureDraft 取代 Field.secret，並限定 fail-closed 載入為政策載入；唯讀 key presence/status 錯誤不改政策。已對齊 design、兩份相關 spec 與未完成 task 3.1，未改已完成任務描述。獨立 reviewer 的唯讀載入鎖定建議因此不採用；重啟警告缺漏採用並修復。

| 驗收內容 | 可執行證據 |
|---|---|
| 已存 key 不回讀、只保存本次草稿、無 key 訊息／投影 | `saved_key_never_returned_to_ui_and_does_not_commit_budget`、`logged_events_and_projection_have_no_key_payload` |
| 密碼／revealed 草稿、複製剪下、清空與 Undo 歷史 | `real_widget_secret_lifecycle`：實際 Slint 元件、獨立 process、記憶體剪貼簿，含普通輸入的 Copy 正控制 |
| 0600 權限與其他 secret 項目保留 | host `a_saved_key_reads_back_from_a_private_file`、`wider_permissions_are_narrowed`、`other_entries_survive_saving_and_forgetting` |
| 損壞秘密檔不能 Save/Clear 覆寫 | `a_damaged_file_is_left_alone`、`damaged_secrets_refused_without_overwrite_or_general_preferences_change`、新增 `non_object_secrets_clear_fails_closed_preserves_disk_and_recovers_via_policy_save` |
| 背景序列化、UI 可讀取狀態、關窗重開仍阻擋衝突 | `owned_mutation_snapshot_and_busy_are_responsive_during_worker_io`、`owned_mutation_concurrent_begin_is_busy_not_failure`、`owned_mutation_blocking_helper_waits_for_owned_completion`、`accepted_operation_survives_close_reopen_busy_clears_by_id_not_epoch` |
| Policy／Key 分開保存，不順帶提交另一草稿 | `toggle_uses_saved_budget_not_draft_and_preserves_unrelated_files`、`desktop_policy_roundtrip_preserves_generic_staging_and_other_files`、`owned_mutation_key_write_only_runs_on_worker_and_preserves_latch`；前輪原生 GUI 有對應觀察 |
| 寫入／worker 啟動失敗鎖定、明確 Policy Save 恢復 | `desktop_policy_write_failure_reports_and_requires_explicit_recovery`、`desktop_key_failure_latches_key_success_cannot_unlock_restart_can`、`dispatch_failure_drops_owned_ticket_fail_closed_and_budget_recovery_stays_off`、`failed_dispatch_drops_owned_key_ticket_and_clears_busy` |
| 正確的重啟邊界提示 | `restart_notice_shipped_copy_matches_the_visible_settings_binding` 讀實際 BUILT_IN en/zh-TW 與實際 UI 條件 binding；新增 Clear 測試涵蓋重啟恢復磁碟 enabled，host codec 測試涵蓋損壞政策停用 |
| 唯讀 presence 錯誤是 unknown、不鎖住政策 | `descriptors_distinguish_unknown_absent_present_and_read_failure`、`readonly_presence_error_is_unknown_and_does_not_change_policy` |

新增警告回歸的預期失敗：`task7-red.log` 為 **21 passed / 1 failed**，唯一失敗是實際英文警告仍為舊文案；不是編譯／fixture 錯誤。先前完整 GUI suite 的語系缺漏失敗另記於 `task7-full-tests.log`（339 passed / 1 failed），不可視為全套通過。

### Task 3.1 本輪收斂結果

- `task7-host-green.log`：host **356 passed / 5 ignored**；逐一核對上表 host 測試名稱均有 `ok`。`task7-api-green.log`：API **130 passed / 2 ignored**。
- `task7-gui-rerun.log`：GUI library **342 passed**、main **6 passed**，包含新增警告／Clear 回歸與真實 widget busy 禁編輯／禁送出且保留草稿測試。`task7-workspace-check.log`：workspace check 成功；既有 concat-android manifest 警告仍在。全部使用 Rust 1.100、scratch HOME、offline/locked、network sandbox，loopback 僅開放給 mock 測試。
- 不能抹去先前失敗：`task7-gui-green.log` 曾在既有 GUI/API 換 key 整合測試得到 `[true,true,false,true]`。隔離重跑 `task7-worker-isolated.log` 與完整重跑皆通過，沒有改 production 或弱化斷言；原因未證實，另追蹤 **concat-09u**，留待後續兩入口整合驗證，不宣稱已修復。
- 24 個其他語系各補 24 個 Jev 英文 fallback（共 576 個）；保留既有翻譯，en/zh-TW 僅修正本項警告。完整 GUI 的 inventory test 已通過。
- `scripts/locales.py` 的 `live()` 在第一個 `#[cfg(test)]` 截斷 Rust 檔，誤漏後續 production 呼叫，寫入模式因此刪除 46 個非 Jev key／語系。語意 guard 發現後，從先前 binary 的完整 include_str 資料取回原始檔：24 檔符合子代理執行前 SHA256；en/zh-TW 符合 Spectra task baseline 的 git-blob hash。再精確重套核可的警告／fallback edits，26 檔所有現存值保留並還原 46 keys；證據 `locale-recovery/recovery-proof.json`。**未保留刪除、未從 Git HEAD 覆蓋 dirty worktree、未再執行寫入模式。**
- 語系 `--check` 仍 exit 1，見 `task7-locales-known-gap.log`，追蹤 **concat-9xq**；不是通過結果。它是第 3.3 項的工具 gate，不作第 3.1 項完成宣稱。範圍不包含修正工具或刪既有翻譯。
- Artifact validate 通過；analyze **0 Critical / 0 Warning / 24 Suggestion**（缺具體 Example 的既有建議）。本項測試目標已通過，標記 task 3.1 完成；上述未解整合失敗與工具 gate 仍公開保留，整個 change 尚未完成，不進入第 8 項、不 archive。
- 本項歸屬僅 owned mutation host 檔、settings state/adapter/widget 與 UI 接線、26 個 locale；使用顯式路徑登記，不採用整個 dirty worktree。前輪原生 GUI 控制證據沿用；新警告沒有新增原生截圖，只主張實際 shipped catalogue／UI binding 編譯測試。

## Task 3.2：明確背景連線檢查

- 使用者允許續行第 8 項；preflight clean，fresh，analyze 0 Critical / 0 Warning / 24 Suggestion。已建立 3.2 baseline，不開啟後續用量／揭露工作。
- `task8-red.log`：**22 passed / 9 failed**，已編譯成功；新純 state／worker stub 的預期行為失敗，包含停用＋零預算檢查、草稿／mutation 守門、關閉重開保留名額、世代作廢、GET 無 body／ledger、無 key 零連線及失敗清理。不把 stub 視為完成。
- UI 增加獨立檢查按鈕與結果，不藉此修改開關；mutations 可作廢舊檢查，檢查名額仍保留到工作／發布結束。只有 SettingsMsg::JevCheck 明確動作進入 adapter。
- 26 個 locale 已先完整備份於 `task8-locale-baseline/` 和 `task8-locale-preinsert/`，再各新增 22 個檢查字串；父層獨立核對原有值全部不變，其他語系新增值完全等於英文，繁中提供譯文。未再執行會誤刪字串的 write-mode 工具。這只是字串完整性，不是產品功能通過。

### Task 3.2 收斂結果

- `task8-green2.log`：設定 state／adapter／worker／真實 widget **34 passed**。最後補入避免草稿提示重複顯示的回歸；`task8-final-tests.log` 完整 concat crate **355 library + 6 main passed / 0 failed**，不是 361 個實機 GUI 測試。`task8-workspace-check.log`、`task8-final-build.log` 均成功；既有 Android manifest／native linker 警告保留。
- `explicit_check_while_disabled_get_models_has_no_body_or_ledger` 證明關閉且零預算仍可明確 GET models、不帶 body／問題／專案內容、不記帳；`no_key_and_readonly_credential_error_make_zero_connections_and_no_policy_change` 證明無 key／讀取失敗零連線、不改政策。
- `captured_generation_changed_before_saved_key_load_never_connects`、`rotation_during_saved_key_load_cannot_rebind_old_capture_or_connect`、`admitted_check_rotation_and_reopen_discard_actual_late_response` 覆蓋讀 key 前後與已送出後的世代／關窗競爭；純 state 額外驗證舊 completion 不清新狀態。
- `dispatch_nonblocking_and_check_slot_retained_through_publication`、`spawn_failure_and_panic_release_check_without_policy_latch` 覆蓋非阻塞、名額持續到發布與失敗釋放；完成事件只有固定 outcome，不傳 model names、body 或 key。`every_stable_failure_has_a_payload_free_localized_category` 驗證原因分類。實際 `on_ui_retained` 保留 work 到 `publish` 後才 drop，排程失敗／shell 消失亦釋放。
- 真實 Slint widget 額外驗證開啟不自動檢查、按鈕可送出、草稿與 mutation 阻擋。初次 locator 在 rounded corner x=22 找不到預期 26 fill rows；延長動畫等待無效。實際 software frame probe 顯示 x=22 是 24 rows、x=26 是 26 rows，修正採樣座標後通過；這是測試定位修正，非產品行為失敗。保留 `task8-widget-probe.log` 與 scratch probe 圖。
- 最終 native binary SHA256 `04b23eaad7b62d9cddee785753d0a9facfe611a0037aaec55a53ea04fc9a30b5`，與 `gui/check-2/evidence/before.json` launch record 核對一致。隔離原生視窗點擊無 key 檢查，顯示 NoKey；輸入未存假草稿後按鈕停用、提示只顯示一次、再次點擊無新增 JevCheck/CheckFinished。沒有 key／policy 檔寫入，application log 無假 key。AX 證據 `no-key.json`、`draft-blocked.json`，截圖 `final-check-draft.png`；owned PID 60585 已停止。前輪 PID 42165 亦已停止。原生不測保存假 key 後向 provider 連線，成功與競爭用 loopback 證明；未接觸 OS 剪貼簿或真實 key。
- 獨立靜態 review 未發現目前可達的 3.2 缺陷；限制：實際僅一個 settings adapter 持有 check，mutation 也由它處理。若未來新增第二個 reservation owner 或外部政策 mutation，需要重新審查按鈕可用性及已顯示結果失效，不宣稱任意未來呼叫路徑已覆蓋。
- Read-only locale scanner 比對仍只有 **同一批 46 個既有 false positives**；新增 22 keys 全部可被掃描。`concat-9xq` 與 `concat-09u` 保留；本輪完整測試通過不宣稱已解決先前偶發失敗。沒有再執行 locale 寫入模式。
- Artifact validate 通過；本項完成後為 **8/12**。只以 task 3.2 顯式檔案登記，不將其他 dirty worktree 變更納入；未開始第 9 項、未 commit／push／archive。

## Task 3.3：用量與資料／費用說明

- 新增 credential-independent `read_usage`／`UsageSnapshot`：一次擷取 UTC 時間，共用原有 ledger 與 42 nano-USD/input-token 計價，不建立 client、不讀 key、不修復／寫入帳本。缺檔為已知零；不可讀（以目錄占用月份檔重現）為 unknown，月份與生效預算仍保留。沿用 malformed TSV 行略過的既有行為，不改帳本格式。
- GUI 使用獨立背景 usage worker，typed completion 綁 sheet epoch／政策 generation，過期或 mutation 期間不發布；讀 key 失敗不妨礙 usage，usage 不清掉操作錯誤。Spawn failure／panic 回 unknown，不永久停在 Loading。固定模型只顯示不可編輯文字，估算費用保留 nano-USD 精度；明示非供應商帳單、不是硬上限、進行中請求可超支，以及實際更新時機與傳送資料範圍。
- 預期失敗：`task9-red.log` 為 adapter 0 passed / 5 failed；`task9-host-red-targeted.log` 為 host 0 passed / 4 failed。較早 broad `usage` filter 在嚴格 network deny 下額外挑到 3 個需 loopback 的既有測試，屬 setup failure，不算 RED。新增 worker failure 回歸未觀察獨立 RED，不虛報。Usage ledger 測試最後改用 private timestamp injection，避免 UTC 月份切換時的偶發失敗；公開 API 仍只擷取一次現在時間。
- `task9-final-tests.log`：concat 362 library + 6 main、API 132、host 361，合計 **861 passed / 7 ignored**；不是 861 個實機 GUI 測試。`task9-final-build.log` 與 `task9-final-workspace-check.log` 成功；既有 manifest/linker 警告保留。
- 英／繁中最新 native binary SHA256 `8260a7e4d33cda81a1dd4243dac3b3aeb02c8839138f0e528721aa7a5fa09d3e`。隔離 `gui/usage-en-final` 顯示固定模型、UTC 月份、1,000,000 input tokens、USD 0.042、預算 7.25；`gui/usage-zh-final` 不可讀帳本顯示 token／費用「未知」，月份與 7.25 仍在。兩個 disclosure 的完整 AX 文字匹配翻譯；證據各自 `evidence/verified-usage.json`、`usage-final.png`、launch record。先前版的兩張截圖亦經人工檢視，無裁切。最終 PID 63450／66322 及前輪 26918／43354 都已停止。未按測試連線；window.log 無 JevCheck，scratch 無 secrets.json。第一次 Cmd+, 自動化未開啟設定，改用已驗證的 welcome 快速鍵按鈕後才通過，不宣稱該 shortcut 已驗證。
- 26 語系各新增 10 keys，修正 3 個既有 Jev 文案（內建效果庫而非專案媒體；enabled 明確為權限）。已核對所有 placeholders；其他非目標值保持不變。完整備份為 `task9-locale-backup/`、`task9-pre-sync/`。
- 修復 **concat-9xq**：scanner 以 bounded lexical filtering 移除各個直接 `cfg(test)` item，而非截斷後續 production；兩個間接 key 明確登記並檢查 production producer/consumer，過期登記或 inventory 錯誤在第一次寫入前拒絕。`scripts/tests/test_locales.py` **15 tests passed**。這不是完整 Rust/cfg/data-flow parser；不宣稱涵蓋任意語法或動態 key。
- 保護式 inventory 比對後才執行 `python3 scripts/locales.py`：唯一刪除為全庫未再使用、現行 remote ownership 已改走 TakeOverProject 的 `studio.projectOpenThroughRemote`，其餘 45 個先前誤判 key 均保留。26 檔同步後 dict 與預期逐一完全相同。`python3 scripts/locales.py --check` **exit 0，0 missing／0 stale**；2729 個既有／新增英文 fallback 警告保留，不宣稱所有語系皆翻譯。工具文件補於 TRANSLATING.md。
- 完成僅涵蓋 task 3.3／scanner follow-up；進度 **9/12**，不開始第 10 項。先前整合偶發 **concat-09u** 仍保留，不因本輪通過而宣稱已解決；未 commit／push／archive。

## Task 4.1：雙消費者收斂與整合

- 盤點 Host::start → ShelfSearch、window apply_server → Api、GUI run_worker、API search_desktop、settings check；均在讀 Saved key／送出前綁共享 control/capture。`JevConfig::default` 在這些位置只提供固定模型／傳輸預設，budget 被 capture 覆蓋，不是應刪除的獨立桌面政策。移除 apply_server 在 `use_jev_desktop` 後的多餘 `read_jev_key_from(Saved)`；保留 unbound/headless legacy 分支並澄清 setter 文件。
- 真正 GUI worker 與 Api.dispatch 的 fixture 不再呼叫 legacy source setter，證明僅 desktop binding 就使用 Saved。新增 `desktop_actual_consumers_policy_reenable_replace_budget_and_clear`、`desktop_actual_consumers_retry_429_then_valid_reply`、`desktop_fast_loopback_responses_survive_repeated_generations`，涵蓋同 query、政策 off/on、A→B、零預算、Clear/no_key、兩端各一次 429 retry、8 世代；以 HTTP 次數與 boolean auth 驗證，不列印 key/body。既有 `headless_policy_unchanged_hermetic_environment` 與 desktop binding 覆蓋 legacy environment source 的測試也通過。
- **concat-09u 根因／修正**：先加穩定 reason 診斷，`task10-worker-tests.log` 重現 offline；`task10-io-diagnostic.log` 記到 InvalidInput/EINVAL，`task10-fast-peer-red.log` 的 8 世代重現 ConnectionAborted。更精確的 `task10-nonblocking-repro.log` 證明 server `WouldBlock buffered_bytes=0` 後 client ConnectionReset/offline：macOS accept 繼承非阻塞旗標，fixture 把「資料尚未到」當結束而關線。
- 修正僅在 fixture 的 accepted socket 設 `set_nonblocking(false)`，保留原 read timeout、加 bounded write timeout，讀／寫失敗用非秘密 error kind 明確報錯。未延長產品 timeout、未放寬排名斷言。曾試 response-drain，因 inherited nonblocking 而 WouldBlock 失敗；其後 `task10-close-ablation.log` 顯示 blocking＋立即關閉 response 已通過，因此 drain/keepalive 替代方案**未保留**。這是測試 fixture bug 修正，不宣稱修復 production transport bug。
- `[DEBUG-jev09u*]` 的暫時 host/logger instrumentation 全移除。七份 protected 檔（host mod/search/band/wire/secrets、API message、MCP tools）與 task4.1 baseline 相符；原先 clean 檔使用未變 tracked index 作基準，見 `task10-boundary-hashes.json`。這只證明本項範圍，不冒稱整個歷史 dirty tree 對 HEAD 都未改。無新增公開 key RPC／Secret expose／question／picks／rule／threshold 修改。
- `task10-final-tests.log`：concat **365 library + 6 main**，API **132**，合計 **503 passed / 2 ignored**。`task10-workspace-check.log`、`task10-build.log` 成功，既有 manifest/linker 警告保留。Rust/Cargo 1.100、固定 CARGO_HOME、scratch HOME、offline/locked、loopback-only sandbox、nice19/j4/單測試執行緒；清理後原生快取仍可用，未下載或呼叫真實 provider。
- 獨立靜態 review 未見 4.1 blocker，另重算七份 hashes 相符；review 沒有代替執行測試。整合測試繞過原生 window/server startup，timeouts 為每操作上限而非整個 teardown 的硬上限；原生與完整 MCP 驗證仍在 4.2。
- 本項完成為 **10/12**；僅三個實際變更檔顯式歸屬（settings.rs、API jev.rs 文件、worker_tests.rs）。concat-09u 以 fixture 原因結案；未開始第 11／12 項，未 commit／push／archive。

## Task 4.2：目前內容的隔離回歸與證據

- Scratch：`/private/tmp/concat-jev-final.UZ7EMB`；完整重跑命令`run-gates.sh`。Rust/Cargo1.100、isolated HOME/TMPDIR、固定CARGO_HOME/RUSTUP_HOME、offline/locked、nice19/j4/test-threads1。為控制磁碟，dev/test debug資訊設0；不是沿用舊toolchain的pass。Skia/ORT僅用已授權且驗hash的本機cache，sandbox禁止外部網路，只准loopback/Unix socket。
- 最新Rust結果：related crates **867 passed/7 ignored**，MCP unit **76 passed**，實際MCP Jev e2e **1 passed**；合計 **944 passed/7 ignored/0 failed**。app check/build exit0。Locale scanner **15 passed**，locales --check exit0、0 missing/0 stale，既有2729英文fallback提示保留。新測試直接通過，未虛報曾觀察behavior RED。
- 新增actual 4 GUI run_worker＋4 API HTTP同時held的測試，反覆policy/key generations時名額不重設、無額外wire sends、舊completion不發布，新代同query可恢復；完整suite後額外三次獨立重跑皆通過。USD.04/1M tokens也由兩個實際consumer共同驗budget_exceeded、零HTTP。
- Refused-key trace capture包含positive controls、401→status重讀／B替換／A恢復，實際warning恰一次，key/request state/echo body不在log。New listener accepted socket顯式blocking，避免先前macOS nonblocking fixture問題；未改production transport或timeouts。
- MCP e2e分開驗完整traffic（含notifications）、text存在且無fake key、structuredContent與captured stderr無key。Settings GET models成功後新增同shared control的window API status斷言，仍disabled/user_disabled且檔案不變。
- Doctor及`jev-status.json` fresh headless journey通過，包含effects_list中文query no_key fallback；`jev-desktop-disabled.json`透過真正owned window/server/MCP通過Saved-only、default user_disabled與effects_list fallback。Scratch seed僅fake key，非原生Save動作。18個desktop MCP輸出/應用log檔掃描無sentinel；fixture journey.json本身含logLacks sentinel，明確不是輸出洩漏。實際user automation.json兩位置mtime未變。
- 本輪native GUI確認隔離啟動、welcome→scratch project建立，未操作真專案。但Orca keyboard/coordinate操作回window_not_focused，restore及owned-PID activate後仍無可驗focus；已停止進一步鍵盤嘗試。**CANNOT-VERIFY（本輪）**：Settings切換／草稿遮罩與關窗清空／完整en與zh-TW disclosure視覺／真Studio tab/Enter/publish互動及native responsiveness。軟體平台上的真Slint widget與worker事件測試目前通過；task3.1/3.3歷史native證據保留，沒有假稱已對本輪binary重驗。
- Queue/check behavior有occupied-slot/pre-acquisition barrier測試；沒有直接觀察Condvar停駐，不宣稱窮舉所有排程。40 scenarios與six-row example的actual passing test names及component/native界線見`scenario-coverage.md`，不拿原始目標測試名當存在證據。
- Setup failures如實保留：journey初次缺synthetic fixtures後才用本機ffmpeg建立；outer sandbox使helper ps不可用，改為僅實際GUI/MCP進sandbox且helper可做owned PID檢查。這些不是產品行為失敗。Owned Concat PID15563與34887已停止；不觸碰其他Concat或剪貼簿。
- 現binary SHA256：`3533c7632aa2b755edafc5307e454c5237c3cf3aba205f8a6a3ac66ea1464c45`。七個protected來源與task4.1 hashes仍相符；本輪只改測試/journeys/驗證紀錄，沒有新增key RPC、Secret exposure或排名/band/threshold改動。

## Task 4.3：最終範圍、verify／review收斂

- `spectra analyze jev-settings`：0 Critical/0 Warning/24例子提示；`spectra validate`通過。獨立code reviewer檢查touched_tracking resolved的63檔，無confirmed actionable Critical/Warning；33個preexisting_dirty路徑仍有hunk attribution限制。
- 初次coverage CLI 41missing，不把人工test-name mapping當完整THEN。逐斷言核對後只補17行comment，對應13 scenarios＋six-row example：最後**14annotated/27missing/0excluded**。八檔去除指定markers可還原原bytes，reviewer獨立核對，其餘55檔patches不變。27項依verify規則仍列warnings，追蹤`concat-egy.9.14`；未用錯誤annotation灌成全覆蓋。
- Annotation後重跑全部gates仍944passed/7ignored，check/build成功。新binary SHA256=`64b17621335275b5207af7eb4ed566e7c7315530f68429fd8f97a7f33ec2545a`，headless-annotated及desktop-annotated兩journeys再通過；owned GUI PID26768已停止，輸出/log再掃描無fake sentinel。先前3533…binary證據保留為前一輪，不混用identity。
- Review snapshot更新為29c8fc5b950391b2fa310161518c49aa2e135508並check-snapshot current；原5674…在comment更新後失效，不用它作final review。Task歸屬／報告更新會使snapshot失效，因此所有文件完成後再capture/check，結果存scratch scope-terminal.json與scope-terminal-check.json；再次確認63檔diff與受審版本相同，不把先前check當最終current。原code inspection與新增comment accuracy都已覆查；詳細見review-report.md、verify-report.md、coverage-results.json及verification-results.json。
- Task4.2允許明列CANNOT-VERIFY；本次native Settings限制及完整scenario proof後續保留，故**實作收斂不等於完整場景/原生UI驗收**。沒有真實provider/key、band/ranking policy改動、commit/push/archive或後繼proposal。

## 後續介面接線的已確認來源行為

- `ui/primitives/modal.slint` 的 Field 有自己的 draft／kept，且外部 value 改變時若仍有焦點不會重新 seed；清除敏感草稿不能只把外部 value 設空。需驗證保存失敗／成功／關窗及舊編輯歷史都不能恢復已清除草稿。
- `panes/mod.rs::activity` 會以 Debug 格式化一般訊息；只有 Edited 等特定種類才省略資料。因此新 SaveKey 訊息不能放入可被 Debug 印出的明文 String；需不含秘密的訊息或明確 redacted wrapper，並測試 activity／Debug 輸出。
- 草稿的複製／剪下行為須符合不進剪貼簿契約，不能假定把 password 欄位切成普通文字後仍有保護。
- UI 發送保存操作失敗（例如無法啟動背景工作）也須保持關閉權限；不能只更新勾選外觀卻讓共享控制物件保留舊允許狀態。
- 契約解讀：鎖定停用的 load 指 host 政策載入；唯讀的 saved-key presence／jev.status 失敗只回非敏感錯誤，未知不是不存在，不藉由讀取修改共享政策。晚到 presence 以 generation／sheet epoch 拒絕；明確 policy/key mutation 失敗仍鎖定停用。此解讀維持原有 key_unreadable／唯讀狀態契約，已與 Advisor 釐清，未擴充 headless 或外部 API 權限。
- 3.1 分為 owned mutation 基礎與 UI/state 接線兩個內部批次，整項仍須全部驗證才可勾選。UI state worker 第一個啟動因服務 overloaded、0 tools／0 edits 失敗，已重試，未算為進度。
- impeccable 的 product register 參考檔在本機缺失，未下載替代資源；實作仍以既有 PRODUCT.md 的適用範圍、Slint 元件及 Theme 為依據，不導入新視覺系統。

