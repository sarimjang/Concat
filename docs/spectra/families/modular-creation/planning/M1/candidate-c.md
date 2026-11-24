# Candidate C — creation-module-kernel

## Proposal

**Why**：既有 template 是 Project＋路徑資源的封裝，不能表達「typed primitives → compound definition → 再組合」。M1建立可驗證、可攜、不可變的創作核心，避免把 clip recipe 或成功存檔誤稱模組能力。

**What**：新增 typed graph/schema registry、private immutable draft workspace、驗證與 publication、bounded non-executable package，以及精簡 MCP authoring 入口。

**Owns**：creation-modules；module-authoring 的 definition/draft/schema/publish 子集。  
**Refs**：document-authority、mcp-tool-surface、templates。  
**Non-goals**：Project instance writer、preview/render、文字動畫、executor、legacy template/FillSlot 行為變更；未提供能力明示 unavailable。

**Capabilities**：建立 primitive graph、明確接線及參數綁定、發布 compound、以固定 definitionDigest 再組合；單代理具完整已支援 authoring，不需 executor。

**Impact**：新增純 kernel 與 host workspace/store；API/MCP additive。M0仍為 **PLANNED**，apply須待其 archive及介面 drift確認。Canonical glossary不變，無 amendment。

## Design — 五項決策

1. **嚴格 graph，而非 Project 解析器延伸。**  
   Registry明列可用 primitive kind、版本、typed ports、單位、空間及參數範圍；初始 authoring包含常數／參數、surface、shape、resource reference與 CompoundCall 的宣告及接線，不宣稱 evaluation。nodeIDs唯一且在未修改節點上保持穩定；slot輸入、defaults、explicit parameterBindings、ordered outputs全部驗證。shape-mask與cutout-matte不互換；未知節點／欄位整體拒絕。定義不帶播放時長，不改既有時間語意。拒用 tolerant-drop/tidy，避免「成功」卻丟內容。

2. **分開 definition、blob及font face身分。**  
   Server以版本化 canonical encoding計算 definitionDigest：物件鍵排序、數值規則固定、禁止非有限數；保留 output順序及nodeIDs，包含固定 dependency references與resource descriptors。closure為去重且完整的遞迴固定依賴。Blob以內容digest識別；font另固定face index、variation selection，不以family/path判等。私有絕對路徑及workspace aliases不進可分享manifest。來源及packing permission須明示，未知權限拒絕packing；digest不是授權證明。

3. **immutable snapshots取代可覆寫工作檔。**  
   draftHandle綁caller/workspaceEpoch/graphDigest，transform回新handle；read/copy分享不賦予來源修改權。validate綁精確snapshot及registry/resource fingerprints，publish重驗。Aliases僅供定位：同名同digest冪等，不同digest衝突；不得隱式更新或在publish時重新解參照alias。相較可變工作樹，成本是快照配額，收益是無隱藏lost update。

4. **publication有單一可見性提交點。**  
   資源先寫私有staging、驗hash，再進不可見blob區；在同一受序列化的metadata transaction提交definition closure、resource references、ACL、label及預留receipt。讀者只經已提交metadata取得內容。失敗留下的不可達blob由有界cleanup清除；published／in-flight pins禁止GC。Recovery先處理不完整staging再開放讀取，不承諾跨crash exactly-once。拒用legacy template逐檔寫入方式。Project instance commit是後續獨立操作，失敗不刪publication或放寬ACL。

5. **授權及limits是全流程契約。**  
   重用M0認證principal/default-deny、delivery重驗、控制通道及取消墓碑。Ledger同namespace格式但採draft-workspace authority；先重算canonical intent並查hit，再查draft/prepared期限。Disconnect不代表取消；同epoch可查最小receipt，restart換epoch。限制request bytes、parse depth、nodes/edges、closure、expanded graph、資源數／bytes、並行ingest、snapshots/prepared/ledger及cleanup backlog。真cycle用DFS活躍路徑判斷，與depth/expansion limit分開。Package只允許manifest及regular blobs，拒絕絕對路徑、traversal、symlink、device、script及外部URL；本地資源取得須授權，不下載或生成。

## 三條因果鏈與反證

- **路徑／family可變 → 固定blob＋face身分、私有locator分離 → 可重現且不洩路徑。**  
  同family不同font bytes、驗證後換檔、無packing permission、跨caller探測digest；若替換成功或洩露存在性即反證。
- **可變alias＋先寫manifest → lost update／半成品publication → immutable snapshot＋單一metadata commit。**  
  兩操作競爭同label，於每個寫入點注入失敗；若讀到部分closure、覆寫另一digest或成功無receipt即反證。
- **遞迴compound＋過期快照 → 資源爆量／retry失敗 → 分離cycle與展開上限、ledger先查。**  
  Diamond DAG須合法、真cycle須拒、重複展開須受限；刪除draft後matching retry仍回原receipt，任何重發publication即反證。

## ADDED Requirements — creation-modules

### R1. Typed reusable definitions
The system SHALL support registry-known typed primitives and pinned CompoundCall composition, explicit input slots, parameter defaults/bindings and ordered outputs. It SHALL reject duplicate nodeIDs, dangling references, incompatible types/units/spaces, invalid parameters and unknown fields without partial acceptance.

- **WHEN** an author publishes a primitive compound and uses its definitionDigest inside another compound  
  **THEN** both graphs SHALL retain their canonical structure and validate without flattening.
- **WHEN** a binding confuses shape-mask with cutout-matte  
  **THEN** validation SHALL reject the whole snapshot.

### R2. Canonical identity and bounded closure
The server SHALL compute canonical definitionDigest and verify the complete pinned dependency closure. True cycles, depth exhaustion and expanded-size exhaustion SHALL have distinct diagnostics.

