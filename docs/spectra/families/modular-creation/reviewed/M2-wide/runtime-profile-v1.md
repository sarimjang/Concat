# sdr-rgba-v1 — M2 descriptor and sampling contract

本檔保留為M2 historical設計契約；新版由runtime-profile-v2.md明列繼承其非時間條款。舊時間profile未實作且不要求交付renderer，不能拿它限制新版完整改速，也不能悄悄重新解釋它的pins。不改M1七種node-v1 schema。新nodes以新kind/version註冊。Structural-valid不等於runtime-available。

## Value model

Registry ports仍是M1 typed values/bindings，不引入隱式Signal→Scalar cast。Runtime按SampleContext逐點求值；新Curve可輸出Scalar(U)，接到同type/unit且值域相容的既有binding，例如shape.rectangle.x。時間相依性是runtime dependency metadata，不改wire value type。Derived range必須落在target constraints；所有運算與range bounds必須有限。Surface extent、Repeat count/body、Curve keys及字體/資源選擇須在一次prepared invocation內不隨sample改變；違反則unsupportedCapability，不改M1 schema。

## New node signatures (version 1)

| Kind | Inputs / parameters | Output / exact semantics |
|---|---|---|
| phase.root | none | Scalar(fraction)，root p=k/rootFrameCount |
| scalar.curve | phase Scalar(fraction)，預設root p；unit U；非空static keys(at,value,ease) | Scalar(U)；at在0..1嚴格遞增、重複拒絕，value有限。區間[a,b]使用目的key b.ease，與既有Track::value_at一致；exact key命中回該value。linear或bounded cubic-bezier解x(u)=區間normalized phase再取y(u)，四controls在0..1且x1<=x2；域外hold。range為keys極值，不允許overshoot |
| phase.stagger | p Scalar(fraction)，index非負integer(unitless)，delay>=0 fraction、span>0 fraction；derived bounds有限 | Scalar(fraction)，q=(p-index*delay)/span；不隱式hide/loop/retime |
| scalar.mulAdd | x Scalar(unitless)、gain Scalar(U)、offset Scalar(U) | Scalar(U)=x*gain+offset；U=unitless/px/fraction/deg，range代數須有限 |
| picture.place | Picture S、target SurfaceRef T、position x/y in T px、pivot x/y in S px、scale x/y unitless、rotation deg | 新型別CompositionItem<T>，內含existential Picture<S>及顯式S→T placement；不改pixels/extent。由新composite.list消費，不宣稱可直接接M1 inline items |
| compound.repeat | static count整數0..configured maximum、body definitionDigest/outputPort、bindings、indexParameterId | ordered List<T>；v1 T限Scalar/Color或CompositionItem<Target>，不接受每occurrence有不同qualified surface的裸Picture作同質T。index parameter須容納0..count-1的integer(unitless)；依i升序展開，path含repeat nodeId/i。Body以picture.place包裝Picture後可回共同target的items |
| composite.list | target SurfaceRef T、List<CompositionItem<T>> | Picture<T>；逐項解開各自existential S，驗證source identity、顯式S→T placement及相同target，再按list順序source-over。無implicit fit/list splicing/surface coercion |
| picture.opacity | Picture、amount Scalar(unitless)範圍0..1 | 同surface Picture；合成結果premultiplied RGB與alpha各乘amount一次 |
| visibility.window | Picture、phase Scalar(fraction)預設root p、static start/end fraction且start<=end | 同surface Picture；[start,end)內原圖，外部transparent black；無hold/loop |
| picture.shapeMask | Picture、shape為既有MaskShape之一；cx/cy px、w/h>0 px、angle deg、feather>=0 px、roundness0..1、invert bool | 同surface Picture；native coverage乘premultiplied RGBA，不是cutout。以W/H及短邊轉換既有mask公式；中心x=(cx-W/2)/W、y=(cy-H/2)/H，w/h/feather除min(W,H)，不改legacy mask空間 |
| effect.motionBlur | Picture、length2..60 px、angle -90..90 deg | 同surface isolated Picture；既有concat.motion-blur固定版本空間濾鏡，透明/色彩adapter須conformance，不是shutter blur；其他effect ID拒絕 |
| source.image | M1 ResourceRef(image)、明示source color interpretation | 凍結bytes解碼成自身native pixel extent的Picture，surface identity限定該occurrence；不自動放入target。由M1 composite.ordered的inline item（Picture＋明示placement）完成placement/crop。M2只支援PNG/JPEG的已宣告sRGB解碼profile |
| source.video | M1 ResourceRef(video)、sourceInFrame（root output grid之非負整數frame index）、明示source color interpretation | 產生自身native extent的Picture，再經顯式picture.place。經驗證CFR、FPS與root相同、PTS無gaps；speed=1、hold=false、無reverse/speedCurve。sourceTime只由root-span engine Clip::source_time_at取得；精確選取對應frame index，缺格/重複或不規則PTS拒絕 |
| text.basic | static UTF-8 content、非空有序M1 FontRef列表(bytes/face/variations)、SurfaceRef、box x/y有限px、w/h>0有限px、fontSize>0 px、lineHeight>0 unitless、fill Color、align(left/center/right)、overflow(wrap/clip/error) | 整段基本shaping/raster Picture；只固定face/明示已pin fallback集合可用，缺glyph或不支援variation拒絕exact；不提供cluster動畫、autofit或system fallback |

