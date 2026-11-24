# M1 Plan A — creation-module-kernel

## Proposal

**Why**  
現有 template 是普通 Project 加素材封裝，不是可再次組合的定義；document reader 又會容忍未知欄位、丟棄壞項目及 tidy。直接沿用會讓「驗證成功」其實代表圖已被改寫。本階段建立真正 typed primitives → authored compound → compound reuse 的資料與 authoring 核心，不提供固定 recipe 菜單。

**What**  
新增獨立、非執行式 module package、strict registry、immutable draft workspace、精確驗證與交易式 publish。最小 authoring 支援從空圖建立、增刪節點、接線、宣告參數、顯式參數綁定、排列輸出，以及引用已發布 compound。驗收作品必須由 generic 操作建立，不能靠內建 preset。

**Owns**：`creation-modules`；`module-authoring` 的 definition/draft/schema/publish 子集。  
**Refs**：`document-authority`、`mcp-tool-surface`、`templates`。  
**Non-goals**：Project instance writer、preview/render、文字動畫、executor、網路或素材生成；不修改 legacy template／FillSlot。  
**Capabilities**：分開回報 `authoring/validation/publication` 與 `evaluation/preview/instantiation`；後三者 unavailable，不以成功 receipt 冒充成品。  
**Impact**：新增純 graph 核心、host workspace/store、API DTO 與薄 MCP 入口。M0 仍是 planned；apply 必須等 M0 archive 並核對交接介面。無 contract amendment。

## Design：五個選擇

1. **獨立 canonical 型別，不借用 Project JSON。**  
   Definition 含格式版本、穩定 node IDs、typed ports、參數宣告及 bindings、ordered outputs、digest-pinned dependencies、resource manifest。Node map 排序；輸出陣列順序保留；拒絕重複鍵、非有限數字、未知欄位。伺服器以版本化 canonical bytes 計算 digest，排除 handle、ACL、alias、機器路徑。拒絕「先 tidy 再 hash」方案，避免內容身分掩蓋資料損失。

2. **小而完整的 registry，不是 recipe catalogue。**  
   初始 authoring vocabulary 包含 typed literal、參數引用、surface input、surface rectangle 與 CompoundCall；rectangle 僅定義資料契約，不承諾求值。座標固定 surface identity／composition-surface／logical px，顏色及尺寸有明確範圍；不暗加 duration。例：建立可調色與尺寸的 `Tile`，發布後在 `Pair` 內呼叫兩次、顯式轉接參數並排列兩個輸出，再被第三個 compound 引用。選擇 schema-driven generic 操作，拒絕每種模板一個工具。

3. **驗證整張圖與固定 closure。**  
   檢查 ID、端口方向／型別／單位／surface identity、必填與唯一 binding、參數 defaults、輸出順序及所有節點，包括未連接節點。局部資料流與 dependency graph 分別做 cycle detection；共享 DAG 不算 cycle。另以 bounded traversal 計算最大深度、引用展開成本及資源量，不能只數 unique definitions。Registry semantic fingerprint、closure digest 與資源 fingerprint 綁定驗證結果；publish 重驗，不信 caller 的 validated 宣告。

4. **私有 snapshot，加顯式 alias CAS。**  
   Transform 接收精確 draftHandle，成功回新 handle，原圖不動；失敗不產生半張圖。分享只有明確 read/copy grant，copy 產生接收者私有 snapshot。Workspace alias 若提供，更新必帶 expected generation/digest，不能把 alias 當 publish target。操作沿 M0 ledger namespace，authorityKind 改為 draft-workspace；canonical intent 自帶 base graphDigest，不依賴過期 handle 才能重算。

5. **內容發布與權限封裝分離。**  
   Publish 先在不可見 staging 驗證 closure、授權本地資源與容量，最後一次交易提交 definition、closure pins、ACL association、label 與 receipt；任一步可恢復失敗皆不可見。相同 label／digest 可冪等，不同 digest 衝突；跨 ACL 去重不洩漏存在性。資源以內容身分、來源、font face 身分與 packing permission 表示；私有 locator 不進共享圖。缺檔、內容變動、禁止封裝皆拒絕，不下載或替代。Published store 滿拒新；M1 不提供刪除 API。Project commit 是未來另一操作，不能宣稱跨 store atomic。

## 三條因果鏈與反證

