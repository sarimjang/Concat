## Context

AppDirs 的 config/data 同時承載其他資料，不能為模型改寫 data。轉錄與 TTS 各有路徑 helper、安裝狀態、刪除及引擎快取；只改下載目錄會使載入與狀態分歧。工作樹含兩項已歸檔但未提交的改動，必須逐檔歸屬而非重新套用或還原。

## Goals / Non-Goals

In scope：轉錄／TTS 各自的模型目錄設定、GUI/headless 共用、HF GGML 唯讀借用、路徑切換一致性、來源顯示與隔離測試。
Out of scope：proposal 所列項目，另不提供跨程序即時設定同步、不搬移模型、不擴充 RPC 回覆、不修改剪輯或字幕資料。

## Decisions

### 共用設定不改 AppDirs

在 concat-speech 新增 locations 模組；ModelLocations 含 transcription、tts 兩個可選絕對路徑。以 AppDirs.config/model-locations.json 保存 version=1 與兩個欄位。缺檔代表既有預設 AppDirs.data/whisper-models 與 tts-models；null 表示該類重設預設。格式錯誤、未知版本、非絕對路徑與讀取權限錯誤都回傳可理解錯誤，不當作缺檔。

選取的是直接容納該類模型的資料夾，不再額外附加 whisper-models 或 tts-models。新設定用同目錄暫存檔與原子替換保存；保存成功才切換記憶體狀態。既有檔案不搬、不刪。GUI 與 headless 使用同一 reader；不把設定塞進 GUI-only Preferences。不同程序在啟動時讀取，已開啟的其他程序須重啟生效，UI 明示。

### 以來源區分擁有模型與借用模型

ResolvedModel 帶 path、provenance（Managed 或 HuggingFaceBorrowed）與檔案識別。managed 根優先；存在但無法讀取的 managed 候選明確報錯，不偷偷改從其他位置載入。不存在才查 HF；HF 僅限已知模型 id、檔名、預期 bytes 與 SHA-256。TTS 不查 HF，Chatterbox 保持 bundle 目錄結構，Silero VAD 保持內嵌資產路徑。

HF 根優先序依已同意需求：HF_HUB_CACHE，否則 HF_HOME/hub，否則 HOME/.cache/huggingface/hub。不擴充 legacy 或 XDG 規則。非空的明確 override 若非絕對路徑則回報錯誤；未設定／空字串才進下一級。只枚舉 models--ggerganov--whisper.cpp/snapshots 的直屬 revision 目錄與固定檔名，依 revision 名排序以保持確定性，不遞迴掃描其他 repo。

允許 snapshot 連到同 repo 的 blobs；canonical target 必須仍在 canonical repository cache 內。拒絕 repo 根本身逃出 HF 根、斷鏈、非一般檔案與跨 repo 連結。只在 bytes 與 SHA 同時符合時借用；失敗候選記錄原因並繼續其他 revision；全無有效模型才維持原本缺模型流程。不能把 approx_bytes 未確認的值直接當 exact：實作須核對現有表的 bytes 契約，若不具精確大小依據，先回報而非放寬驗證或連網查詢。

### 借用模型不允許修改

下載及刪除只使用 managed 目的路徑，不使用任意 resolved path。選取 managed root 時拒絕與 HF 根重疊（祖先或後代）、檔案與子目錄的 symlink 逃逸。HF 借用列顯示來源並停用刪除；底層 delete 同樣拒絕，不能只靠 UI。managed 模型移除後可重新顯示同 id 的 HF 借用版本，明示來源而非假稱刪除失敗。遇到不可用的明確根目錄時不另選下載位置。

### 工作期間保持路徑快照

ModelStore 管理不可變路徑快照、generation 與作業租用。API/GUI 的工作接納與設定 Apply 使用同一鎖：從接納、下載到推論完成均持有租用；TTS、刪除、設定頁下載同樣涵蓋。仍有作業時拒絕 Apply，提示完成後再試，不取消既有作業；此忙碌拒絕規則及其他程序重啟後生效的語意已獲使用者明確同意。

