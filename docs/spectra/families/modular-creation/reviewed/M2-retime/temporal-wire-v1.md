# Temporal wire/numeric contract v1 — normative supplement to runtime-profile-v2

此檔為M2 retime revision第一輪修訂，尚待critic。以下明定重建與數值算法；不是runtime測試證據。

## 1. Scalars and single authority

`Time`為canonical RationalTime {num:i64,den:i64}，positive denominator/reduced；checked widened integer arithmetic後約分，再檢查i64範圍，禁止使用會panic的Rational operators作未檢查計算。`F64`是finite binary64，JSON採shortest round-trip decimal，-0規範為0；對canonical欄位不偷偷修整。`RN(Time)`必須以integer quotient/remainder實作正確round-to-nearest ties-to-even，而非把num/den分別as_f64後相除。`Dec(F64)`精確解析其canonical decimal後約分；非可表示明確NumericRepresentability，不改成microsecond。

Caller window唯一authority為`placement:Time`與`duration:Time`；end只能用checked placement+duration求出。Content span用明示{start:Time,end:Time}，length為checked差。Legacy projection的start=RN(placement)、duration=RN(duration)、end=RN_binary64_add(projectedStart,projectedDuration)；不要求這個end等於RN(canonical end)。

從legacy carry結果匯入時：placement=Dec(rawStart)，duration=Dec(rawDuration)，canonical end=兩者相加；另保留rawStart/rawDuration/rawEnd=binary64_add(rawStart,rawDuration)供membership/envelope provenance，不把Dec(rawEnd)當canonical end。驗證兩個field的RN round trip相等，不要求不可能的三者同時相等。若Dec(rawEnd)不等於canonical end，`canonicalEndpointAdjusted=true`。

Golden：rawStart=0.1、rawDuration=0.2、rawEnd=0.30000000000000004；canonical placement=1/10、duration=1/5、end=3/10；start/duration projection仍是原兩個F64。Save/reopen不得改採rawEnd重算duration。

## 2. Closed records

Envelope為{formatVersion:1,numericVersion:"module-map-f64-v1",rootDigest,records}。records是digest→record的有界map，digest為M1同一canonical hash程序作用於完整record（不包含其digest map key）。所有refs在此closure內；拒絕unknown/duplicate fields、cycles、missing refs及錯domain。所有record含tag、contentSpan、duration、numericVersion；duration是持久化、hashed、不可獨立寫的assertion，不只放prepared handle。Reader/prepare以該numericVersion重算並要求精確Time相等，不能因runtime升級改寫保存值。

| tag | 額外欄位（全部必填，除明示nullable） | caller-local domain及驗證 |
|---|---|---|
| rate | rate:F64 | r在[1/16,16]；D=Dec(RN_binary64(RN(contentLength)/r))，duration必等D；local[0,D]→contentSpan |
| curve | interpolation:linear/hermite, points:[{at:F64,speed:F64,slope:F64或null}] | linear的slope全null、hermite全finite；端點0/1/嚴格遞增，已符合monotone限制；mu由pinned core積分求；D=Dec(binary64_div(RN(length),mu))；duration必等D |
| durationScale | priorDigest, targetDuration:Time | prior.contentSpan必與本record相同，duration=targetDuration>0；M_new(u)=M_prior((u/D_new)*D_prior)，inverse反向；不重寫prior |
| linkedTransport | priorDigest, oldPlacement:Time,newPlacement:Time,beforeMain:Operand,afterMain:Operand, endpointStrategyVersion, legacyResult:LegacyWindow, extensionProvenance:ExtensionProvenance, adjustment:Flags | prior duration決定old canonical end；本duration=Dec(legacyResult.duration)，newPlacement=Dec(legacyResult.start)；依§3重建H，M_new(u')=M_prior(H_inverse(newPlacement+u')-oldPlacement)。不把absolute時間直接傳入local map |

`LegacyWindow`={start:F64,duration:F64,end:F64}，end必等pinned binary64 add結果。`Flags`={mainCoverageAdjusted,transportBoundaryAdjusted,touchExtended,canonicalEndpointAdjusted}，全部bool assertions，由operands/windows重算精確相等，不接受caller自行宣稱false。Coverage endpoints不另存可寫副本，從operand的closed endpoint方法導出。Persisted snapshots包含此完整closure及numeric/endpoint/legacy-adapter versions；prepared fingerprint另加implementation/build identity。Unsupported canonical version拒絕讀寫，不部分修復。

