## Context

D-11 已核可，前置已歸檔；本輪沿用九項工作的上游同步豁免。重新讀取的現況：src/crates/concat-api/src/jev.rs 的 Api::jev_status 使用 JevConfig::default；src/crates/concat-api/src/search.rs 的 Api::search 先讀排名快取，jev_client 留住第一個 client；src/crates/concat/src/studio/shelf_search.rs 的 Studio::jev_client 同樣保留 client。src/crates/concat-host/src/jev/mod.rs 的 JevClient::call 在背景執行同步 HTTP 並自行重試。這些入口必須一起接到桌面政策，不能只加表單。

父層人工 review 修正（非先前 CLI validation 失敗）：另明訂跨世代搜尋／檢查名額不得重置，並以實際 checkbox／CLI 核對共 12 項任務。確認 i18n.rs 註冊 zh-TW；Preferences::save 寫整份 settings.json、回傳 ()、忽略錯誤且使用 PID 暫存檔，因此不可加入背景 Jev 寫入與它競爭。本設計改用 host 專屬政策檔，並明定 mutation 後必須有新的 GUI 搜尋意圖，不能因 publish 自動重送。

## Goals / Non-Goals

**Goals:** 單一預設關閉開關控制 GUI 與視窗 API；安全替換／清除金鑰；設定後下一筆搜尋與狀態一致；離線及舊世代回覆安全退回；明確檢查不阻塞 UI。

**Non-Goals:** 模型選擇、已存明文讀回、公開設定 RPC、headless 政策改動、proxy、問題／排名／jevBand／門檻修改、真實 API 校準。沒有視覺設計來源；沿用現有 Settings 元件，不新增外觀系統。

## Decisions

### 桌面共同政策與保存

在 concat-host 的 jev 模組新增桌面專用共享控制物件，持有 enabled、monthly_budget_usd、generation；視窗建立時注入 GUI 搜尋與 window Api。既有未注入路徑保持 headless 行為，不以 KeySource::Saved 隱含新政策。host 擁有獨立 AppDirs.config/jev-policy.json，明確 JSON 形狀為 {"enabled":false,"monthlyBudgetUsd":1.0}，只含這兩個非秘密欄位。不得使用 Preferences::save、salvage 或寫入 settings.json；不重構一般偏好。檔案不存在或有效 JSON object 缺少欄位時，該欄預設 enabled=false、monthlyBudgetUsd=1.0；完整檔或欄位的解析／型別錯誤、非有限或負預算、讀取錯誤均回報非秘密錯誤，整份有效政策停用且預算為 0，不能退回 USD1。null 是型別錯誤而非缺值；額外欄位拒絕，避免秘密被順帶保存。預算輸入接受有限且非負 f64，0 表示耗用請求全擋；無效輸入拒絕、不保存。桌面 host 啟動只載入一次並注入共享控制物件，headless 不讀該檔。模型僅顯示 jev-1.14.0。

Policy Save 與 Key Save／Clear 是各自獨立、由同一背景佇列序列化的操作。Policy Save 只寫 jev-policy.json；Key Save／Clear 只經既有 secrets 操作寫 secrets.json，不順帶保存政策草稿。政策 codec 回傳 Result，使用專屬唯一暫存檔再 rename，所有錯誤回報 UI；與一般 settings.json 無共用 staging。不存在跨兩檔的原子提交承諾；每次操作各自顯示成功或失敗。開始操作先關閉 admission、增加世代並撤銷所有 GUI 搜尋意圖；期間 status 使用 user_disabled。Policy Save 成功發布該政策；Key Save／Clear 成功保留最後成功載入／保存的政策，僅更新金鑰世代。政策載入或已接受的 policy/key mutation 失敗均鎖住本行程停用，須一次成功的明確 Policy Save 才解除；唯讀 saved-key presence／status 錯誤只顯示未知與非秘密錯誤，不修改共享政策或世代；單獨 key 操作或連線檢查不能解除。錯誤不宣稱保存成功；重啟重新載入磁碟政策，提示清楚說明本行程的暫時停用未保存、重啟可能依最後已存 enabled 再啟用；若磁碟仍損壞則依 codec 停用，不默認 USD1。不把 key 放進任一非秘密設定檔。

