## 1. 占用資訊與 claim 安全

- [x] 1.1 實作 `Holders and refusals`、`OpenProjects::claim`、`Cross-process lock file`、`Lock owner parsing`，並落實設計決策「占用資訊用一個可序列化 owner 形狀傳到底」：lock owner 與同行程 claim 都帶可選開始時間，格式損壞仍可讀，其餘拒絕形狀一致。驗證：`concat-host` lock parser 與 `concat-api` claim/refusal 測試涵蓋 pid、role、開始時間、唯讀 claim 與 unsafe owner-write refusal。
- [x] 1.2 更新 formal project-lock 模型與 reviewed-code hash，納入 owner metadata 與 unsafe refusal 狀態。驗證：實作與模型共同審查後，`.claude/skills/formal-verify-project-lock/run.sh` 通過。[after: 1.1]

## 2. 安全的視窗接手

- [x] 2.1 實作 `Opening a target does not discard the current project on failure` 與修改後的 `Window opens a project`，落實「先取得目標，再釋放目前專案」：目標先 claim；目前專案儲存或目標 session 建立失敗時只釋放目標 claim，保留目前 session。驗證：單元／整合測試涵蓋目標被占用、目前專案儲存失敗與目標 session 開啟失敗。
- [x] 2.2 實作 `Window takeover of an embedded API session` 與「只允許接手同一行程的 API holder」：顯示 API owner／開始時間，確認後在 worker 經 `Hub` 呼叫 `project.close{save:true}`，回 UI 時驗 request token，再由視窗 claim/open。驗證：可控制 Hub 的測試證明 API 編輯已保存、API 變 not-open、過時 callback 無作用，save/close error 仍保留 API claim。[after: 1.1, 2.1]
- [x] 2.3 新增本地化的 holder、時間、接手與錯誤文字，Recent/Open UI 對另一行程只顯示資訊、不顯示接手動作。驗證：locale completeness 加 window-mode journey／人工截圖確認同一行程與另一行程兩種對話框。[after: 2.2]
- [x] 2.4 補正 2.1（2026-11-11 review 發現）：`Studio::open_project` 先以 `Session::open_info` 載入目標，成功後才儲存並釋放目前專案；目標載入失敗時 `TargetClaim` 隨 early return 釋放，目前 session 保持開啟。驗證：`cargo test -p concat` 通過，並在 5.4 的人工確認中開啟一個 `concat.json` 損壞的目標專案，畫面上的目前專案仍在。[after: 2.1]
- [x] 2.5 補正 2.2（2026-11-11 review 發現）：每次接手遞增 `Studio.takeover` 並把該號碼帶進 worker 回呼；`finish_project_takeover` 遇到不是最新號碼的回覆只記 log、不開啟專案。連續接手 B、C 時，最後開啟的是 C。驗證：`cargo test -p concat` 通過；兩個回覆交錯抵達的競態無法以人工穩定重現，改以讀碼確認並記錄於 `verification.md`。[after: 2.2]
- [x] 2.6 補正 2.3（2026-11-11 verify 發現）：另一行程占用時，視窗訊息 `studio.projectOpenElsewhere` 顯示 pid（{0}）、占用者角色（{1}，新 key `studio.projectHolderOther` 用於角色不明）與可讀開始時間（{2}，`when_phrase`），26 個 locale 同步更新；API 的 `Refusal` 文字以「held for N minutes」取代原始 epoch 毫秒；英文接手訊息改為 "{0} opened this project {1}."。驗證：`concat-api` 測試 `refusal_text_tests`（`a_hold_reads_as_a_duration_not_a_timestamp`、`another_process_refusal_names_its_role_process_and_hold`）與 locale completeness 測試通過。[after: 2.3]

## 3. 跨 registry 分析 lease

- [x] 3.1 實作 `Analysis cache writer lease` 與設計決策「Cache lease 同時處理同行程與跨行程 writer」：每個 canonical cache key 有 process-global queue 與持久 `.analysis.lock` OS lease；等待可取消，lock file 不靠刪除維持正確性。驗證：同行程與 child-process 測試證明同 key 只有一個 holder、不同 key 可並行、取消可退出、crash 會釋放 OS lock。
- [x] 3.2 cutout 在 model selection／missing 重算前、stabilize 在 missing 重算前取得 lease；取得後重新 open store，讓等待者跳過已完成工作。驗證：兩份 `Cutouts` 與兩份 `Stabilizers` registry 同時請求相同 key，第二份不重做已完成分析。[after: 3.1]

## 4. Atomic cache publication

