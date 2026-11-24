# Integrated design — 可組合創作核心與可選多 agent 執行

狀態：待獨立審查的未註冊候選。所有新名詞／能力名稱均是 BOUNDARIES 申請，不是現行規範。

## Context

直接核對的來源見 source-evidence.md。現有 typed commands、Batch、Session、shape-mask、速度曲線、文字與 render pipeline 是基礎，不是一般 module graph 或公開交易協定。

特別修正：目前 `concat-project/src/doc.rs::migrate` 已會在 document version 大於 `DOCUMENT_VERSION=2` 時整份拒絕；不需要先發明另一個文件容器。仍須用保留的受支援舊 binary 驗證拒絕與不覆存，不能把現行源碼推論成任意歷史版本都安全。

## Goals / Non-goals

- Goal：同一 canonical graph 供 agent 創作、GUI 修改、封裝重用與 preview/export；compound 與 primitive 的已支援 port 可以再次組合。
- Goal：多 agent off 時功能不減；on 時真正並行準備獨立工作，提交仍安全且可追溯。
- Non-goal：固定 recipe 清單、多人／CRDT、任意程式執行、預設外部 provider、改既有時間域／Jev 語意。
- 第一個可執行 change 僅做 document-authority；完整創作能力是後續有序 milestones，不假裝一次完成平台。

## Decisions

### D1. Canonical module 與衍生物分離

`ModuleDefinition` 包含 stable moduleId、immutable content digest、schemaVersion、requiredCapabilities、typed ports、exposed parameters、nodes/edges/ordered outputs、pinned dependency digests 與 asset/font manifest。

`ModuleInstance` 包含 stable instanceId、definitionDigest、slot bindings、parameter bindings、explicit overrides、placement、duration 與保存的 random seed。其內部身分是 instance path + stable nodeId，不是陣列索引。

- published version immutable；可讀版本標籤不作浮動解析依據。修改草稿或發布新版本不改既有 instance。
- digest由server依版本化canonical encoding計算（候選v1為SHA-256）；object key/node-id排序，語意有序arrays保留順序，數值必須有限且有固定編碼，文字不暗做Unicode正規化。caller提供的digest必須驗算，不能自稱可信。
- 專案保存所有使用中的 definition closure；本機 registry/cache 消失不會刪掉結構。素材位元組是否能打包仍受授權限制。
- canonical body 是 typed nodes/edges，不是唯一一份 `Vec<Clip>`。從 clips 匯入可以是 adapter，但不能取代 graph authoring。
- lowered clips、GPU plans、字形／影格快取可刪除重建，不可成為唯一來源。
- 無 module 專案直接使用既有路徑；不額外 clone/rewrite 作品來模擬 no-op。

### D2. 型別、組合與限制

首個 visual 子集：MediaSlot、Video/Image source、TextContent、FontRole、StyleTokens、LayoutBox、Shape、native shape-mask adapter、Transform、Opacity、bounded Repeat/Stagger、Curve、OrderedComposite、CompoundCall。

首批 Picture port 是帶 extent、premultiplied-alpha/color context 與明確時間需求的視覺結果；不是任意 texture ID。Mask port 不可與 Picture/Audio 混接；shape-mask 與 cutout-matte 保留不同空值／次序語意。Audio／進階 TimeMap／文字 cluster motion 由後繼能力明確新增，不因 enum 預留便宣稱可用。

參數宣告：typed value、default、range/unit/space、是否可動畫、是否觸發 layout、public parameterId 與顯式 node-field binding。值選擇順序固定為 definition default → instance binding → explicit override；動態值是該來源的一種 signal，不是無定義的第四層覆蓋。

檢查 local edges 與跨 definition closure 的真正 cycle；另檢查 depth、serialized size、expanded node count、repeat cardinality、surface pixels、glyph count 與資源估算。深度上限不能代替 cycle detection。限制由版本化 runtime profile/config 提供；提交及配置資源前均強制執行，不以未量測常數冒充效能結論。

新增 `composition-surface` 詞彙申請：某個 definition 的 intrinsic extent，top-left origin，x向右/y向下，logical pixels，並以surface/instance identity限定。它不是既有timeline output-frame的改名。v1 surface固定為[0,width)×[0,height)，外部透明、內部超出bounds的ink在此邊界裁切；不提供隱含auto-grow/overflow，要求expand時回unsupportedCapability。child保持自己的extent，放入不同大小parent不自動縮放，fit須顯式layout/transform。column-vector placement順序固定為T(position)·T(pivot)·R(angle)·S(scale)·T(-pivot)，角度使用deg、正值在y-down空間順時針；child先在自己的surface求值/裁切，再placement到parent，最後由parent bounds裁切。跨到output-frame或native clip-picture需要明示adapter；禁止fraction/mask-units/px無標籤混用。

