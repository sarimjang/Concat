# M0 候選：shared-document-authority

狀態：獨立規劃候選；僅讀取來源，未修改、執行測試或啟動應用。沿用 contract-v1，無契約修訂申請。

## Proposal

### Why
現有 socket 認證只驗 token；Hub 的 Task 沒有 principal，事件直接廣播。API 自有 Session，不能代表視窗文件。直接放行 legacy edit 或複製 GUI 文件，會造成越權或第二份權威。

### What
新增受認證的 document attach/read/prepare/submit、operation outcome/cancel、task grant/revoke、receipt undo。共享提交只開放 opacity-only `UpdateClip`、具 delete/ripple 權限的 `RemoveClips`、遞迴有界 `Batch`。所有提交落在真正 GUI Session，成功後同步既有畫面更新。

### Owns / References
- **Owns**：document-authority。
- **References**：project-ownership、clip-timing、keyframes、mcp-tool-surface。
- **Capabilities**：新增 document-authority；不修改被 reference capability 的規則。
- **Non-goals**：modules、executor、worker dispatch、視覺節點 UI、跨 crash exactly-once、選擇性補償 undo。
- **Impact**：追加 API/RPC/schema；保留 ProjectLock、legacy project.open 拒絕與 trusted-owner/headless 行為，不建立第二套 server。

## Design

### D1．認證上下文隨呼叫與訂閱傳遞
JSON 握手及 gRPC interceptor 將 credential 解析為不可由 payload 覆寫的 principal；Hub Task、延後回覆與 subscriber 都攜帶此上下文。owner 發行獨立 delegated credential，綁 principal/task/document/epoch，不轉交 master token。入口授權必須早於 `search_later`、dispatch 與任何資料讀取；事件送出時重驗 scope，未知 RPC/event/artifact 預設拒絕。匿名入口不支援新能力。

**理由／替代**：僅篩 MCP 工具清單擋不住 raw RPC；僅驗共用 token 無法區分委派者。

### D2．Session 唯一權威，Studio 只負責呈現
Session 新增公開 epoch/revision，不拿 private dirty counter 或 Studio revision 代替。持久 apply、undo/redo、active timeline、實際 rename 推進公開版本；selection/playhead/scroll 不推進。snapshot 與 commit 前先處理既有 inspector pending commit，再檢查 base；這些使用者編輯不是被拒 agent 操作的副作用。

Hub 採類似 `search_later` 的延後回覆分支，不阻塞 API actor 等 UI。新增帶 reply guard 的 UI bridge；不能沿用 `Shell::with`／stale callback 靜默丟棄。成功安裝後共用 Studio 的 `after_change`、preview echo 清理及 publish。

**理由／替代**：另開 API Session 或只呼叫 Session、不更新 Studio，都不能完成真實 GUI 整合。

### D3．可信準備結果，一次安裝
從 authority 取得 immutable snapshot，server off-thread 使用 `Editor::staged` 執行嚴格新入口語法；未知欄位、非 opacity patch、超限巢狀 Batch 全拒。完整 diff 包含 tidy、linkage、字幕／overlay 刪除等間接效果；read projection 不回傳整份 EditorView。

新增窄型別 prepared-install seam，保存 live history、mint、gesture 邊界；不得以 staged Editor 取代 live Editor。提交點重驗 principal、grant、task、epoch、base、dependency fingerprint、完整 diff，才一起安裝 history/revision/receipt。preparedHandle 綁 caller/base/digest，設 count/bytes/lifetime 限額。

**理由／替代**：只驗輸入 clipIds 漏掉 ripple；現場重跑 commands 不是已驗 stage 的原子安裝。

### D4．結果身分與撤銷分開
ledger 使用契約的五元 namespace，digest 由 server canonical intent 計算，不含 credential/preparedHandle。先查可讀既有 receipt，再判新 mutation 權限；滿額拒新，不淘汰。mutation grant 撤銷後仍認證的原 principal／授權 lead 可讀最小 outcome。

cancel、task revoke、commit 在同 authority 排序；task 撤銷不因 A 已提交而放過 B。receipt undo 必須同時符合頂端 history identity 與無後續 revision；no-op receipt 不得撤掉前人的 history。timeout 回可查詢的未確定結果，不聲稱未提交；close／換文件結束等待並回 `sessionChanged`。

**理由／替代**：taskId 去重會吞掉第二個操作；全域連續 Undo 會撤掉使用者工作。

## Causal chains

1. **現有 token 無角色 → principal 貫穿 Hub／訂閱 → delegated 無 legacy 旁路。**  
   反證測試：真 loopback delegated 直接呼叫 legacy read/export、偽造 actorId、訂閱其他文件事件；任一資料外洩即推翻方案。

2. **GUI 有 pending inspector edit → flush 後取得／檢查 revision → stale stage 不覆蓋人類修改。**  
   反證測試：prepare 後排入 knob commit，再 submit；必須 conflict、保留 knob 修改，且沒有 agent history entry。

3. **RemoveClips 有間接效果 → stage 完整 diff 授權 → 越界整批拒絕。**  
   反證測試：主軌刪除牽動未授權字幕／overlay；文件、history、公開 revision 不因 agent 提案改變；擴足授權後只產生一個可 undo batch。

## Spec delta：document-authority

### ADDED Requirement: Authenticated dispatch-wide authority
The system SHALL derive principal identity from transport authentication and deny delegated RPC, event and artifact access unless explicitly granted. Anonymous callers SHALL NOT use shared authority.

