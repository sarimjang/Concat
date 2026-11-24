# M3 feature integration v1 — contract-v3 / reviewed M2-wide

本檔是M3新版規劃契約，取代舊M3的i64/固定floor/module-free即v2假設。M2-wide的short-main-wide-time-v1、全部版本/record/trace語意不重寫。所有新驗收仍待實作，spike不是完整M3驗收。

## H1: Feature lifetime and strict schema

Project version3新增requiredFeatures有序去重集合：module-time128-v1、retained-clip-timing-v1；未知feature拒絕。moduleState.schemaVersion=2，instance callerPlacement採Time128、clock採wire2；舊schema只允許明示migration，不在open時暗換。Module與retained timing markers都要求對應feature及v3。Feature可在沒有目前使用者時繼續存在（sticky），正常delete/save不清除或降版；Undo可還原完整較早的Project狀態。從未採feature的legacy-only Project保持v2。所有authoritative timelines都參與檢查，不只active。

Retained ordinary clip新增closed timingState={schemaVersion:1,policy:module-carried-short-v1,placement:Time128,duration:Time128}，positive duration。成功採新module-main policy carry時建立，之後保留，即使長度長回1/60以上或main被刪。不是module instance、不引用仍存活的main、不改普通clip kind/媒體身份。start/duration是RN projections；end按M2 canonical/projection分界。Generic extra/patch不能創造或移除typed state。Unknown record/projection mismatch整體拒絕，不先tidy；known missing media仍保留canonical timing。

### Closed module clip wire

CamelCase欄位固定如下。Writer對module clips只emit第一列required fields，其餘中性欄位省略；reader可接受省略或明示唯一neutral值，不能接受其他值。固定中性表不是引用會變動的Clip::default。

| Fields | Rule |
|---|---|
| id,trackId,name,kind,moduleInstanceId,start,duration | 必填；id/trackId/instance ref有效、name string、kind=module、start/duration finite且等canonical RN projections |
| mediaId,blend | optional，只能空字串 |
| sourceStart,fadeIn,fadeOut,offsetX,offsetY,rotation | optional，只能0 |
| volume,scale,stretchX,stretchY,opacity,speed | optional，只能1 |
| preservePitch | optional，只能true |
| flipH,flipV | optional，只能false |
| keys,filters,videoEffects | optional，只能空array |
| speedCurve,crop,cutout,mask,stabilize,audioStream,muted,detachedFrom,transitionIn,enhanced,text,captionConfidence,shape,chapterOverlay,background | optional，只能null |

Module clip其他flattened extras/hold/未列字段全部拒絕；retained ordinary clips仍使用其ordinary欄位schema加typed timingState，不套module neutral表。

### Mirrors

Raw duplicate-key gate先行。timelines為authority，activeTimelineId必有效；top-level tracks/clips必存在且與active內容在順序、IDs及strict typed values上相同。比較前只展開schema明定defaults：module表的omitted neutral與explicit neutral等價；ordinary欄位按已知schema default展開，未知inert ordinary extra保留且比較，不做tolerant drop、alias repair、tidy或ID重建。top-level video必精確含width/height/rateNum/rateDen四欄，等active.video對應四欄；不要求它鏡射canvas/colorSpace。任何其他video mirror欄位拒絕。Mirror中的module IDs不計第二個owner。

Disk/template/import/RPC/clipboard ingress一致；非法canonical不進autosave。Legacy-only v2容錯不改。Feature-bearing template走專門路徑，即使沒有moduleState。

## H2: Mutation inventory and authoritative updates

所有writer先在private staged state執行，再以source command＋before/after diff分類；不是先寫projection再用tidy蓋回去。新增command variant必在feature dispatcher的exhaustive match分類（無wildcard）；未分類是交付阻擋。下面列出目前Command inventory，之後variant新增必同步spec/test。M0 generic delegated whitelist不因這個adapter擴張。