Operand為以下closed tagged union：

| tag | 欄位 | 意義 |
|---|---|---|
| legacyEngine | adapterVersion:"project-source-map-v1",rawWindow:LegacyWindow,rawSourceStart:F64,rawSpeed:F64,rawSpeedCurve:null或[{at:F64,speed:F64,slope:F64或null}],effective:{start:Time,duration:Time,sourceStart:Time,speed:Time,curve:null或{interpolation:linear/hermite,points:[{at:F64,speed:F64,slope:F64或null}]} } | raw欄位是immutable pre/post project timing；effective必與pinned source_map::engine_clip轉換相等（包括既有microsecond/curve normalization），不得沿invalid fallback製造0/1。Continuous B/A只讀effective timing的shared core primitive，不解碼、不帶locator。End方法在closed interval計算，不呼叫half-open source_time_at當endpoint |
| moduleClock | placement:Time,mapDigest,rawProjection:LegacyWindow | mapDigest參照同closure，window由map.duration導出；rawProjection須等本節指定projection。B/A(t)=referencedMap(t-placement)，content endpoints來自該record。包含already-transported main map，不得使用legacy clip.speed占位值 |

before/after main operands須有相容的content/source domain identity（同一main的同一logical source domain；identity為opaque stable domain ID，作為兩variant的必填`domainId`），不可跨不相關來源做source共軛。M3 builder須由已授權Session前後狀態驗證domainId與main身份，不信任caller自行貼的label。Source-span改變可正規化但必記flag。

linkedTransport的mandatory reconstruction順序：先驗contentSpan精確等於prior.contentSpan；以oldPlacement及prior.duration重建舊raw projection（start/duration RN、end binary64 add）；before/after須同為legacyEngine且策略legacy-endpoint-v1，或同為moduleClock且策略module-endpoint-v1，mixed variants/錯策略拒絕。按§3重算完整legacyResult，三個F64欄位必與保存值精確相等；接著重算newPlacement、duration、extensionProvenance及Flags逐欄精確比較。自洽flags不能替偽造window背書。改span、任意放大window但重做flags、策略與variant不符的record都必拒絕。
若legacy record normalization依pinned版本不可重建則明確不支援canonical版本，不能用新helper重算舊pins。

## 3. Endpoint strategy and final transport

Eligibility/trigger完全沿原legacy f64 main-lane/make_room/linkage/TOUCH predicates。Same-duration curve reshaping而未push時，不因map變了額外觸發carry。之後的ripple exclusion不變。

Endpoint策略與floor算式分開：

- legacy main：`legacy-endpoint-v1`精確沿原Retime::at（其existing microsecond inverse/endpoint/clamp行為只用於取得外框），不把該函數拿來作可逆H。
- module main：`module-endpoint-v1`以實際immutable maps建立H0。t為legacy endpoint F64；在raw before start/end外先回raw after start/end。內部將Dec(t)在raw before端點區間的fraction，仿射轉入before canonical caller window，再由H0映到after canonical window，最後RN成F64並限制在raw after start/end。這是明示projection adapter，無microsecond round、無None→end fallback；before map可已含多次transport。

兩策略隨後使用相同原floor/start算式：rawStart=E(old projected start)；rawDuration=max(E(old projected end)-rawStart,MIN_CLIP_DURATION)；rawStart=min(rawStart,rawNewMainEnd-rawDuration).max(rawNewMainStart)；所有運算沿原binary64順序。得到LegacyWindow後按§1匯入canonical newPlacement/duration。這保留ordinary main原外框行為，並為新module main補齊原程式尚不存在的endpoint策略。Module作main時該endpoint provider同樣供其他kind的既有carry計算使用，其rate/fade/key/fallback算式不改；只有被carry的module才走完整clock composition，不宣稱順便修正普通Video的平均rate語意。

