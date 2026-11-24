# sdr-rgba-module-time-v2 — visual runtime and retime contract

依contract-v2與A-20261121核可。此為待實作的新版規劃，取代family的unit-speed限制；不把historical runtime-profile-v1的時間語意重新命名成新版。M1七node-v1 schema完全不變。時間serialization、caller/local domains、envelope projections、numeric acceptance與media conversion以本change的temporal-wire-v1.md為normative細則；本文的方程與摘要須依其明示轉換執行。

## Compatibility and spatial rules

v2沿用runtime-profile-v1.md的Value model、List/item compatibility、Curve and text oracles、Leaf color and alpha interpretation，以及root extent 1:1、isolated Picture、明示affine placement。只引用這些非時間條款，不繼承舊Root and output mapping或Video sampling限制。

不涉及clock的node-v1保留：phase.stagger、scalar.mulAdd、picture.place、compound.repeat、composite.list、picture.opacity、picture.shapeMask、effect.motionBlur、source.image、text.basic。scalar.curve@1與visibility.window@1只有明示phase wiring可用於v2；未連線的root-default版本不冒充retime-ready。phase.root@1與source.video@1不在v2執行集合。Historical sdr-rgba-v1尚未發布，不要求實作它的renderer；discovery清楚標historical/unavailable，不謊稱兩個profile都可執行。明示migration產生新snapshot/digest、semantic diff及重新驗證，絕不改舊pins。

新增closed trusted descriptors（static clock record不是可執行code，也不替M1舊node加欄位）：

| Node | Signature / semantics |
|---|---|
| phase.module@1 | 無inputs；Scalar(fraction)=(resolved moduleTime-a)/(b-a)，scope由當前root/timed call決定 |
| scalar.curve@2 | 與@1相同keys/unit/ease/range；未接phase時明確使用modulePhase，不改@1預設 |
| visibility.window@2 | 與@1相同Picture/start/end及半開規則；未接phase使用modulePhase |
| compound.timedCall@1 | static definitionDigest/outputPort、M1 typed bindings、callerStart、playbackMap（contentSpan由其root record取得）；output限Picture，保留call-qualified surface；先解析clock再求body；caller半開active interval外回相同surface transparent black。父scope結束自然停止求值，不擴大父span |
| source.video@2 | immutable ResourceRef(video)、streamId、sourceSpan RationalTime interval（start為唯一source-in）、moduleStart RationalTime、leafTiming（closed rate/curve record，與下述primitive相同bounds）、明示color interpretation；leafDuration=sourceSpan長度/leafTiming mean；active=[moduleStart,moduleStart+leafDuration)，外部透明。在當前module domain建立以該start/duration/sourceSpan.start與leafTiming為唯一輸入的engine Clip adapter後呼叫source_time_at，得到native PTS selector的sourceTime；產生native-extent Picture，無implicit fit |

M1 compound.call@1不加clock欄位，透明繼承caller的已解析clock/span；獨立child span/map只由timedCall建立。所有dynamic樣式、shape/mask、字卡與影片均在其qualified occurrence clock下求值。Stagger僅motion offset，不能私自改sourceTime。Static-required參數、Repeat count/body、surface及resource選擇仍不可隨sample改變。

## Canonical time and map records

RationalTime採{num:i64,den:i64}，den>0、gcd=1、zero為0/1；拒絕非正分母、未正規化與checked運算溢位。Caller placement與contentSpan端點為此型別；contentSpan=[a,b)，0<=a<b。新資料不以frame index或模糊f64相等代替canonical時間。

Legacy f64 adapter v1先要求finite，按canonical shortest round-trip decimal表示精確轉為約分rational；超出表示範圍明確失敗，不round到frame或microsecond。反向clip/GUI start與duration projection為正確round-to-nearest ties-even binary64值並須嚴格一致，不能成為第二個writer。Canonical caller end只由placement+duration求出；legacy f64相加的end另存provenance，兩者不強求相等（見wire 0.1/0.2 golden）。M3仍用原始legacy f64/TOUCH predicate決定carry membership，不用新rational比較改成員資格。