### D3. 正確編譯，而非無條件 flatten

流程：

canonical graph + bindings → schema/type/dependency validation → resolved immutable IR + source map → 等價 lowering／isolated passes → 共用 evaluation/render plan。

- 對已證明等價的原語重用既有 clips/text/effects；保留 source map 供 inspector 回寫 canonical parameter/override。
- 最小 visual milestone 必須支援 ordered composition 與真正 isolated group output。兩個重疊 opaque children 經 group opacity 0.5，交集 alpha 仍須為0.5；不能各 child 乘0.5冒充。
- 任意矩陣／非等比伸縮／旋轉組合可能產生 shear；不能強制拆成現有 TSR 欄位而近似。支援的 IR/group pass 必須保持語意；未支援的變形在 schema/capability 與 validate 明確拒絕。
- group effect/mask 必須作用於該 group 的合成結果，不能意外作用到外部 timeline lanes。一般 adjustment layer 不充當通用 parent group。
- unsupported node、缺依賴、資源超限：exact preview/export 失敗，回 nodePath 診斷；不得跳過節點再回成功。診斷預覽可明示 placeholder，不得冒稱 exact。
- primitive implementations 由可信本機程式註冊；資料包不能包含自動執行的 JS、任意 shader 或下載腳本。

### D4. 時間與 preview/export

沿用 timelineTime/sourceTime/clipFraction；來源映射只透過既有 engine map。第一個 visual profile 限定 composition 與其 lowered media boundaries/source-in 對齊目前輸出幀格；不自動改寫不對齊輸入。

- root instance提供start/duration，p=clamp((timelineTime-start)/duration,0,1)。Published definition不攜帶獨立播放時長；CompoundCall引用definition，不引用另一個timeline instance的duration。v1內部Curve都取呼叫端傳入的同一p，nested compound不另設duration/phase-remap；要求childDuration或nested media retime即拒絕。曾以2秒instance使用的definition放入8秒root時，t=start+4秒取p=0.5；不是把child播完四次。
- 改 duration 重新編譯曲線與 layout；Video slot 維持顯式 rate/source span，不暗中拉速。超出素材可用區間或無法滿足 aligned profile 時拒絕，使用者／agent 必須明確修改 binding。
- bounded Repeat的index由穩定順序決定；Stagger只變更motion signal取樣q=(p-index×delay)/span，delay以clipFraction表示且非負、span有限且>0。Curve在q<首key時hold首值、q>末key時hold末值，不隱含loop/renormalize/隱藏；要隱藏用顯式VisibilityWindow（半開範圍，外部opacity0）。該q不得接到VideoSource時間輸入；stagger不改media sourceTime。一般phase-remap／巢狀retime需新取樣profile與time-mapping決策。
- preview/export 消費同一 resolved IR，差異由明示尺寸／quality/color/sample context 表示。同 context 的 oracle 比對才可談等價，不把不同品質畫面要求逐位元一致。
- cache key 包含 dependency closure、effective bindings/overrides、asset/font hashes、compiler/renderer version、time context、尺寸／quality/color及seed；磁碟／記憶體限額可設定、可淘汰，canonical graph 不受影響。
- `docs/research/2026-11-18-time-grid/REPORT.md` 的差異仍未決；不宣稱 shared compiler 或 f64 已解決所有既有映射問題。

### D5. 生命週期、資產與字卡

建立 draft → validate → immutable publish → instantiate → edit bindings/overrides → explicit upgrade 或 editable detach。

- exposed value 修改保持 definition 不變。任意內部增刪 node 使用 local fork，不以任意 JSON patch 偷改共享定義。
- upgrade 三方比較舊 definition、新 definition、instance overrides。穩定目標與型別相容才保留覆寫；刪除被覆寫參數/節點、必填 slot 改變等回 conflict，整批不改。
- detach 建立 project-local 私有 definition 與完整 closure，保留 graph/IDs mapping/assets/overrides；不轉成普通片段或影片。明示有損 bake/export-copy 是另一個操作。
- 資產與字體包含 digest、來源、packing permissions、角色及解析狀態。只讀已授權來源；path traversal/symlink escape/zip bomb 拒絕。不得因套用風格就下載或上傳。
- 缺 pinned font/asset：exact export 拒絕；使用者明確接受 replacement binding 後生成新 pin。Preview placeholder 必須醒目標記，不當成精確結果。
- 第一版用多 text node 與 font roles 支援卡片。後續文字管線為 content → font resolution → shaping/line breaking → layout → cluster/word selectors → motion → paint。不是逐 Unicode code point 截圖。
- 配方／模板改字、比例、時長必須維持 declared overflow（wrap/fit/clip/error）與可編輯來源；style tokens 不等於水彩等圖像生成服務。