- **WHEN** two branches reuse the same dependency  
  **THEN** sharing SHALL NOT be reported as a cycle, while expanded evaluation size SHALL still be bounded.
- **WHEN** object-key order changes but semantic content does not  
  **THEN** the digest SHALL remain equal; changing ordered outputs SHALL change it.

### R3. Resource identity and safe packages
Packages SHALL be versioned, bounded and non-executable. Resource identity, provenance and packing permission SHALL be explicit. Fonts SHALL identify bytes and face selection independently of display family. Access authorization SHALL precede existence disclosure.

- **WHEN** a resource is missing, changes after validation or lacks packing permission  
  **THEN** publication SHALL fail without downloading, generating or silently substituting it.
- **WHEN** a package contains traversal, links, unsupported features or exceeds ingestion limits  
  **THEN** admission SHALL fail before unsafe extraction or unbounded allocation.

## ADDED Requirements — module-authoring

### R4. Private immutable authoring
Draft snapshots SHALL bind caller, workspaceEpoch and graphDigest. Transforms SHALL create new snapshots. Sharing SHALL require explicit read/copy grants; copying SHALL NOT broaden resource permissions.

- **WHEN** two transforms start from one draftHandle  
  **THEN** both results SHALL remain independent and the original SHALL remain unchanged.
- **WHEN** a validation fingerprint becomes stale  
  **THEN** publication SHALL require fresh validation of the exact snapshot.

### R5. Atomic publication and aliases
Publication SHALL expose complete closure, resource references, ACL, label and receipt at one commit boundary. Conflicting labels SHALL reject rather than overwrite. Published capacity exhaustion SHALL reject new publications; deletion SHALL require authorization and pin checks.

- **WHEN** publication encounters a recoverable failure before commit  
  **THEN** no partial publication SHALL be visible.
- **WHEN** a later Project instance commit fails  
  **THEN** the publication and receipt SHALL retain their original ACL without automatic attachment or deletion.

### R6. Retry, cancellation and delivery
Draft operations SHALL use the canonical M0 ledger key with draft-workspace authority. Canonical-intent ledger hits SHALL precede expired draft/prepared checks. Outcomes and cancellation tombstones SHALL survive artifact expiry until epoch end under bounded capacity.

- **WHEN** a committed reply is lost and draft data expires  
  **THEN** an authenticated matching retry SHALL return the original minimal receipt; different intent SHALL fail.
- **WHEN** task revoke precedes publication commit or permission is revoked before queued delivery  
  **THEN** publication or protected delivery respectively SHALL be refused.
- **WHEN** a connection disconnects  
  **THEN** no noncommit guarantee SHALL be inferred; same-epoch outcome lookup SHALL remain available.

### R7. Discoverability and compatibility
The API SHALL expose a compact operation index, on-demand schemas and finite limits. Unimplemented preview/instance/executor operations SHALL report unavailable. Existing tool budgets SHALL remain total <150000 and per-entry <36000 bytes.

- **WHEN** an existing module-free project or template is opened and saved  
  **THEN** M1 SHALL introduce no module migration or FillSlot change.
- **WHEN** a package requires an unsupported version or feature  
  **THEN** it SHALL be refused whole. Project embedding and its retained-reader refusal gate remain M3 prerequisites, not M1-delivered behavior.

## Tasks

| # | Bounded implementation / validation | Dependencies |
|---|---|---|
| 1 | Confirm M0 archive/handoff; freeze DTO, registry vocabulary and finite-limit schema | Apply gate |
| 2 | Implement strict graph DTO/registry and canonical encoding vectors | 1 |
| 3 | Implement typed bindings, output/reference checks, cycle and expansion accounting | 2 |
| 4 | Implement resource descriptors, authorized local ingest and font face identity | 2 |
| 5 | Implement safe package reader/writer and unsupported-feature refusal tests | 3,4 |
| 6 | Implement private immutable workspace, read/copy grants and snapshot quotas | 2,4 |
| 7 | Bind validation artifacts to exact snapshot/registry/resource fingerprints | 3,5,6 |
| 8 | Implement staged blob storage, metadata transaction, alias conflicts, pins and bounded cleanup | 5,7 |
| 9 | Integrate draft ledger, publish receipts, cancel/revoke and disconnect reconciliation | 6,8; M0 |
| 10 | Add authenticated API/MCP index and on-demand schemas; unavailable capability responses | 7,9 |
| 11 | Test nested authoring success, privacy, path/identity attacks, quota boundaries and transaction fault injection | 3–10 |
| 12 | Verify legacy project/template regressions, transport delivery revocation and tool budgets; document M2/M3 handoff | 11 |

## Source evidence / risks

Read-only source inspection；未執行測試、Cargo、Git、network或app。

- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/doc.rs:7–24`：legacy reader刻意 tolerant/drop/tidy，不能承接strict module payload。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/editor.rs:73`：已有staged Editor，但M1不應因此寫入Project。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/model.rs:3607–3613`：現有CustomFont只有family/path，不能充當package face identity。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/templates.rs:79–143`：逐資源copy再寫manifest；保留legacy行為，不當作atomic publication範本。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-mcp/src/schema.rs:5–19`：已有API-derived schema及按需command schema模式。

主要風險：metadata transaction與blob生命週期接線、跨平台canonical數值／font selection一致性、資源權限並非可由hash推導，以及M0實作後介面漂移。

### Critical Files for Implementation
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/modules.rs` — 建議新增純typed graph、canonicalization與validation核心。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/modules.rs` — 建議新增workspace、resource ingest及publication store。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-api/src/message.rs` — Additive authoring DTO與capability入口。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-server/src/hub.rs` — 認證dispatch、delivery及M0 authority接線。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-mcp/src/schema.rs` — 精簡index、按需schema與budget維持。
