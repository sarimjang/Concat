# short-main-wide-time-v1 — proposed profile-v3 / wire-v2 supplement

Status: §1–§8 文件審查已通過（reviewed/M2-wide，0C/0W）；§9 為2026-12-22 apply階段補充；§9.3明文取代§6第4、5步的一種情況，其餘與§1–§8衝突時須回報，不自行取捨。Evidence是兩輪isolated spike及full-envelope probe，不是以下codec/core/render已實作。與contract-v3/A-short-main-wide-time一同使用。Historical runtime-profile-v2/temporal-wire-v1及reviewed hashes不改；本檔只定義新版本。

## 1. Capability promise and scope

選擇core-owned module-only wide execution，不是只有wide storage再無條件窄化。新profile為`sdr-rgba-module-time-v3`；舊ordinary Rational/Clip/source_map APIs與未採feature專案不變。此profile支援正向constant/curve/nested/transport，但不是任意可存值都保證可執行：全部operation、decoded resource、work/precision limits須通過prepare；runtime失敗不發布成功artifact。所有超界都是有位置的diagnostic，不silent approximate或skip Module。

Non-time IR、M1七node-v1、geometry/color/alpha/text/effects、ACL/atomic artifacts/draining沿已reviewed規則。No module audio/reverse/freeze/shutter/optical-flow。

## 2. Rational128 codec and bounded arithmetic

`Rational128={num:string,den:string}`；Time128是seconds，Ratio128是無單位ratio，不能隱式混用。num在[-(2^127-1),2^127-1]、den在[1,2^127-1]；ASCII canonical integers，無+、空白、exponent、leading zeros、-0；gcd=1，zero固定0/1。輸入不canonical即拒絕，不改hashed bytes。排除i128::MIN。

Add/sub採denominator gcd縮約後checked multiply/add；mul/div先cross-cancel再checked products/約分；division denominator不得0。Compare使用sign與Euclidean quotient/remainder演算法，不用可能overflow的unchecked cross-products。每一步與operation count都有限，任一checked overflow回NumericRepresentability；不承諾所有數學上可約分的結果都可被有界演算法接受。Caller interval存placement＋duration，end是checked wide transient，不另有可寫end。Final persisted fields仍須符合128 bounds，不能只檢input。

RN是correctly-rounded binary64 ties-to-even，使用bounded integer quotient/remainder生成mantissa/guard/sticky bits，不分別cast numerator/denominator後相除。Dec128只精確解析已pin的shortest-decimal F64（finite、-0規範）；超界拒絕。已知rational不經F64往返；只有decimal來源不得猜回frame fraction。不得以ns或µs round改canonical membership。

Observed i128 envelope matrix成功只是有限範圍證據；parse/RN/full arithmetic codec仍需獨立goldens、overflow與resource tests。

## 3. Version owners and mixed closure

Envelope={formatVersion:2,rootRef,legacyRecords,records128}；Ref={recordVersion:1|2,digest}。legacyRecords的record與hash preimage完全沿v1，隱式digest refs只查legacyRecords；old→new禁止。records128用明示Ref，new→old先按原numeric semantics求值，再losslessly lift其有效rational結果；不得由outer profile重新計算old duration。new→new允許。重複digest跨tables、unknown fields/tags/versions、cycles、missing refs、wrong domains與limit超額拒絕。

New common record字段：recordVersion=2、tag、numericVersion=`module-wide-map-v1`、contentSpan:Time128 interval、duration:Time128 assertion。Hash包含所有semantic discriminators/Ref/flags，沿既有canonical hash機制；不往舊record插字段。

| tag | Payload and assertion |
|---|---|
| rateRational | rate:Ratio128，1/16<=rate<=16；duration=(end-start)/rate的checked exact quotient；來源須明示rational或明示Dec import，不能識別相似frame值後猜測 |
| curveWideF64 | interpolation與finite binary64 points/slopes沿strict已normalized規則；mu=pin core SpeedCurve::mean；duration=Dec128(binary64_div(RN(contentLength),mu))；mu正finite、結果正finite且可表示，否則拒絕 |
| durationScale128 | priorRef,targetDuration；span等prior，duration等targetDuration；求值順序prior((u/Dnew)*Dprior)，全為checked wide operations |
| linkedTransportV2 | priorRef、oldPlacement、新placement assertion、beforeMain/afterMain typed operands、endpointStrategyVersion、envelopePolicyVersion、endpointResults、reconstruction provenance/flags；span必等prior，duration/placement必按下節重建 |