| Commands / paths | Module targets | Retained ordinary / indirect effect |
|---|---|---|
| AddMedia,SetMediaPlaceholder,AddFont,RemoveFont,UpdateMediaPath,SetMediaColorRange | 普通asset操作不浮動module pins | 保留timing，必要readiness失效；不以asset metadata重算duration |
| RemoveMedia,RemoveTrack,RemoveTimeline | 原子刪除受影響owner/instances，history pins保留 | 原刪除語意；survivors及requiredFeatures保留 |
| AddClip,AddClipAtFirstFree,AddClipsInSequence,AddTextClip,AddTranscribedCaption,AddShapeClip,AddLayerClip,AddTransitionClip,AddChapterOverlayClip | 不用legacy Add*建立Module | 新獨立ordinary clip仍legacy；其insert/push對feature clips的間接位移必走placement adapter |
| MoveClips | 用canonical placement，保留clock | 保留duration/feature，沿既有group nearest-gap規則，以canonical span作feature佔位；不ripple |
| RemoveClips | 原移除/間接位移；不偷偷trim module clock | 一般survivors更新placement；另外必接下述chapter_overlay::cap_after_main_removal的duration/key/remove adapter，不得用projection重建蓋掉它；non-ripple與ripple分開驗 |
| SetClipSpeed,SetClipSpeedCurve | explicit typed module operation；不可直接寫neutral speed欄 | feature-aware rate/curve adapter，見下文；make_room/全部間接writers同批 |
| TrimClip,SplitClips | 尚不支援，整批拒絕 | 本版明示feature-aware trim/split，保留既有source/key rewindow與ripple範圍，只改timing authority與positive-result gate；不得再floor到1/60 |
| FillSlot,ReplaceClipMedia | 不動ResourceRef pins；直接target module拒絕 | 保留canonical placement/duration/feature，source reset/replacement沿明示既有語意；stage最後重驗kind/media/source |
| MatchClip | 不允許 | 只匹配原style payload；保留target timingState及全部target timing，不複製source的feature。不是duplication入口 |
| UpdateClip | 只有有定義的module typed adapter可用 | 非timing patch保留state；timing patch改canonical state，未知/extra不可mintfeature |
| SetClipKey,ClearClipKey,ClearClipKeys,SetEffectKey,ClearEffectKey,ClearEffectKeys | 用module exposed controls，不套legacy keys | 原relative clipFraction語意不變，保留timingState |
| SetClipCutout,SetClipStabilize,AddCutoutStroke,SetClipMaskRect,SetClipEnhanced,StyleTextRange,ClearTextStyles,SetClipTransform,FrameClip | 無明示module adapter則拒絕 | non-timing改動保留canonical window；分析/準備失敗不隱式改時間 |
| FreezeFrame,MergeClips,ConsolidateClips,DetachAudio,ReattachAudio,AddRedactionLayers | 本版不提供module derivation | 若target/派生來源含retained feature，本版整批unsupported；unfeatured路徑不變。不得以generic clone遺失feature或擅自補新derived timing語意 |
| AddTrack,SetTrackFlag,AddTimeline,RenameTimeline,SelectTimeline,MoveTimeline,SetTimelineBackground,SetTimelineLinkage | preserves ownership；刪/改active需mirror完整更新 | 保留timing/requirements，source visibility/locked flags沿既有規則 |
| SetTimelineVideo | 不改clock/pins，評估新context readiness | 不重算canonical times，update evaluation context；普通路徑照舊 |
| AddMarker,UpdateMarker,RemoveMarkers | marker不是module clock authority | marker/linkage既有規則，若source command造成其他clip變更同樣納入full diff |
| Batch | 逐command見staged結果，一次commit/history | 任一adapter拒絕則全部不安裝，不允許unmarked中間態漏到public |
| Studio place_copy、keyboard/menu dup、clipboard、跨timeline/Project paste、timeline clone、template instantiate | 新clip/instance IDs、完整clock/deps | 專門clone-before-placement，fresh IDs、source不變、retained timing/requiredFeatures/rights保留；不走Add*+MatchClip。Locked track/authority與collision須驗 |
| tidy_touched、follow_first_hdr、Session migrations、save/autosave、Undo/Redo | validate projections，不mutatecanonical | 普通未feature處理不改；feature僅validate/rebuild projections，不能再floor；source/context變化需診斷 |