Continuous H0的固定順序為A_inverse(A0+(((B(t)-B0)/(B1-B0))*(A1-A0)))。Inverse為B_inverse(B0+(((A(y)-A0)/(A1-A0))*(B1-B0)))。Derivative順序為((B'(t)*((A1-A0)/(B1-B0)))/A'(H0(t)))；使用analytic speed/chain rule，不做finite differences。

ExtensionProvenance是closed record，所有下列欄位必填且重算驗證：continuousStart、continuousEnd、rawEligibleLower、rawEligibleUpper、carriedLeftGap、carriedRightGap、maxLeftExtension、maxRightExtension，皆Time。continuousStart/end對legacyEngine取effective.start及checked start+duration，對moduleClock取placement及checked placement+map.duration。Raw main window取legacyEngine.rawWindow或moduleClock.rawProjection，這兩種gap不能混用。rawEligibleLower=Dec(binary64_sub(rawMain.start,TOUCH))，rawEligibleUpper=Dec(binary64_add(rawMain.end,TOUCH))，使用pinned原predicate運算順序。由重建的raw carried window及old canonical window得到carriedLeftGap=max(0,Dec(rawCarried.start)-oldPlacement)，carriedRightGap=max(0,oldCanonicalEnd-Dec(rawCarried.end))。其餘用checked rational計算：maxLeftExtension=max(0,continuousStart-(rawEligibleLower-carriedLeftGap))；maxRightExtension=max(0,(rawEligibleUpper+carriedRightGap)-continuousEnd)。這同時包含legacy engine µs轉換gap及module projection gap。只有已通過原f64 eligibility的carried物件可用這些界線；不能以extension新增成員。實際延伸距離須在各側界線內，採該側H0端點的positive derivative。touchExtended表示任何已授權transport延伸，真正gap來源由此record辨識。

先重建continuous H0及extension，再以old canonical module placement/duration求q0/q1；用new canonical placement/duration作final H的range。H的固定順序為s'+(((H0_extended(t)-q0)/(q1-q0))*(e'-s'))，H_inverse為H0_extended_inverse(q0+(((y-s')/(e'-s'))*(q1-q0)))。所有derivative須有嚴格positive lower bound。

Canonical window/end、membership、projection gaps及wire assertions用checked rational；continuous map entry先將effective Time與所有Time operands各自正確RN，再進binary64 kernel。包含absolute/local caller平移在內，所有continuous加減乘除一律binary64 RN，按括號及從內到外順序，不允許有的實作先做rational subtraction。其cancellation誤差必進§4 bound。Primitive rate順序ADD(a,MUL(r,u))，curve順序ADD(a,MUL(D,A(DIV(u,D))))；durationScale為prior(MUL(DIV(u,Dnew),Dprior))。Local linked reconstruction為prior(SUB(H_inverse(ADD(s',u')),s))。Closed canonical endpoints先RN才參與continuous formulas。輸出離開continuous evaluator時用Dec轉effective Time；§5 exact witness為獨立、可證明的membership資訊，不暗改上述nominal運算順序。Numeric vector：B0=A0=0、B1=.2、A1=.1、B(t)=.1；進A_inverse前的source值必為0.05，binary64 hex 0x1.999999999999ap-5；乘後除會成0x1.999999999999bp-5，必判不相符。

`mainCoverageAdjusted`比較before/after source/content endpoints；`transportBoundaryAdjusted`檢查final envelope是否等H0_extended(old canonical endpoints)的指定canonical conversion，含floor/rounded bounds；`touchExtended`表示實際使用extension；`canonicalEndpointAdjusted`按§1。任何flag為true不得宣稱未調整footage correspondence。Flags及legacy windows是可驗證的receipt provenance，不是改圖指令。

## 4. Checked numeric acceptance algorithm

`module-map-f64-v1`固定CPU binary64 RN、禁fast-math/FMA contraction與重排；scalar values及Hermite basis取pinned core順序。實作fingerprint可換build，但若改derived時間/順序則須新numericVersion及explicit migration。

接受程序不可只檢查is_finite：