### List/item compatibility

M1 composite.ordered@1仍接受其固定inline有序item records（Picture＋明示placement），不新增List port、list splicing或隱式record coercion。M2 CompositionItem<T>是新trusted registry型別：每一項的source S可以不同，target T固定；其解包對應一個M1式item的語意，但只由composite.list@1顯式執行。「existential」只描述不同source欄位可各自不同，不要求M1新增一般化高階型別推論：M2在有界展開後逐record檢查具體source/target identity，list共用同一target約束。Repeat兩個不同Tile surface都place到同一target後可接composite.list；不同targets或偽造source identity必拒絕。要混入其他items需明示形成同型list，不暗接到M1 items欄位。

### Curve and text oracles

Curve keys=(0,0,linear),(1,8,bezier(0,0,1,0))，phase=.5時解u=.5、y=.125，輸出1而非4；phase=1回8，第一key的ease不控制後一區間。此node不修改既有ClipKey interpolation。

text.basic三種overflow均要求positive box w/h，遵守顯式hard line breaks。wrap允許依width做soft wrap，但完成後ink/layout仍超出box寬或高即layoutOverflow，不silent vertical clipping；clip不soft-wrap，只把明示行的ink裁至box；error不soft-wrap，任一水平/垂直ink/layout overflow即失敗。box內結果再依surface固定bounds裁切。長單字無法wrap及多行超高有明確負例；fit/autogrow未提供。

Bindings可供Scalar等sample-dependent值；static-required欄位只能用準備期可解析常數/參數。Repeat body/CompoundCall closure仍經M1完整驗證，實際occurrence成本計入限額。Repeat不是新無界迴圈，也不能把不同call surfaces合併為同一identity。

## Root and output mapping

Exact的output raster extent必須等於resolved root composition-surface extent，logical pixel 1:1對應output pixel；root先固定bounds裁切，之後只做最終color/alpha encode。M2不提供非相等extent的成功exact輸出、不提供implicit fit/stretch。

Preview初期亦只實作exact profile；需要低解析時須caller明示建相應root surface/layout後重新prepare，不能偷偷縮小既有prepared root。未實作的proxy/nearest/reduced profile discovery=false並拒絕，不預留含糊降級行為。後繼若要新增preview profile須新版本/明確映射。

Root timing以rootStartFrame>=0、rootFrameCount>0、rateNum/rateDen>0、sampleIndex k表示；t=(rootStartFrame+k)*rateDen/rateNum，p=k/rootFrameCount，k取0..count-1。Definition不帶child duration。Video sourceInFrame轉成sourceTime；以decoder明示的媒體時間原點正規化PTS，須從0開始並逐格符合i×rateDen/rateNum，且保留origin metadata於資源fingerprint。準備時檢查CFR/FPS/PTS/span及所有整數界限；不同FPS、VFR、PTS gap、retime在此profile均unsupported，不以nearest/floor猜測。這只限制新M2 profile，不更改既有timeline decoder行為。

## Leaf color and alpha interpretation

| Leaf | Input interpretation | Working conversion |
|---|---|---|
| M1 Color RGBA | RGB為sRGB encoding、alpha為linear coverage且unassociated | sRGB decode→linear RGB，乘alpha一次 |
| text/shape raster | adapter聲明sRGB straight-alpha；不得把已premultiplied raster再乘一次 | 顯式decode/association conversion |
| PNG/JPEG image | supported sRGB標記；JPEG alpha=1、PNG alpha為straight | 解碼到宣告profile再轉working |
| video | 支援的SDR transfer/primaries/range明示由decoder轉到sRGB straight-alpha（opaque來源alpha1） | 再入同working path |

未標記來源必須有caller明示、被記錄的sRGB interpretation binding；沒有binding即拒絕。已知但不支援或與binding矛盾的profile拒絕，不覆寫metadata。HDR不默默tone-map。Working intermediate維持linear premultiplied，group passes不做final resolve；PNG輸出才unpremultiply、sRGB encode，alpha=0時RGB固定0。

Oracle：Color(.5,.5,.5,1)最終8-bit輸出約128，不是188；同backend/profile的preview與exact pre-encoding RGBA須相同。解析的working alpha .5容差1e-6；8-bit量化oracle容許1LSB，不能以任意放寬容差接受.75或錯來源格。Transparent-edge、opaque同色blur與parent-backdrop隔離各有fixture。