- **容錯 reader 丟資料 → 獨立 strict decode → digest 真正代表完整定義。**  
  反證：注入未知節點、欄位或壞 binding 後仍發布成功，或輸出順序改變但 digest 不變。

- **compound 重用放大成本 → cycle 與展開限額分離 → 合法 DAG 可組合且不能資源炸彈。**  
  反證：diamond DAG 被判 cycle，或低 unique-count／高展開量圖繞過限額。

- **TTL、撤權與丟回覆交錯 → canonical-intent ledger-first＋原子發布 → 可對帳且不重複。**  
  反證：publish 後清 draft/prepared、撤 mutation grant、同 principal 重試，得到 expired 而非原 receipt；或 label 可見但 receipt 不存在。

## ADDED Requirements — creation-modules

### Requirement: Canonical typed definitions
The system SHALL publish immutable, server-digested definitions with stable node IDs, explicit typed bindings, ordered outputs and pinned dependency closure. It SHALL reject unknown fields, duplicate identities and unsupported node versions without normalization or dropping data.

#### Scenario: Identity and ordering
- **WHEN** object-key order changes without changing semantic content
- **THEN** the digest SHALL remain equal; changing ordered outputs SHALL change it.

### Requirement: Strict closure validation
The system SHALL validate every node and binding against a fingerprinted registry, including type, unit, surface identity, required inputs and parameter defaults. It SHALL distinguish cycles from depth, expanded-node and resource limits.

#### Scenario: Reuse versus recursion
- **WHEN** two calls share one dependency
- **THEN** reuse SHALL be allowed within limits; a back-edge SHALL fail as a cycle and excessive expansion SHALL fail as a limit.

### Requirement: Bounded non-executable resources
Packages SHALL contain only known declarative records and authorized resources. Resource identities, provenance and packing permissions SHALL be explicit. Imports SHALL reject executable payloads, traversal, absolute package paths, symlink escapes and excessive decoded bytes/counts. Resource access SHALL use authorized locators, not caller-selected arbitrary paths.

#### Scenario: Resource changes after validation
- **WHEN** a referenced asset disappears, changes bytes or loses packing permission
- **THEN** publication SHALL fail without substitution, download or partial visibility.

### Requirement: Atomic private publication
Publication SHALL atomically install the exact definition, closure pins, ACL association, label and minimal receipt after reserving capacity. Labels SHALL NOT retarget existing content. Published data SHALL survive workspace expiry with its original ACL.

#### Scenario: Concurrent label publication
- **WHEN** two operations publish different digests to the same scoped label
- **THEN** at most one SHALL commit and the other SHALL receive labelConflict.

#### Scenario: Separate future instance commit
- **WHEN** publication succeeds but a later Project instance operation fails
- **THEN** publication SHALL remain intact; M1 SHALL NOT create a Project instance or compensate by deleting the artifact.

## ADDED Requirements — module-authoring

### Requirement: Generic reusable authoring
The system SHALL support blank creation, atomic bounded graph transformations, parameter exposure/binding, ordered output editing and pinned CompoundCall construction through generic operations and on-demand schemas.

#### Scenario: Author without presets
- **WHEN** a caller authors Tile, publishes it, composes Pair from two Tile calls and references Pair again
- **THEN** all definitions SHALL retain editable typed structure and exact dependency identities without generating clips.

### Requirement: Immutable private workspaces
Draft handles SHALL bind caller, workspaceEpoch and graphDigest. Transform SHALL create a new snapshot. Sharing SHALL require explicit read/copy authorization; mutable aliases SHALL use compare-and-swap and SHALL NOT replace snapshot identity.

#### Scenario: Concurrent alias updates
- **WHEN** two transformations use the same alias generation
- **THEN** both snapshots may exist, but only one alias update SHALL succeed; neither SHALL overwrite the other's graph.

### Requirement: Exact preparation and retry-safe outcomes
Validation SHALL bind the exact snapshot and registry/resource/dependency fingerprints. Publish SHALL recheck them. Operations SHALL use M0's ledger key with draft-workspace authority and distinct taskId/operationId. After authentication and outcome authorization, canonical-intent ledger lookup SHALL precede draft/prepared expiry and new-mutation grant checks.

#### Scenario: Expired data retry
- **WHEN** a successful operation is retried with identical canonical intent after artifact expiry and credential rotation to the same principal
- **THEN** its original minimal receipt SHALL return; different intent under the same ID SHALL fail.