Record payload是closed schema，common fields之外只准上表字段。linkedTransportV2具體payload為priorRef、oldPlacement、newPlacement、beforeMain、afterMain、endpointStrategyVersion、envelopePolicyVersion、endpointResults:{x,y,producerVersion,numericPath}、reconstruction:{rawRequest:{start,end},legacyEnvelope:null|F64Window,projectionResult:F64Window,extension:ExtensionProvenance128,flags}。F64Window沿v1的start/duration/end binary64 add定義；ExtensionProvenance128逐欄沿v1但Time128。Flags固定mainCoverageAdjusted、transportBoundaryAdjusted、transportExtended、canonicalEndpointAdjusted、floorApplied、parentCapApplied、startShifted、endpointImported，皆recomputed assertions。Legacy-compatible必有重算的legacyEnvelope；module-contained必為null，不能拿legacyEnvelope改canonical結果。

Operands closed union為legacyEngine（完整沿v1字段/adapter/domainId，effective i64時間僅lossless lift）或moduleClock128:{domainId,placement:Time128,mapRef,rawProjection:F64Window}。Before/after必同variant/domainId；moduleClock128的mapRef可指舊或新records，但Ref1求值的input需可按其原契約表達，否則報historical capability unavailable，不在舊語意內加入wide近似。Legacy-compatible只接受legacyEngine pair；module-contained只接受moduleClock128 pair。Raw requests由oldPlacement/prior.duration的規定projection重算；endpoint results/numericPath由適用strategy重新求，不信caller assertions。全部flag及endpoint trace的精確重建規則依§4雙policy表，不得將contained policy的變數套用到legacy-compatible。Complete closure先驗，再逐欄重建hash/assertions。

RateRational與flat curveWideF64不是同一numeric policy；不得承諾duration或sampling相同。若要轉換，明示新record與semantic diff，不靜默normalization。舊curves可按Ref1使用；wide-span curves用新tag，不能只改舊span型別。

Time-bearing owners全部升版：root request context-v2 placement/span；compound.timedCall@2 callerStart與Envelope2；source.video@3 timing/span/leafStart；M3 moduleState schema2 instances/retained-timing records與requiredFeatures；snapshots/prepared/cache/provenance均含版本。phase.module及Scalar Curve/Visibility僅消費resolved phase、不持有Time fields，可沿原abstract規則；phase.root與舊implicit defaults仍不可偷換。compound.timedCall@2沿@1欄位，callerStart改Time128、playbackMap改Envelope2；source.video@3沿@2欄位，sourceSpan/moduleStart改Time128、leafTiming為closed {tag:rateRational,rate:Ratio128} 或 {tag:curveWideF64,interpolation,points}，duration由sourceSpan及本版規則導出，不重複保存第二個span。Root context-v2沿既有snapshot/output/bindings/seed/extent/rate/sample欄位，callerPlacement採Time128且clock為Envelope2；所有input/output scope明示，不以JSON數字自動猜版本。Direct old time-bearing node在v3拒絕或經明示migration；舊record Ref不是授權任意混用舊node context。

### Profile dispatch table

| Profile / status | Root context / envelope | Time-bearing nodes | Record execution |
|---|---|---|---|
| sdr-rgba-v1 / historical renderer unavailable | historical frame-grid context | original source.video@1/root-phase defaults | 不隱式升級，不承諾舊renderer交付 |
| sdr-rgba-module-time-v2 / historical full renderer not required | context-v1 / wire1 | timedCall@1、source.video@2 | pure-time-v1 evaluator是獨立capability；只有實際available才可執行Ref1 |
| sdr-rgba-module-time-v3 / 本次implementation target，未實作前unavailable | context-v2 / wire2 | timedCall@2、source.video@3 | Ref2照module-wide-map-v1；Ref1僅經available的pure-time-v1 evaluator並lossless lift；old→new永不允許 |

Discovery須分開完整renderer、pure time evaluator、node/schema與request readiness。能讀old records不等於能執行整個old profile；v3需要的legacy evaluator缺失時prepare回located unsupported，不假裝新kernel兼容。所有limits/tool schemas維持既有有界規則。

## 4. New module-main envelope

Module-main新policy=`module-main-contained-v1`、endpoint strategy=`module-endpoint-v2`。舊record與legacy-main舊policy不改。若carried map已有new refs而main為legacy，使用linkedTransportV2的`legacy-compatible-envelope-v1`＋原legacy endpoint adapter重建原f64 envelope，再Dec128匯入，不能建立old→new ref。

新module-main canonical window [S,E)，D=E-S>0。Raw requests固定為t_start=RN(oldPlacement)、t_end=binary64_add(t_start,RN(prior.duration))，不是獨立RN(canonical end)。Endpoint策略如下，start再end固定順序求值：

