## 1. 加入可獨立測試的桌面政策

- [x] 1.1 開始 apply 前確認 Owns 與前置 archive、執行 spectra drift jev-settings；維持九項同步豁免、不 fetch／rebase／commit。逐一對照四份 spec scenario 建立測試對應表於本 change 驗證記錄，無遺漏才繼續；本次不得呼叫真實 API 或讀真實 key。
- [x] 1.2 [after: 1.1] 實作「桌面共同政策與保存」的可注入控制物件與 host 專屬 jev-policy.json codec／Result 保存，滿足 Desktop settings start disabled and keep non-secret preferences、Desktop consumers share an effective policy generation；保留未注入的舊路徑。以 desktop_default_off 驗證缺檔／缺欄 false+USD1、parse/type/null/負預算損壞停用+0、保存失敗鎖住停用直到成功 Policy Save、重啟載入磁碟政策及錯誤提示；round-trip 只含 enabled/monthlyBudgetUsd。用隔離 AppDirs 驗證一般 settings.json 完全不變，headless 不讀政策檔。
- [x] 1.3 [after: 1.2] 實作「世代與送出邊界」的逐 attempt admission，滿足 Desktop generations define admission for every HTTP attempt；舊世代排隊與重試不可重新送出，已 admitted 回應仍照既有帳本計費。以 desktop_generation_admission 的 barrier／假 key／loopback 測試覆蓋更新先到、admission 先到、429 backoff 與 check 排隊；固定住各四個舊搜尋工作後反覆換 key／政策，確認名額跨世代持續占用到實際結束、不得重置或誤釋放新工作，sheet 重開也不能產生第二個未結束的 check；不改既有 transport 信任及 headless 呼叫。

## 2. 接通兩種消費者再開放設定

- [x] 2.1 [after: 1.3] 接通 window Api 的共享政策與「狀態與搜尋一致」，滿足 jev.status reports whether Jev is in use、The reason a status is disabled、The key source depends on the program that embeds the API。以 desktop_status_policy 驗證 user_disabled 優先、有效 budget、缺 key／被拒 key／未知用量的原順序，以及 headless_policy_unchanged；狀態讀取不連網或建立檔案。
- [x] 2.2 [after: 2.1] 遷移 Api::search 至世代隔離的 client／排名／等待者，滿足 catalogue.list takes a query 與 Desktop search invalidation separates old and new waiters。以 desktop_cache_invalidation 驗證停用在快取之前、替換 A/B 同 query、舊 waiter 一次 fallback、不移除新 entry、clear／budget 更新及無 query 原形狀；保留排名、問題與 shared band 測試。
- [x] 2.3 [after: 2.2] 遷移 ShelfSearch 與 Studio::search_tabs 至同一政策，滿足 The library tab never waits for Jev；mutation 使 shelf version 改變、停用即發布子字串結果，舊 completion 不發布。以 GUI 搜尋模型測試驗證既有防抖與名額、兩消費者同時失效及舊結果不能回來；加入非 ASCII 舊查詢在 toggle／replace／clear／budget mutation 後 publish、tab 切換與 Enter 均零新呼叫，只有 mutation 完成後實際編輯該 tab 查詢才有新世代意圖；所有修改階段保持建置可通過。

## 3. 可操作且不洩漏的設定

- [x] 3.1 [after: 2.3] 完成「寫入式金鑰與明確檢查」中的 Save／Clear UI 與背景序列化 mutation，滿足 Saved credentials are write-only from the settings UI。使用 SecureDraft 的永遠遮罩輸入、不可選取的草稿顯示與子樹重建，只顯示本次草稿；以 saved_key_not_in_ui、檔案權限／其他項目保留／損壞檔不覆寫測試及開關、預算保存失敗測試驗證；成功、失敗及關閉皆清草稿，未完成操作禁止衝突操作；驗證 Policy Save 只寫政策檔、Key Save／Clear 只寫 secrets.json，互不保存草稿且無跨檔提交宣稱，失敗提示說明重啟重新讀磁碟政策。
- [x] 3.2 [after: 3.1] 加入 Connection checking is an explicit background action 的單一背景檢查，僅用保存 key 與 user-action permit；以 explicit_check_while_disabled 驗證關閉仍可明確檢查、無 key 零連線、未存草稿禁用、失敗碼在地化、無用量寫入、關窗／換 key 後忽略結果；loopback 確認只有 GET /v1/models，絕無專案 payload。
- [x] 3.3 [after: 3.2] 完成「用量說明與在地化」，滿足 Usage and disclosure are honest and localized；呈現固定模型、UTC 月份、帳本未知／估計／非硬上限及資料揭露，依 TRANSLATING.md 補 en.json、src/crates/concat/locales/zh-TW.json。以 python3 scripts/locales.py 及 python3 scripts/locales.py --check 驗證新 key、參數佔位符與無 raw key，並在隔離 GUI 以英／繁中逐一檢視。

## 4. 收斂與驗證

- [x] 4.1 [after: 3.3] 移除桌面消費者舊的各自預設設定接線，但保留 headless 舊路徑；以兩消費者端到端 fake-key／loopback 測試確認 policy 保存、key 替換、clear、重試與同 query 的結果一致，並審查無新增公開 key RPC、無 Secret 暴露與無 question／picks／rule／thresholds 修改。
- [x] 4.2 [after: 4.1] 執行隔離目錄的相關 host／api／GUI／MCP 測試及 verify-concat Jev 狀態 journey，補假 key 不出現在 text／structuredContent／logs 的斷言；記錄每份 spec scenario 的實際測試結果。實機檢查不阻塞 UI、草稿遮罩與關窗清空、停用後兩入口 fallback；做不到的項目明列 CANNOT-VERIFY，不啟動真實 Jev。
- [x] 4.3 [after: 4.2] 執行 spectra analyze jev-settings 與 spectra validate jev-settings，記錄剩餘警告與驗證限制，確認只含有限 Owns 的變更；完成 verify／review 後才另依授權走 archive，不在本 tasks 內提出 jev-band-rules。