### Chapter-overlay postprocessor reference

明示consume chapter-overlay-follow-end的現有規則，並在apply前完成該owner交接；不藉本change把Module加進其Video/Image集合。Trigger仍是成功RemoveClips、ripple及linkage開啟，且刪到**pre-edit main lane上的Video或Image**。Pre-edit main lane沿M3已定module-aware選擇，但removed-picture predicate只含Video/Image：單獨刪Module不觸發cap。Remaining-picture end仍只看那一條lane上的Video/Image，忽略Module，不promote其他lane；沒有這兩種picture時所有ChapterOverlay移除，即使同lane還有Module。這個限制必可見，不暗改owner政策。

cap_after_main_removal是具名indirect writer，在既有ripple shifts之後執行。Unfeatured overlay沿原helper。Retained overlay消費同一logical cap：remaining picture若有canonical feature window用其end，否則用原f64 start+duration的明示Dec128；max為canonical E。若沒有remaining picture移除；overlay canonical end<=E保持不變（不extend）；否則D'=E-placement。D'小於既有MIN_CLIP_DURATION **同一binary64常數的exact rational lift**時移除，不把新的module-contained floor套到此門檻；其餘更新canonical duration後再產生projection。Start不變。這是typed timing adapter，不變更cap觸發/kinds/門檻值。

Surviving cap須用checked舊/新canonical spans驅動既有key/effect rewindow契約與KeyTolerance，F64輸入以明示RN取得，fades仍維持原秒數語意。不能只寫clip.duration後再被tidy還原。整個cap/remove及keys、requiredFeatures、history/receipt與原RemoveClips一同提交；不保證重用舊f64中間結果逐位相等。無法表達的adapter明確失敗，不silent repair。Fixture：retained overlay先經carry，再刪Video/Image→cap/remove→Undo/save/reopen；另測刪Module不觸發、mixed main lane剩Module但無Video/Image、短於門檻的移除及原較短overlay不被延長。

### Retained timing adapters

成功普通carry先取得M2新版canonical s/d，再按final duration ratio套既有rate/curve-slope/fade/key規則一次。若普通Video/Audio rate越界，保留既有not-carried→ripple fallback，回明示outcome；不先mintfeature或局部改資料。Module不能走此fallback。

Retained direct constant speed沿既有requested-speed clamp，將最後finite速度明示Dec128成ratio；logical source quantity=old canonical duration×Dec128(old effective speed)，新duration=quantity/new ratio，無1/60 floor。Curve沿既有engine normalization/none/mean規則，明示Dec128(mean)再導出canonical duration；不稱source native PTS完全不變。源sourceStart仍為ordinary欄位，未因feature就改為module clock。

Trim/split先以Time128解算positive segments、canonical gap及頭尾位置。Source consumption與key/effect rewindow必走既有共同core邏輯的checked adapter，不在host另寫speed公式；sourceStart若回到既有F64欄位，使用明示RN並把變更/精度診斷納入prepare，不宣稱lossless source coverage。Positive split pieces都保留feature；head保留id、tail mint新id，兩段payload/source/key連續性須測。不存在positive可表示結果時拒絕，不替使用者挑一個minimum。其他未列明derivation不得自動支援。

一般movement含legacy same-lane shift、follow_main insert/remove、speed push/ripple、ordinary trim/add/delete造成的移動；chapter-overlay cap屬上一節明示的duration/remove例外。對feature clip要把具名legacy運算的delta明示Dec128（不是覆寫start projection），以checked加減更新placement，沿floor-at-zero規則；duration不變。Complete diff包括markers/lanes/HDR，scope/auth/history一起驗。對module或feature傳來f64 request也需明示Dec import，不能猜frame值。

