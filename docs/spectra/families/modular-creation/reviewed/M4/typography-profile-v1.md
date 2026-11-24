# creation-typography-v1 — typed registry and evaluation profile

這是M4新registry capability，不是Project requiredFeatures新字串，也不改M1 node-v1/M2 text.basic/M3 schema2。Canonical payload與runtime derived layout分開；unknown kind/version/type在完整graph validation fail closed。M2 profile-v3/Time128/modulePhase、Picture isolation/geometry/color與M3 authority/slots不變。

## Closed types and descriptors

全numeric finite，P為M2已宣告maxSurfaceDimension；所有style/content/layout inputs均static-required，輸入domain須為consumer約束子集。Static-required沿M2 readiness/dependency規則判定，不把structural-valid與render-ready混為一談。M4不做sample-dependent font metrics/reflow。

| Node @1 | Inputs/defaults | Output |
|---|---|---|
| text.content | required UTF-8 content，最多16KiB，原bytes不normalize | TextContentV1 |
| style.type | required有序FontRef[1..8]；fontSize=48px [1,512]；lineHeight=1.2 [0.5,4]；language=und（bounded BCP47 tag，unsupported language/script pair拒絕）；direction=auto/ltr/rtl；features kern/liga/clig皆true | TypeStyleV1 closed record，含上述欄位 |
| style.paint | fill=opaque white Color；strokeColor=opaque black；strokeWidth=0px [0,64] | PaintStyleV1 closed record |
| style.field | required TypeStyleV1或PaintStyleV1，static selector：fontSize/lineHeight或fill/strokeColor/strokeWidth | 依已知record與selector得到exact Scalar(px/unitless)或Color；wrong selector/type拒絕，不是dynamic property lookup |
| text.layout | TextContentV1、TypeStyleV1、SurfaceRef S、box(x,y px finite,w/h positive<=P)、align left/center/right、overflow wrap/clip/error（必填） | derived TextLayout<S> |
| text.units | layout、kind atom/grapheme/word/line/run（default atom）、order logical/visual（default logical） | derived UnitSet<layoutIdentity>，完整安全單位，不接受任意glyph slices |
| text.modifier | translateX/Y=0px [-P,P]、scaleX/Y=1 [-8,8]、rotation=0deg [-360,360]、opacity=1 [0,1] | TextModifier；pointwise sample values可用，非finite拒絕 |
| text.mapUnits | UnitSet、required pinned modifier definition/output、typed bindings、indexParameterId、phaseParameterId、phase Scalar(fraction) default resolved modulePhase | UnitMotion<layoutIdentity,unitSetDigest> |
| text.paint | layout、PaintStyleV1、optional同layout的UnitMotion | native Picture<S> |

text.mapUnits按UnitSet排序對每個unit呼叫modifier compound：index為0..count-1 integer unitless，phase為輸入phase（不是暗中stagger）；body輸出必為TextModifier。indexParameterId與phaseParameterId必須不同、都resolve到body宣告的parameter，且不得同時出現在ordinary bindings中，碰撞直接拒絕而非override。Index宣告須integerOnly、unitless並涵蓋完整[0,count-1]；phase須Scalar(fraction)，宣告domain須涵蓋caller完整已推導phase區間，不只當前sample。Explicit phase可以超出[0,1]（如stagger），但需有限可推導bounds並滿足所有consumer約束；未知無界domain在prepare拒絕。Default modulePhase才是其declared正常範圍。Count=0仍驗body全closure、兩ID/type/domain及bindings；index以schema-validation sentinel0檢宣告能容納，不執行body或回假unit。Body透過M2 phase.stagger/scalar.curve/mulAdd定義任意有界transform/opacity曲線。Closure僅准literal.scalar、parameter.ref、phase.stagger、scalar.curve@1/2、scalar.mulAdd、text.modifier與遞迴受同限制的compound.call；無resource/shape/layout/任意code節點，cycle與expanded work仍受M1/M2限額。所有body/參數完整驗證，包括disconnected nodes；不改M1 compound.call schema。Body closure內scalar.curve@1及@2皆必須明示wire phase input（可接注入phase或明示其他合法值），不得把@2的ambient default暗換成injected phase，@1 unwired也不可執行。M1 substitution後重驗domain-subset/static依賴：sample-dependent phase或其他bindings不能流到Curve static keys；index在每unit準備期可解析成固定值，其依賴與成本仍逐occurrence驗證。程式不是可執行腳本，不新增hidden task authority。