#### Scenario: Transport identity cannot be forged
- **WHEN** a delegated JSON or gRPC caller supplies an owner actorId and invokes legacy edit.apply
- **THEN** access SHALL be refused before document access.

### ADDED Requirement: Live Session identity and revision
A documentHandle SHALL identify an authorized live Session and sessionEpoch. Persistent mutations SHALL advance documentRevision at the Session boundary; transient UI state SHALL NOT.

#### Scenario: Pending GUI edit invalidates preparation
- **WHEN** an inspector commit advances the revision before prepared installation
- **THEN** installation SHALL return revisionConflict and preserve that GUI edit.

### ADDED Requirement: Bounded trusted staged submission
Shared submission SHALL accept only opacity-only UpdateClip, authorized RemoveClips and bounded recursive Batch. The server SHALL prepare the result and authorize its complete persistent diff before atomic installation.

#### Scenario: Indirect deletion exceeds scope
- **WHEN** ripple deletes an unauthorized linked object
- **THEN** the entire proposed batch SHALL fail with scopeViolation and add no history entry.

### ADDED Requirement: Epoch-qualified operation outcomes
The ledger SHALL use `(authorityKind, authorityId, epoch, authenticatedPrincipalId, operationId)`. Matching digest retries SHALL return the original receipt; collisions SHALL fail. Capacity exhaustion SHALL reject new operations.

#### Scenario: Receipt survives mutation expiry
- **WHEN** a committed reply is lost and the mutation grant expires
- **THEN** the authenticated original principal SHALL retrieve only its minimal receipt without regaining snapshot access.

#### Scenario: Credential rotation
- **WHEN** reauthentication verifies the same principal within the same epoch
- **THEN** receipt identity SHALL remain unchanged; matching display names SHALL confer no access.

### ADDED Requirement: Ordered termination and conditional undo
Cancel, task revoke and commit SHALL be authority-ordered. Receipt undo SHALL require the current top batch and no intervening revision. Timeout SHALL NOT imply noncommit.

#### Scenario: Revocation after an earlier commit
- **WHEN** task T has committed A and pending B and T is revoked
- **THEN** A SHALL remain, B and subsequent operations SHALL be refused, and readable receipt summaries SHALL be returned.

#### Scenario: Window closes during delivery
- **WHEN** the Session closes before a bridge request finishes
- **THEN** waiting SHALL terminate with a known outcome or sessionChanged.

#### Scenario: Later user edit prevents undo
- **WHEN** a user edit follows a receipt's commit revision
- **THEN** receipt undo SHALL return undoConflict without changing history.

## Tasks

| # | 有界工作與驗收 | 依賴 |
|---|---|---|
| 1 | 盤點 Session／Studio 所有持久入口及 pending commit；建立 revision/no-op 分類測試表 | — |
| 2 | 追加嚴格 document DTO、錯誤、limits 與 canonical digest 規則；legacy schema 不變 | 1 |
| 3 | JSON／gRPC credential→principal；owner 發行／輪換 delegated credential；真握手負例 | 2 |
| 4 | principal 貫穿 Hub，授權先於 search_later；事件／artifact default-deny；read projection | 3 |
| 5 | Session 公開 identity/revision；apply wrappers 不重複計數，rename／undo／tab 測試 | 1–2 |
| 6 | reply-bearing UI bridge 與非阻塞 Hub 分支；attach/read 指向 Studio.session；close/deadline 測試 | 4–5 |
| 7 | 嚴格命令子集、server snapshot preparation、完整 diff、prepared quota／binding | 6 |
| 8 | 窄 prepared-install API；保留 mint/history，原子重驗並安裝 receipt；雙 caller barrier 測試 | 7 |
| 9 | ledger retry/collision/full、重認證與 expiry 後 outcome-read 測試 | 8 |
| 10 | operation cancel／task revoke 排序；A committed/B pending 與遲到結果測試 | 9 |
| 11 | top-receipt undo；gesture、no-op、後續 rename／tab／user edit 保護測試 | 10 |
| 12 | Studio 更新接線、精簡 MCP 工具與 schema parity；隔離 GUI journey、legacy/headless 回歸及既有工具預算 | 11 |

## Source evidence / risks

以下均為已讀來源；路徑為絕對路徑。

- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-server/src/json.rs`：驗 token 後直接 `hub.call`、自動全事件訂閱；須補真 principal。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-server/src/grpc.rs`：Bearer interceptor 與訂閱亦須一致，不能只修 JSON。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-api/src/lib.rs`：自有 sessions map 與 legacy dispatch；共享 GUI 分支不可落入 `session_mut(path)`。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/editor.rs`：已有 staged、tidy、HDR 與 gesture history；prepared-install 是最高風險新增接縫，需證明不丟 history/mint。
- 配額是配置契約，不是效能保證；M0 不引入 executor，也不承諾防禦同 UID 惡意程序。

### Critical Files for Implementation
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/session.rs` - 唯一公開版本、提交與 receipt 排序。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat/src/host.rs` - 可回覆、可終止的 GUI bridge。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat/src/studio/edit.rs` - pending commit、history 與畫面更新整合。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-server/src/hub.rs` - principal-aware dispatch、非阻塞回覆與事件隔離。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/editor.rs` - 可信 staged result 的保守原子安裝。