## W3: Deterministic setContentSpan

Request={instanceId,baseRootRef,newSpan:Time128Interval,mode}。mode是closed union：preservePrimitive或replaceRoot{primitive:rateRational|curveWideF64 payload,acceptDiscard:true}。

preservePrimitive只接受Ref2 root rateRational或curveWideF64：複製原rate或curve/interpolation/knots到新span，按M2規則重算duration/newdigest。拒絕Ref1、durationScale128及linkedTransportV2；不能原地改它們的span assertion。

replaceRoot可明示取代任何root，建立新的Ref2 primitive，不改舊record。若有scale/transport/legacy lineage，prepare必顯示丟棄的root/映射、old/new duration與所有affected內容，canonical intent含acceptDiscard及baseRootRef；不帶ack拒絕。History/prepared owners保留舊closure。任何mode都重驗全部affected graph/resource coverage，不能證明則拒絕；這不新增M2 transformation primitive。

## H3–H5: Feature evaluation, sample extent and audio boundary

使用M2 v3 root/leaf context及wide core trace；ordinary未feature resolver/quantise保持。Module與retained clips在普通duration獨立quantise前分流；canonical半開membership決定是否有內容，不能只延長extent卻仍被舊resolver丟掉。

### Producer → consumer timing lineage

Feature owner record在render expansion前建立，包含timelineId/clipId、featureKind、canonical parent window及snapshot fingerprint。Extent對每個feature owner的parent window算一次（包括hidden/audio），不依是否產生可見pieces決定，也不把parts再算一遍。Generated entries必帶owner identity、stable partId、canonical part window及source/context fingerprints；只能從其canonical source派生，不從已量化的ExportClip.start/duration倒推。Consumer將feature entries全部排除於legacy extent路徑。這是暫時render expansion，不是Project split/derive命令，也不mint persistent clip identity。

| Producer | Preserve / construct | Consumer and acceptance |
|---|---|---|
| flatten.rs的Video/Image/Audio | 在ordinary flatten前分流，保留owner window/feature classification、media身份及snapshot；舊f64欄位僅projection | feature visual resolver／audio contributor adapter使用canonical membership；短Video/Image/Audio逐kind驗 |
| host/titles.rs的Text/Shape raster→Image ExportClip | raster payload可沿既有機制，但Image entry繼承原Text/Shape owner與完整canonical window；不得變成unfeatured Image | feature visual resolver，不走普通duration quantise/drop；測short Text/Shape、relative keys與typed cache identity |
| ChapterOverlay timed Image pieces | producer以parent canonical span、原markers明示Dec時間與relative key breakpoints建立有序canonical pieces，逐項與parent相交；不讀rounded generated durations重建；即使零pieces仍保留owner extent | chapter piece consumer／feature visual resolver；驗marker/key邊界、空chapters、最後一段與short overlay，不改章節內容/樣式規則 |
| Layer | treatment entry保留parent canonical window、effect identity與source context | effect/treatment consumer使用canonical active window及relative phase，不能變成無owner的全長filter |
| SoundLayer | bus/treatment entry保留canonical window與bus/effect身份，不冒充一個新音訊source | feature audio-bus consumer；驗短window與控制點/音訊sample位置，不能沿ms-only boundary冒充支援 |
| Transition | 特殊resolver保留owner/part window、相鄰source identities及明示進度context | transition consumer；驗short span及crossing/carry policies；不靠普通Image/Video分類遺失feature |
| Module | M2 prepared IR/pins/native leased Picture與qualified occurrence | native-Picture consumer，不走titles/PNG替代；sample/provenance沿M2 |

