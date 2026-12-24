## Context

M1依docs/spectra/families/modular-creation/contract-v1.md與reviewed/M0 planned contract；M0 archive前不得apply。現有doc.rs採容錯/settle，Editor staged後仍tidy；templates是普通Project+資產+FillSlot，不能直接當strict module kernel或原子發布。CustomFont目前family/path不等於固定font-face身份。

## Goals / Non-Goals

Goal：agent可從空圖author、publish compound、以其definitionDigest再組合並保留完整結構。Non-goals：Project實例writer、preview/evaluation、字體動畫、executor、網路、生成資產、舊template語意、mutable aliases、published刪除。

## Decisions

### Canonical型別與authoring registry

獨立strict DTO：schemaVersion、registry node kind/version、唯一nodeId、typed input/output ports、explicit parameter bindings/defaults、語意有序outputs、pinned dependency digests與resource descriptors。拒絕duplicate JSON keys、未知欄位/節點版本、非有限值、dangling/多重不合法binding，不能tidy/drop後才hash。

Server使用版本化canonical encoding與SHA-256 definitionDigest：物件/node map按穩定key排序、語意array不排序、文字不暗做Unicode正規化、數值固定編碼且有限。ACL、handle、alias、machine path不在definition內容身份；resource blob digest/face selection及宣告式provenance是內容，實際grant/packing授權另驗。

初始registry提供authoring schemas：typed literal/parameter reference、composition-surface input/rectangle、ordered composite與CompoundCall。它們只承諾資料型別與structural validation，evaluation=false；不是runtime成功。M2可追加可信primitive descriptors及實作，不能偷改這些版本的port語意。Generic create/add/remove/connect/expose/bind/order操作足以建立Tile→Pair→再組合，無preset識別特例。

Parameter與port constraints不是只有Scalar(px)：每個宣告攜finite/integerOnly/min/max、enum/cardinality與unit/surface constraints。surface width/height必須為[1,profile.maxSurfaceDimension]的整數；default及所有literal/binding皆驗證。Parameter reference的宣告值域必須為每個target constraint的子集，不以有效default掩蓋可傳入非法override的寬型別；矛盾值域拒絕。Compound signature substitution代入參數約束與surface變數後重新驗證，不能只比較type名稱。寬度0或1.5拒絕，100在配置範圍內才接受。

M1固定registry metadata（node版本皆1；只authorable，尚非executable）：

| Node kind | 輸入／參數 | 輸出與限制 |
|---|---|---|
| literal.scalar | finite value、unit（unitless/px/fraction/deg） | 同unit的Scalar；不隱式轉單位 |
| literal.color | RGBA四個0..1有限分量 | Color；不是任意字串 |
| parameter.ref | declared parameterId | 該parameter宣告的精確type/unit |
| surface.input | 定義的intrinsic surfaceId與width/height（正整數logical px，可由宣告參數指定） | 該定義context的SurfaceRef，不是timeline output-frame |
| shape.rectangle | SurfaceRef、x/y/width/height（px，尺寸>0）、fill(Color) | 該surface的Picture宣告 |
| composite.ordered | target SurfaceRef、語意有序items，每項Picture＋顯式placement（position/pivot px、scale unitless、rotation deg） | target Picture；跨child surface只經此明示placement，不自動fit |
| compound.call | pinned definitionDigest、以port/parameterId作key的typed bindings | 被引用定義的精確output signatures與child surface identities |

Surface identity必須限定為(root graph/definition digest, stable CompoundCall node path, definition-local surfaceId)，而不是只用definitionDigest/local surfaceId；未來repeat展開還須把index加入path。相同Tile digest的兩個call在不同path有不同surface identities，參數化extent各自代入。Qualified identity是由已計算的graph digest與canonical local IDs/path派生的驗證／求值身分，不序列化self-digest進被hash的graph，避免循環身分定義。Picture/SurfaceRef及port signature使用這些qualified identities；跨child連接只有明示from→to placement/adapter可轉換，不能憑相同local id相容。

Picture保留自身surface/extent；Composite items的顯式placement依contract-v1順序轉到target。最小Tile範例使用100×100自身surface與Rectangle；Pair使用240×100 target，把兩個Tile以x=0與x=120的顯式placement組合，不靠把不同surface誤認相同。M2只為這些固定schemas加evaluation，新增能力另註冊版本，不修改既有v1。

### 全圖、closure與資源驗證

驗證全部nodes/ports/params/outputs，包括未連接節點；型別含unit/space/surface identity，shape-mask不能當cutout-matte。local edges及跨definition closure分別以active recursion path找cycle，diamond共享不是cycle。另計depth、references展開次數而非只計unique definitions，以及nodes/edges/serialized bytes/decoded resource bytes/counts。

Dependency完整固定到digest，不能在publish時重新取latest。Registry fingerprint、closure、resource bytes/face/packing authorization fingerprint與graphDigest共同形成validation證據。未知registry/version與缺依賴明確失敗，不成功發布部分graph。

資產只由已授權本機locator ingest，先複製/驗證成受控immutable bytes，publish使用這份bytes而非重讀live path。私有locator不進共享manifest。Font識別包括blob digest、face index與variation selection，不能以family名稱判等。來源/packing permission是明示宣告與授權檢查，不聲稱驗證著作權法律效力。允許非作用性的provenance URL文字，但不解參照、不fetch。

Package僅manifest與已支援regular blobs；版本/feature、traversal、絕對package path、symlink/device、可執行entry及解壓/解析限額均在安全staging驗證。資源不齊、不packable、hash不符就拒絕，不下載/生成/替換。

