# M1-B — creation-module-kernel

獨立、唯讀候選；未讀其他候選。M0 是已審查規劃，**不是已實作能力**；本案可 park，apply 必須等待 M0 archive。無契約 amendment。

## Proposal

- **Why**：讓 agent 從 typed primitives 創作 compound definition，再以固定 digest 組合它；不是只能挑選既有 clip recipe。
- **What**：嚴格 definition schema、私有不可變 draft、完整驗證、具權限的 published store，以及薄 MCP authoring 入口。
- **Owns**：`creation-modules`；`module-authoring` 的 definition/draft/schema/publish 子集。
- **References**：`document-authority`、`mcp-tool-surface`、`templates`。
- **Non-goals**：Project instance writer、preview/render、文字動畫、executor、網路／資產生成；不改 legacy template／FillSlot。這些操作明確回 unavailable。
- **Capabilities**：建立／讀取／轉換 snapshot、明確 read/copy 分享、schema discovery、validate、publish、operation lookup/cancel；沿用 M0 task revoke。
- **Impact**：新增 kernel、workspace/store 與 additive API/MCP schemas；不把 canonical graph 塞進既有 tolerant Project parser，也不修改無 module 文件。

## Design：五項決策

1. **純 definition kernel，而非 Editor command 擴充。**  
   Definition 固定 schemaVersion、node kind/version、唯一穩定 nodeIDs、typed ports、顯式 parameter bindings、ordered outputs、digest-pinned dependency closure。型別含單位與 surface identity；shape-mask 不等於 cutout-matte。保留 contract 的時間／空間名稱，definition 無獨立 duration。Server 規定 canonical bytes：map 排序、保留語意陣列順序、拒絕非有限數值；計算 digest。替代方案沿用 legacy tidy，會把錯誤改成另一份作品，故拒絕。

2. **不可變 snapshot，加可選 CAS alias。**  
   `draftHandle` 綁 caller/workspaceEpoch/graphDigest；transform 指定精確輸入並產生新 handle，失敗不改原稿。分享僅 read/copy；copy 在接收者 workspace 建立私有 snapshot，不授予後續發布權。若有 mutable alias，更新必須附 expected generation，競爭者回 conflict，禁止 last-write-wins。內容 digest 不構成讀權，亦不得藉 dedup 回覆探測他人內容。

3. **validate 是精確證據，不是永久通行證。**  
   Registry 宣告有限可 author 的 primitive／CompoundCall schema，不暗示可 render。嚴格檢查未知欄位、節點版本、連線、參數型別及輸出；以 recursion stack 分辨真 cycle 與共享 DAG，另算 depth、expanded occurrence、bytes/resource limits。驗證綁 snapshot、registry、dependency、resource fingerprints。缺檔、未知來源或 packing permission 不足均不能 publish。只接受受權的本機資源；拒絕路徑逃逸與 symlink 越界，publish 消費已驗證的固定 bytes，不重讀可替換來源。

4. **publish 是單一 store transaction，不是跨 Project transaction。**  
   先預留 ledger／store 容量，再 staged 寫入 bounded、不可執行 package；序列點重驗身份、scope、task/cancel、fingerprints、alias 條件。definition、closure、ACL、label 與可恢復 operation 結果一起成為可見；任何可恢復失敗均不可留下半發布。label 指向異 digest 時整批拒絕；同 digest 不擴張 ACL。以原子可見 manifest 管理內容與 outcome，receipt cache 可由它重建；不宣稱跨 crash exactly-once。刪除不屬公開 v1 操作，禁止自動 eviction；未來刪除仍須授權及 live-pin 檢查。

5. **小介面、完整 lifecycle。**  
   MCP 僅提供 generic operation index、按需 schema 與薄 dispatch；operation 使用 M0 namespace，但 authority 是 draft workspace，`taskId≠operationId`。retry 攜帶 bounded canonical intent：先驗 principal／outcome-read，再重算 digest 查 ledger；hit 不依賴 draft、prepared TTL 或新 mutation grant。miss 才驗新工作。cancel/revoke、延後 delivery、control capacity 與 tombstone 沿 M0。斷線不回滾；同 epoch 對帳，換 epoch 回失效、不盲重送。所有 count/bytes/lifetime 有有限可查上限，滿額拒新而不淘汰可重試身份。

