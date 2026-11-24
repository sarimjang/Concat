# M0 候選 C：shared-document-authority

規劃候選；僅擁有 document-authority，沿用 contract-v1，無契約修訂申請。未修改檔案、執行測試或啟動應用程式。

## proposal.md

### Why
現有 socket 認證只驗證 token；Hub 的 Task 沒有 principal，事件則向所有 subscriber 廣播。只新增安全的 `document.submit` 仍可從 legacy read、提前執行的 `search_later`、事件或輸出檔案繞過限制。另一方面，GUI 與 API 各持 Session；不能解除 ProjectLock 來假裝共享。

### What
先建立真實 transport principal 與全入口 default-deny，再交付最小垂直切片：受權 attach/read → server prepare → GUI Session 原子提交 → 畫面更新 → receipt 查詢／條件 undo。共享提交只接受 opacity-only `UpdateClip`、具 delete/ripple grant 的 `RemoveClips`、遞迴受限 `Batch`；GUI 原有編輯能力不縮減。

### Owns / References
- **Owns:** document-authority。
- **References:** project-ownership、clip-timing、keyframes、mcp-tool-surface。

### Non-goals
不建立 modules、draft workspace、runtime、executor、worker dispatch 或 visual-node UI；不修改時間政策、legacy `project.open`、ProjectLock、headless 行為；不宣稱跨 crash exactly-once。

### Capabilities
新增 live `documentHandle/sessionEpoch/documentRevision`、scoped read、prepared submission、operation receipts、operation cancel、task revoke、top-receipt undo。draft namespace 僅保留契約分離，不實作 draft store。

### Impact
跨 transport、Hub、API schema、GUI bridge、Session/history 與 MCP 接線；methods/schema append-only，不擴大既有工具預算。

## design.md

### D1．principal 是傳輸上下文，不是 JSON 欄位
重用 token mint/compare 與 JSON/gRPC 握手，加入 server-issued delegated credential；credential 輪換可維持經 server 確認的 principal 身分。owner 才能建立／撤銷 grant，delegated 不得取得 owner token。匿名模式保留舊行為，但拒絕共享 authority/delegation。

授權必須早於 `search_later` 和 dispatch；訂閱、延遲回覆、artifact 取得及事件送出另驗 resource scope。撤權後丟棄尚未送出的不再授權資料，只保留 canonical 最小 outcome-read。拒絕「只過濾 tools/list」方案，因直接 RPC 仍可繞行。

### D2．沿用 GUI 派送，但新增必回覆 bridge
`on_ui_gated` 現在會靜默丟棄 stale callback；新 bridge 必須對排程失敗、Shell 消失、換專案及關窗完成 reply。Hub 不同步阻塞等 GUI，避免取消／查詢被卡住。Session 擁有穩定 authorityId；attach handle 不是 ledger identity。read 回 scope 投影，不直接洩露完整 `EditorView`、媒體路徑或未授權依賴。

拒絕另開 API Session；保留同 folder 的 legacy open 拒絕與鎖。

### D3．窄指令、完整效果
以 immutable snapshot 和既有 `Editor::staged` 準備；不接受 caller 提交「已驗證 Project」。遞迴限制 command 數、深度、bytes；prepared store 限 count/bytes/lifetime。preparedHandle 綁 caller、epoch、baseRevision、payloadDigest、dependency fingerprint。

完整 diff 包含 tidy、linkage、ripple 與刪除引用；任何未授權改變整批拒絕。新增保留 live history 的 staged-install 接縫，不能以 staged Editor 替換 live Editor。相較 UI thread 重新跑整批指令，此方案縮小提交臨界區；代價是必須證明安裝與 history 語意一致。

### D4．同一 authority 排序所有持久變更
public revision 與 private dirty/saved 分離。apply/apply_within、set_video、SelectTimeline、實際 undo/redo、真正 rename 均納入；wrapper 不重複計數，selection/playhead/scroll/end_gesture 不計。`prepare_save` 改名亦須失效舊提案。

commit 在同一序列點重驗認證／grant、task revoke、cancel、epoch/base/dependencies、完整 diff，再安裝、記 history/revision/receipt，最後發事件。拒絕先檢查再排隊安裝。

### D5．結果權限與修改權限分離
ledger key 固定 `(authorityKind, authorityId, epoch, authenticatedPrincipalId, operationId)`；digest 綁 kind、semantic target/task、base、canonical intent/dependencies，不綁 credential/preparedHandle。同 ID 同 digest 回原 receipt，異 digest collision；容量滿拒新不淘汰。

operation cancel 與 commit 排序；task revoke 阻止所有後續未提交工作，不撤銷已提交 A。仍認證的原 principal／授權 lead 可讀最小 receipt 至 epoch 結束，不能藉此讀 snapshot。timeout 不是未提交證明；關窗回終態或 sessionChanged。receipt undo 只允許頂端且沒有後續 revision。

### 因果鏈與反證
1. **認證上下文 → 全入口授權 → 不洩漏。** 真 loopback delegated 偽造 actorId、走 legacy/search、猜 artifact、撤權前排隊事件；若讀到一筆 scope 外資料即推翻。
2. **immutable prepare → 完整 diff → 原子重驗。** barrier 後插入 GUI edit／revoke，或 RemoveClips ripple 越界；若部分修改、history 增加或 stale 成功即推翻。
3. **穩定 namespace → receipt 與 commit 同步 → 可安全對帳。** 丟 reply、換 credential、task 到期、關窗競態；若重試多一筆 history、跨 caller 取結果，或 undo 撤掉新 GUI 修改即推翻。

## specs/document-authority/spec.md

### ADDED Requirements