Source identity與feature classification在每次展開/合併/cache hit都必傳下去。產生的任一necessary part失敗不得以省略當exact成功。各producer/consumer若尚無可驗adapter，discovery/prepare回具名unsupported，而不是讓legacy路徑接走；所有上列routes都須有integration fixture才可宣告此能力交付。

### Versioned retained source-field adapter

`retained-media-fields-v1`只供feature ordinary，不改未feature路徑。sourceStart取stored finite F64的明示Dec128；不先用source_map::engine_clip做µs轉換，也不frame-snap。Constant speed取既有command clamp後的finite值，明示Dec128成ratio；source logical length=canonical duration×ratio。Curve先使用pinned legacy curve_of/normalization語意形成effective curve與mean，保存其version/fingerprint及normalization diagnostics，再將finite mean明示Dec128，logical length=duration×mean。Canonical duration始終來自timingState，不以source.video@3 graph-node factory重新推一份duration；這裡接的是M2低層core-owned trace，參數source span由上述公式與sourceStart導出。若effective curve不滿足可用wide core capability（例如未支援的duplicate knots），回located unsupported/readiness，不擬合、抹curve或換algorithm。

非finite、source bounds/checked arithmetic/支援型別失敗都必明示；core映射及consumed-offset conversion仍按已pin adapter執行。Direct speed、carry、trim與split須分別保存/驗證logical requested timing、實際engine q與decoded observation，不把乘積等價當來源sample相等。Trim/split產生sourceStart回寫既有F64時使用RN並記具名conversion，不能藏在generic as_f64 cast或稱lossless。

Retained音訊路徑另需`feature-audio-samples-v1` boundary adapter：output placement/active ranges以共同O和output sample rate求checked integer sample indices；source trim以checked core時間換成source-rate sample窗，半開邊界採ceil，量化量及原requested times保留。使用native sample-index delay/trim接口或經驗證可round-trip到相同sample boundary的等價接口；不得直接沿用integer-millisecond adelay或有限小數秒字串而稱精確。Tempo/fade及preserve-pitch處理保持具名backend/version，若其參數轉換無法滿足declared acceptance則明確unsupported。Native counter範圍、sample-format/codec latency與bus window也須檢查。

Required audio fixtures不只量總長：非零origin與sub-ms placement的impulse/已知landmark來源（含embedded Video audio、mute/no-audio controls），記錄first/last audible sample、source對應、requested/engine/decoded分層值；分別覆蓋carry、direct speed、trim、split與codec priming/padding。舊µs/ms/decimal formatting並非新路徑已驗證的證據。

Retained ordinary保留其既有視覺/音訊kind、style、relative keys及媒體身份，不轉成假的Module。Feature source adapter使用canonical caller window與明示ordinary source/rate字段轉換，調core-owned checked mapping；對Video native sample selection及Audio source-sample/tempo接口各自驗證。不得把舊source_map microsecond adapter直接當wide execution；logical coverage、engine conversion與decoded samples分開呈現。若既有field/後端不能滿足已宣告checked adapter，prepare或runtime明確失敗，不silent fallback。此低層adapter接線及sourceStart轉換必有具名unit/integration fixtures，不宣稱spike已測。

共同origin adapter：O=Q_rate(rawSelectionOrigin)，video global sample t_n=O+n/rate。Canonical global intervals直接比較t_n；local interval只加rawSelectionOrigin轉global一次。對feature [s,e)：lo=max(0,ceil((s-O)*rate))，hi=ceil((e-O)*rate)-1；hi<lo貢獻0，否則1+hi。這是checked算式，所有count/index/timebase範圍與quota先驗，不以F64 cast代替。先分群：legacy_entries僅含unfeatured render entries，feature owner集合含module/retained canonical intervals，render expansions繼承該分類但不另增加extent contribution；同一owner/entry不得重算兩邊。Combine N=max(legacy timeline_extent(legacy_entries) count,各feature owner contribution)，N<=0沿原empty-export refusal。

