# agent-execution-v1 — bounded optional execution contract

Planning only。M0/M1/M2-wide/M3是前置planned contracts，未實作前不可宣告available。M4 registry可選，單agent完整authoring不依賴M5。此稿不授權provider/model/egress呼叫、任意executor或OS sandbox。

## 1. Identities and strict data

所有v1 DTO strict reject unknown fields/duplicate keys、unsupported versions及size/depth超限。Run/Task/Attempt/outputs都不含任意Project replacement、executable code、host path或credential。

| Record | Required fields / authority |
|---|---|
| RunV1 | runId、executionServiceId/epoch、ownerPrincipal、immutable dagDigest/tasks、document authority/id/epoch（若使用）、executor/config fingerprint、consent policy fingerprint、limits/accountingScope、state/sequence/outcome |
| TaskSpecV1 | logicalTaskId（run內不可重用）、kind worker-author/host-publish/host-integrate、semantic target、dependency selectors、initial input refs/readset、allowed read/tool scopes、closed output contract、acceptance policy、timeoutMs/maxAttempts |
| AttemptV1 | attemptId、logicalTaskId/ordinal、input/dependency digest、authenticated principal、executor invocation/dispatch nonce、fence、authority enrollments、operation refs、reservations、execution/disposition/settlement states |
| Enrollment | authorityKind/id/epoch、authorityTaskId、principalId、grant refs、authorized outcome-reader identity、pending/active/revokedAck/unknown state；before usable grant必journal |
| Output | closed union：draftResult、proposedIntent、diagnosticResult、publishedDefinitionOutcome、documentCommitOutcome、previewArtifactRef（conditional capability）。每項含authority-qualified identity/digest/schema，角色矩陣如下；worker不能提交host-only outcome |
| Dependency | predecessor logicalTaskId、output slot/type、accepted immutable digest、必要authority receipt identity與read sharing；不是process exit |
| Readset | initial snapshot plus broker-recorded actual reads：authority/epoch/revision、semantic anchors、definition/resource/runtime fingerprints；worker不可自行縮小 |

DAG中的DependencySpec固定producer logicalTaskId/output slot/expected schema；尚未知的output digest不偽裝成start時已知。Producer通過acceptance後，journal一次綁定DependencyBinding的accepted result identity/digest/authority ref/read grant；binding不可替換，這不是model改DAG。Failed/expired/revoked dependency另呈availability，不能用同logicalTaskId悄悄換輸出。

### Dependency availability and reducer outcomes

DependencyBinding指向實際授權copy/ref，不因原來源handle過期就忽略仍有效的獨立copy，也不把內容digest當存在性證據。接受事實/receipt永不因後來expiry改寫，availability另為available/authBlocked/expired/missing/epochChanged/unknown。

| 使用前或尚未consumed時的新availability | Successor / Run處理 |
|---|---|
| authBlocked，bound object仍存在且epoch/identity未變 | successor→needsReview(reason=authorization)，不得dispatch；owner明示恢復scope後重新驗同binding才可回ready；已revoked attempt需fresh enrollment/attempt，不復活authorityTaskId |
| expired/missing/epochChanged，無另一個已綁定且獲授權的有效copy | successor→needsReplan（只將此task在本run標terminal），descendants→dependencyFailed；必須新run/input capture，不能讓已accepted producer換結果或同op重新render |
| unknown（authority暫不可查） | successor維持blocked(reason=reconciliation)，Run→reconciling，保留相關reservations；不能猜是expired或available |

本版選擇branch-local failure，不採implicit fail-fast：不相關branches可在既有授權/limits/deadlines下繼續dispatch、完成或commit；只有受影響task及其descendants停止。全run cancellation仍是另明示操作。Run要等所有required tasks有terminal結果，不能因一條branch needsReplan立刻finished。reconciling本身不是全局dispatch fence；restart recovery、corrupt accounting或run cancellation的全局fence另行檢查，不被branch-local continuation繞過。