Style是普通compound output與complete typed replacement，沒有floating alias/deep merge。要單欄控制，就expose constructor input；definition default→instance binding→explicit override照舊。style.field允許同一paint fill餵Rectangle等原有typed consumer。

## Unicode and contextual layout

保留UTF-8 bytes及byte ranges，不暗做NFC/NFD、case conversion。Empty/newlines/whitespace合法，零可見glyph為transparent，不是假missing glyph。Paragraph與forced line break分開：依pinned UAX #9 paragraph規則，LF、CR（CRLF合為一break）、U+0085、U+2029結束paragraph；U+2028只強制換行，不重設paragraph base/embedding/isolate context。先解整個paragraph bidi levels，再對final lines套line-level規則。Direction=auto按該paragraph first-strong，empty/全neutral paragraph固定LTR；explicit ltr/rtl照宣告，不沿上一段或UI locale。所有原range保留。

Pipeline：grapheme/paragraph bidi→script/language/font itemization→contextual run shaping→有界合法line-break量測→final line contextual shaping/bidi order→glyph geometry。不是每個animation unit各自shape。Common/Inherited依grapheme base及paragraph/bidi-run內相鄰strong script解決（先前、無則後、再無則Common）。Paragraph base direction、resolved bidi資訊與Common/Inherited script assignments只建立一次；candidate lines只能slice這些assignments並套line-level bidi adjustments，不能因候選變短而重選strong鄰居或重跑paragraph base。format controls保留mapping但不當可見字形。

Layout保存original ranges、extended graphemes、runs(script/language/bidi level/face)、shaper clusters→glyphs/offsets/advances、line baselines/visual order。Glyph ID只對其font bytes/face/axes有效。resolvedLayoutDigest hash effective static inputs、原text bytes、實際resolved faces/完整axes/features、fallback選擇與所有segmentation/bidi/script/linebreak/shaper/metric/raster-data fingerprints及ordered layout結果；不能只hashcanonical作者輸入。Layout identity=(resolvedLayoutDigest,qualified occurrence,SurfaceRef identity)，UnitSet identity與range anchors都攜此resolved digest；Unit IDs僅derived且綁此identity，不寫入canonical Project當可變文字物件。

Text atom是grapheme與shaping-cluster的相交閉包；Arabic/Devanagari等joining初期再合併完整contextual **line-run**，不宣稱細粒度移動仍保留連接外觀。若某atom跨非連續visual glyph位置，合併其visual interval內所有相交atoms直到固定點；不得重新shape或以矩形割出重疊ink。

text.units：atom返回安全atom；grapheme/word若切到atom即unitBoundaryConflict，不默默擴張。Word用pinned Unicode word-boundary spans（包含標點/空白segments，不是split空白）；跨行word明示為line fragments，每fragment保留parent logical range。Run/line沿final layout，不能拆atom；要求非連續visual glyph集合的unit拒絕。純format controls只進下述source-only mapping，不附會變動的可見鄰居；有advance的空白units可參與ordinal且不paint。沒有glyph/advance的純空行不另占motion ordinal，但保留layout行高與source mapping；返回實際unit數/範圍/fragment資訊。

Logical order按source range起點、line-fragment tie；visual order按final line順序及shaper/bidi visual ordinal，不用glyph ID或螢幕x自行猜。Modifier scheduling order與paint order分離。Ownership分三種：paint-bearing unit擁有contiguous visual glyph interval；advance-only unit擁有已定位visual advance span、可以沒有glyph且不paint；source-only controls只有sourceOnlyRanges mapping，沒有unit/ordinal。Final-line bidi排定包括advance-only tokens的visualSlot，不由x排序；同slot依logical range start、end、固定kind順序paint-before-advance破tie。畫圖仍按原visual order，不能因logical stagger重排overlap，也不能為空白捏造glyph。

## Fonts, scripts and support

只用M1 immutable FontRefs（blob digest、collection face、variation selection），不讀system fallback或重開原locator。第一版支援SFNT TrueType glyf與static CFF outline；variable僅經驗證的glyf/gvar path。CFF2、bitmap/SVG/COLR等需要額外paint實作者拒絕，不偷偷降級。Font family只供顯示，不是identity。

Static非default axis只接受wght/wdth/opsz且在font bounds內；其他axes只能維持pinned font defaults。準備時materialize完整axis selection到fingerprint，shaper與outline extraction必用同一組；不得synthetic bold/italic或automatic optical sizing。Features kern/liga/clig為whole-context booleans；required script shaping features不能被關閉，unknown requests拒絕。