### Private immutable workspace

workspace authority有穩定authorityId與workspaceEpoch，沿M0 namespace/CallContext/terminal/control契約，不假設已實作。draftHandle綁caller/epoch/graphDigest；transform以精確input產生新snapshot，原圖不變，失敗不產生partial snapshot。v1不提供mutable working alias；顯示名稱只是資料，不能作publish target。空圖是合法但不可publish的draft（無outputs）；建立/接線支援有界atomic generic edit batch：每個op先驗syntax與scope，可在staging暫有未接線狀態，最後才驗完整graph。只有final graph有效才建立新snapshot；非空final graph缺必填binding/outputs、dangling edge或type錯誤均拒絕，不公開半成品。Agent可在同batch加surface/rectangle/links/outputs，不需要recipe特例。Read/copy授權明確，copy成接收者私有snapshot但不擴張source resource/publish權限；content digest不是讀權或存在性查詢權。

create/transform/validate/publish均有限額；snapshot/prepared可TTL清理，operation/terminal身份留到epoch結束。Retry帶足夠canonical intent與base graphDigest，先auth/outcome-read+ledger比較，再檢查新mutation grant與expired handles。新epoch回sessionChanged(authorityKind=draft-workspace)，不創造同義錯誤。M0仍只實作document store；M1依其已歸檔介面實作workspace adapter，不聲稱M0已含draft runtime。

### Exact發布與單一可見性

Publish精確指定draft digest、validation/dependency/resource fingerprint、scoped module label及operation identity；不以mutable alias或caller validated旗標授權。準備資源與closure在private staging/off-thread，先預留ledger/store容量；在workspace/store authority排序點重驗grant、cancel/task revoke、指紋與label條件。

選用單一可見commit-record：內容blob/definitions先完整寫入不可見且有界的store區，record內含definition/closure/resource references、ACL association、scoped label及最小operation outcome；原子安裝record後才進catalogue/可讀路徑。安裝前所有可恢復失敗無可見publication；安裝後丟reply不回滾，可從已預留ledger/record恢復同epoch outcome。不得把逐檔拷貝當atomic。Crash後重新掃strict committed records、清有界未提交staging，換epoch；不承諾跨crash exactly-once。

同scope label同digest可回既有artifact，但不得擴張ACL；不同digest回labelConflict。每一個transitive dependency definition除read/use權限外，還必須有針對目標publication audience的明示redistribution/package授權；讀取或copy私有Tile不等於能把其canonical closure放入另一audience的Pair。驗證及commit點都重驗全部definition/resource權限與target ACL，不允許parent ACL自動擴張child權限；失敗不洩未授權closure或存在性。不同operation的no-effect結果仍各自有receipt，不重寫既有record。Published版本不自動evict/刪除，容量滿拒新；無法回收的staging亦占quota，不忽略磁碟成本。in-flight/published pins阻止cleanup移除依賴。

所有visible metadata提交與workspace task/grant revoke由同authority排序；M1只承諾workspace範圍。未來跨document/workspace的總任務撤銷需M5明確聚合ack，不假裝一次跨storeatomic。Publish與未來Project instance commit是兩個操作，後者失敗不刪artifact/不放寬ACL。

### Thin MCP與能力界線

發現/讀schema/讀definition或draft/建立空圖/transform/validate/publish/operation/cancel/read-copy sharing使用generic index及按需schema，typed DTO伺服器再驗。所有route先走M0式principal/default-deny，deferred replies/package delivery再驗scope；control容量不能被data工作吃光。tools/list總長<150000、單工具<36000 bytes，未提供的preview/render/Project instance/executor明確unavailable。

## Implementation Contract

有限定位diagnostics區分typeMismatch、cycle、resourceLimit、missingDependency、unsupportedCapability、assetMismatch、scopeViolation、operationCollision、labelConflict、cancelled、sessionChanged。Structural-valid/已發布不等於render-ready。所有limits是有限可查配置而非效能承諾。

驗收主線：generic authoring Tile（顏色/尺寸參數）→Pair內兩個pinned Tile與ordered composite→第三層compound；重開package保留graph、ports與digests。負例包含duplicate keys、diamond/真cycle/膨脹炸彈、cross-ACL digest probing、font face混淆、資源TOCTOU、失敗注入、TTL後retry與revocation delivery。

## 因果鏈

- tolerant parse會drop/tidy→獨立strict decoder→digest代表完整輸入；未知欄位仍成功或ordered outputs改變但hash不變即反證。
- Compound重用可放大成本→cycle/depth/expanded occurrences分離→合法diamond可用且不繞quota；unique-count低卻無界展開即反證。
- 可變locator與先寫label→TOCTOU/半發布→immutable bytes＋單一commit-record；barrier換檔/撤權/注入write失敗後讀到替換bytes或部分closure即反證。
- draft TTL與reply遺失→ledger獨立記intent/outcome且先查→不重發布；刪draft、輪換同principalcredential、撤mutation grant後matching retry若失敗或重扣容量即反證。

## Risks / Trade-offs

新kernel不借用Project parser，代價是需維護獨立strict schema。Immutable snapshots增加暫存量，靠quota/lifetime控制，不以可變alias換回lost update。Atomic record與ACL/pin/store recovery是最高風險接縫，必須在失敗注入下驗證，不以rename一詞當作證據。

## Migration Plan

M0 archive及介面drift後再實作，先strict schemas/registry，再workspace/resource store與publish，最後MCP。M1不寫module-bearing concat.json或改legacy template；M2/M3依reviewed契約接手。前置尚未完成時本提案僅依e9先park。
