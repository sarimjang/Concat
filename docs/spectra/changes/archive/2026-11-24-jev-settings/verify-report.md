# Jev 驗證報告（2026-11-22 follow-up）

軟體／整合場景的追蹤缺口已補齊；**原生 Settings 驗收仍受焦點限制阻擋，不能宣稱完整 native E2E 通過**。計畫維持 12/12；`concat-egy.9.3`、`concat-egy.9.14` 都保持 in_progress。

## 本輪結果

| 項目 | 結果 |
|---|---|
| Rust 回歸 | 959 個不重複測試通過、0 failed、7 ignored |
| 明細 | related 882 + MCP unit 76 + MCP status e2e 1；排除兩行重複子行程摘要 |
| app check / build | 通過 |
| locale | 15 tests 通過；0 missing / 0 stale，既有英文 fallback 保留 |
| 規格追蹤 | 40 scenarios + 1 six-row example：41 annotated、0 excluded、0 missing |
| analyze / validate | 0 Critical / Warning；保留24項具體例子建議；validate valid |
| 原生 Settings | 部分人工觀察（見下方 2026-11-23 增補）；其餘未驗／automation focus 仍受限 |

執行命令、來源／binary／log／圖片 hash 見 `verification-results.json`；完整 log 保存於 `evidence/gates/`。`scenario-coverage.md` 逐項連到標註；標註旁保留跨測試組合說明，沒有把單一測試名稱當成全部 THEN 證明。

## 2026-11-23 追加原生人工觀察（部分觀察、其餘使用者停止）

證據已自 `/private/tmp/concat-jev-native-udr9ezo3/` 複製保存於 `evidence/native-observed/`（含 `launch.json`、`app.log`、`focus-panel.json` 與 5 張實機截圖／對應 AX tree JSON）。先前開啟的隔離測試視窗（PID `63408`）已核對執行檔路徑後以 `SIGTERM` 乾淨關閉。

- **已實際觀察**：
  - 英文初始頁：AI 權限關閉、預算 USD 1、無已存金鑰（`native-ai-search-top.png`、`ai-search-focused.json`）。
  - 英文與繁中用量／隱私區可捲動、文字可讀且未見裁切，月份、零用量與有效預算可見（`native-ai-search-bottom-en.png`、`native-ai-search-bottom-zh.png`）。
  - 未存金鑰時按 Test connection，顯示先儲存 API key 的提示（`native-no-key-check-en.png`）。
  - 繁中輸入負預算並保存，顯示有限且非負的驗證訊息，生效預算仍維持 1（`native-invalid-budget-result-zh.png`）。
- **未驗／限制維持**：
  - 使用者要求停止後續瑣碎手動檢查，因此「恢復預算、假金鑰草稿／儲存／清除」與真 provider 連線均**未執行、不可計為通過**。
  - automation focus 座標操作仍回 `window_not_focused`（見 `focus-panel.json`），synthetic scroll 無效。
  - `concat-egy.9.3`、`concat-egy.9.14` 維持 `in_progress`，不宣稱完整 native E2E 通過、不 archive。

## 要求與證據

| 要求 | 實作位置（src/crates） | 當前證據 |
|---|---|---|
| 預設關閉、獨立設定保存 | concat-host/jev/desktop.rs | valid saved-key upgrade、policy roundtrip/failure/restart；真 App startup Settings 投影仍 off |
| 金鑰只寫不回讀至 UI | concat/settings/jev.rs、jev_ui、JevSettings | 實際 software input/reset/reveal、private storage、Save/Clear 失敗；不使用 OS clipboard |
| 明確背景連線檢查 | settings/jev/check.rs、Adapter.check | GET models/no body/no ledger、held HTTP UI heartbeat、獨立 close/rotation stale rejection；真 App callback→worker→UI bridge→成功文字且仍 off |
| 用量與雙語揭露 | host/jev/usage.rs、Adapter、locales | readonly unknown usage、正控制 HTTP observer、14張正式元件英／繁中畫面已檢視 |
| 共同政策世代 | DesktopControl、API、GUI worker | 兩 consumer 真實 budget/clear/rotation，失敗 latch，明確 opt-in |
| 每次 HTTP admission | host/jev/mod.rs | zero-socket 更新先到；billing + cache/publication 排除；非零 retry 邊界；實際 Condvar wait；4 GUI +4 API 與獨立 check 名額 |
| 狀態、原因、來源 | API jev/status、MCP | literal six-row example、拒絕金鑰單次 warning/redaction、Saved/Environment 與 headless 行為隔離 |
| 非阻塞搜尋與失效 | Studio shelf_search、API search | 真 startup 綁定 callbacks、400ms debounce、worker→UI bridge、published Pixelate；每次 mutation 後舊查詢維持 substring baseline |
| waiter 隔離 | API generation cache | first/joined callback 各一次 substring fallback、old/new cache 不互相移除、actual positive controls |