needsReview/reconciliation都有ExecutionProfile明示finite reviewTimeoutMs，計時不因inspect重設；到期轉failed(reason=reviewTimeout)，descendants→dependencyFailed。若bound input在successor執行中失效，先fence其attempt並按上述規則處理；已commit facts仍保留，work/cost另drain。所有required tasks都有結果後：全數accepted/verified host success才是success；有accepted或known commit且其他未滿足為partial；完全無成果為failed。User取消用cancelled並另列partialEffects/known commits；unknown資源結算不被terminal execution outcome掩蓋。Terminal summary必另外保留unknownOperationEffects（authority/epoch/principal/operationId、intent digest、last observation/reconcile state），與unknown billing/resource settlement分欄。reviewTimeout只停止等待/該branch排程，不是未commit證據，也不停止可授權的outcome reconciliation。之後查到late verified receipt可更新known-effects/unknown-effects與原operation事實，但不接受fenced worker result、不釋放dependency、不redispatch；原execution outcome及finished時的result facts維持immutable，以附加reconciliation observation呈現後知的effects。Finished run之後artifact到期只改availability，不回寫原成功事實。

### Kind/output matrix and verified outcomes

| Task kind | Accepted output variants | Receipt gate |
|---|---|---|
| worker-author | draftResult/proposedIntent/diagnosticResult；previewArtifactRef僅在下述M2-sharing capability真的available時 | Draft/intent不是commit證據；worker回host-only tag立即拒絕 |
| host-publish | publishedDefinitionOutcome | trusted host直接對M1查驗，含workspace authority/id/epoch、principalId/operationId、canonical-intent digest、minimal receipt ref、definitionDigest/publication identity、status committed或noEffect |
| host-integrate | documentCommitOutcome | trusted host直接對M0/M3查驗，含document authority/id/epoch、principalId/operationId、canonical-intent digest、minimal receipt ref、status committed或noEffect；commitRevision/historyEntryId只依真receipt條件帶入，不自行補造 |

未對帳的host outcome存在OperationObservation（qualified operation ref＋unknown/pending reason），不是可接受的Output；不能綁dependency或把task標committed。查到正式receipt後才產生immutable outcome output。DependencySpec對receipt可要求committed或successIncludingNoEffect（必明示）；noEffect不能滿足前者、也不產生可undo的假history。DAG admission須驗producer accepted-output type/status集合是每個dependency要求的子集；不符合就拒絕plan，不能留下永遠等不到committed的edge。Same-epoch lookup仍只回既有最小結果，不重建資料。

Task/Run labels只顯示。logicalTaskId不是M0 taskId；broker把enrollment.authorityTaskId填入既有intent.taskId。每attempt每authority獨立配置不可重用task authorization ID，已revoked身份不復活。operationId沿底層namespace，不等於任何task/attempt ID。

M5 runtime start/outcome使用自己的agent-execution authority namespace：serviceId/epoch/principal/operationId＋canonical intent digest。Start replay先auth/minimal-outcome-read與ledger比較，後檢新grant/expiry；same ID不同intent拒絕。Intent含DAG/input/config/consent policy/limits，不含credentials或temporary handles。此journal不取代document/workspace ledger。

## 2. Execution graph and reducer

DAG在admission固定；cycle、node/edge/depth/expanded work與bytes分開檢查。No worker spawning/new tasks/dynamic DAG edits；改plan或替換已accepted output需新run。Ready順序採stable topological rank、logicalTaskId tie；integration order固定，不以誰先回來決定覆寫。

Run execution：proposed→admitted→running，running/reconciling可依未解對帳事件互轉，最後finished；outcome為success/partial/failed/cancelled；resource settlement獨立held/draining/unknown/settled。Task：blocked→ready→executing→validating→accepted（host receipt為committed才另標committed；noEffect僅在task acceptance允許時accepted/noChange，不造commit/history），或needsReview/needsReplan/failed/cancelled/dependencyFailed。Attempt execution：reserved→dispatchPending→running→resultReceived→finished，ambiguous為unknown；disposition=pending/accepted/rejected/superseded，settlement另列。Only validated accepted output釋放依賴，且使用時仍需read rights/存在性檢查。

所有外部ack、completion、timer、review及revoke回覆作有序事件交單一reducer；replay state不重發side effects。Deadline是等待/停止排程條件，不是未執行/未提交證據。Model輸出不因此可重現。

## 3. Trusted broker and actual worker contexts

初期只准approved broker-owned model/tool loop，每attempt獨立conversation、context與真authenticated transport principal。Credential由trusted plumbing持有，不進model messages。Broker、auth issuer、underlying authorities、approved adapter/provider transport是trusted computing base；model、Project文字/metadata、tool args與outputs是不可信資料。惡意same-UID process/compromised broker/arbitrary executable agent不在此威脅模型；不得宣稱OS隔離。