- [x] 4.1 實作 `Analysis cache publication is atomic` 與修改後的 `Mask cache layout`，落實「正式 cache 檔以同目錄唯一暫存檔 atomic publish」：mask/model 以 writer-unique partial + rename 發布，成功後才更新 `times` 與 memory cache，讀者／missing scan 忽略 partial。驗證：barrier 測試在 partial write 中讀取、writer 中止後沒有正式 mask、下一 writer 可完成。[after: 3.1]
- [x] 4.2 實作修改後的 `Camera stabilization tracking`：motion 使用 writer-unique partial；lease 內重讀最新正式 store 再 merge，避免 disjoint writer 遺失 covered range。驗證：並行 disjoint ranges 與 interrupted writer 測試產出可解析、包含全部完成範圍的 motion，且沒有共用 partial path。[after: 3.1]
- [x] 4.3 新增 best-effort stale partial cleanup；不得刪除 live/new writer partial，正確性不依賴清理成功。驗證：時間／owner fixtures 保留 live/new partial、移除 stale partial、正式檔不變。[after: 4.1, 4.2]
- [x] 4.4 補正 4.3（2026-11-11 verify 發現實作與文字不同）：清理規則改為「取得 analysis lease 後，立即刪除該 cache 目錄頂層所有 `.part-*`」，不做時間／owner 判斷。理由：只有持 lease 的 writer 會在此目錄寫 partial，所以取得 lease 時看到的 partial 必然來自已中止的 writer；筆刷資料寫在 `strokes/` 子目錄，清理不會碰到。design.md 已同步。驗證：`concat-host` 的 `analysis_lock` 測試與 `concat-vision` 的 `partial_cache_files_are_not_masks_or_models` 通過。[after: 4.3]

## 5. 雙 registry／雙行程驗證與收尾

- [x] 5.1 落實「測試以兩份 registry 與兩個 process 驗證，不只測 helper」：重現 API export pre-analysis → project release → window reopen/auto-analysis，斷言 mask 全部可解碼、motion ranges 完整且無 silent fallback。驗證：deterministic integration test 在 baseline 失敗、在 lease/publication protocol 通過。[after: 2.2, 3.2, 4.1, 4.2]
- [x] 5.2 新增雙行程 cache contention journey 與 takeover window journey，在正式 RPC/UI surface 驗 OS lock、holder 資訊與 saved-edit handoff；所有 evidence root 與專案複本只在 scratch。[after: 2.3, 5.1]
- [ ] 5.3 跑 workspace tests、project-lock formal check、golden S1–S7、既有 export/project ownership/cutout/stabilize journeys、Spectra validate/analyze，並確認使用者專案與真實 app data mtime 未變。[after: 1.2, 5.2]
- [x] 5.4 以替代方式完成 5.2（取代原 journey 做法，見下方變更說明）：(a) 跨行程快取競爭由 cargo 測試證明——`concat-host` `analysis_lock` 的跨行程 mask 測試與 `another_process_publishes_motion_before_the_waiter_rereads_it`；(b) 視窗接手由下方 human-verify checkpoint 證明，結果寫入本 change 的 `verification.md`。驗證：(a) 測試通過，(b) `verification.md` 記錄 user 的確認結果；兩者完成後勾選 5.2 與本項。[after: 2.4, 2.5, 2.6, 5.1]
- [ ] 5.5 重跑 5.3 的全部檢查，把結果摘要（指令、通過數、失敗數、日期）寫入 `verification.md`；原始證據只留在 scratch。驗證：`verification.md` 含每項檢查的結果；全部通過後勾選 5.3 與本項。[after: 4.4, 5.4]

## checkpoint human-verify: 視窗接手內嵌 API 的專案

**context:**
- 以暫存 HOME 啟動 checkout 的視窗版 Concat，開啟 Remote API；由 API 開啟一個暫存專案並做一筆未儲存的編輯。
- 在視窗的「最近的專案」點這個專案，應出現接手對話框，顯示「遠端 API」與開始時間；按「接手」後，視窗開啟專案且看得到 API 那筆編輯，API 再操作此專案時回報未開啟。
- 另以一個 `concat.json` 損壞的專案確認 2.4：開啟失敗時目前專案仍在畫面上。
- 不使用 user 的真實專案與真實 app data。

**action:** user 回報結果後，把日期、build commit、每一步的觀察寫入 `verification.md`，再勾選 5.4。

## 變更說明（2026-11-11）

- 5.1 由 commit `48808fd9` 補齊：`concat-host/tests/analysis_handoff.rs` 以兩份真實 `Cutouts`／`Stabilizers` 重現「API 分析中 → 釋放 → 視窗自動分析」，視窗等待後只補缺少的部分；此測試抓到 `Tripwire::tripped` 把同行程、持 lease 中的分析誤判為 crash，已改為 lease 由本行程持有時不算 crash（`analysis_lock::held_here`）。另新增 motion 跨行程測試與 `concat-vision` `a_reader_never_sees_a_mask_being_written`。
- 5.2 取消勾選：branch 上沒有它要求的兩個 journey；`verify-concat` 一次只能驅動一個 headless engine、不能操作視窗。經 user 同意（2026-11-11）改由 5.4 完成。
- 5.3 取消勾選：上一輪的執行結果沒有留下紀錄（證據放在已被系統清除的 `/private/tmp`），由 5.5 重跑並留摘要。
- 2.4、2.5、2.6、4.4 是對已完成任務的補正，原任務的勾選與文字保留不變。