接受新位置後增加 generation，清除閒置引擎與 TTS accelerator-failure 快取；快取識別至少包含模型 id、canonical path、generation 與檔案 identity，不能只比 id。背景結果含 generation，過期結果不能更新現行 UI。另一程序的設定更動不在工作中熱載入，避免 fetch 與 inference 用到不同根。

### 非同步探索與共用狀態

HF 搜尋與雜湊在 worker 執行，UI 同步只讀快照，不在每次 data()/refresh 畫面流程重算多 GB hash。檢查期間顯示正在檢查；完成後更新來源與可用性。檔案 identity 改變時重驗 bytes/hash；一次作業取定已驗證來源，不將舊的驗證結果套到替換檔案。缺少模型或驗證錯誤的探索結果以單調時鐘保留最多 5 秒，之後的 status 請求可觸發背景重查；這是明確的重試策略值，不是量測效能數字。未變動的成功結果須逐模型重用，不能因另一模型缺少而反覆雜湊所有權重；新增 managed 候選時仍須重新按 managed 優先順序驗證。公開 models 回覆形狀不變，只有來源已確認可用才回 installed。實作需覆蓋無 prepare hook 的 API admission 路徑，不靠假設已存在鉤子。

## Implementation Contract

1. 設定 reader/writer 與 resolver 可注入 scratch 根及環境值。設定錯誤不得觸發下載；原子保存失敗保留舊記憶體快照及原設定。兩種類別獨立，選取／重設只改指定類別。
2. 合成 manifest 測試使用小型內容 abc（3 bytes，SHA-256 ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad）驗證 bytes/hash；不能要求真實幾 GB 模型來跑一般測試。包含正確／錯誤大小／錯誤摘要、snapshot-to-blob、跨 repo／逃逸／斷鏈、環境優先序、同 id managed 優先與借用刪除拒絕。
3. 接納到 worker 啟動間隙、進行中下載／推論／TTS／delete、保存失敗、切換後舊 worker 結果均有確定性的同步測試。拒絕切換不改設定也不取消工作；接受切換後同 id 必須使用新位置，不重用舊 engine。
4. GUI/headless 讀同設定；用假下載器證明指定不可用根不寫預設根；借用載入不寫 HF、不複製。需要替換檔案時驗證指向的實體檔案 identity，無法保證時回報錯誤而非載入未驗證內容。
5. 設定頁沿用資料夾 picker、theme、翻譯與非同步慣例；各自顯示目前位置、選取／重設、檢查狀態與模型來源。按取消不變；忙碌拒絕與保存錯誤可見。隔離 GUI 親自驗收，不將編譯視為視覺通過。
6. 測試從 src、scratch HOME、真實 CARGO_HOME、nice -n 19、--offline --locked、-j 4 執行，禁止對外連線（workspace 可允許 loopback）；不讀真實 HF cache、不搬移或刪除真實資料。明確保存每階段命令與退出碼。跨檔最小增量接線，不做無關重構。

## Risks / Trade-offs

- 同步閘門若只包 worker 會漏掉排隊間隙 → 接納時取得租用並測試兩種先後順序。
- 讀取巨型檔案摘要有延遲 → 背景驗證及檔案 identity 快取，不宣稱尚未量測的速度。
- 跨程序設定衝突 → 原子保存保障檔案完整性，重啟語意明示；不承諾跨程序作業鎖。
- 本機惡意同時替換檔案 → 驗證後變動需拒絕／重驗，對照檔案 identity；不宣稱防範具同等檔案寫入權限的所有攻擊。

## Migration Plan

缺少新設定檔時維持原路徑。自訂位置為 opt-in，舊模型不搬移；重設回預設只更新設定，不移除自訂目錄。

## Open Questions

忙碌拒絕 Apply 與其他程序重啟生效已獲使用者同意，沒有待決的切換規則。現有七個模型的 bytes/SHA 可對照 models/manifest.toml；large-v3 使用前一變更的本機實測大小與摘要。這些是本機契約依據，不宣稱重新核對遠端；如新增模型缺乏精確大小依據，須回報，不可自動連網補足。