### D6. 文件格式與既有模板

含 canonical modules/instances 的文件寫入下一版本（候選為3）；沿用 `doc.rs::migrate` future-version refusal。無 module 的文件維持可讀寫的既有格式路徑；writer 必須依實際使用能力選擇所需版本，不能因全域 max version 增加就升級每個舊專案。

- 首次儲存前保留原始備份；轉換失敗不替換原檔。
- 使用已列明的受支援舊 binary 測試拒絕、無 autosave/overwrite；未測歷史版本不在保證內。
- 新version3的module canonical payload採嚴格整體驗證，不走legacy tolerant collection/drop/tidy修復。即使primitive已知，壞欄位、重複ID、dangling edge、closure/digest mismatch也整體拒絕；保留原始位元組供診斷，禁止以部分graph覆存。未知required primitive/version同樣禁止破壞性保存／成功exact export。
- module package 是新的 definition/asset closure 包裝；legacy template.save/instantiate/FillSlot 的舊專案語意維持。
- 在允許含 modules 的專案走 legacy bundle save/instantiate 前，必須通過 module-aware closure/asset mapping 測試與 templates 有限 owner 核准；未完成時明確拒絕該新格式路徑，不生成缺依賴的模板。

### D7. MCP authoring 與 source-map GUI

候選RPC family：creation.discover、creation.schema、creation.read、creation.validate、creation.preview；專案修改由typed creation commands經document.submit提交。獨立authoring workspace採**私有immutable draft snapshots**，不另建未定義的共享可變draft：

- draftHandle綁caller/workspaceEpoch、canonical graphDigest與資源讀取scope。create/transform回新的immutable snapshot，原handle內容不變；兩個caller需要分支時取得授權副本，不共寫同一handle。
- validate回精確draftDigest與registry/runtime-profile/asset/font dependency fingerprint；publish必須指名同一snapshot並由server重驗，不能publish一個可變的「目前draft」。validate後另做transform會有新handle，舊validation不能授權新內容。
- create/transform/publish同樣使用每operation的ID+digest、caller-bound receipt與task cancellation/revocation規則；taskId不是去重ID。label與不同digest衝突時拒絕，不覆寫既有published version。
- publish產生immutable本機artifact；再把instance提交到Project是第二個明示操作，不宣稱跨registry/Project原子。後者衝突或取消時，artifact保持原ACL且不自動掛到Project，回傳已發布receipt；不自動刪published definitions。私有未發布draft可依quota/lifetime清理；published store滿時拒絕新publish，刪除另需顯式授權及無live pin檢查。

- discover 分頁摘要、ports/availability/version/schema digest；schema 依 primitive/operation 按需取，不把所有 schemas 塞入 tools/list。
- authoring 包含 create/edit graph、connect、expose parameters、publish、instantiate、override、upgrade、detach；不要求 shipped recipe ID。
- 既有 tools/list total <150000 bytes、每工具 <36000 bytes 的上限維持；新增 surface 若超限，重新拆分新增介面，不擅自提高上限。
- draft registry有count/bytes/lifetime配額；validation不是mutation許可。讀取、preview、artifact下載與publish均檢查caller/resource scope，不能猜handle讀他人draft。耗時compile用immutable snapshot off-thread；提交時重新核對版本與依賴fingerprint。
- GUI inspector 編輯 canonical binding/override。不能把生成 render object 當另一份可編輯真相；不能反向映射時只提供明確 local fork 或有損 derivative。
- 完整 node editor 不是前提；一般參數面板、來源路徑與 preview diagnostics 即可支援第一輪 authoring。

### D8. 單一文件權威與呼叫者身分

重用 window transport、Hub 與 host UI dispatch，不新建第二套 server。新增帶回覆/終態的 bridge，送到真正 GUI-owned Session；headless 為其自身 Session actor。保留 ProjectLock/project.open claim 行為，不另開同一資料夾的第二份文件。

`document.attach` 產生受權 document handle；`document.read` 回 sessionEpoch、public documentRevision 與允許的 snapshot；`document.submit` 使用：

`{documentHandle, sessionEpoch, baseRevision, operationId, payloadDigest, taskId?, preparedHandle?}`。