Clock descriptor為temporal-wire-v1的完整envelope；root record是contentSpan及numeric-version-derived duration的唯一authority（duration持久化為需精確重算驗證的assertion）。Root caller placement由context/M3 canonical instance提供；timedCall另有parent-content-domain callerStart。不能另寫duration或複製一份可獨立修改的span。Map是一個有界content-addressed DAG：root digest、closed records；refs缺失/循環/unknown tags/錯domain一律拒絕。只允許rate、curve、durationScale、linkedTransport四種record；不是一般expression VM。rate/curve為caller-local [0,D]→contentSpan；durationScale含priorMap與positive targetDuration，求值為priorMap((u/targetDuration)*priorDuration)，inverse反向縮放，contentSpan不變；linkedTransport引用prior map及immutable before/after main timing operands、old/new module caller envelopes、normalization版本及adjustment flags。每個record的clock domain、端點及digest可驗證。

直接setPlaybackSpeed替換root primitive但保留contentSpan；setPlaybackDuration是明示比例rescale map的操作並重新驗證範圍；setContentSpan是不同intent，重驗所有affected source coverage。移動只平移caller placement。不得因更改speed重寫內部keys、已發佈definition或source bytes。

## Constant, curve, nested evaluation

令L=b-a，caller-local u∈[0,D)。固定speed r表示content秒/caller秒：D=L/r，M(u)=a+r*u，inverse=(m-a)/r。

曲線v(x)的x是caller playback fraction，不是modulePhase。A(x)=integral(0..x,v)，mu=A(1)，D=L/mu，M(u)=a+D*A(u/D)，inverse=D*A^-1((m-a)/D)。不把speed暗normalize成mean1。使用core SpeedCurve::consumed/mean/fraction_at_consumed的Hermite/linear基底與共享實作，不另寫spline、不擬合maps為knots。

Canonical curves至少2點，endpoint精確0/1、x嚴格遞增、speed在[1/16,16]；smooth須完整finite slopes並已符合engine monotone限制。prepare/publish不得依with_slopes默默sort/filter/clamp/補點；若engine normalization會改任何欄位則拒絕，authoring可明示產生normalized新draft。Direct constants亦在[1/16,16]。巢狀/transport有效速度可超出此primitive範圍，不clamp或退回legacy video rate fallback；改以finite derivative/arithmetic及公開資源上限驗證。

Parent M_p及位於parent content c的child M_c：m_child=M_c(M_p(t-s)-c)。Inverse反序：t=s+M_p^-1(c+M_c^-1(m_child))。Identity child在對應origin/span下保留incoming clock，不重起global frame index。Closed endpoint mapping供編輯計算；render只取半開active domain。所有leaf完整declared sourceSpan要有固定資源coverage，不以parent裁切作為缺資源的成功理由。

Numerical version module-map-f64-v1：continuous maps使用binary64共享core積分/反解，不在每層做microsecond或frame rounding。Inverse遵循現core至多64次consumed、bracket<1e-15或停止收縮、回midpoint的順序；NaN/out-of-domain須先拒絕，不能沿helper的NaN→0 fallback。Kernel版本/計算順序固定於此numeric profile；會改canonical derived時間的修改必須升numeric版本並明示migration。Implementation fingerprint只隔離不改語意的build/backend/cache，不授權重解saved duration。Primitive duration由finite binary64 L/mu的shortest-decimal rational導出並保存到prepared descriptor；closed end映至b。有限算術誤差需以實際op count/ULP與derivative bounds逐層傳播，inverse誤差包括D*finalBracket/2；不能拿一整格當clock tolerance。對已判定為interior的sample，若map僅因一ULP round碰到exclusive end，採明示nextDown端點修正並計入誤差；大於該界或未可證明的out-of-range失敗。Media邊界才使用既有Clip::source_time_at的rational/microsecond conversion；其module-only near-boundary accommodation及numeric uncertainty provenance依temporal-wire-v1§4–5，不改ordinary API、不宣稱離散轉換可逆。

