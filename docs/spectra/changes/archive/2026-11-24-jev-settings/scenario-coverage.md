# Jev 場景驗證對照（2026-11-22）

40 scenarios + 1 six-row example：41 annotated / 0 excluded / 0 missing。標註是具名測試的組合追蹤，不等於 native E2E。完整 THEN 的組合說明放在標註旁；原生焦點、modal 捲動與 OS 輸入仍 CANNOT-VERIFY。

最新驗證：959 個不重複 Rust 測試通過、7 ignored；另15個locale測試通過。兩行子行程測試摘要不重複計數。命令、hash、保留log見 verification-results.json。

| Capability | Scenario / example | 執行測試標註位置 |
|---|---|---|
| asset-search | Replacement with the same query in flight | `src/crates/concat-api/src/search.rs:838` |
| asset-search | Budget and clear invalidate both consumers | `src/crates/concat/src/studio/shelf_search/state/worker_tests.rs:336` |
| asset-search | A ranking arrives | `src/crates/concat/src/studio/shelf_search/state/worker_tests.rs:276` |
| asset-search | Without a ranking | `src/crates/concat/src/studio/shelf_search/state/worker_tests.rs:256` |
| asset-search | Existing non-ASCII query waits for fresh intent | `src/crates/concat/src/jev_routing_tests.rs:110` |
| asset-search | Disabling removes a held ranking | `src/crates/concat/src/studio/shelf_search/state/worker_tests.rs:277` |
| asset-search | No key | `src/crates/concat-mcp/tests/e2e.rs:789` |
| asset-search | A Chinese query with Jev | `src/crates/concat-api/src/search.rs:1024` |
| asset-search | Window API cannot bypass desktop opt-in | `src/crates/concat-api/src/search.rs:756` |
| jev-client | One policy for both consumers | `src/crates/concat/src/studio/shelf_search/state/worker_tests.rs:745` |
| jev-client | Mutation failure | `src/crates/concat/src/studio/shelf_search/state/worker_tests.rs:422` |
| jev-client | Update wins the admission race | `src/crates/concat-api/src/search.rs:723` |
| jev-client | Admission wins the update race | `src/crates/concat-api/src/search.rs:839`; `src/crates/concat-host/src/jev/desktop_generation_tests.rs:96`; `src/crates/concat/src/studio/shelf_search/state/worker_tests.rs:700` |
| jev-client | Retry loses admission | `src/crates/concat-host/src/jev/desktop_generation_tests.rs:145` |
| jev-client | Rotation cannot multiply work slots | `src/crates/concat/src/studio/shelf_search/state/worker_tests.rs:626` |
| jev-client | Queue and explicit check | `src/crates/concat-host/src/jev/desktop_generation_tests.rs:168` |
| jev-mcp-tools | Nothing set up | `src/crates/concat-api/src/jev.rs:135` |
| jev-mcp-tools | A key and spend below the budget | `src/crates/concat-host/src/jev/status.rs:303` |
| jev-mcp-tools | The capability is listed | `src/crates/concat-api/src/jev.rs:206`; `src/crates/concat-mcp/tests/e2e.rs:787` |
| jev-mcp-tools | Desktop effective budget | `src/crates/concat-host/src/jev/status.rs:205` |
| jev-mcp-tools | Each reason | `src/crates/concat-host/src/jev/status.rs:318` |
| jev-mcp-tools | Each reason / states and reasons | `src/crates/concat-host/src/jev/status.rs:319` |
| jev-mcp-tools | A refused key | `src/crates/concat-host/tests/jev_logs.rs:397` |
| jev-mcp-tools | Desktop disabled reason precedes key reasons | `src/crates/concat-host/src/jev/desktop_generation_tests.rs:198` |
| jev-mcp-tools | Explicit check does not enable desktop use | `src/crates/concat/src/panes/settings/jev/check_tests.rs:27` |
| jev-mcp-tools | A headless API ignores a saved key | `src/crates/concat-api/src/jev.rs:136` |
| jev-mcp-tools | The window's API reads the saved key | `src/crates/concat-api/src/jev.rs:97` |
| jev-mcp-tools | The standalone server takes the agent's key from the environment | `src/crates/concat-mcp/tests/e2e.rs:788` |
| jev-mcp-tools | Headless ignores desktop switch | `src/crates/concat-api/src/jev.rs:137` |
| jev-settings | Upgrade with a saved key | `src/crates/concat/src/jev_routing_tests.rs:111` |
| jev-settings | Budget validation and restart | `src/crates/concat-host/src/jev/desktop.rs:666`; `src/crates/concat-host/src/jev/desktop.rs:687` |
| jev-settings | Corrupt policy is not a default allowance | `src/crates/concat-host/src/jev/desktop.rs:618` |
| jev-settings | Distinct saves and restart warning | `src/crates/concat/src/panes/settings/jev/tests.rs:303` |
| jev-settings | Replace without revealing | `src/crates/concat/src/panes/settings/jev_ui/widget_tests.rs:267` |
| jev-settings | Damaged storage | `src/crates/concat/src/panes/settings/jev_ui/widget_tests.rs:269` |
| jev-settings | Clear and close | `src/crates/concat/src/panes/settings/jev_ui/widget_tests.rs:268` |
| jev-settings | Explicit check while off | `src/crates/concat/src/panes/settings/jev_ui/widget_tests.rs:270` |
| jev-settings | No automatic transmission | `src/crates/concat/src/jev_routing_tests.rs:118` |
| jev-settings | Late check result | `src/crates/concat/src/panes/settings/jev/check_tests.rs:222`; `src/crates/concat/src/panes/settings/jev/check_tests.rs:228` |
| jev-settings | Unknown usage | `src/crates/concat/src/panes/settings/jev_ui/widget_tests.rs:271` |
| jev-settings | Disclosure in both supported test locales | `src/crates/concat/src/panes/settings/jev_ui/widget_tests.rs:272` |

## 證據邊界

- Studio 測試使用真正 startup 綁定的 Settings／Library／Editor callbacks、背景 completion bridge、400ms debounce 與 published shelf；不是原生滑鼠或 SearchField 鍵盤操作。既有查詢在每次 mutation 後仍維持 substring rows。
- 搜尋與 models check 都使用 loopback fixture；明確 check 的正控制驗證同一路徑真的能送出並更新成功文字。
- Update-wins 由 host zero-socket + API first/joined waiter 各一次 substring fallback 組成；retry 由非零 backoff 邊界控制、實際等待至少一秒、無第二次 HTTP 及同一 consumer refusal/fallback 路徑組成。沒有宣稱觀察到 OS sleep 內部。
- Admission-wins 由 host billing、API cache/waiter 隔離、GUI late-result publication guard 組成。四 GUI／四 API slots 與獨立 check slot 由多個具名測試共同覆蓋。
- Condvar queue 測試取得與 worker 相同 mutex，證明 notification 後實際釋放進入 wait，不再只是 before-slot hook。
- 14 張正式元件軟體渲染涵蓋英／繁中 Save/Clear 失敗、unknown usage、checking、success、401 failure、budget validation；已目視確認。見 evidence/rendered-settings/README.md。
- HTTP observer 限於 matching data-dir 新建 JevClient，有真 HTTP 正控制；不是通用網路監控器。
- 舊944／955測試及原生window MCP旅程為歷史紀錄，未冒稱在本輪最終binary重跑。沒有真provider／真key／OSclipboard驗證。