#### Requirement: Authenticated dispatch-wide access
The system SHALL derive principals from transport authentication and deny delegated RPC, event and artifact access unless explicitly authorized. Shared authority SHALL be unavailable anonymously.

##### Scenario: Direct legacy bypass
- **WHEN** a delegated connection invokes legacy read/export or an asynchronous search without permission
- **THEN** access SHALL fail before data access or work admission.

##### Scenario: Revoked queued event
- **WHEN** read permission is revoked before an event is emitted
- **THEN** unauthorized queued content SHALL NOT be delivered.

#### Requirement: Authoritative session and scoped reads
Handles SHALL bind caller and live epoch. Reads SHALL expose only authorized objects/properties. All persistent GUI changes SHALL participate in public revision sequencing without weakening ProjectLock.

##### Scenario: Rename after read
- **WHEN** prepare_save changes the name after a caller reads revision R
- **THEN** a new submission based on R SHALL fail with revisionConflict.

#### Requirement: Bounded server-prepared atomic mutation
Shared submission SHALL accept only opacity-only UpdateClip, explicitly authorized RemoveClips and recursively bounded Batch. Preparation SHALL be server-owned; commit SHALL validate the complete resulting diff atomically.

##### Scenario: Indirect ripple escape
- **WHEN** deletion would move an unauthorized clip
- **THEN** the entire operation SHALL fail without changing document or history.

#### Requirement: Same-epoch operation receipts
The canonical ledger namespace and payloadDigest bindings SHALL apply. Matching retries SHALL return the original minimal receipt; collisions SHALL fail. Capacity exhaustion SHALL reject new operations without evicting retryable identities.

##### Scenario: Expired mutation grant
- **WHEN** a committed reply is lost and its mutation grant expires
- **THEN** the still-authenticated original principal SHALL retain minimal outcome-read, but not snapshot access.

##### Scenario: Credential rotation
- **WHEN** reauthentication establishes the same principal within the live epoch
- **THEN** receipt identity SHALL remain unchanged; matching actor labels alone SHALL grant nothing.

#### Requirement: Ordered cancellation, revocation and undo
Cancellation SHALL affect one operation; revocation SHALL block every subsequent uncommitted operation for the task. Conditional receipt undo SHALL require the current top history batch and no intervening document revision.

##### Scenario: A committed, B preparing
- **WHEN** task T is revoked
- **THEN** A SHALL remain committed, B SHALL be rejected, and authorized minimal summaries SHALL remain readable.

#### Requirement: Defined lifecycle outcomes
Close, replacement and scheduling failure SHALL resolve pending bridge requests. A timeout SHALL NOT assert that no commit occurred.

##### Scenario: Timeout after commit
- **WHEN** commit wins but the response deadline expires
- **THEN** same-epoch outcome lookup SHALL recover the committed receipt without another mutation.

## tasks.md

以下均為未執行任務；依序形成安全垂直切片。

| # | 有界任務／驗證 | 依賴 |
|---|---|---|
| 1 | 盤點 Session 持久 mutation、全部 transport/async/event/artifact 入口，建立拒絕矩陣與測試定位。 | — |
| 2 | JSON/gRPC 認證產生 principal；owner-only delegation/grant 管理；真 loopback 測 owner/delegated/invalid/anonymous。 | 1 |
| 3 | Hub/API 提前分支 default-deny；scope 投影、事件送出與 artifact 存取檢查；驗證撤權及猜 ID。 | 2 |
| 4 | Session authorityId/epoch/public revision；逐列測 apply、gesture、timeline、rename、undo/redo、UI-only。 | 1 |
| 5 | 可回覆 GUI bridge、attach/read、關窗／換專案終態；確認不另開 Session、不解除鎖。 | 3,4 |
| 6 | opacity/remove/recursive Batch 嚴格輸入驗證及 configured quotas；拒未知欄位／其他 patch。 | 5 |
| 7 | immutable snapshot、server preparation、handle binding、完整 diff；測 ripple/tidy/linkage scope escape。 | 6 |
| 8 | 保留 history 的 staged install；原子前置重驗、revision、receipt 預留；競爭只一成功、一 history。 | 7 |
| 9 | canonical digest/ledger、lookup、同 ID collision、容量拒新；測 reattach、雙 principal、credential rotation。 | 8 |
| 10 | operation cancel/task revoke/deadline 排序；barrier 驗證 A committed/B pending、晚到結果與 timeout。 | 9 |
| 11 | receipt undo 的頂端 history 身分及 revision gate；測後續 rename/edit/undo/redo 均保護新狀態。 | 10 |
| 12 | append-only API/schema/MCP 接線及 principal-filtered tools/list；總量 <150000、單工具 <36000 bytes。 | 11 |
| 13 | 隔離 GUI 普通片段 journey：讀取→prepare→提交→畫面→receipt→undo；補 legacy owner/headless/鎖回歸。 | 12 |

### 來源與風險

- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-server/src/grpc.rs`：與 JSON 共用政策，不能遺漏 streaming subscriptions。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-api/src/message.rs`、`/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-api/src/rpc.rs`：既有 wire contract；新輸入嚴格化不可破壞 legacy。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/editor.rs`：已有 staged editor，未見現成 staged-install API；history 保存是主要實作風險。

限制是 configured contracts，不是效能承諾；測試與 CLI 驗證仍待後續授權執行。

### Critical Files for Implementation
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-server/src/json.rs — 握手 principal 與事件出口。
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-server/src/hub.rs — 全入口授權、提前分支與非阻塞回覆。
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-api/src/lib.rs — legacy dispatch、scoped authority 接線。
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/session.rs — public revision、原子提交與 history。
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat/src/host.rs — 真 GUI Session bridge 與生命週期終態。