| envelopePolicyVersion / endpointStrategyVersion | Accepted operands | Endpoint producer與envelope |
|---|---|---|
| legacy-compatible-envelope-v1 / legacy-endpoint-v1 | before/after皆legacyEngine | 完整沿原Retime::at，包括raw外框branch、constant比例、既有engine round/None fallback/clamp；令rx/ry為返回F64，x=Dec128(rx)、y=Dec128(ry)。w=binary64_sub(ry,rx)，rd=max(w,pinned legacy F64 MIN)，rs=max(min(rx,binary64_sub(rawAfter.end,rd)),rawBefore.start)。保存legacyEnvelope={rs,rd,binary64_add(rs,rd)}；canonical s=Dec128(rs)、d=Dec128(rd)。不套新parent cap |
| module-main-contained-v1 / module-endpoint-v2 | before/after皆moduleClock128 | 對每個raw t先以F64比較：t<=before.rawProjection.start回after canonical placement；t>=before.rawProjection.end回after canonical end；相等也走這兩branch。只有內部點才算r=(Dec128(t)-Dec128(rawBefore.start))/(Dec128(rawBefore.end)-Dec128(rawBefore.start))，tc=beforePlacement+r*beforeDuration，再回H0(tc)的effective Time128。逐步checked、先除後乘。結果若不在closed after canonical window則NumericPrecisionLimit，不另加未記錄clamp。再按下述wide containment求s/d，legacyEnvelope必null |

因此TOUCH外部requests先取endpoint branch，而**continuous H0的side extension仍單獨用於q0/q1與可逆transport**，不能把兩個階段互換。Before raw window若collapsed、不finite或operand不相容即拒絕。

producerVersion是closed enum且必精確等於endpointStrategyVersion。numericPath是bounded有序array：Entry為{kind:record,endpoint:start|end,ref:Ref,operation:forward|inverse}或{kind:legacyEndpoint,endpoint:start|end,adapterVersion:legacy-endpoint-v1}。Legacy endpoint每次進入都發一個legacyEndpoint entry；module boundary branch不評估record所以不發record entries。Module內部H0及其遞迴forward/inverse在進入record時先記entry，再依既定求值順序記子calls；start endpoint全部在end前，不排序、不去重，cache必重放同一logical trace。只記endpoint求值，不把驗證或q0/q1的額外計算混入。每個ref/kind/version需可解析；不准caller自訂版本字串或因cache改path。

若內含curve/legacy evaluator，effective結果仍依其已pin版本，不從數值長相猜frame fraction。endpointResults逐欄從此演算法重建。

Flags固定重建（所有相等比較用對應型別精確相等）：

| Flag | legacy-compatible | module-contained |
|---|---|---|
| floorApplied | w < pinned legacy F64 MIN | (y-x) < min(1/60,D) |
| parentCapApplied | false（舊算式沒有此cap） | max(y-x,min(1/60,D)) > D |
| startShifted | rs != rx | s != x |
| endpointImported | true | numericPath含Ref1或curveWideF64 entry，**或**下述projection mismatch；否則false |

兩policy共通：mainCoverageAdjusted=(B0!=A0或B1!=A1)；transportBoundaryAdjusted=(s!=q0或checked(s+d)!=q1)；transportExtended=(oldPlacement或oldEnd超出before continuous domain且實際使用核可side extension)；canonicalEndpointAdjusted=(checked(s+d)!=Dec128(projectionResult.end))。projectionResult始終是RN(s)、RN(d)及其binary64 sum，不是第二個authority。

Module projection mismatch精確定義為任一成立：Dec128(rawRequest.start)!=oldPlacement、Dec128(rawRequest.end)!=oldEnd、任一before/after rawProjection.start與其canonical placement不同、或rawProjection.end與其checked canonical end不同。此保守旗標揭露曾用不相等projection，不宣稱每個branch都損失了端點。所有flags都在endpoint/envelope/extension完整重建後計算；caller supplied flags不能改演算法。

允許x=y作已折疊的endpoint request並由floor展開；但底層continuous q1仍須大於q0以建立可逆transport，數值collapse須報NumericPrecisionLimit，不用floor虛構可逆性。x>y拒絕，parent D<=0拒絕。Endpoint只決定請求，不把零request當零parent。新floor明確是數學Ratio1/60秒，**不是**legacy double的Dec值。

以下僅適用module-main-contained-v1的固定wide運算：f=min(1/60,D)；d=min(D,max(y-x,f))；s=max(S,min(x,E-d))。檢查S<=s<s+d<=E，無epsilon。record.duration=d、newPlacement=s；end不另存authority。RN legacy start/duration與其binary64-added end僅projection/provenance，不要求非結合的兩種end相等；投影collapse/nonfinite或下游要求無法表達時明確拒絕，不改canonical時間。

