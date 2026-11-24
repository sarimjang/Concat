# IndependentM0PlanB：shared-document-authority

## Proposal

**Why**  
現有 GUI 與 API 各持 Session；Hub 雖序列派送，不能代表 GUI 文件交易。JSON 握手只驗單一 token，事件直接廣播；UI callback 在關窗或 epoch 改變時可靜默丟棄。直接加入 submit 會造成權限繞路、失去回覆後重複修改，以及「文件已改、receipt 未記」的裂縫。

**What**  
新增 authenticated principal、GUI document attachment、公開 revision、server-prepared staged commit、同 epoch receipts、operation cancel／task revoke 與條件式 receipt undo。M0 只開放 opacity-only `UpdateClip`、具 delete/ripple grant 的 `RemoveClips`、遞迴受限 `Batch`。

**Owns** document-authority。  
**References** project-ownership、clip-timing、keyframes、mcp-tool-surface。  
**Non-goals** module、draft store、publish 實作、executor、runtime worker、presence／visual-node UI、跨 crash exactly-once；不改 legacy project.open、ProjectLock、headless 行為。  
**Capabilities** 僅新增 document-authority；沿用 contract-v1 名稱，無 amendment 請求。  
**Impact** transport→Hub→API→GUI bridge→Session／Editor；RPC/schema append-only。所有限額為配置契約，不是效能承諾。

## Design：五項具體選擇

1. **principal 隨可信 envelope 傳遞，不放 Request payload。**  
   JSON／Unix／gRPC 認證建立 owner 或 delegated 身分；授權必須先於 `search_later`、dispatch、subscription、artifact 存取。delegated 全面 default-deny，tools/list 篩選不取代授權；匿名模式禁止新能力。替代「只保護新 RPC」會留下 legacy 與事件旁路。owner 才能簽發 caller/document/epoch/task 綁定 grant，credential 不進作品與一般 log。

2. **GUI Session 為唯一提交點，bridge 必須可回覆。**  
   重用 UI 派送，但新增有界 outstanding requests 與 reply guard；排程失敗、關窗、換專案均終結等待。穩定 authorityId 不隨 attach 改變，sessionEpoch 不直接沿用可在重啟歸零的程序計數。公開 revision 與 dirty/saved 分離：成功 apply/apply_within 一次、實際 undo/redo、改名各推進；set_video／SelectTimeline 經共同出口計一次，純 UI、同名保存不加。替代第二份 Session 會破壞所有權。

3. **先完整 staging，再一次安裝；不以 rollback 假裝交易。**  
   server 從 immutable snapshot 執行既有命令及 tidy 等後處理，檢查完整持久 diff，包括 ripple、linkage、marker、keyframe 等間接變化。preparedHandle 綁 caller/epoch/base/payload/dependencies，配置 count/bytes/lifetime 及 Batch depth/count/bytes 限額。提交點重驗 grant、期限、撤銷、版本與 fingerprint；預先備妥 history／receipt 所需資料，再以無可恢復失敗的安裝區段更新整體狀態。不能只換 Project 而遺失 history；不接受 worker 自稱 validated。

4. **receipt 是提交結果，不是送達證明。**  
   ledger 使用完整 canonical namespace，digest 不綁 credential／preparedHandle。先驗身分及 outcome-read、查重，再驗新 mutation grant；同 ID 同 digest 回原結果，異 digest 拒絕。新操作先保留 ledger 容量；滿額拒新、不淘汰舊 ID。事件在安裝後送出，掉事件／掉 reply 不反轉 commit。timeout 只表示等待結束，仍須 outcome lookup；epoch 已消失回 unknownSession／sessionChanged，不宣稱未提交。

5. **cancel、revoke、undo 都在 authority 排序。**  
   準備不可阻塞 Hub 至 cancel 無法抵達。cancel 贏則不安裝，commit 贏回 alreadyCommitted；task revoke 保留已提交 A，拒絕 B 與晚到結果。仍認證原 principal／授權 lead 可讀最小 receipt 至 epoch 結束，不能因此讀 snapshot。receipt undo 另需當下授權，核對 history 頂端及 commitRevision；rename 等非 history revision 也阻止 undo。Undo 本身有 operation receipt，舊 commit receipt 不改寫。

## Causal chains 與可推翻測試

- **先改文件再記 receipt → reply／記錄失敗 → 重送再改。**  
  在 staging、容量預留、安裝前注入失敗，斷言 document/history/revision 不變；安裝後丟 reply，再送同 ID，斷言僅一 history 與原 receipt。任何半提交即推翻設計。

- **只驗 clipIds → ripple／後處理觸及 scope 外 → 未授權持久修改。**  
  以合法 opacity 加越界 ripple 組成 nested Batch；整批應拒絕，序列化文件、history、revision 完全不變。再給完整 scope，同批應一次成功。

- **等待準備阻塞 revoke／UI 丟 callback → 晚到 commit 或永久 pending。**  
  barrier 控制 A commit、B prepare、revoke、關窗的排列；A 保留、B 拒絕、所有等待在配置期限內結束。另插入 rename 後 receipt undo，應 undoConflict；若撤掉較新狀態即失敗。