## 三條因果鏈與反證

1. **共享 alias 可變 → expected-generation CAS → snapshot 不被隱性覆蓋。**  
   反證：兩 caller 同 generation 更新同 alias，若兩者皆成功或 loser 改變任何 binding，即失敗。

2. **publish reply 丟失且 draft 過期 → ledger 獨立保留 canonical intent/outcome → retry 不重發布。**  
   反證：刪除 draft/prepared、撤 mutation grant、同 principal 換 credential 後重試；若不能取得原最小 receipt、重寫 alias 或重複扣容量，即失敗。

3. **validate 後資源被替換／權限被撤 → 固定 bytes＋commit/delivery 重驗 → 不發布不同內容或洩漏。**  
   反證：在 barrier 替換檔案、撤 packing/read grant；若發布替換 bytes，或撤權後仍送出 package，即失敗。

## ADDED Specifications

### creation-modules

**Requirement: Strict versioned definitions**  
The system SHALL accept only supported package/schema/node versions and known fields. Definitions SHALL contain stable unique node IDs, typed ports, explicit parameter bindings, ordered outputs and immutable dependency digests. Canonicalization SHALL preserve semantic order.

- **WHEN** a node is unknown, a field is unsupported, or a binding has incompatible units/surface identity  
  **THEN** the entire definition SHALL fail with a bounded located diagnostic, without dropping or repairing content.
- **WHEN** a supported compound is used inside another definition  
  **THEN** its exact interface and transitive digest closure SHALL be validated without flattening the canonical graph.

**Requirement: Independent graph and resource limits**  
Validation SHALL distinguish true cycles, missing dependencies, unsupported versions, depth limits and expanded-size limits.

- **WHEN** two branches share one dependency  
  **THEN** sharing SHALL NOT be reported as a cycle, while occurrence expansion SHALL remain bounded.
- **WHEN** an actual back edge or an acyclic expansion bomb is supplied  
  **THEN** validation SHALL return distinct cycle or resource-limit outcomes.

**Requirement: Safe immutable packages**  
Packages SHALL be bounded and non-executable. Assets/fonts SHALL have fixed identity, provenance and packing permission. Publication SHALL consume verified immutable bytes and authorized closure.

- **WHEN** resources are missing, changed, inaccessible or not packable  
  **THEN** publication SHALL fail without downloading, generating, substituting or revealing unauthorized paths.
- **WHEN** paths escape permitted roots or package names contain traversal  
  **THEN** packaging SHALL fail before external file access.

**Requirement: Compatibility boundaries**  
M1 SHALL version standalone module packages independently and SHALL NOT write module-bearing Project documents. Unsupported package versions SHALL be refused whole.

- **WHEN** preview, rendering or Project instance creation is requested  
  **THEN** the capability SHALL be reported unavailable.
- **WHEN** legacy documents/templates are processed  
  **THEN** their existing behavior SHALL remain unchanged. Future Project integration requires the separate feature-required version and retained-reader refusal gate.

### module-authoring

**Requirement: Private immutable workspace snapshots**  
Draft transformations SHALL create new caller/epoch/digest-bound snapshots. Read/copy sharing SHALL require explicit authorization. Mutable aliases SHALL use compare-and-swap.

- **WHEN** a transformation fails or two alias updates race  
  **THEN** existing snapshots SHALL remain unchanged and at most one matching-generation alias update SHALL succeed.
- **WHEN** a recipient copies a shared snapshot  
  **THEN** the copy SHALL have independent workspace authority without inheriting the source's publish permissions.

**Requirement: Exact validated publication**  
Publish SHALL revalidate the exact snapshot and registry/resource/dependency fingerprints. A store transaction SHALL make definition, closure, ACL, requested label and recoverable operation outcome visible together.

- **WHEN** a label already identifies another digest, capacity reservation fails, or authorization changes before commit  
  **THEN** the entire publication SHALL fail without partial visibility.
- **WHEN** publication succeeds  
  **THEN** it SHALL NOT attach anything to a Project or claim cross-store atomicity.