Legacy f64 eligibility/trigger/make_room/TOUCH/hidden/crossing/after/ripple ordering不變。Main module endpoint策略不使用placeholder speed；same-duration reshaping未push不新增carry。新ordinary成功carry取得retained feature；rate-invalid ordinary Video/Audio保留原not-carried→ripple fallback並回明確outcome，不聲稱contained；Module不可走rate fallback。

H0沿coverage-before-inverse：A_inverse(A0+((B(t)-B0)/(B1-B0))*(A1-A0))。在new record中ratio/translation是checked wide operations；embedded numeric records依各自版本求值並攜error/provenance。Extension bounds仍從原raw eligibility及各variant continuous domain/clip projection gaps逐側重建，只延伸已通過membership的物件。New ExtensionProvenance128欄位與v1對應但皆Time128，不限制成單一TOUCH值。

q0=H0_extended(oldPlacement)，q1=H0_extended(checked oldPlacement+prior.duration)。固定求值：H(t)=s+(((H0_extended(t)-q0)/(q1-q0))*d)；H_inverse(y)=H0_extended_inverse(q0+(((y-s)/d)*(q1-q0)))；H0_inverse(y)=B_inverse(B0+(((A(y)-A0)/(A1-A0))*(B1-B0)))。全部先內括號再外括號、checked wide、ratio-first。M_new(u)=M_prior(H_inverse(s+u)-oldPlacement)；不重warp內部keys或二次ripple。重建prior span、operand domain/variant、endpoint results、envelope、flags與全closure後才接受。Canonical結果不再被v1的duration=Dec(legacyResult.duration)限制；legacyResult/projection若存在只作已重建provenance。

## 5. Wide continuous evaluation and curves

RateRational forward/inverse使用checked rationals，保持exact witness。Scale與exact affine compositions按closed algebra保持witness；curve/legacy paths不製造未證明witness。

curveWideF64 duration derivation沿§3固定兩次RN/div的規則；不稱exact rational積分。求值先用wide相減取得caller-local u，再計wide u/D後RN；共享core consumed(x)按既有Hermite/linear operation order求A；offset=binary64_mul(RN(D),A)，再a+Dec128(offset)。Inverse先wide (m-a)/D再RN，核心bounded fraction_at_consumed後binary64_mul(RN(D),fraction)，Dec128 elapsed再加caller placement。非finite/underflow/不可區分domain/非正derivative/超限誤差拒絕。

這是新的module numeric policy，不宣稱逐位等同v1的absolute F64 subtraction。仍禁fast-math/FMA reassociation，採pinned版本、outward interval replay、inverse conditioning與公開precision/work limits。採樣membership用wide effective time與trusted exact witnesses，half-open語意不變；uncertainty不授權改選影格或提升inactive。v1 records維持v1的operating order、duration與限制。

## 6. Core-owned wide media trace

新增`module-wide-source-v1` checked core entry，不改普通Clip/Rational API；使用共同source-map/curve公式，不在host另寫speed mapping。傳Time128 leafStart/duration/source span、typed rate/curve與effective sample，先wide membership/offset；不能因持久欄位可存就呼叫舊i64 operators。

- Wide affine：checked (sample-start)*rate + sourceOrigin。移除舊i64中途窄化fallback是此新numeric policy的明示改變，不能冒稱舊結果。
- Wide curve：wide local offset/duration→correct RN，核心consumed，先依pin規則把**consumed offset** round至µs，再wide加sourceOrigin。不能改成把total sourceTime round。對consumed offset不能安全進原legacy round helper時明確NumericLimit，不隱式飽和。
- Trace包含canonical/effective input、active witness decision、conversion stage及下列offset-domain provenance。V3不繼承historical §5的absolute-F64 candidate/nearest-interior-F64搜尋。

### V3 source-boundary sequence

令source span=[S,E)、L=checked(E-S)>0。先依已宣告wide input-membership/witness規則判leaf active；inactive直接不求source。輸入domain accommodation先於source計算，不能在source階段把inactive提升。