- actor identity由經驗證的連線／server-issued delegation綁定，不相信JSON actorId。分trusted-owner與delegated-worker兩種principal；後者在**全部RPC dispatch、event subscription、artifact下載**預設拒絕，只放行其grant列出的new document/creation/self-task/presence操作與必要public discovery。legacy project.open/read/edit/export/import/settings/grant管理入口不因工具仍存在就對worker開放。tools/list依principal篩選且仍遵守budget。
- MCP/server需在資料存取前建立不可由payload覆寫的principal。M0先以真loopback握手測trusted-owner與delegated credential，不只測手工注入principal。共享authority/delegation要求已啟用認證；匿名automation模式不提供此能力，不默默把匿名caller視為owner。
- worker不取得coordinator/master credential，也不能自行換連線身分。legacy能力仍供另行認證的trusted-owner使用；不是刪除既有headless行為。
- grant 綁 owner/caller、document+epoch、task、可讀寫物件/屬性/commands、期限與revocation；授權憑證不進 project、普通活動 log 或 module package。
- read scope、preview/artifact存取與write scope分開；dependency解析不能把scope外的內容自動洩露給worker。publish/package目的地亦須授權，不因能編輯專案就能發佈其全部素材。
- 現有私有 revision/saved 是 dirty tracking。新增公開提交 revision，盤點 apply/undo/redo、active timeline、rename/prepare_save 等所有持久變更；UI selection/playhead/scroll 不推進 document revision。
- 舊 legacy API 入口保留既有用途；新共享-session 路徑不能繞過 authority。GUI自身文檔寫入也必須參與同一 revision sequencing。

### D9. 原子提交、重試、取消、撤銷

Authority流程：驗證authenticated principal與resource/epoch identity → 依outcome-read權限查既有operation receipt → 若為新mutation再檢查有效mutation grant/task revocation/cancellation/revision → 建立或核對受信staged result → 驗證完整diff/scope → 原子安裝及history/revision/receipt → 發事件。

同epoch的最小receipt不含snapshot、資產內容、秘密或完整before/after資料，只含operationId/payloadDigest/status/commitRevision與有限錯誤碼。task mutation grant到期/撤銷後，原authenticated principal與授權lead仍保有自身operation的outcome-read，直到epoch結束；不是保留一般document/preview讀權。其他worker不得查其receipt。舊credential/session本身已失效時由trusted-owner查詢／對帳，不承諾失效身分仍可查。

- staged diff 必須含 ripple/linkage/刪除引用等間接效果；只檢查輸入clipIds不足以授權。
- 大型驗證／compile 不在UI鎖內跑。prepared handle 是server建立並綁 caller/epoch/baseRevision/payload/dependency digest 的有界物件；不接受worker偽造整份validated Project。
- 在commit點重新檢查所有前置條件；版本檢查與真正安裝不能分成兩個可交錯步驟。
- ledger key固定為(authorityKind, authorityId, epoch, authenticatedPrincipalId, operationId)。document authorityId是該live Session的穩定身分，不是每次attach的新handle；draft authorityId是workspace store身分，使用workspaceEpoch。兩caller都用ID=1互不碰撞；同caller在draft/document用同ID也不混淆。
- 每個operationId代表一個操作，不等於taskId。payloadDigest綁操作種類、語意目標／task、baseRevision或baseDraftDigest、canonical commands/bindings與必要dependency fingerprint；不綁可輪換credential或暫態preparedHandle。scope與authentication另驗證。同namespace同ID同digest回原receipt，變更意圖須新operationId；不同digest拒絕。重新認證若仍是server確認的同principal／同epoch可查原receipt，新principal不能靠同顯示名稱冒認。失去reply先查operation狀態，不盲目重送。
- v1去重僅在同sessionEpoch有效。receipt ledger滿時停止接受新操作並回resourceLimit，不靜默淘汰仍可重送ID。新sessionEpoch使舊grant/operation失效；重啟後重讀／重新提案，不承諾跨crash exactly-once。
- deadline/timeout不能自動解讀成未提交；必須可查committed/rejected/unknownSession等終態。關窗、換專案、排程失敗均回明確失敗或sessionChanged，不永久pending。
- **operation cancel**與**task revoke**不同：前者取消一個operation，與其commit排序，已提交回alreadyCommitted。後者一定阻擋該task所有後續未提交操作／publish，並回傳呼叫者可讀的已提交receipt摘要，不因已有一次commit就放過後續操作；不暗中Undo既有修改。A已提交、B仍準備時revoke T，A保留、B與所有遲到結果拒絕。
- 一批成功修改對應一個history單位。v1「撤銷某receipt」只在它是目前頂端且無後續文件revision時允許；否則回undoConflict，保留較新修改。細粒度補償另做，不連按全域undo冒充選擇性撤銷。