## ADDED Requirements — English examples

### Requirement: Authenticated authoritative attachment
The system SHALL bind documentHandle to an authenticated principal and the actual live Session, preserving legacy ownership behavior.

#### Scenario: Transport and isolation
- **WHEN** owner, delegated and invalid credentials connect through real loopback authentication
- **THEN** only authorized attachment SHALL succeed; delegated legacy RPCs, unauthorized events and artifacts SHALL disclose no data.
- **AND** anonymous automation SHALL NOT expose shared authority.

### Requirement: Public revision coverage
Persistent Session mutations SHALL participate in one public revision sequence independently of dirty tracking.

#### Scenario: Rename versus UI movement
- **WHEN** prepare_save changes the name and the user subsequently moves the playhead
- **THEN** only the rename SHALL advance documentRevision and invalidate an older baseRevision.

### Requirement: Atomic bounded staged submission
The system SHALL accept only the M0 command subset and SHALL validate the complete staged effect before atomically installing document, history, revision and receipt.

#### Scenario: Two competing batches
- **WHEN** two different operations target the same baseRevision
- **THEN** at most one SHALL commit; the other SHALL receive revisionConflict without partial changes.
- **AND** unknown patch fields, excessive nesting and forged prepared handles SHALL be rejected.

### Requirement: Same-epoch retry and outcome access
Receipts SHALL use the canonical namespace and digest rules; capacity exhaustion SHALL reject new operations without evicting retryable identities.

#### Scenario: Lost reply after grant expiry
- **WHEN** a committed reply is lost and mutation permission expires
- **THEN** the still-authenticated original principal SHALL retrieve the minimal original receipt without another history entry or snapshot access.
- **AND** another principal using the same operationId SHALL NOT inherit that receipt.

### Requirement: Ordered cancellation and conditional undo
Cancellation, task revocation and conditional receipt undo SHALL be ordered by the same authority.

#### Scenario: Revoke after partial task completion
- **WHEN** A has committed and B is preparing for the same task
- **THEN** revocation SHALL preserve A and reject B and subsequent task mutations.

#### Scenario: Protected history and closing session
- **WHEN** any later document revision exists
- **THEN** receipt undo SHALL return undoConflict.
- **WHEN** the window closes while a request is outstanding
- **THEN** the request SHALL terminate with a defined outcome or sessionChanged; timeout SHALL NOT imply non-commit.

## Tasks（12 項；括號為依賴）

1. 盤點 Session 持久寫入、transport／event／artifact 入口，建立 mutation 與拒絕矩陣。
2. 建立 principal／grant 型別、真握手與 credential rotation 測試。（1）
3. 接通 dispatch-wide default-deny、subscription／artifact 過濾及 outcome-read。（2）
4. 建立 authorityId／epoch／handle 與 public revision，共同出口回歸測試。（1）
5. 實作有界、可回覆 GUI bridge 與 close／switch／schedule-failure 終態。（2–4）
6. 定義嚴格 M0 command DTO、canonical digest、Batch／prepared 配額。（3–5）
7. 建立 server staging、完整 diff、dependency fingerprint 與 history 安裝接縫。（6）
8. 加入 ledger 預留、原子安裝、查重／collision／容量測試。（7）
9. 排序 operation cancel、task revoke、deadline；用 barrier 驗證晚到結果。（8）
10. 加入具獨立 operationId 的 top-receipt undo，測 rename／gesture／redo 干擾。（9）
11. append-only RPC/replies/schema/MCP 接線；驗 parity、未知欄位及 tools/list `<150000`、單工具 `<36000` bytes。（10）
12. 隔離 GUI journey：同 Session 畫面更新、兩 caller、掉 reply、關窗、鎖及 headless 回歸；執行三條 failure-injection chains。（11）

## Source grounding／風險

以下均為本次直接讀取，未執行程式或驗證測試：

- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/session.rs`：`apply_within` 現在每次成功加 private revision；`prepare_save` 可改名卻未加它，不能直接公開該計數。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat/src/host.rs`：`Shell::with`、`on_ui_gated` 可無回覆退出；現有 PROJECT_EPOCH 僅程序內防晚到結果。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-server/src/json.rs`、`grpc.rs`：單 token 認證後呼叫無 principal 的 `hub.call`，subscription 無 scope。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-api/src/lib.rs`、`rpc.rs`：API 自持 Session map／OpenProjects；JSON-RPC id 只是回覆關聯，不是 operationId。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/editor.rs`：history、gesture、tidy 與 HDR 後處理集中於 `apply_within`；staging 必須保持其語意。

最大風險是安裝接縫破壞既有 history、非同步前置派送漏授權、Hub 等待造成 cancel 飢餓。原子性保證限同 live epoch 的受控失敗；panic-abort／程序崩潰不提升為 durable transaction。

### Critical Files for Implementation
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/session.rs — 公開 revision、提交與 receipt undo 權威。
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat/src/host.rs — 真 GUI Session bridge 與關閉終態。
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-server/src/hub.rs — principal 派送、事件隔離與非阻塞提交。
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-server/src/json.rs — 真認證與 caller 身分接線。
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/editor.rs — 保留 history／後處理語意的 staged install。