1. Affine產生exact checked offset及raw q=S+offset；其active/domain及duration assertion都成立時應在span內。若exact affine仍越界，報NumericInvariant/Representability，不套µs accommodation。
2. Curve core同次計算回finite unrounded **offset** c、其outward reference enclosure I、實際µs轉換的offset_raw與各stage誤差。µs轉換固定沿已pin的legacy consumed-offset程序：binary64 c*1_000_000後round ties-away-from-zero及其範圍檢查，再lift tick/1_000_000成Time128；不把S轉F64。raw q=checked(S+offset_raw)。
3. raw q在[S,E)內就用它，accommodation=none，即使I跨內部PTS邊界也不換frame。若raw q在外，只能嘗試下列**唯一**curve候選，不對decoder q clamp。
4. 先證明：active已成立、curve/coverage assertions與positive map已驗、I整體位於offset domain [0,L)（upper嚴格小於L），且所有reference/offset conversion誤差通過已宣告temporal budget。比較F64 enclosure bounds與L時須保持精確/outward方向；無法checked表達或證明時回NumericPrecisionLimit，不能把I往內round。這項保守條件可能拒絕極近邊界的合法stored inputs，discovery/diagnostic須明示，不誤報缺資源。
5. candidate_offset=Dec128(c)，只轉**偏移**。需0<=candidate_offset<L且candidate q=checked(S+candidate_offset)在span內；source-origin addition必checked、不得形成absolute F64。將candidate相對reference enclosure的最壞誤差納入原預算，並記raw→candidate correction大小；不自動把預算調大。通過才用candidate q，kind由raw q<S判start、raw q>=E判end。
6. 任一條件失敗即NumericPrecisionLimit/Representability；不繼承absolute nextDown fallback、不猜native PTS或尋找另一個看似合法sample。第4、5步在I觸及L時的處理由§9.3取代。真正超出source coverage仍是coverage失敗，不是可修正的conversion事件。

V3 detail schema固定為closed union，traceSchema=module-wide-source-detail-v1，沿原sample/qualified-leaf索引。Common fields：sourceOrigin:S、sourceLength:L、rawOffset/effectiveOffset/rawSourceTime/effectiveSourceTime（皆Time128）、input witness/activity、accommodationKind:none|start|end、numeric/adapter版本及mappingKind。mappingKind決定唯一payload：

| mappingKind | Required payload / invariants |
|---|---|
| affine | {exactOffset:Time128,referenceOffsetEnclosure:{lower:Time128,upper:Time128}}；rawOffset=effectiveOffset=exactOffset、rawSourceTime=effectiveSourceTime=S+exactOffset、accommodationKind=none。若incoming clock具exact witness，reference enclosure是exactOffset singleton；否則以checked wide affine map傳播incoming enclosure，不能把繼承不確定性假稱為0。無法表達該bound則numeric failure。不產生unroundedOffset F64或curve candidate |
| curve | {unroundedOffset:F64,referenceOffsetEnclosure:{lower:F64,upper:F64},convertedOffset:Time128,candidateOffset:Time128或null}；F64 bounds必finite、ordered且保持outward規則，rawOffset=convertedOffset。無accommodation時candidateOffset=null、effectiveOffset=rawOffset；有時candidateOffset是§6第5步或§9.3實際採用的候選值，effectiveOffset等candidateOffset |

禁止其他payload fields/隱式F64 coercion。Reference source enclosure是sourceOrigin加對應offset enclosure的平移，不形成absolute F64。Curve與affine的不確定性不能混用型別或製造假的c。全部欄位進trace/cache identity與artifact quotas，preview/sequence同context同詳情。新增planned fixture：affine offset=1/3、適當exact span/rate，trace保留1/3及singleton rational enclosure，不經0.333…的decimal化；另測有incoming clock uncertainty的affine propagation。

Required vectors（規劃待實測）：S=0、1/10、10^18各配L=1、curve1、elapsed .9999996，raw offset1而candidate=Dec128(core實際unrounded c)，應位於約.9999996附近；golden須pin實際binary64結果，不直接拿輸入值代替c。在證明I內含條件成立時須得到S+candidate而非RN(S)+candidate。另測exact start、near-start（µs offset可能0，仍合法）、exact end inactive、未能證明I<L的拒絕、origin+candidate溢位及constant exact path不走curve救援。這些不是前次f64 spike已覆蓋。

Native PTS/timebase/origin可精確lift至Time128比較；不為了使用i64而近似q。Seek只使用selector已確認的native decode anchor及其原始stream timestamp，該native API的i64範圍必檢查；不可將wide q直接round成seek值再宣稱精確取樣。Backend固定、terminal evidence、reorder/GOP/thread/work/pin/draining規則不變。

## 7. M3 retained feature and output boundaries

M3新typed retained-clip-timing-v1保存Time128 placement/duration＋policy，不是extra flag，不依賴main存活。跨所有timelines、history、duplicate/paste/template留requiredFeatures；沒有module但仍有feature不得落回v2。Ordinary未採feature路徑保持原規則。完整mutation inventory逐項preserve/update/derive/remove或明確原子拒絕，不能以未測的merge/freeze等廣泛承諾代替adapter。Module trim/split等仍不新增。