### D10. 可選真多 agent 執行

開關off時不派出額外worker，所有authoring仍可由單agent使用。on只啟用已配置且授權的 executor adapter；沒有executor時明確unavailable，不自動啟動付費或network worker。

- lead/executor建立任務DAG，Concat管理grants、artifact/commit狀態、資源admission與事件。v1不綁特定LLM provider；adapter實際啟動獨立worker context並回報launch identity與結果，不只是寫一筆TaskSpec。
- **候選executor信任模型（待使用者核可）**：trusted coordinator/executor broker可持有owner credential；delegated worker只取得受限制的MCP/tool介面，不繼承任意shell、filesystem、network/subprocess工具、完整主agent對話／環境、discovery/master token或其他task artifacts；只傳經授權的task inputs。所有允許資料由broker按grant提供；外部模型傳輸亦受資料/費用授權。這是tool-broker隔離，不宣稱防禦已入侵主機／同UID任意惡意程序或不可信broker。
- 不能實際強制上述工具／憑證／資料限制的adapter，v1不得啟用scoped multi-agent模式；不得只靠prompt說「請勿越權」。一般不受限本機coding worker不是預設可用adapter。若使用者要trusted-but-unconfined模式，需另案明示縮減安全保證，不自動退回。
- revoke/expiry/off阻擋新提交與新資源工作；已進行的外部工作可在安全點停止，資源permit保留到實際結束，不假裝取消即已釋放GPU/解碼名額。
- Task狀態與presence保存在host工作registry，不是作品Project或undo stack。任務含scope、dependencies、snapshotRevision、required artifact/receipt digests、deadline與resource class。
- 真正running只在executor接受且取得admission後成立。依賴要求的artifact/receipt未產生時不得解鎖下一任務。
- 可平行分析／authoring；同一GPU、decode、preview/export slots或資產寫入仍受排程。Concat直接控制本機資源；外部provider費用/worker資源由可信adapter按授權限制，報告的費用不能冒充供應商硬上限。
- 同baseRevision的不同結果可由lead整合成一批當前提案；不得只替換revision數字。自動套用限已授權且通過驗證的範圍；衝突/超界/外部成本回主agent或使用者。
- 失聯/lease expiry回lost/expired，不假裝完成。mode改off停止新dispatch、撤銷未提交worker grants；已提交變更不自動撤銷，遲到結果隔離。
- presence以document/epoch、task/worker、phase、semantic object/time anchor表示；依UI縮放捲動轉座標，TTL過期清除。reported telemetry與受信launcher觀察要能區分；心跳或游標動畫不證明進度。
- 不搶使用者playhead/selection；follow某worker為使用者選擇，手動操作退出follow。ghost proposal與committed狀態明確區分。

## Implementation Contract

### Error / invariant surface

結構化、有限且可定位的code/nodePath/expectedType/retryability；不附原始憑證、未授權檔案內容或任意provider body。主要codes：typeMismatch、cycle、unsupportedCapability、missingDependency、assetMismatch、updateConflict、revisionConflict、scopeViolation、operationCollision、sessionChanged、cancelled、resourceLimit。

不支援不等於成功省略；validate成功不等於獲准執行；多worker不等於加速；preview placeholder不等於精確成片。

### Acceptance anchors

- 由另一個未看 shipped examples 的agent，僅依discovery/schema建立一個未預製的nested組合，不改產品程式；發布、雙實例、覆寫、升級衝突、detach、刪cache重開均驗證。
- group-opacity overlap oracle、coordinate conversions、CJK/RTL/emoji shaping、missing-font exact-export拒絕。
- GUI/MCP交錯提交、同ID不同payload、reply遺失、cancel/commit競爭、關窗重啟、ripple scope escape、Undo保護較新編輯。
- off模式功能相同；on模式兩個獨立worker在barrier下同時進入running並回不同artifact，非游標數量。
- serial/parallel使用同任務、相同quality gate/資料權限/總資源預算，記錄全部end-to-end時間（包含LLM、等待、整合、重試、render與review）、資源峰值及費用；交替冷/暖cache測量。沒有測到縮短就如實報告，不任意訂40%門檻。

## Migration / rollout

每個child change先expand新contract，再migrate必要呼叫點，最後移除重複接線；不能移除既有headless工具或所有權保護。第一個authority切片用既有普通片段驗收；module writer須在版本拒絕、closure包裝、最小正確visual evaluator與所需owner核可均到位後才開放。

## Remaining approvals, not hidden implementation defaults

見governance-request.md。本文提出的是待核可的具體契約；未決g1、owner與新詞仍阻止正式propose/apply，不以候選文檔掩蓋。