Initial qualified scripts：Latin/Greek/Cyrillic/Arabic/Hebrew/Devanagari/Han/Hiragana/Katakana及相容Common/Inherited；其他script拒絕直到有conformance。Emoji acceptance使用pinned Unicode emoji sequence data：初期只考慮fully-qualified Basic Emoji、RGI ZWJ、modifier、flag classes；emoji tag sequences（含tag codepoints）、keycap及unqualified/未識別序列明確unsupported，不因只剩black-flag glyph就通過。Emoji grapheme先作獨立itemization邊界，不把它強行併入鄰接Latin/Arabic font run。對ZWJ、modifier或regional-indicator sequence，初期只有整個grapheme最終shape成單一可支援的非empty outline glyph才可接受；多component結果拒絕而非假稱組合成功。Explicit variation selector另須有該face可驗的cmap variation mapping（含declared default mapping），不能因shaper忽略selector就當支援。Color-only glyph不當作outline成功，不能去掉selector或另找system font。單一glyph只是必要條件。還須在同pinned face/features/context下作bounded counterfactual shape：移除各semantic base/modifier/RI或ZWJ時，結果不得仍是同一成功glyph selection；否則視為component被忽略而拒絕。Counterfactual probes用獨立proof path，**只略過正常sequence-class admission gate**；pinned face/axes/features、paragraph assignments/direction與shaping context、glyph coverage/format檢查及work limits全部不變。比較成功shaping後的ordered glyph-selection tuple：face blob digest、face index、materialized axes、按輸出順序的glyph IDs；不把改變的input bytes/cluster ranges當成selection差異，也不以position-only差異冒充換glyph。Probe無法執行、缺required glyph、unsupported或budget耗盡都是missing proof，原request拒絕；不能把unqualified admission failure當成changed selection。這是保守支援條件，可能拒絕無法取得proof的字型。VS以明示cmap variation mapping證據處理，不要求default mapping改glyph。只允許已驗參與序列塑形的ZWJ/VS等控制本身不paint，不能把semantic modifiers/tags當任意default-ignorable丟棄。每個proof shape計入work budget與cache fingerprint；必要proof缺失即refuse。這是保守支援條件，不驗證字型作者圖像的文化/語意正確性。

Preliminary paragraph shaping只是provisional，不可因沒有單一face涵蓋整paragraph run就提前coverage-fail。每個candidate final line先slice已固定paragraph script/language/bidi assignments、套line-level rules並建立完整final-line shaping context，再獨立依固定fallback列表選第一個能完整shape該line-run且無必要missing glyph的face；不把joining sequence拆成逐codepoint fallback。Default-ignorables可無glyph但其語意不得丟失。無face完整涵蓋則unsupportedCoverage，不能問system font。Parser/shaper/segmentation/bidi/script/line-break/rasterizer各自版本與Unicode data revision/hash全部入runtime fingerprint，不假設不同crates共享同一Unicode版本。

每個reachable FontRef（含unused fallback、defaults/reset）都需read/use與target-audience redistribution權；license/provenance是宣告與授權資料，不是法律認證。無font download/generation/subsetting。

## Layout, paint and motion

wrap允許Unicode soft breaks，但完成後仍超出box的layout/ink回overflow；clip不soft-wrap、保留hard breaks並裁box；error不soft-wrap且任何overflow拒絕。No autofit/ellipsis/autogrow/vertical/dictionary hyphenation。所有candidate/face/sequence-proof attempts共用同work budget，不能每次重新給額度。Line measurement不可無界重shape。每個line start先以**下一個mandatory line-break boundary**（包含U+2028及paragraph end）限定候選最遠端；wrap只在該segment內枚舉legal soft-break endpoints，不能跨mandatory boundary。Clip/error也必遵守同一forced-line segmentation，只是不枚舉soft breaks；enclosing paragraph bidi context保持。Wrap在限定segment內從最長候選到最短依序用final-line context量測，選第一個完整advance/ink可容納者；無可用break即overflow，不偷偷按codepoint拆長單字。每次重shape計入work cap；layout之後仍驗height。Candidate coverage失敗可繼續較短legal candidate；若沒有fit但至少一candidate coverage完整，回layoutOverflow；若全部coverage失敗，回unsupportedCoverage並列最早logical uncovered range及attempt summary。Malformed/unsupported font resource屬全局preflight error，不拿fallback掩蓋。Whitespace不暗trim，所有hard/soft break的source ranges保留。