Root/M3 exporter採一個明示sample adapter：output-local n/rate；global effective instant=Q_rate(selectionOrigin)+n/rate。Canonical global intervals直接比較此instant；若resolver持local intervals，先加raw selectionOrigin轉global一次，不重複減origin。Ordinary未採feature的extent contribution不變。Module/retained intervals有eligible indices時貢獻1+max(n)，無則0；combined N取max，shared local video/audio endpoint=N/rate，不用global endpoint當mix長度。

Integer index/ceil/range/count必checked；N或底層frame counter不可表示即prepare失敗。實際ordinary renderer仍沿舊local clock；feature resolver不可再獨立round其duration而把已排sample丟掉。Audio時間轉sample-count遵循既有mixer adapter並驗range；rounding/codec delay不得默默宣稱decoded端點相等。Mux使用encoder實際timebase/packet timestamps且做range檢查；不把wide canonical end直接cast進container。真renderer/audio/encoder/mux fixture是交付gate，不是3370 harness已覆蓋。

### M3 mandatory handoff acceptance map

M3修訂提案必將以下每列映射到named requirement/scenario及實作task；不能只以「沿M2」帶過。Planning可在tests未執行時審查，但M3 implementation交付前須各列實證。

| ID | M3必規範並驗證的範圍 | Gate examples |
|---|---|---|
| H1 | retained feature跨全部timelines、history、dup/paste、template/import及最後main/module刪除的lifetime；無隱式v2 downgrade | inactive timeline、main刪除後重開再duplicate、跨Project paste、Undo/Redo |
| H2 | 每個直接/間接timing writer逐項preserve/update/derive/remove或原子refuse；包含UI/內部commands/Batch與postprocess | exhaustive inventory、legacy AddText+Match防回歸、普通trim/add/delete導致位移、timeline clone與失敗batch |
| H3 | feature-bearing ordinary clips的**evaluation timing**與canonical membership，而非只加extent | resolve不得再把短duration量化成0；source selection/provenance及following-main overlap |
| H4 | selection raw origin、Q(origin)、global/local intervals只轉換一次；checked frame/sample counters | nonzero origin、rational FPS、empty-membership、terminal valid sample；審核concat-export resolve.rs的round/cast接縫 |
| H5 | video scheduler/audio mixer共同local endpoint及檢查過的sample-count/timebase/encoder/mux conversion | 真export lib.rs timeline_extent到mixer的as_f64邊界、audio padding/trim、codec delay/packet endpoints；不得用harness充當mux驗證 |
| H6 | legacy-only invariance與普通rate-invalid not-carried fallback分開列明；Module不得用該fallback | 純舊Project goldens不變、成功carry與fallback結果分流、retained feature不因fallback丟失 |

## 8. Evidence and delivery gates

已測：candidate scoped f64 carry/persistence/專門duplication接縫、2332 wide envelope及139920 membership、630 floor paired differences；只支援本次有限觀察。不使用±1µs fixture作一般容差，也不宣稱Time128 codec/core adapter已跑。

新增必測：canonical strings/unknownversions/128 bounds/unchecked-overflow負例；mixed ref矩陣依§9.5執行（原列的old hash穩定測試隨歷史evaluator一併取消）；exact1/240與Dec1/240 boundary；rational-rate與wide-flat-curve差異明示；curve wide-span duration assertions；core checked trace overflow/consumed-offset rounding；native PTS anchor、選段origin、audio sample counters/mux packet端點；retained feature全部mutation及刪最後main後保存。有限range內不相容不可藉「structural valid」宣稱render成功。

## 9. Apply階段補充（2026-12-22）

§1–§8 未定或只寫意圖的細節在此固定。任何改動須升版並重審。

### 9.1 Wire2 canonical編碼與closure

Record digest為下列bytes的小寫十六進位SHA-256。基本編碼沿M1 canonical程序：`str`＝u64 LE位元組長度＋UTF-8；`u32`＝LE；`f64`＝IEEE bits LE，-0寫成+0，非有限值拒絕；`bool`＝單byte 0/1；nullable＝byte 0，或byte 1＋值；array＝u64 LE長度＋依序元素；closed enum與tag以wire名稱的`str`寫入。Time128與Ratio128各寫canonical十進位`num`、`den`兩個`str`。Ref＝u32 recordVersion＋digest `str`。Interval＝Time128 start、Time128 end。欄位名稱不寫入。

Record＝`str`「module-time/record/v2」、u32 recordVersion、`str` tag、`str` numericVersion、Interval contentSpan、Time128 duration，再寫該tag的payload。Digest不寫進自己的bytes。各結構的順序：