1. 所有rational加減乘除以checked widened integers、先約分/交叉約分，再range check；轉換使用§1正確RN。對實際需要absolute evaluation的domain，RN(start)<RN(end)，且local length/duration的RN嚴格positive；無法區分的span回NumericRepresentability。Knots相鄰距離須正且投影可區分。
2. 每個primitive以outward-rounded interval arithmetic驗其全domain的速度上下界。Hermite每segment一律用Bernstein控制值v0、v0+m0/3、v1-m1/3、v1（m為該segment寬度乘slope）的outward interval hull求speed bounds；linear用兩端hull。不能由各backend自行選較寬鬆算法。所有division denominator interval須排除0，lower derivative>0且upper有限；乘積underflow到0也拒絕。Compose/scale/transport按chain rule累積bounds，不只查個別rates。
3. 同一core polynomial/integral操作序列以interval scalar replay：exact rational input轉換須有floor/ceil binary64 enclosure；每個+/-/*// outward round（以exact integer quotient/remainder或等價IEEE directed rounding產生，不能只對最後結果加epsilon）。跨segment/branch的input interval求所有可能分支的hull；sum按相同順序。這同時涵蓋integral roundoff、domain conversion、subtraction cancellation及duration approximation，不把bracket當唯一誤差。
4. Nominal inverse仍用既有最多64次consumed/bisection規則。其reference-root enclosure擴張量至少=(target uncertainty+integral evaluation uncertainty)/certified derivative lower bound，加final bracket half-width與其他outward arithmetic；composition按E_out<=L_upper*E_in+E_local傳播。若無法得到有限enclosure或超出公開`maxTemporalError`（Time，進prepared identity；此profile上限固定1微秒，caller可下調不可提高），回NumericPrecisionLimit，禁止放寬pixel tolerance吞掉時間問題。
5. Sampling的normative值為此numericVersion產生並經§5處理的effective sourceTime rational；不是無限精度實數理想值。若reference enclosure跨native PTS邊界，仍精確依effective q選interval，不改成nearest或隨backend猜測；記`boundarySensitive=true`、reference enclosure與numeric/adapter版本。這不聲稱不同數值算法會選同frame。相同pinned算法/cold/warm/request order必須相同。超過temporal error上限則失敗，不以boundarySensitive逃避精度gate。

對source coverage端點的special handling只依§5；不能把reference uncertainty當可任意讀越界frame的權限。Artifact manifest必含provenance summary：boundarySensitive sample/leaf數、input/source accommodation數、是否有clock gate sensitivity及detail index identity。詳細records以output sample index＋qualified occurrence定位；media leaf包含raw/effective input及source q、reference enclosure、numeric/adapter/membership版本、accommodation kind、active decision，未執行source mapping時q為null。Clock gate records定位到實際timedCall occurrence，不偽造其未執行的leaf q。詳情經artifact-read受權分頁取得，沿同artifact ACL/TTL/revoke/quota；最小operation outcome不因此洩漏內容。Preview與sequence在同context/sample的provenance必等價，summary不能取代可定位詳情。所有records/index計入metadata/artifact quota；容量不足不得發布缺失detail的成功manifest。不要求泛用subprocess/新provider。

## 5. Engine media conversion and endpoint accommodation

所有root/timedCall/leaf活動判定共用`resolved-clock-membership-v1`，不是只判root。ResolvedTime包含nominal:F64、effective:Time、reference enclosure及可選exactWitness:Time。Root rational sample保留witness；closed endpoint、已證明的identity/純rational平移、以及不引入近似的identity durationScale/call可傳遞witness；general Hermite/inverse沒有未證明的witness。Witness須由可信evaluator的closed規則導出，不接受caller宣稱；identity/rational translation包含rate=1的interior映射，並須驗映射值位於declared content span，不能用witness掩蓋duration近似造成的超界。存在witness時effective=witness；否則effective=Dec(nominal)。這明訂有限精度profile的clock值，不假稱無限精度真值。

每個活動window以effective Time做精確半開比較；before-start與exact-end永遠inactive，不能靠epsilon或reference enclosure把inactive變active。若無witness且enclosure跨活動邊界，仍依effective比較並記clockBoundarySensitive，不能偷偷向內clamp。若有witness使active但Dec(nominal)在外，engineInput使用effective witness並記inputAccommodation=exactWitness；這是source calculation前的input-domain步驟，誤差仍須通過§4 budget。其餘active samples使用effective；engine entry不得再改成Dec(nominal)而丟掉membership。Input raw nominal/effective/witness-policy/active decision皆留provenance。代表向量：nested identity timedCall內leaf start=1/3，effective sample=1/3 active、engineInput=1/3；1/3-δ inactive；end-δ active，exact end inactive。對未能證明identity的nonlinear maps使用已宣告effective clock與sensitivity資訊，不發明boundary witness。

`module-engine-leaf-v1`順序固定：以canonical moduleStart、derived leafDuration、sourceSpan.start及constant speed的Dec值建exact engine Rational（checked可表示）；curve用已驗pinned core knots。對module sample，先依上述規則做該leaf的canonical membership，再以ResolvedTime.effective傳engine，不在呼叫前round到microseconds。時間domain轉換不使用Rational::approximate作pre-membership rounding。

source.video@2的leafTiming是§2 rate/curve的payload（{tag:rate,rate}或{tag:curve,interpolation,points}），不另存contentSpan/duration副本；sourceSpan為唯一span，leafDuration依本numericVersion導出並入prepared identity。此node/profile組合的numericVersion不可隨default升級而改變；改語意須新profile/node compatibility及明示migration。

source_time_at仍是唯一source map算法。核心需提供同一次計算的checked trace adapter（共享原公式，所有Rational中間運算都用checked variant，不以輸入檢查後直接呼叫可能panic的operators冒充安全）：原ordinary API結果不變；module可取得engine自身的unrounded continuous source值/interval及既有converted rational result。不得在host手寫sourceStart+speed或第二套積分。

正常q位於declared sourceSpan內時，effective q=q。若converted q跨sourceSpan任一端，但canonical sample確實位於leaf active domain且core trace證明只是conversion/finite arithmetic誤差：先將core unrounded nominal用Dec轉rational；若它在span內即用它。若unrounded nominal本身僅因受界定的roundoff觸端，使用最近的嚴格interior binary64值再Dec；需有可表示interior值且修正誤差含在checked reference bound/maxTemporalError內。無法證明則NumericPrecisionLimit，不誤報missing resource。不改canonical times或decoder的PTS比較，也不hold到來源終點之外。

記錄raw/effective q、roundingAccommodation(start/end/none)、reference enclosure及adapterVersion；cache/sample provenance包含此選擇。這是明示module-only conversion policy，不改ordinary Clip映射。常數與flat curve在內部PTS邊界可能因既有engine conversion不同而有不同q；規格保證各自的declared-policy結果，不假稱無限精度等價；near-terminal兩者均須經上述規則保持有效interior sample。

Golden：curve全為1、sourceSpan=[0,1)、module sample=0.9999996；sample不預先µs round，core converted q=1，effective q取engine unrounded .9999996，選最後合法presentation interval並記end accommodation。加入near-start、非零source-in、constant/flat-curve及terminal邊界兩側vectors。

## 6. Native presentation evidence

固定明示streamId，不用best-stream heuristic。支援單一連續forward presentation segment；非平凡edit-list裁入frame中途、多段/空洞/矛盾edit mapping明確unsupported。Origin是該已驗segment第一個presentable frame的native PTS，保留原timebase與edit/offset provenance；B-frame按presentation order建立index，不按packet/decode順序。不得用nominal FPS或無provenance的best-effort timestamp補缺PTS。

Terminal end只能由正的、可歸屬最後presentation sample的duration得出：已解析container sample timing table，或decoder frame duration與唯一對應demux sample/packet duration。可用多份時須在同timebase/edit interpretation後一致；矛盾拒絕。總container duration、其他stream結尾、估計stream duration及平均FPS不是terminal證據。沒有terminal證據時，只能準備完全落在已有下一PTS可證明區間的sourceSpan，不可取未知最後格。

Hardware/software decoder在prepare選定並入fingerprint；同job不得透明fallback或重開不同backend。可另行prepare明示software路徑，但已付出的decode/seek/reopen work不從原budget抹除。threads必有explicit positive cap，不用threads=0。所有選幀仍由native PTS selector完成，不由backend的pacing slack決定。

## 7. Required reconstruction/conformance vectors

持久化goldens含完整record hashes、Time與F64字串、numeric/adapter版本、flags、forward/inverse點及sample IDs。至少：nested exact-start1/3／just-before-start／just-before-end／exact-end；legacy start=.00000049,duration=1的兩側raw eligibility edge，以及start/duration rounding方向相反的正例；altered transport span／自洽flags但偽造window／錯strategy負例；non-power-of-two coverage reassociation hex；8→4、Hermite midpoint2.75、parent/child順序、0.1+0.2、重複carry、已transported nonlinear module作main、same-duration-no-push、main/carried floors、TOUCH兩側、large-origin tiny-span拒絕、近鄰knots、deep scale/transport誤差gate、PTS-boundary-sensitive、near-terminal accommodation、nonzero-origin/B-frame/multiple stream/矛盾terminal evidence、save/reopen/Undo。

Generic M1 end-to-end必經atomic graph authoring→publication→package reopen→render：timedCall/video-v2、Repeat placement、舊implicit defaults拒絕、migration新digest及transitive/default redistribution permission；不得只直接建IR繞過registry/package checks，disconnected nodes仍驗。

資源fixtures：小DAG多次引用造成大work、inverse expansions、reordered/cancelled seeks耗盡discard budgets、cache eviction但job仍pin、explicit decoder thread cap、fallback/reopen同budget。所有vectors目前是驗收契約，非已執行測試。