### typography-metrics-v1

只採每個selected face的horizontal hhea ascent/descent與unitsPerEm：A=ascent*fontSize/unitsPerEm，D=(-descent)*fontSize/unitsPerEm；需A,D>=0且A+D>0。缺失/非法metrics拒絕，不偷偷改用OS/2/Win metrics；hhea lineGap與USE_TYPO_METRICS不參與此版pitch。Axes先套用，再取得該face在相同variation設定的有效metrics與outlines；不支援一致variation metrics即unsupported。

每final line的A_i/D_i取實際selected faces scaled metrics最大值；空行/純control行使用primary pinned face。Empty string定義0 lines，consecutive/trailing hard breaks保留空行。全layout首baseline B0=box.y+A_0；之後Bi=B0+i*(fontSize*lineHeight)，跨paragraph同樣前進、不重設y；不因fallback較高而偷偷改pitch。允許lineHeight造成重疊，但overflow仍依完整幾何判斷。

Run按resolved visual順序放置其advance-pen span，glyph順序沿shaper結果，不再用cluster索引reverse；font y-up座標與y-offset轉成surface y-down。對整line，horizontal span是advance-pen interval（包括trailing spaces）與unstroked ink bounds的hull [l,r]。Alignment shift：left=box.x-l；center=box.x+(box.w-(r-l))/2-l；right=box.x+box.w-r。此明示hull inset處理負bearing/overhang，不另擴canvas。Wrap candidate fit用此width與實際final-line shaping；vertical overflow看所有line metric boxes與實際ink的hull，不只line count。

Paint-bearing unit advance box的水平範圍為其glyph pen positions及advance endpoints的hull；advance-only unit直接使用其owned positioned visual advance span，兩者均套line alignment；垂直範圍固定[Bi-A_i,Bi+D_i]，不是各glyph ink高度。Pivot為此box中心；零advance但有ink的unit仍有確定x，無glyph/advance且無ink的control-only範圍沒有unit/pivot。這些metrics與算法版本全部入resolvedLayoutDigest。

### Paint sequence and bounds

Paint固定為**每個glyph依final visual order，先該glyph stroke，再該glyph fill**，不是全段/全unit先所有stroke再所有fill。Stroke centered、join=round、cap=butt、miterLimit=4（round join不啟用miter延伸）；非法/open outline contour拒絕。layout不因stroke暗reflow。text.paint準備時對expanded stroke ink再驗box：wrap/error超界回paintOverflow，clip裁box。之後unit motion可移出box，按box及fixed surface裁切，不因motion重新排版。Unit pivot為上節明定的靜態advance-box center；matrix遵守M2 y-down/rotation/affine順序，zero scale為空、negative scale為明示reflection。每unit先合成其glyph fill/stroke，再套unit opacity一次；不按glyph重複alpha。Static與motion都使用相同glyph-local paint sequence及coverage grid，unit groups只在contiguous visual span內隔離。Bounds使用analytic glyph ink加round stroke的width/2外擴，不以anti-alias fringe反覆擴layout；coverage最後裁box/surface。Raster mask與M2 linear-premultiplied paint/composition接線須明示，禁止在不同比較路徑改用sRGB blend或額外中間8-bit量化。Identity parity沿M2同backend oracle：working alpha容差1e-6、final8-bit最多1LSB；不是任意grouping皆bit-identical，也不允許放寬到掩蓋重疊/alpha錯誤。不能拿legacy look-aggregated PNG當唯一reference。

Style/metrics static，motion只由generic modifier values改transform/opacity；全段color/stroke調整是binding edit後重新prepare，不承諾animated paint/axes。M2 group Picture opacity/mask/effects仍可再組合，沒有特效recipe ID。

### Whitespace/control policy

| Input | Layout / ownership rule |
|---|---|
| U+0009 TAB | located unsupportedTab；不猜tab stops、不自動換spaces |
| U+000B VT、U+000C FF及未列支援C0/C1 controls | located unsupportedControl，不當空白吞掉 |
| U+0085 NEL | paragraph break，保留range，依上節bidi/base-direction規則 |
| U+2028 line separator | 強制line break但保留paragraph bidi context；final-line L1等規則仍適用 |
| U+00AD soft hyphen | 初期located unsupportedDiscretionaryHyphen，無論該break是否可能被選；不隱藏或改成普通hyphen |
| spaces/NBSP/其他支援Unicode whitespace | 保留bytes及font advance；UAX line-break決定是否可斷，trailing spaces在final-line bidi處理後仍計advance/fit，不trim |
| U+200B ZWSP | 依pinned line-break語意作break opportunity，無ink/advance/獨立ordinal，range保留 |
| bidi controls、支援的default-ignorables | 參與其Unicode語意；無glyph時寫sourceOnlyRanges含byte range/reason/paragraph/run，不捏造可見鄰居或unit。Control-only content仍有mapping，沒有motion ordinal |
| ZWJ/ZWNJ、variation selectors | joining/已驗presentation語意保留，不通用地刪除；emoji controls另受sequence proof規則 |