| 結構 | 順序 |
|---|---|
| CurvePoint | f64 at、f64 speed、nullable f64 slope |
| F64Window | f64 start、f64 duration、f64 end |
| rateRational | Ratio128 rate |
| curveWideF64 | str interpolation、array of CurvePoint |
| durationScale128 | Ref priorRef、Time128 targetDuration |
| linkedTransportV2 | Ref priorRef、Time128 oldPlacement、Time128 newPlacement、Operand beforeMain、Operand afterMain、str endpointStrategyVersion、str envelopePolicyVersion、endpointResults、reconstruction |
| Operand | str tag、str domainId，再寫該variant的payload |
| moduleClock128 | Time128 placement、Ref mapRef、F64Window rawProjection |
| legacyEngine | str adapterVersion、F64Window rawWindow、f64 rawSourceStart、f64 rawSpeed、nullable array of CurvePoint rawSpeedCurve、Time128 start、Time128 duration、Time128 sourceStart、Ratio128 speed、nullable（str interpolation、array of CurvePoint） |
| endpointResults | Time128 x、Time128 y、str producerVersion、array of Entry |
| Entry | str kind、str endpoint；record再寫Ref ref、str operation；legacyEndpoint再寫str adapterVersion |
| reconstruction | f64 rawRequest.start、f64 rawRequest.end、nullable F64Window legacyEnvelope、F64Window projectionResult、ExtensionProvenance128、八個bool（依§3順序） |
| ExtensionProvenance128 | continuousStart、continuousEnd、rawEligibleLower、rawEligibleUpper、carriedLeftGap、carriedRightGap、maxLeftExtension、maxRightExtension，皆Time128 |
| leafTiming（source.video@3內） | str tag；rateRational寫Ratio128；curveWideF64寫str interpolation、array of CurvePoint |

`rawRequest`是F64，不是Interval。

Envelope2嵌入definition的canonical編碼時寫u32 formatVersion、Ref rootRef、array of records128的digest（遞增排序）；寫入的是由record內容**重算**的digest，不得直接寫map key。Record集合必須恰為rootRef的可達集合，邊為priorRef、beforeMain.mapRef、afterMain.mapRef；numericPath內的ref只需存在於集合內，不算可達邊。缺少、不可達、key與重算值不符、重複digest都是格式錯誤，在definition驗證時拒絕，早於digest比對、草稿建立與發布。Records128的canonical bytes總長計入definition大小上限。

Dec128採用的最短十進位固定為：在能round-trip回同一binary64的最少有效位數中，取最接近真值者；兩者等距時取末位為偶數者。這與serde_json及Python repr的輸出相同，不得依賴語言內建格式化在等距時的選擇（例：705175673205.53125取705175673205.5312）。

型別運算固定為：時間±時間得時間；時間×或÷比率得時間；時間÷時間得比率；比率×或÷比率得比率。沒有時間×時間。

Wire物件：Time128與Ratio128為`{"num":string,"den":string}`，型別依欄位位置決定，不能互換；Ref為`{"recordVersion":2,"digest":string}`。

### 9.2 Clock的取樣端點

本節只用於**取樣**：產生影格的forward路徑，以及它的inverse查詢。§4的endpoint x/y、q0/q1與record重建採閉區間求值：raw等於閉端點時保留；raw超出閉端點，但越界量加reference enclosure誤差不超過§9.4 budget時，取該閉端點；超過才回NumericPrecisionLimit。這是決定性規則，重建時重算，不另存欄位，也不套用本節的取樣修正。§4對H0(tc)最終結果的視窗檢查不變。

1. 閉端點回exact端點：u=0→contentSpan.start、u=duration→contentSpan.end；transport在兩端回exact的s與s+d，反向回exact的oldPlacement與oldEnd。端點結果帶exact witness。
2. 取樣只接受0<=u<duration，其餘是inactive，不是錯誤。u=0合法。
3. 目標區間[T0,T1)與L=T1-T0依方向決定：forward為contentSpan；inverse為[0,duration)；H為[s,s+d)；H_inverse為[oldPlacement,oldEnd)。複合運算的每一步各自套用並各自留紀錄。
4. Interior輸入的raw結果落在[T0,T1)內就直接使用。落在外面時只允許下列唯一修正：先證明raw超出該端點的量加上reference enclosure誤差不超過§9.4 budget；下側取exact T0；上側取T0+Dec128(p)，p是滿足**Dec128(p)<L**的最大binary64，以精確有理數比較Dec128(p)與L，不是比較p與L（L=3/10時p=0.3的最短十進位等於L，不可用）。p在offset domain計算，不把絕對origin轉成F64。修正量計入誤差，並記accommodationKind=clockStart或clockEnd。無法證明，或沒有正的p，回NumericPrecisionLimit。
5. 理由：curveWideF64的duration=Dec128(RN(L)/mu)可能比真正的L/mu大約1 ulp，落在真正終點的output sample依canonical半開membership仍屬該module。拒絕會讓合法片段無法輸出。下一段若採canonical判定且從本段canonical end開始，把該格視為inactive會留下空格；下一段若是舊量化的普通片段，或放在精確的影格時刻，該格會同時屬於兩段，疊放順序由M3 H3定義並測試。
6. 子層或leaf以父層修正後的effective值做精確半開判定，不再提升。子層或leaf因此inactive時輸出透明並記clockBoundarySensitive；這不是錯誤。
7. Exact affine路徑不會產生越界的raw；若發生即為NumericInvariant錯誤，不套修正。閉端點供編輯計算，不因此成為可取樣的影格。