## Linked carry adapter handed to M3

不修改legacy linkage trigger、main lane、make_room、ripple/push、TOUCH、crossing/after或hidden-lane規則。新module case不得走video/audio primitive rate越界fallback，不因kind略過/拒絕。Carried set仍排除後續第二次ripple。Main可以是legacy media timing operand，或模組的immutable clock operand；不得把module main的placeholder clip.speed當成真正map。

B、A是before/after main continuous maps，定義closed source/content端點B0/B1、A0/A1。先處理coverage，再inverse：

H0(t)=A^-1(A0+(((B(t)-B0)/(B1-B0))*(A1-A0)))；括號順序是numeric契約，不可重新結合。

Coverage與origin相同時才等於真正A^-1∘B；main floor導致不同coverage時，此式是明示source-span accommodation，不宣稱相同footage時刻。不能在未定義的A^-1(B(t))之後才補救。Constant operands退化為既有比例transport。所有operands為immutable完整timing snapshots/versions，不引用可變live clip ID。

對僅因原TOUCH predicate被包含的端點外小段，用H0左/右端的positive單側derivative（engine speed_at及chain rule，不用finite differences）線性延伸；延伸距離依temporal-wire-v1的side-specific ExtensionProvenance計算，包含raw eligibility、legacy effective engine window或module canonical window與carried projection的各自差異，不以單一TOUCH值取代；原f64 predicate仍是唯一membership gate。這只延伸transport，不允許media越出sourceSpan。

依temporal-wire-v1§3分離endpoint策略與共同floor/start算式：legacy main沿原Retime::at；module main用immutable真實map的明示projection策略（含已transported main），再沿原MIN_CLIP_DURATION/start adjustment。Canonical新module envelope [s',e']由匯入的start與duration相加導出，不把legacy rawEnd另當authority；raw結果與差異皆記provenance。取舊module [s,e]，q0=H0_extended(s)、q1=H0_extended(e)，要求q1>q0。最終H(t)=s'+(((H0_extended(t)-q0)/(q1-q0))*(e'-s'))。H_inverse(y)=H0_extended_inverse(q0+(((y-s')/(e'-s'))*(q1-q0)))；H0_inverse(y)=B^-1(B0+(((A(y)-A0)/(A1-A0))*(B1-B0)))，延伸區採對應linear inverse。F_new(t')=F_old(H^-1(t'))；所有內容與內部keys不另warp。當legacy boundary rounding/floor/TOUCH或main coverage改變時，記錄actual flags、before/after envelopes與map identity，UI/receipt不得聲稱未調整的footage時刻完全相等。無adjustment時驗證與原continuous transport一致；所有case驗證H及inverse事件oracle。Rounded Retime::at本身不是可逆函數，不採其None→new_end fallback作新map。

M3須對main-floor changed coverage、末端carried-floor、TOUCH門檻兩側、無floor但rounded curve bounds、module-as-main、Undo/save/reopen逐項驗收；generic authority/numeric/resource失敗仍原子失敗，但不設module-specific unsupported-retime例外。普通clip/key/fade的既有計算不變。先前time-grid研究揭露的普通clip差異仍是獨立議題，不宣稱此adapter解決全域同步。

## Output and native presentation sampling

Output rate為positive rational，sample t_n=n*rateDen/rateNum。以canonical rational caller interval判斷membership/count，無epsilon，僅實際求clock才轉binary64；所有計數/乘除checked。任意合法off-grid placement與非整格duration保留；manifest記exact caller/content spans、map digest、rate及實際sample indices，不把duration改成幀數。Root logical extent仍必須與exact raster 1:1。

