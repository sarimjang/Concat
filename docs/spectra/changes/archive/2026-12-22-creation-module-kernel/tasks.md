## 1. 核心資料與驗證

- [x] 1.1 確認M0 archive/介面drift、contract-v1與apply授權，固定M1 acceptance matrix與future unavailable能力；驗證：document-authority接縫對照及Standalone compatibility boundary不提前宣稱M2/M3。
- [x] 1.2 [after: 1.1] 實作「Canonical型別與authoring registry」並滿足 Strict canonical module definitions；驗證：module_canonical_vectors涵蓋duplicate keys/未知欄位/數值/ordered outputs與無資料修復；驗證參數domain/default/binding constraints，surface width 0/1.5拒絕。
- [x] 1.3 [after: 1.2] 實作固定M1 registry signatures與generic graph operations；驗證：Registered compound authoring and bounded closure 的Tile→Pair→第三層案例、空間/單位/型別負例、call-path-qualified surface identity與參數substitution；相同Tile不同calls不可誤認同surface。
- [x] 1.4 [after: 1.3] 實作「全圖、closure與資源驗證」的完整closure/cycle/depth/expanded occurrences限額；驗證：module_dag_limits區分diamond、真cycle與低unique高展開炸彈。

## 2. 資源、草稿與發布

- [x] 2.1 [after: 1.4] 實作 Fixed resource identities and non-executable packages，將授權本地資源凍結成驗證bytes；驗證：module_resource_ingest涵蓋font face/variation、TOCTOU、packing permission、路徑/連結/解壓限制與無網路。
- [x] 2.2 [after: 2.1] 實作「Private immutable workspace」並滿足 Generic private immutable authoring；驗證：module_private_snapshots涵蓋原稿不變、read/copy限制、無mutable alias與snapshot quota；空圖不可publish，atomic generic edit batch可暫不完整但只公開final-valid snapshot。
- [x] 2.3 [after: 2.2] 接M0 namespace/control/grant/terminal契約，滿足 Workspace retry cancellation and terminal identity；驗證：module_lifecycle_interleavings含TTL後retry、credential輪換、cancel-before-admission、A published/B preparing與容量滿拒新。
- [x] 2.4 [after: 2.3] 實作exact validation evidence及publish recheck；驗證：Exact atomic publication 在graph/registry/dependency/resource/packing權限改變時拒絕，不以caller validated旗標通過。
- [x] 2.5 [after: 2.4] 實作「Exact發布與單一可見性」的staging/commit-record/ACL/label/pins與bounded recovery；驗證：module_publish_faults對每個可恢復失敗點及label race注入，驗證dependency-definition redistribution/audience權限（read/copy不等於publish），無partial publication、無跨ACL dedup洩漏，不宣稱跨Project原子。

## 3. 表面與獨立驗收

- [x] 3.1 [after: 2.5] 實作「Thin MCP與能力界線」及 Thin authorized schemas and delivery；驗證：module_schema_budget、真delegated transport/delivery負例，總長/單項預算不變。
- [x] 3.2 [after: 3.1] 完成Standalone compatibility boundary與legacy回歸；驗證：不含module的Project/template/FillSlot不變、不寫新Project格式、不把preview/instances回成功。
- [x] 3.3 [after: 3.2] Owner以隔離workspace執行generic nested authoring、package重開、共享/撤權/失敗/expiry/receipt旅程及相關tests/analyze/validate；驗證：保留canonical圖與權限，無專用recipe程式碼、無真實資產/provider。記錄M2/M3交接schemas及所有不可驗限制。
- 3.3：以 host 旅程結案（create→validate→publish→prepare／deliver→parse_package）。真實 GUI workspace 外部旅程未驗，列為不可驗項。
- Clippy 全 crate 仍受既有基線 lint 阻擋；本次新增檔案無診斷，`concat-project` 單獨 exit 0。