Provider配置固定endpoint/model/adapter版本、credential reference、data categories/egress consent、request/output limits及lookup/cancel/accounting能力。Default off/unconfigured不dispatch。Native shell/fs/browser/plugin/provider-hosted tools/extra MCP connections須由實作關閉，不靠prompt禁用；無法enforce的adapter不可用。Redirect或config變更必重新驗證。SDK自動retries必停用或被納入同一已記錄request協定，不能暗加model calls。

Worker inputs只含scoped immutable projections與opaque resource refs。V1選擇**一次擷取**：owner對本run的單一document以一次M0既有scoped read取得一份有界、完全獲授權的完整input projection，M5在自己的private run-input store保存該回覆與authority/epoch/revision、capture digest和scope。不聲稱M0提供歷史snapshot accessor，也不建立shadow Session。Worker後續reads只能是這份已捕獲payload的local subsets；沒有捕獲的字段/範圍即使現在有權也需新capture與新run，不讀live Session湊資料。Store bytes/TTL/pins依run quotas管理，讀/出站仍重驗scope/revoke；epoch失效或權限無法確認時停用，不因持有copy而延長授權。無owner transcript、master token、HOME credentials或host locators。所有新增provider message（含tool結果/derived pixels）都重驗data classification/egress scope，不以read權自動推導可外送。已送出的資料無法靠revoke追回；取消只阻後續受控傳送/工具與交付，不宣稱provider失憶。

Worker tool allowlist限scoped schemas/read、M1 private draft create/transform/validate/read-copy，以及另授權的M2 prepare/preview/artifact read。禁止document mutation、publish、project open、legacy export、asset acquisition、delegation/settings及任意method passthrough。Underlying authorities再次驗證，auth必先於Hub search_later/deferred/events/artifact routes；模型自稱actor/owner不生效。Broker生成operation refs並驗每個取消/lookup target屬本attempt授權，不准任意ID tombstone攻擊。

Local deterministic reference executor必有真正獨立執行contexts及authenticated broker calls；它驗排程/權限，不算AI模型效能。實際AI adapter需獨立provider/egress/spend核可後才跑驗收。

## 4. Enrollment, dispatch and output identity

先journal reservations、attempt nonce及每個pending enrollment，才向authority申請grant；全部必要enrollment完成且fence/current consent有效才dispatch。Grant reply lost期間保持pending/unknown；cancel收到notFound但仍有issuance in-flight不能當已撤銷，需待issue outcome/epoch對帳後再revoke。模型永遠拿不到未受broker控制的capability。

Executor dispatch nonce必由trusted adapter做durable bounded dedup/lookup。Lost dispatch ack重送相同attempt/nonce，只查/附著既有execution，不啟第二個loop。這不是provider HTTP exactly-once：每個provider request另記request identity/dispatch/usage；沒有provider保證的重送或lookup能力時，ambiguous send就是unknown，不盲重送。

Result先quarantine，核principal、run/attempt/fence、input/dependency/readset digest、schema/bytes與output contract，再向authorities驗graph/runtime（若要求）、rights及artifact facts。Exit0/模型說成功不是acceptance。Same result identity同digest回原disposition；異digest collision；late/fenced/superseded/old epoch結果不得滿足依賴。

Transport retry沿原operationId＋canonical intent，lookup-first；semantic retry另new attempt/principal/enrollments。V1不自動重試尚有unknown execution/effects的attempt；先fence並對帳所有owned operations/work，原reservation不能清掉。已accepted output不在同run替換，需新run。

## 5. Private sharing, publication and integration

Worker看不到sibling private workspace。Draft outputs必經M1明示read/copy grant供named integrator；admission須已有只准該recipient/該attempt outputs的sharing授權，由trusted broker在驗證後執行並記operation refs，不把grant issuance或任選recipient暴露給model。沒有sharing權就停needsReview，不假設coordinator天生可讀。resource/redistribution權不擴張。Outputs保守繼承broker actual readset全部input的data-handling/allowed-audience限制，包括被複製成新literal的文字；新digest或copy不能洗掉限制。Host publish/分享/再次provider傳送都重驗這些限制，owner需明示新核可才能擴大，不信模型宣稱已去識別。這是M5 admission metadata，不重寫M1 canonical hash。下游worker只接已授權copied/shared inputs，不繼承前worker或owner的token。