Leaf adapter在module-content座標建立engine Clip（明示moduleStart、declared active/source intervals、engine timing），sourceTime只經core source_time_at及同計算trace取得。每個nested call與leaf依wire的ResolvedTime/effective/exactWitness規則做半開membership，再保留該effective值進engine；不能重新Dec(nominal)而遺失1/3等boundary witness，inactive不因epsilon變active。Pre-engine不做µs round。若已驗interior sample因engine conversion觸source端點，依wire§5明示bounded accommodation並記raw/effective q，不在decoder偷偷clamp或誤報missing source。真正超出declared sourceSpan不hold。輸入bytes/stream/origin均pin；不因source file重定位或proxy變動改圖。

Native PTS selector v1：normalized P_i<=q<P_(i+1)選i，exact PTS選新frame。最後一格需依temporal-wire-v1§6的sample-duration evidence驗證terminal end；總container/估計stream duration不能代替。允許不同FPS、irregular positive PTS spacing與慢速重複格；不聲稱interpolation。Missing/duplicate/矛盾PTS、不支援discontinuity、缺terminal coverage或decode失敗拒絕exact。Origin、timebase、presentation-order index與terminal end均入fingerprint，explicit streamId、nonzero origin/B-frame及edit interpretation依wire§6；hardware/software在prepare固定，不在job中透明fallback。Native seek由足夠早的decode anchor開始、decode/reorder到能證明包含q的interval；不以first frame after seek、nominal FPS index、pacing slack、nearest/proxy/keyframe-only或EOF hold代替。

Standalone preview/sequence與M3 exact timeline adapter共用prepared IR、clock及selector。M3傳既有effective output frame instant，但module邊界不經普通clip的獨立frame量化；不改普通clip resolver。M2 standalone只提供native exact；M3 reduced outer-preview仍可維持既有Auto但必標近似，不宣稱等同Full後縮圖。

## Resources, caches, cancellation

除既有pixels/surfaces/artifact quota，加限map records/depth/knots/反解work/derivative arithmetic、PTS metadata/index scan/paging、decoded與discarded frame/byte數、GOP/seek distance/count、reorder buffers、decoder threads、輸出sample數及slow-motion總work。全部limits可discovery、checked且進prepared identity。Streaming sequence不常駐所有frames。超額明確失敗，不降級錯格。

Decoded-frame cache可按immutable bytes/stream/decode settings/PTS identity；composition-pixel cache另含全部closure、qualified clock path、effective bindings/seed、contentSpan/composed-map digest、rational sample、source adapter/selector/profile/implementation fingerprint、extent/color/backend及ACLpartition。相同video格不代表文字/遮罩像素相同。Cache讀與交付仍重驗權限。

取消立即阻新work/install/delivery，但decoder/GPU完成前permits及pinned bytes不釋放；noninterruptible work進draining。Hard kill deadline須有明示supervised worker，不假裝thread可中止。M2 artifact atomic commit/receipt、revocation order、staging/expired-but-undeleted quota完全保留。

## Temporal acceptance oracles

- [0,8)在2x下D=4；content2事件在output1；output4排除，影片/字卡/mask/motion一致。
- v(x)=1+6x²-4x³（端點speed1/3且slope0）：mean2、D4、output2→content2.75，不是4；inverse符合numerical bound。
- Parent2x、child在parent content2開始且0.5x：output3→parent6→child2；逆序還原output3。
- PTS [0,.04,.10,.15]、terminal .20：q=.039/.04/.099/.10對應0/1/1/2；.20無coverage。
- 24fps於0.5x到30fps，按實際engine conversion後的sourceTime+PTS oracle選格，不用floor(0.4n)忽略microsecond邊界作唯一golden。
- Cold/warm/sequential/shuffled請求同source IDs及同backend pre-encoding pixels；改parent map不重用錯誤child pixels。
- Legacy no-module time-grid fixtures不變；linked-floor/TOUCH adjustments明示，canonical module times/pins經save/reopen/Undo不漂移。
