# Verification: project-ownership-handoff

## 視窗接手 human-verify（tasks 5.4 (b)、2.4）

- 日期：2026-11-11
- Build：branch `change/project-ownership-handoff` @ `e23f5e90`，`cargo build --profile quick -p concat`
- 環境：暫存 HOME（不接觸 user 的真實專案與 app data）；視窗 Remote API 開在 `127.0.0.1:7431`；測試專案都在暫存 HOME 的 `work/` 下
- 操作者：user 手動點擊；Claude 以 JSON-RPC 驅動 API、讀視窗 log

| 步驟 | 預期 | 觀察 | 結果 |
| --- | --- | --- | --- |
| API `project.create`「Takeover Test」+ `media.import a.mp4`，不儲存 | 磁碟上的 `concat.json` 沒有 a.mp4 | `a.mp4 in saved concat.json: False` | 通過 |
| 視窗「開啟專案」選 Takeover Test | 出現接手對話框，顯示遠端 API 與開始時間 | user 確認正常 | 通過 |
| 按「接手」 | 視窗開啟專案，素材區有 a.mp4 | user 確認正常；log `project: opening …/Takeover Test` | 通過 |
| 接手後 API `project.get` | API 回未開啟，未儲存的匯入已寫入磁碟 | `notOpen`；`a.mp4 in saved concat.json: True` | 通過 |
| 開著 Takeover Test 時開啟「Newer」（`version: 999`，專案資訊可讀、`Session::open` 拒絕） | 底部錯誤訊息，Takeover Test 仍在畫面上 | user 確認正確；log 02:55:18 opening Takeover Test → 02:55:27 opening Newer，之後沒有 `closing Takeover Test` | 通過 |

註：最初用的「Broken」（`concat.json` 不是 JSON）在 `projects::open` 讀專案資訊時就失敗，沒有走到 2.4 修正的程式路徑，因此改用「Newer」重測。

## 未以人工重現的項目

- 2.5 連續接手兩個專案時只開啟最後一個：需要兩個接手回覆在同一 project epoch 內交錯抵達，人工無法穩定觸發。以讀碼確認：`take_over_project` 每次遞增 `Studio.takeover` 並把號碼帶進回呼，`finish_project_takeover` 遇到不是最新號碼的回覆直接 return。

## 自動化測試（tasks 5.4 (a)）

- 跨行程快取競爭：`concat-host` `analysis_lock` 跨行程 mask 測試與 `another_process_publishes_motion_before_the_waiter_rereads_it`
- 同行程雙 registry：`concat-host/tests/analysis_handoff.rs`（commit `48808fd9`）
- 結果：`cargo test -p concat-host -p concat-vision` 全數通過（2026-11-11）

## 完整檢查（tasks 5.5）

待重跑後填入。
