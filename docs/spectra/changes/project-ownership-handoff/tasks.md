## 1. 占用資訊與 claim 安全

- [x] 1.1 實作 `Holders and refusals`、`OpenProjects::claim`、`Cross-process lock file`、`Lock owner parsing`，並落實設計決策「占用資訊用一個可序列化 owner 形狀傳到底」：lock owner 與同行程 claim 都帶可選開始時間，格式損壞仍可讀，其餘拒絕形狀一致。驗證：`concat-host` lock parser 與 `concat-api` claim/refusal 測試涵蓋 pid、role、開始時間、唯讀 claim 與 unsafe owner-write refusal。
- [x] 1.2 更新 formal project-lock 模型與 reviewed-code hash，納入 owner metadata 與 unsafe refusal 狀態。驗證：實作與模型共同審查後，`.claude/skills/formal-verify-project-lock/run.sh` 通過。[after: 1.1]

## 2. 安全的視窗接手

- [ ] 2.1 實作 `Opening a target does not discard the current project on failure` 與修改後的 `Window opens a project`，落實「先取得目標，再釋放目前專案」：目標先 claim；目前專案儲存或目標 session 建立失敗時只釋放目標 claim，保留目前 session。驗證：單元／整合測試涵蓋目標被占用、目前專案儲存失敗與目標 session 開啟失敗。
- [ ] 2.2 實作 `Window takeover of an embedded API session` 與「只允許接手同一行程的 API holder」：顯示 API owner／開始時間，確認後在 worker 經 `Hub` 呼叫 `project.close{save:true}`，回 UI 時驗 request token，再由視窗 claim/open。驗證：可控制 Hub 的測試證明 API 編輯已保存、API 變 not-open、過時 callback 無作用，save/close error 仍保留 API claim。[after: 1.1, 2.1]
- [ ] 2.3 新增本地化的 holder、時間、接手與錯誤文字，Recent/Open UI 對另一行程只顯示資訊、不顯示接手動作。驗證：locale completeness 加 window-mode journey／人工截圖確認同一行程與另一行程兩種對話框。[after: 2.2]

## 3. 跨 registry 分析 lease

- [ ] 3.1 實作 `Analysis cache writer lease` 與設計決策「Cache lease 同時處理同行程與跨行程 writer」：每個 canonical cache key 有 process-global queue 與持久 `.analysis.lock` OS lease；等待可取消，lock file 不靠刪除維持正確性。驗證：同行程與 child-process 測試證明同 key 只有一個 holder、不同 key 可並行、取消可退出、crash 會釋放 OS lock。
- [ ] 3.2 cutout 在 model selection／missing 重算前、stabilize 在 missing 重算前取得 lease；取得後重新 open store，讓等待者跳過已完成工作。驗證：兩份 `Cutouts` 與兩份 `Stabilizers` registry 同時請求相同 key，第二份不重做已完成分析。[after: 3.1]

## 4. Atomic cache publication

- [ ] 4.1 實作 `Analysis cache publication is atomic` 與修改後的 `Mask cache layout`，落實「正式 cache 檔以同目錄唯一暫存檔 atomic publish」：mask/model 以 writer-unique partial + rename 發布，成功後才更新 `times` 與 memory cache，讀者／missing scan 忽略 partial。驗證：barrier 測試在 partial write 中讀取、writer 中止後沒有正式 mask、下一 writer 可完成。[after: 3.1]
- [ ] 4.2 實作修改後的 `Camera stabilization tracking`：motion 使用 writer-unique partial；lease 內重讀最新正式 store 再 merge，避免 disjoint writer 遺失 covered range。驗證：並行 disjoint ranges 與 interrupted writer 測試產出可解析、包含全部完成範圍的 motion，且沒有共用 partial path。[after: 3.1]
- [ ] 4.3 新增 best-effort stale partial cleanup；不得刪除 live/new writer partial，正確性不依賴清理成功。驗證：時間／owner fixtures 保留 live/new partial、移除 stale partial、正式檔不變。[after: 4.1, 4.2]

## 5. 雙 registry／雙行程驗證與收尾

- [ ] 5.1 落實「測試以兩份 registry 與兩個 process 驗證，不只測 helper」：重現 API export pre-analysis → project release → window reopen/auto-analysis，斷言 mask 全部可解碼、motion ranges 完整且無 silent fallback。驗證：deterministic integration test 在 baseline 失敗、在 lease/publication protocol 通過。[after: 2.2, 3.2, 4.1, 4.2]
- [ ] 5.2 新增雙行程 cache contention journey 與 takeover window journey，在正式 RPC/UI surface 驗 OS lock、holder 資訊與 saved-edit handoff；所有 evidence root 與專案複本只在 scratch。[after: 2.3, 5.1]
- [ ] 5.3 跑 workspace tests、project-lock formal check、golden S1–S7、既有 export/project ownership/cutout/stabilize journeys、Spectra validate/analyze，並確認使用者專案與真實 app data mtime 未變。[after: 1.2, 5.2]