### Requirement: Revocation, delivery and bounded lifetime
Delegated access SHALL default-deny and recheck authorization at data delivery. Cancel/revoke and publication SHALL share an ordering point. Tombstones and minimal receipts SHALL remain until epoch end independently of snapshot TTL. Finite advertised limits SHALL cover requests, graph/closure expansion, snapshots, prepared data, operations, grants and published storage.

#### Scenario: Late publish and disconnect
- **WHEN** task revocation precedes a late publish
- **THEN** publication SHALL fail even if an earlier task operation committed.
- **WHEN** a reply is lost or the caller disconnects
- **THEN** disconnect SHALL NOT imply rollback; authenticated same-epoch lookup SHALL reconcile the outcome, while a replaced epoch SHALL report workspaceChanged.

#### Scenario: Exhausted identity capacity
- **WHEN** a new cancellation tombstone or operation cannot reserve capacity
- **THEN** resourceLimit SHALL be returned without claiming cancellation or evicting retryable identities.

### Requirement: Thin additive tool surface
API additions SHALL derive schemas from strict DTOs. MCP SHALL expose a compact generic index and on-demand operation/node schemas, preserving total tools/list below 150000 bytes and each entry below 36000 bytes. Unsupported execution capabilities SHALL be explicitly unavailable.

#### Scenario: Full data admission
- **WHEN** validation occupies data capacity
- **THEN** cancellation and minimal outcome lookup SHALL remain serviceable through M0's reserved control path.

## Tasks — bounded implementation sequence

1. **Gate**：確認 M0 archive、authority介面與來源 drift；否則停在 planned。  
2. **Canonical model**：strict DTO、node IDs、ports、bindings、ordered outputs及 canonical digest golden tests。依賴 1。  
3. **Minimal registry**：實作上述最小 vocabulary、版本／fingerprint與按需 schema。依賴 2。  
4. **Graph validator**：完整型別檢查、兩層 cycle detection、depth／expanded-cost限額。依賴 2–3。  
5. **Package/resource boundary**：closure manifest、授權 locator、provenance／permission與安全封裝驗證。依賴 4。  
6. **Workspace core**：private snapshots、atomic transforms、read/copy與alias CAS、TTL／容量。依賴 2、4。  
7. **Operation lifecycle**：接 M0 principal／ledger／tombstones／task revoke；ledger-first retry及最小 receipt。依賴 1、6。  
8. **Exact validation artifacts**：snapshot＋registry／dependency／resource fingerprints與publish recheck。依賴 3–7。  
9. **Published store**：staging與單一可見性交易、label衝突、ACL、closure pins、receipt及失敗注入。依賴 7–8。  
10. **API/MCP**：append-only DTO與generic routes、薄索引、按需schema、delivery checks及既有budget gate。依賴 3、7–9。  
11. **End-to-end contract tests**：Tile→Pair→再組合、私密分享、丟reply／TTL／撤權競態、同connection控制容量及store failure matrix。依賴 10。  
12. **Regression/handoff**：證明 Project／legacy templates 不變；記錄 M2/M3介面、unavailable能力及驗收證據。依賴 11。

## Source evidence / risks

- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/doc.rs:5–46`：目前明確採 tolerant parse／settle；文件版本為 2，M1 不借道寫 module Project。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/editor.rs:72–85`：staged Editor 仍走既有 validation/tidy，不適合作 strict graph workspace。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/templates.rs:5–17,87–145`：template 使用普通 document、素材拷貝與 FillSlot；只參考，不擴寫。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-api/src/message.rs:45–57`：現有 Request 以 project path 為中心；新 workspace 必須有自己的 authority。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-mcp/src/schema.rs:5–20,592–594`：已有索引／按需schema模式及預算斷言。

主要風險：canonical encoding跨版本穩定性、資源TOCTOU、發布交易與receipt一致性，以及尚未實作的M0介面漂移。以上僅讀檔規劃；未執行測試、CLI、網路或 provider。

### Critical Files for Implementation
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/modules.rs` — 建議新增；canonical型別與strict validator。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/module_workspace.rs` — 建議新增；snapshot、sharing、ledger整合。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/module_store.rs` — 建議新增；closure/resource與原子發布。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-api/src/message.rs` — 新增workspace API與strict DTO接線。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-mcp/src/schema.rs` — 薄索引、按需schema與工具預算。