## 不可擴張的結論

- 41/41 是具名證據的追蹤完成，不是所有平台／排程已窮舉。原生 modal 尺寸、捲動、頁籤點擊、focus、OS 鍵盤仍未驗。
- retry 在選定一秒 backoff 後、sleep 前改世代；檢查實際 sleep 路徑及至少一秒經過，不宣稱觀察到 OS sleep 內部。
- row-ID preservation 與 `actual_unranked_shelves_equal_substring_rows_without_http` 組合證明 fallback；不是只把初始畫面當獨立 oracle。
- HTTP observer 僅觀察 matching data-dir 的新建 JevClient；不是所有網路流量的通用 detector。App 搜尋與 check 另有同一路徑正控制。
- 14張圖為正式元件 software rendering；預算錯誤圖驗證訊息，不是鍵盤輸入 NaN 的端到端流程。
- 舊 headless／owned-window journeys 保存為歷史紀錄，沒有冒稱在最終 binary 重跑；本輪另有真正 MCP status e2e。
- 沒有呼叫真 provider、讀真 key 或 OS clipboard；沒有 archive、commit、push。

## Scope 與交接

捕獲65個 implementation paths，34個 `preexisting_dirty` 歸屬限制保留，不認領整個 dirty tree。舊63檔獨立 review 是歷史基線；本輪 reviewer `c5bc90d4-6a05-459` 聚焦新增測試、hook、證據組合並複核修補，未找到阻擋性 false-positive／isolation 問題。它未執行測試或看圖片；執行與14張圖片由主代理核對。

Task 4.3 僅為補登 follow-up 檔案暫時重開後經 CLI done，原 baseline 未重設，計畫內容未改。最後文件完成後重新 scope/check-snapshot，結果路徑見 `verification-results.json`；不重用歷史 snapshot。

剩餘驗收動作：在可安全聚焦的 owned isolated 原生視窗完成 Settings 操作／版面檢查，或由使用者明示接受此限制。處置前不關閉主 issue、不 archive。

## 2026-11-24 收尾決議與最終離線回歸

- **使用者決議（`1a`）**：明確核可接受既有已驗範圍（41/41 軟體／整合場景追蹤、`python3 scripts/locales.py check` 通過、14 張英／繁中正式元件軟體渲染圖、4 項原生視窗有限觀察）進行歸檔與結案；保留既有限制紀錄（使用者停止之後續假金鑰草稿／儲存／清除手動檢查未執行、automation `window_not_focused` 限制未解、未呼叫真實 provider API），不宣稱完整 native E2E 通過。
- **最終 4-crate 離線回歸（2026-11-24，隔離 `HOME`/`TMPDIR`、loopback-only、`--offline --locked`）**：共 **976 個頂層不重複測試通過、0 failed、7 ignored**（`concat` 378 lib + 6 bin，`concat-api` `--features concat-api/schema` 137 lib + 2 `mask_track_e2e` / 2 ignored，`concat-host` 337 lib + 2 `analysis_handoff` + 18 `export` + 6 `jev_logs` + 1 `stabilize` + 2 doc-tests / 5 ignored，`concat-mcp` 80 lib + 7 `e2e`；依原規則排除 2 行 `jev_routing_tests` nested child 摘要）。