### 世代與送出邊界

每次政策保存、金鑰替換／清除使 generation 遞增；快取 client 與 ranking 皆帶 generation，取用前比對。更新後舊項不可讀，不必等舊 worker 結束；通知 GUI 增加 ShelfStamp 所讀版本並發布子字串結果。API 等待者只完成一次，舊世代以 fallback/busy 完成；若目前停用則 user_disabled。舊 worker 完成不得移除新世代同查詢的等待者或快取。

每個 HTTP attempt（含排隊後與重試醒來後）在共享控制物件的短鎖中檢查世代及 enabled，並標記 admitted；這個不可分割的檢查／標記就是送出邊界。設定更新與此邊界由同一把短鎖排序。先更新的世代令舊 attempt 不送出；先 admitted 的 attempt 視為已進行，即使實際 socket write 稍後才發生也可完成。鎖不涵蓋 DNS、HTTP、睡眠或磁碟寫入；不承諾撤回已 admitted 請求。其回覆仍記錄既有帳本費用，但不進 UI、搜尋回覆或新世代快取；後續 retry 必須重新 admission，不能沿用舊許可。用可控 barrier 測試兩種競爭順序，不靠 sleep 推測。

GUI 與 API 原有各四個搜尋工作名額由跨 generation 存活的各自 limiter 管理，不隨 client 重建或 cache 清除重設。已完成 waiter 的舊工作若仍在 HTTP／backoff，仍占自己的名額，到實際工作結束才釋放一次；舊 completion 不得釋放新工作的名額。設定連線檢查另受 host 持有的一個工作名額限制，跨 sheet 關閉／重開與 generation 保留到工作實際結束。此處不更改 headless 名額。以 barrier 固定住四個舊工作、反覆換 key／政策並送新查詢，斷言每個搜尋消費者峰值不超過四個；釋放後新世代才能使用名額。

GUI 每個 tab 的搜尋意圖綁定 generation；mutation 開始即取消防抖計時器並撤銷所有 tab 的意圖，包括 mutation 期間的編輯。完成後既有文字仍顯示子字串結果，publish、cache invalidation、tab 切換、關閉設定皆不產生新意圖。僅使用者在該 tab 搜尋框實際編輯查詢文字，且發生於 mutation 完成後，才授予新世代意圖並走既有 400ms 防抖；切回有舊文字的 tab 或按 Enter 不算新意圖。背景 search_tabs 只能處理有當前世代意圖的 tab。window API 每個新的明確 query 呼叫本身即為意圖，不受 GUI 文字編輯要求影響。

### 寫入式金鑰與明確檢查

**Supersedes**: jev-settings / 寫入式金鑰與明確檢查（原 Field.secret 復用方案）。使用者於本輪明確同意改用 SecureDraft，因既有 Field 在焦點內不重新 seed，單純清外部 value 無法保證清除草稿／Undo 歷史；不改一般 Field 或新增外觀系統。同時確認上述「載入失敗」指政策載入，而非唯讀金鑰存在狀態查詢。

沿用 Secret::new、save_jev_key、forget_jev_key 與私有 0600 寫入；不擴充 Secret::expose。Settings 使用專用 SecureDraft：可編輯 TextInput 永遠維持 password，眼睛另以不可選取 Text 顯示本次草稿，透過移除／重建輸入子樹清除編輯歷史；已存 key 僅顯示存在狀態。成功保存／清除及關閉 sheet 清空草稿與顯示旗標；失敗清空草稿並保留非秘密錯誤。草稿不進 log、序列化、通知、剪貼簿或 API。保留其他秘密項目及損壞檔案拒絕覆寫的契約。

只有按下測試連線才啟動背景 JevClient::check，使用當下已保存的 key；有未保存草稿時停用測試按鈕並提示先保存或丟棄。停用開關不擋此明確操作，檢查是獨立的 user-action permit，同樣綁 generation；不用 search enable permit。只 GET /v1/models、不送素材或問題、不計帳；成功僅表示連線與 key 被接受，不表示推論成功。一次只允許一個檢查；關閉 sheet 不阻塞等待，忽略晚到結果；政策更動作廢檢查，已 admitted 的邊界同上。錯誤依穩定原因碼在地化，不直接顯示 server body。