### Output access by variant

| Variant | Access rule |
|---|---|
| draftResult/proposedIntent/diagnosticResult | M1 draft用其明示read/copy；其他bounded data由M5 task-output scope及inherited audience限制，不能藉diagnostic夾帶private raw內容 |
| publishedDefinitionOutcome | 最小receipt沿authorized outcome-read；definition內容另驗M1 publication read/copy/redistribution，receipt不是read capability |
| documentCommitOutcome | 最小receipt沿M0/M3 outcome-read；不附新Project snapshot，若要資料另走current authorized read |
| previewArtifactRef | pixels/manifest/provenance detail只能用M2 artifact-read權限與TTL/revoke，M1 draft grant不適用 |

M2 reviewed契約未保證cross-principal artifact sharing的issuance介面，故v1 default `previewOutputSharing=unavailable`：worker仍可在自己M2 scope內preview/讀取回饋，但不能把artifactRef當可交付的cross-task output或向integrator轉送pixels。TaskSpec要求這類shared output在admission拒絕。啟用之前必有M2-owned、已review/交接的explicit named-integrator artifact authorization介面，不能由M5擴ACL。Integrator可用已獲M1 read/copy的draft另外發起自身授權M2 render；那是新operation與新budget，不是讀worker artifact捷徑，任何觀察者仍須M2 read權限。

Draft digest不自動等於可跨workspace引用的published definition。DAG若下一個CompoundCall需要definition，需**host-publish gate**：trusted coordinator驗output後，持另行授權的M1 publish grant發布到固定private audience/label；無grant停needsReview/authorization，不把worker draft偷偷公開。Host-publish必依已admitted dependency receipt policy：verified committed可滿足committed或successIncludingNoEffect；verified noEffect僅可滿足successIncludingNoEffect，不能滿足committed-only。兩者都要重新確認該definition仍可存取且具所需rights，才能釋放dependency；不以noEffect擴ACL。Default不准public/unapproved publication；可在start明示preauthorize限定private publishing範圍。

Host-integrate是另一個授權gate，不讓worker直接寫Project。Integrator先檢broker readset與current dependencies，對真GUI Session取得current base並作M3 server prepare/complete-diff授權/commit；保留pending interaction busy與global CAS。前一integration成功後的下一task可對current state重新準備，不能重用舊prepared handle。若commit conflict或readset變了，v1停needsReplan；不auto semantic merge。每次changed-intent reprepare用新op identity，不能把新base塞進舊op retry。

Trusted host gate的grant/enrollment/operation refs與worker一樣受journal/cancel/accounting；它不是無限owner權限。權限可查的最小outcome由原principal或M0已授權lead查，不以label impersonate。Attempt runtimefenced不刪除原operation identity；outcome-read不恢復已撤artifact/data read。

Publish、instance commit、preview與legacy export是不同交易。部分commit保留原ACL/receipt，cancel不auto-delete publication或global Undo。補償是另授權操作；receipt undo僅M0允許的頂端history/current revision情境。M5不新增export bypass；需要export由既有授權路徑另外請求。

## 6. Cancellation, modes and recovery

Cancel scope只准整run或task+所有DAG descendants。先原子fence broker dispatch/tool/result acceptance，再逐已登記authority發revoke/cancel及executor stop。回ack vector：authority/epoch/taskId、pending/acknowledged/unavailable/epochChanged，加known commits與unknown outcomes；pending issuance亦列入。只有各自ack代表該authority的排序結果，沒有跨storeatomic cancel。已commit結果不被改寫為未發生。

Mode-off在M5 reducer的serialized configuration event作ordering point。這裡的executor dispatch與後續provider request dispatch不同：

| Event後對象 | 處理 |
|---|---|
| New run/attempt admission、semantic retry | deny，不能沿新attempt繞off |
| 已reserved/enrolled但尚未有executor-dispatch intention | 保留reserved、blockedReason=modeOff，不啟動；既有finite deadline/quota仍計時，到期cancel/fence；mode-on後須重驗consent/grants/inputs |
| executor dispatch intention已journal但ack未知 | 視為可能已dispatch，保留unknown並lookup；不以off假定沒執行或重派 |
| 已dispatched attempt | 可在原bounded scope內完成後續provider requests/tools，但每次仍驗consent/resource/fence；不是無限renewal |

