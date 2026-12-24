## Context

等待與無聲操作的差別不能由音量決定。concat-31r.37 需要把教學剪輯經驗變成可離線重播、可撤回的理由，供 Rust 呼叫端查詢，不取得編輯權。

## Goals / Non-Goals

**Goals:** 追溯每條建議，讓使用者限制、內容保護及經驗有不同效力。無法兼顧隱私與保留時停止，不以降級逃避。

**Non-Goals:** 不讀素材、帳號、外部規則或長期偏好。不作跨版本時間換算、風格選擇、配方展開或直接套用。不是可交付的隱私認證。

## Decisions

### 用內建唯讀目錄取代可載入的自由文字規則

固定來源及有限列舉讓呼叫端不能任意指定證據等級、注入指令或替舊版換內容。代價是新增條目需要發新版。L0 限制及 L1 正確性固定保護；L2 獨立驗證、L3 第三方經驗、L4 偏好或假設型別分開。只收本專案自訂政策和設計假設，不假稱有 L2 或獲授權 L3 材料。

### 新判斷與重播分開

不允許由新請求任選歷史版本。以唯讀目錄版本 1 與 2 做撤回示範：版本 2 撤回推近建議，仍保留框選與等待。新請求只能使用當前版本 2。歷史查詢保留當時理由但不傳回可用配方。上述版本均為契約值，不是效能估計。

## Implementation Contract

- `concat_project::editing_rules` 在 src/crates/concat-project/src/editing_rules.rs 實作，src/crates/concat-project/src/lib.rs 只加模組匯出。`catalog()` 唯讀提供規則類型、版本、來源識別與版本、日期、授權依據、層級、適用與禁止條件、反例、撤回起始目錄版本（無則空）與可選有版本 `editingRecipe` 引用。來源為本案自行定義；目錄撤回資料作解釋，不是新提案。
- `evaluate(version, &Facts, &[Rule])` 回傳 `Result<Report, VersionError>`。版本不支援或非當前分別為 Unknown、Stale。`replay(version, &Facts, &[Rule])` 接受已知版本，僅供查核。Report 含目錄版本、硬限制結果和按輸入順序的逐項規則、原因與可選引用。固定條目以列舉識別；不用字串解析或執行。相同輸入逐項相等。
- Facts 由呼叫端交付已知狀態；預設未確定。隱私未解先 Stop，其次時間或內容禁改、證據不全、授權、操作、首次結果或重要更新、語音、閱讀及未知停頓導致 Keep。其餘才檢查個別適用條件。任何保護均先於經驗，撤回的條目一定不提供引用。只有明示加快的已確認連續等待可提 RetainWait；可見且已核實的可引導目標可提 HighlightOperation，減少動態時不提推近。靜音刪除與卡點僅作衝突對照，即使沒有硬限制也無執行路徑。
- 每項測試標記 spectra-scenario；在隔離 HOME 跑 cargo test --offline --locked -p concat-project editing_rules 與整個 crate、fmt、clippy、Spectra 覆蓋及獨立審查。不得用手填中間輸出取代上游整合；此案只驗 E0 的明示輸入，不代表跨案通過。

## Risks / Trade-offs

呼叫端若錯報可見性，規則無法從像素反證；預設不得推定完整。硬限制回報優先原因，不以建議排序代替人工確認。後續版本須保留舊規則語意及測例，不能原地改寫。