### 狀態與搜尋一致

視窗 jev.status 使用有效政策及 budget，停用優先回 disabled/user_disabled，keySource=saved，model 固定；usage 仍依可讀帳本提供。啟用時沿用 key_unreadable、no_key、key_rejected、budget_unknown、budget_exceeded 的既有順序。狀態仍不連網、不寫檔；檢查成功不自動開啟開關。

帶 query 的有效桌面搜尋先過政策再讀快取；停用回原子字串結果與 fallback/user_disabled（不假裝 no_key）。沒有 query 的 catalogue.list 與未知 kind 的既有驗證不變。啟用後保留夠多命中、不含候選等既有 fallback，保留 400ms 防抖、各四個搜尋名額與短逾時。未啟用的 headless 不受桌面偏好影響；search::request、picks、rule、thresholds 不改。

### 用量說明與在地化

顯示 UTC 月份、input tokens、既有固定單價換算的 USD 估計與本機預算；明說非供應商帳單、不是嚴格硬上限，進行中請求可能超出額度。帳本不可讀顯示未知而非 0；保留耗用前可附加檢查及失敗退回。揭露搜尋會送查詢、分頁與公開目錄說明，不送專案素材；連線檢查僅送認證標頭。

依 TRANSLATING.md，所有 UI 字串使用 dotted lowerCamelCase key（例如 settings.jevEnabled），由 I18n.t 或 t/tf 讀取；en.json 為完整清單，src/crates/concat/locales/zh-TW.json 提供繁中，其他既有語系允許既有英文 fallback。不新增語系或 README。執行 python3 scripts/locales.py 及其 --check，既有缺漏另列不得誤算本次。

## Implementation Contract

介面是 host 內部共享桌面控制物件與 embedder 注入，不新增 RPC。外部僅新增 desktop status disabled/user_disabled 與搜尋 fallback/user_disabled；舊世代但仍啟用的搜尋使用既有 busy。generation 不進專案或公開 judgement。Secret 的可見 ASCII／長度檢查不變，transport 的 shipped roots、無 proxy、無 redirect、loopback-only 測試端點不變。

驗收以四份 spec 的每個 scenario 對應測試；測試識別包含 desktop_default_off、desktop_generation_admission、desktop_cache_invalidation、saved_key_not_in_ui、explicit_check_while_disabled、desktop_status_policy、headless_policy_unchanged。全用假 key、隔離 AppDirs 與 loopback；禁止讀真實 HOME 的 secrets、呼叫真實 TypeSafe。GUI 驗證開關、草稿清空、非同步 busy/error、清除後 fallback。未能實機驗證時記錄 CANNOT-VERIFY，不宣稱通過。

任務粒度以每批 30–60 分鐘為規劃估計（非實測），由 apply 記錄各批實際耗時驗證；超過一小時即先拆成可獨立測試的子批，不以此估計承諾交期。每批結束保持建置與對應測試可通過。

在範圍內僅 proposal 的四個有限 Owns；不重新設計 band，不啟動後繼 jev-band-rules。本次交付僅 artifacts。

## Risks / Trade-offs

- 已 admitted 請求仍能完成且產生成本 → 明確邊界、舊回覆不發布、既有帳本仍記帳。
- 多視窗或多 API 實例漏接 → 所有由同一桌面 host 建立的實例共享控制物件；獨立 headless 不共享，跨程序手動改檔不提供即時同步承諾。
- 設定寫入失敗 → 暫停並明示重試，不在 UI 同步執行磁碟操作。
- 程式 rollback → 舊 build 不認新開關，可能重新使用已存 key；回退前清除 key。升級時若無 jev-policy.json 則預設關閉但不刪 key；一般 Preferences 不參與政策保存。
- 無真實 API 證據 → 本 change 不聲稱最新價格或校準有效；真實 API 另需明確資料／次數／費用許可。