Off不撤既有attempt rights，UI不得顯示全部已停止。需要阻後續provider/tool work要另cancel，fence後即禁止。Serial continuation需explicit action，先fence/settle prior attempts，以同TaskSpec/validation/authority gates執行；不能在unknown worker仍可能動作時偷偷重做同task。Normal single-agent authoring不受M5mode影響。

Restart換execution epoch並拒舊result，pause dispatch；讀bounded durable journal對帳executor/authority operations與liabilities。Underlying authority epoch已變回sessionChanged，沒有receipt不推論未commit，也不以artifact存在反推某op成功。可存的immutable output如要重用，需另run/current auth/validation。Missing/corrupt journal fail closed，不能清空會計再開始。

## 7. Resources and accounting

ExecutionProfile必明示有限run/task/attempt/edge/depth/message/output/journal/event限額、worker/model concurrency、requests/input-output tokens/tool jobs、CPU/GPU/decode/export slots、draft/asset/artifact/staging/cleanup bytes。所有requested limits受server maxima，0不得表示unlimited。Reserve-before-side-effect；stage acquisition有界，不持scarce resource無限等另一個；已有M2/export owners仍仲裁，worker不能自行繞過。

Unknown provider execution仍占相應in-flight capacity及reserved cost；billing-only未知在已確認execution terminal後可分欄，但不能釋放其cost reservation。Report estimated/reserved/reported/unknown，reported overrun會debit並停止新admission，不宣稱provider enforced hard cash cap。Native work未結束/fence未完成保留permits；未刪bytes保留quota。Retry/serial/newrun/restart不能重設舊liability；accounting scope至少綁owner及實際configured provider-account/credential identity，不只runId/config label。Trusted owner重新設定也不得由model自行觸發。

Execution完成與settlement分開顯示；terminal run仍可能有unknown費用。Journal在dispatch前保存identity/reservation；control records與terminal identities保留到execution epoch結束、滿額拒新；跨epoch未清liabilities另外持久保留直到有證據settle，不以evict清掉。Progress ring可有界coalesce/drop，但最小outcome/reconciliation/control容量獨立保留。下層TTL/ledger/cleanup規則完全沿M0/M1/M2。

## 8. UI/MCP and evidence

Thin capabilities/schema、start、inspect、cancel、retry、output-read與host-gate approve/invoke；tools/list<150000、entry<36000。Default-deny涵蓋事件/deferred/artifact及status。事件含trusted sequence、run/task/attempt/epoch、sanitized phase與authorized semantic anchors，不含raw prompts、private reasoning、credentials或host paths。Provider claims與broker-observed facts分開。Model文字或heartbeat不能自行宣稱committed；沒有可測分母不造百分比。

Presence是有TTL的實際活動，不持久進Project、不移playhead/假裝游標在工作。Reconnect以authorized inspect snapshot對帳sequence gap，不靠事件缺席推斷結果。UI分configured/authorized/running/outputAccepted/documentCommitted/runtimeReady/settlement；authoring成功但沒integration不能稱Project已完成。

## 9. Acceptance and performance protocol

Offline correctness先用真deterministic workers並行做有用的generic draft work（不是sleep假重疊），測兩個independent authors→host publish→compose dependency→host integrate。驗forged principal/sibling reads/native-tool bypass、grant issue race、lost/duplicate dispatch/result、TTL/ledger replay、busy/CAS、cancel acknowledgement vectors、restart/journal corruption、native barriers/unknown billing/cleanup limits與data-saturated control lane。這只證明executor plumbing。

另經明示provider/egress/cost授權，才跑實際AI adapter與security/performance驗收。每個代表性independent及contention workload至少10組paired serial-DAG/parallel trials：相同immutable inputs/DAG/per-task context/model/config、quality/rights/runtime gates、cache policy與總資源額度；只改scheduler並行度。Serial-DAG不是monolithic單agent策略，後者若比較須另列。量測從start到最後驗證/整合/必要render/review的端到端時間，含queue/planning/token/retry/merge/authorization；記cost/token/peaks/failures/rejected outputs及provider條件。

不丟棄失敗pair以美化結果，timeout不當成功樣本；報分佈與全部attempts、paired成功的條件性指標及盲評（若需）。沒有通過同quality gate就無同品質加速結論。Parallel功能available與workload-scoped accelerationEvidence分開；零或負speedup要報，不發明百分比。未完成live gate不宣稱AI加速已驗。