**Requirement: Retry-safe ordered lifecycle**  
The operation key SHALL be `(authorityKind, authorityId, epoch, authenticatedPrincipalId, operationId)`. Canonical intent SHALL bind kind, semantic target/task, draft digest and dependencies, excluding credentials and transient handles.

- **WHEN** a matching retry arrives after draft/prepared expiry or mutation-grant revocation  
  **THEN** authenticated outcome access and canonical comparison SHALL return the original minimal receipt before expired-data checks.
- **WHEN** the same key carries different intent  
  **THEN** it SHALL fail without mutation.
- **WHEN** cancel precedes admission/commit  
  **THEN** retained tombstones SHALL prevent late publication; cancel after commit SHALL report alreadyCommitted without deletion.
- **WHEN** a task is revoked after operation A commits  
  **THEN** A SHALL remain published while pending B and later publish attempts fail.
- **WHEN** disconnected or timed out  
  **THEN** callers SHALL reconcile outcomes; timeout SHALL NOT imply noncommit. Receipts/tombstones SHALL survive artifact TTL until epoch end.

**Requirement: Thin authorized discovery and delivery**  
Delegated routes SHALL use M0 transport principals, default-deny authorization and delivery-time checks. Schemas SHALL be available on demand; tools/list SHALL remain below 150000 total bytes and 36000 bytes per entry.

- **WHEN** data capacity is full during preparation  
  **THEN** same-channel cancel/revoke for admitted operations SHALL remain serviceable.
- **WHEN** access is revoked before queued delivery  
  **THEN** content SHALL be withheld; only separately authorized minimal outcomes may be returned.

## Tasks（≤13）

| # | Bounded task | Depends |
|---|---|---|
| 1 | After M0 archive, verify actual principal/ledger/channel seams and freeze M1 acceptance matrix | M0 archive |
| 2 | Define strict versioned DTOs, primitive registry, canonical encoding and digest vectors | 1 |
| 3 | Implement type/binding/output validation and pinned closure resolution | 2 |
| 4 | Add cycle/DAG/depth/expansion/resource-limit tests | 3 |
| 5 | Implement immutable private snapshots, read/copy grants, quotas and alias CAS | 2 |
| 6 | Implement provenance/permission checks and bounded immutable resource packing | 3 |
| 7 | Bind validate evidence to exact snapshot/registry/dependency/resource fingerprints | 4–6 |
| 8 | Implement transactional publication, label conflict and failure recovery | 7 |
| 9 | Integrate workspace ledger, retry ordering, cancellation/revoke and terminal retention | 5, 8 |
| 10 | Add authorized API dispatch/delivery and thin MCP discovery/schema routes | 9 |
| 11 | Exercise three falsifiers, quota exhaustion, privacy and same-channel control tests | 10 |
| 12 | Verify legacy compatibility, package refusal, unavailable future capabilities and unchanged tool budgets; document handoff | 11 |

## Source evidence / Risks

已讀共同 contract、BOUNDARIES family/e9、reviewed M0 design/spec，另核對：

- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/doc.rs`：版本拒絕已有先例，但 legacy parsing 明確 tolerant-drop。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/editor.rs`：apply 後 tidy，不適合作為嚴格 module validator。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/templates.rs`：既有 bundle 複製媒體／字型並使用 FillSlot，不能冒充新 provenance/permission 契約。
- API template routes 與 MCP schema/tools 已讀；既有 budget assertions 位於 schema.rs:592–594。

主要風險是 publish/outcome 原子可見性、資源 TOCTOU、digest 存在性洩漏，以及 M0 實作後介面 drift。未執行測試、CLI、網路或任何修改；上述為驗收計畫，不是通過證據。

### Critical Files for Implementation
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/modules.rs` — Proposed new strict definition kernel.
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/module_workspace.rs` — Proposed new private snapshot/publication lifecycle.
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-api/src/message.rs` — Additive typed authoring requests and outcomes.
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-mcp/src/schema.rs` — On-demand schemas and unchanged budget gates.
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-mcp/src/tools.rs` — Thin authoring dispatch and explicit unavailable capabilities.