必測實例：content[0,100/240)、mean 2、24fps、n=5；content[0,16/240)、等速1曲線、30fps、n=2；content[0,348/240)、線性1→2、30fps、n=29；父層content[0,56/240)等速1曲線、30fps、n=7，子層線性1→2、content長84/240（子層inactive）。

### 9.3 Leaf source trace在終點的處理

適用條件：leaf的active已成立，且raw q>=E。§6第4步的curve/coverage assertions、positive map與轉換誤差證明，以及第5步的checked加法、誤差計入與修正量紀錄全部保留；只取代「I上界須小於L」與候選公式。I上界超出L的量（未超出為0）加I的寬度不超過§9.4 budget時，candidate_offset=min(Dec128(c),Dec128(p))，p依§9.2第4點以本節的L定義；candidate q=checked(S+candidate_offset)，kind=end。Trace的candidateOffset記實際採用值。超過budget或任一證明失敗回NumericPrecisionLimit。I上界與Dec128(c)都小於L時，結果與§6相同；raw q<S仍照§6。

理由：content[0,100/240)、mean 2直接放在source.video@3上時，24fps第5格的真值恰為L，再精確的enclosure也不會小於L；不處理則§9.2救回的影格會在leaf再次失敗。

### 9.4 Temporal budget

v3的`maxTemporalError`預設且上限為1/1000000秒，caller只能調低，值進prepared identity。以§5要求的outward interval replay與inverse conditioning計算；超過即NumericPrecisionLimit。Exact witness路徑的誤差為0。RateRational與DurationScale128自身不新增誤差，但必須傳遞輸入或prior的誤差：RateRational的forward乘以rate、inverse除以rate；DurationScale128的inverse乘以Dnew/Dprior。

### 9.5 歷史evaluator不交付

本change不實作pure-time-v1 evaluator。拒絕順序固定，逐步的錯誤碼見node-wire-v1.md §4.3：先驗JSON結構、formatVersion與Ref形狀；再查跨表重複digest與old→new（legacyRecords內任一priorDigest或mapDigest等於records128的key；不必完整驗證舊record），屬格式錯誤；其餘wire1 envelope、recordVersion 1的Ref或非空legacyRecords回located unsupportedCapability。Validate、publish、package reopen與prepare採相同結果，因此含歷史資料的definition不會被發布。

§3與§4中「new→old先按原numeric semantics求值」及endpointImported的Ref1條件保留為未來版本規則，本change無可達路徑。`legacy-compatible-envelope-v1`不需要該evaluator：Retime::at只供endpoint x/y；linkedTransportV2內legacyEngine的連續A/B一律用§5順序，即effective時間先lossless lift，等速為checked affine，曲線同curveWideF64的forward／inverse，單側導數依§4；不使用temporal-wire-v1的absolute-F64順序。LegacyEngine的閉端點：起點為effective.sourceStart；終點在等速時為sourceStart+speed*duration（checked），在曲線時為sourceStart+Dec128(binary64_mul(RN(duration),consumed(1.0)))。

### 9.6 歸屬

Time128、Ratio128、outward interval與module-wide-source-v1在concat-core；concat-project持有record、closure、transport與IR，並re-export時間型別。不改concat-core既有Rational、Clip、SpeedCurve的行為。

### 9.7 Envelope matrix的適用列

`docs/research/2026-11-21-rational-window-probe/full-envelope`的2332列中，1167列採exact 1/60，是§4 wide containment算式（s、d、end與membership）的conformance，不涵蓋endpoint策略、raw request、projection或endpointImported等flags；其中部分列的x或y在parent外，合格的module-endpoint-v2不會產生。其餘1165列採legacy十進位floor，不屬v3 policy，只用於證明兩種floor不可互換（630組配對結果不同）。Fixture由研究資料與其oracle產生，不手抄。