此table優先於任何legacy .lines()/split_whitespace/default-ignorable簡化。Unsupported controls在profile readiness回located error，canonical text bytes仍可保存/修復。

## Authoring, slots and anchors

M1 generic add/connect/expose/validate/publish必足以從空draft構造全部nodes及modifier body；registry metadata明示新types/port constraints/static fields/resource visitor。新增trusted descriptors/type IDs，不重寫M1七node-v1。Unsupported registries在closure讀取/validate fail closed，不把新style資料當任意extra。

不新增M3 Project requiredFeatures字串或moduleState版本；typography是graph registry capability。若實作證明既有registry envelope不能添加trusted type，必另開owner amendment，不能暗改enum或把unknown資料局部保存。

M3模板slots只接完整root inputs/parameters，whole-style與exposed單欄target衝突沿其normalization/refusal；沒有直接glyph/layout slot。Complete-style constructor resource visitor須找到nested font refs、default/reset值與disconnected節點，package reopen不能靠live font path。

文字編輯是完整TextContent binding replacement或明示local graph edit。Range anchors帶M3 instance/definition/call/node/port/baseRevision，加textDigest/layoutIdentity/UTF8 range；UI index encoding須明示轉換，server驗valid boundaries。Text/font/layout改變後舊unit/range anchor拒絕，不自動relocate。Stable node/parameter anchors照M3；edit/upgrade/detach/history/retry/busy/grants不新增另一authority。Known missing font可canonical-save/repair但exact輸出仍失敗；GUI不得沿用「自動system fallback」舊Text文案。

## Bounds, caching and cancellation

Initial ceilings（可更嚴不可無界）：16KiB text、4096 graphemes、16384 glyphs、256 lines、512 motion units、8 fonts、64MiB/font及256MiB total pinned font bytes/request；另限shape attempts/input work=65536 text units、outline segments、layout bytes、raster pixels、body expansion及cache bytes。M2 limits同時適用；超額拒絕，不truncate。All atom-union/fragment/reflection/body work有界。

Layout-payload cache含text bytes/TypeStyle/font order/axes/features/language/direction、box/overflow/alignment與各algo版本；qualified handle在caller scope重建，不能混用UnitSet。Paint/motion pixels另外含static paint、unitSet/body digest/bindings、M2 sample/clock/surface/backend/profile及ACL partition；同video/text bytes不是同pixels。Cache access仍驗授權與memory admission。

Parsing tables、run shaping、line候選、outline/raster工作都計quota；長library call cancellation只阻新work/publication/delivery，permits/pins到實際完成才釋放。Stale結果不更新當前invocation/cache可見性。CPU outline raster的實際premultiplied/transfer格式需明示轉入M2 linear-premultiplied一次，zero-alpha處理固定；不承諾cross-backend bit identity。

## Planned acceptance

- office AV/ffi：liga on/off不同layout，partial ligature unit拒絕；identity motion等static新pipeline。
- é與e+combining acute：bytes不同，mark不能分家；Arabic لا سلام、Hebrew שלום 123 (ABC)、Indic क्षि：context forms/bidi order保留，unsafe細粒度request拒絕。
- 繁體中文、日本語かな：固定fallback及Unicode wrapping；長行/多行/stroke overflow有明確結果。
- Emoji ZWJ/skin tone/flag/VS：支援須能證明完整presentation，否則located refusal，不component substitution。
- Empty/hard breaks/space/control-only、malformed font/axis/爆量combining/bidi controls、cache cold/warm/shuffled/cancel barriers。
- Generic editorial card：style compound→Rectangle＋中英headline、line modifier曲線；generic kinetic strip：同style＋atom/run modifier compound、旋轉/遮罩/group opacity，再nested到另一module。Package→reopen→instance→retime/Undo/repair可維持authoring結構。

所有數值/字型範例是驗收規劃，不是已執行結果。