共同**local**輸出目標T=N/rate；不得以O+T當音訊長度。Feature audio/sample membership採同一origin轉換；ordinary未feature的source/tempo算法不因本change重寫。AudioExtentUnsupported檢查以**實際required retained audio contributors**為集合，不只Audio kind：包含retained Audio及未muted且有audio stream的retained Video。沿既有has_audio/必要probe判定（在已授權snapshot上），muted或confirmed no-audio不構成contributor；缺失/矛盾stream須明確source error。SoundLayer是bus/treatment而非自動新增source。對每個required contribution用共同origin O及output audio rate R求native active sample窗口；若非空且含m>=ceil(T*R)，就回located AudioExtentUnsupported，不延長N、不靜默截尾。即使Video沒有任何video-lattice sample也必做audio檢查。Fixture：T=1/30、retained Audio或unmuted audio-bearing Video於[.04,.05)皆拒絕；同Video muted或confirmed no-audio不得假造audio-tail錯誤。需後續明示profile擴充才可改extent語意。Audio target count=ceil(T*sampleRate)以checked rational算，native counter不可表示拒絕；資料不足pad/超出trim，sample整數化誤差須明示小於一sample。Encoder priming/codec delay/container padding不能被算進已驗decoded內容；各支援codec要有實際decode後sample/PTS與mux metadata驗證，無法滿足契約不標支援。這不新增module audio。

Feature出口不得直接timeline_end.as_f64後假設安全；必要F64 backend轉換要bounded/checked且與目標sample count對帳，或提供typed count入口。Mux只用encoder已驗native timestamp/timebase，range overflow拒絕；不cast wide canonical end進container。M2 native-Picture/provenance/Auto近似標籤仍沿用；Full parity只對完全相同context，真renderer/audio/mux未驗前不稱完成。

## W4: Feature template layout

template.json在feature bundle是strict v3 **template snapshot**，伴隨required module/feature manifest與slot obligations；不是已完成instantiate的Project。必有templateSnapshot=true及manifest digest linkage（屬template wrapper，不進普通Project schema）。專門loader去除wrapper前驗manifest、slots並建立獨立Project；普通project.open看見wrapper/未解obligations直接拒絕，不得用definition default繞過required fill。只有retained feature而沒有Module的模板也走此路徑。Hash scope固定：manifest.snapshotDigest只hash排除reserved templateSnapshot/manifestDigest wrapper欄位後的canonical Project payload；manifestDigest再hash完整manifest，最後storage commit record可hash完整檔案，避免互相包含digest造成循環。Outer文件仍有version3，retained old reader不能當v2普通Project解析；新project.open拒絕v3 reserved wrapper欄位，不以flag=false繞過。

Ordinary layout/legacy auto-open/FillSlot不變；完整default/reset closure、workspace commit、created opened=false及獨立open沿M3設計。Module-template playbackDuration slot只能作用module instance clock，不任意寫retained ordinary timing；未支援slot target明確拒絕。

## Handoff mapping

| M2 gate | M3 normative section | Implementation acceptance |
|---|---|---|
| H1 | H1 feature lifetime / template layout | last module removal、all timelines、reopen→dup、history、cross-project paste/version refusal |
| H2 | H2 exhaustive mutation table | 逐command/indirect writer adapter測試，無wildcard，普通trim/add/delete與timeline clone回歸 |
| H3 | H3 feature resolver | 短interval不被quantise掉、Video/Audio不同adapter、source IDs/provenance |
| H4 | H3–H5 origin/lo-hi | nonzero origin、fractional FPS、zero/terminal membership、counter overflow |
| H5 | H3–H5 sample/codec/mux | 真export/render/mixer/encoder/解碼後endpoint，不能以函式harness代替 |
| H6 | rate fallback / legacy-only | 未feature goldens不變；ordinary rate-invalid明示not-carried、Module不skip |

這張表是M3planning與apply驗收對照，不是完成勾選。所有unsupported paths須discovery可見；未定義行為不能靠tidy補成成功。
