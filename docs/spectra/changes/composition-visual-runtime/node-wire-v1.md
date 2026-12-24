# 新節點的wire格式（node-wire-v1）

Status: 2026-12-22 apply階段補充。語意以runtime-profile-v1.md／v2.md、short-main-wide-time-v1.md與A-20261222-surface-parameter.md為準；本檔只固定JSON欄位、canonical順序與結構驗證。發布後任何改動須升node version；唯一例外是追加closed enum的值，因為舊版遇到不認得的值會整份拒絕，既有資料的位元組與語意不變。其餘新節點在各自的切片實作前補進本檔。

## 1. 共通規則

- 每個node都有`kind`、`id`、`version`；未知欄位、缺欄位與未知input名稱一律拒絕。`version`依各節的表；§2的四個節點為1。
- Canonical編碼先寫既有前綴（str id、u32 version、str kind），再依下表欄位順序寫。`Binding`、`inputs`與`bindings`用M1既有編碼。
- 診斷訊息含node id；與input有關時再含input名稱。`missingDependency`與`resourceLimit`沿用M1既有payload（digest或限制名稱）。整份拒絕，不建立snapshot。
- Static-required：任何definition中用作surface邊長、repeat `count`或`visibility.window`的`start`、`end`的參數，包含經呼叫轉傳到這些位置的參數，都不得綁定隨sample改變的值，不論其型別是`surfaceDimension`或px整數`scalar`。轉傳包含直接的parameterRef，也包含經純量節點（例如`scalar.mulAdd`）或子呼叫輸出再到達這些位置。每個definition由內部反向追蹤，得出哪些參數是static-required，呼叫端據此檢查。第一個隨sample改變的節點在切片5A加入，此檢查與負例必須同片交付；判定方式見§5.2。
- 編輯指令的input名稱：`inputs`與`bindings`用各自的key；`compound.repeat`的`count`指該節點自己的次數，body若有同名參數，須以重建節點的方式綁定。必填input不可unbind，改綁直接用bind。
- 任何會呼叫definition的node走同一個查詢入口，closure、循環、深度、展開次數、授權、打包與qualified surface不得各自列舉kind。

## 2. 節點

| kind | 欄位（依canonical順序） | 輸出port `value` |
|---|---|---|
| `scalar.mulAdd` | `inputs`：`x`、`gain`、`offset`，皆必填 | Scalar(U)，U為gain與offset共同的unit |
| `picture.place` | `inputs`：`picture`、`target`、`positionX`、`positionY`、`pivotX`、`pivotY`、`scaleX`、`scaleY`、`rotationDeg`，皆必填 | CompositionItem<target> |
| `compound.repeat` | `count`（Binding）、`definitionDigest`（str）、`outputPort`（str）、`indexParameterId`（str）、`bindings` | List<T> |
| `composite.list` | `surfaceId`（str）、`surface`（Binding）、`items`（Binding） | Picture<surfaceId> |

### scalar.mulAdd

`x`為unitless；`gain`與`offset`同unit。三者的值域都須有限：literal為該值，參數為宣告的min與max，node output為推導值；缺任一界即拒絕。輸出值域取八個端點組合以binary64依`x*gain`再`+offset`計算的最小與最大值，任一結果非有限即拒絕。三個輸入都保證為整數時輸出才視為整數。輸出值域供下游的positive與domain檢查使用。

### picture.place

`picture`收任何Picture。`target`只收node output：呼叫端自己的surface（`surface.input`），或`surfaceRef`參數的`parameter.ref`。position與pivot為px，scaleX與scaleY為unitless，rotationDeg為deg；值須有限，允許負scale。矩陣為`T(position)·T(pivot)·R·S(scaleX,scaleY)·T(-pivot)`，scaleX等於scaleY時與M1 placement逐位元相同。

### compound.repeat

- `count`只收unitless整數literal，或宣告為integerOnly、min與max都有值的unitless參數。最小值不得小於0。結構驗證與展開次數以可能的最大值計算；實際值在prepare時解析。沒有另設count上限，受`maxExpandedOccurrences`限制。
- `indexParameterId`指名body的一個unitless、integerOnly純量參數，不得同時出現在`bindings`。最大count為N且N>0時，其值域須涵蓋0到N-1。
- `outputPort`是body的output id，型別限Scalar、Color或CompositionItem；Picture與SurfaceRef拒絕。
- `bindings`沿`compound.call`的literal與parameterRef規則，另收node output：純量須unit相同、值域在目標內、目標為integerOnly時須保證整數；顏色收Color。`surfaceDimension`參數不收node output，因為surface尺寸不得隨sample改變。
- `surfaceRef`參數必須綁定，值只能是輸出「呼叫端自己宣告之surface」的node output。其他未綁參數用body的預設值。
- 第i個occurrence的path為`<repeat id>/<i>`，依i由0遞增。count為0時輸出空list，body仍完整驗證並列入closure與授權，但不計展開次數。
- 展開次數為各層count相乘後的總和，以checked運算計算，驗證時間不得隨count增加。

### composite.list

`surface`規則同`composite.ordered`。`items`只收List<CompositionItem<本node的surface>>；target不同、其他List或非List都拒絕。依list順序source-over；空list輸出全透明。Prepare時逐項檢查source：宣告的surface須存在於該次展開；原生surface則其source.video occurrence須存在於該次展開。target須與本node的qualified surface相同。

## 3. 型別追加的canonical編號

| 型別 | 新增 | 編號 | 後接內容 |
|---|---|---|---|
| ParameterType | `surfaceRef` | 3 | 無 |
| ParamValue | `unbound` | 2 | 無 |
| OutputType | `compositionItem` | 4 | str parameterId |

List不可作為definition output。

## 4. 時間節點與Envelope2（切片4）

### 4.1 節點

| kind@version | 欄位（依canonical順序） | 輸出port `value` |
|---|---|---|
| `compound.timedCall`@2 | `definitionDigest`（str）、`outputPort`（str）、`callerStart`（Time128）、`playbackMap`（Envelope2）、`bindings` | Picture，surface保留`<call id>`路徑 |
| `source.video`@3 | `resourceId`（str）、`streamIndex`（u32）、`sourceSpan`（Interval）、`moduleStart`（Time128）、`leafTiming`、`colorInterpretation`（str） | 該節點自己的原生尺寸Picture |

讀取這兩個kind時，先取`kind`、`id`與`version`，再依該version檢查其餘欄位。`compound.timedCall`@1與`source.video`@1、@2，不論其餘欄位為何，都回located unsupportedCapability，不當成未知kind或格式錯誤；其他不在上表的version回unsupportedVersion。文字解析、編輯指令的AddNode、驗證、發布、package重開與prepare結果相同，診斷都含node id。

**compound.timedCall**：`outputPort`限Picture。`bindings`同`compound.repeat`，但沒有index參數，並在呼叫端的clock下求值後再代入body；宣告`surfaceRef`的definition拒絕。`callerStart`在父層content domain，可為負值，也可在父層span之外；definition驗證與prepare都不得因此拒絕，超出部分不求值。`callerStart`加duration須可表示，否則在definition驗證時拒絕。Clock由`playbackMap`的root record唯一決定。

**source.video**：`resourceId`指名本definition的resource，kind須為`blob`；bytes是否為影片在任務2.1解碼時驗證。`streamIndex`即規格其他處所稱的streamId：容器內全部串流（影片、音訊、字幕、資料、附圖）依固定版本demuxer列出的順序從0起算，不是只數影片，也不使用自動挑選。編號不存在或不是影片串流即拒絕，在任務2.1解碼時檢查。Demuxer版本進prepared identity。`sourceSpan`為`{"start":Time128,"end":Time128}`，須0<=start<end；`moduleStart`>=0，可在所屬模組的span之外。leafDuration在definition驗證時依同名record的規則算出；算不出，或`moduleStart`加leafDuration不可表示，即拒絕。`leafTiming`為`{"tag":"rateRational","rate":Ratio128}`或`{"tag":"curveWideF64","interpolation":…,"points":[…]}`，限制與同名record相同；leafDuration由sourceSpan與leafTiming導出，不另存。`colorInterpretation`逐欄看primaries、transfer、matrix與range。`metadata`要求四欄都有標記，且primaries、transfer、matrix皆為BT.709，range為limited或full；其他一律拒絕。`bt709Limited`以BT.709與limited補上未標記的欄位；任何已標記的欄位與此不同即拒絕，四欄都已標記且相符則接受。這項檢查在任務2.1解碼時進行。

原生surface的寬高在解碼前未知。它在型別上是獨立變體，以該source.video的qualified node path識別，不列入qualified surfaces，也不與任何surfaceId比對，即使node id與surface id同名。可接`picture.place`與`composite.ordered`的picture，不能當definition output；其他收Picture的節點在各自的切片寫明是否接受。

### 4.2 Envelope2的JSON

`{"formatVersion":2,"rootRef":Ref,"legacyRecords":{},"records128":{digest:Record}}`，四個欄位都必填。Record為單層物件：`recordVersion`、`tag`、`numericVersion`、`contentSpan`（`{"start","end"}`）、`duration`，再加該tag的payload欄位；欄位名與short-main-wide-time-v1.md §9.1相同。`linkedTransportV2`的巢狀JSON欄位在任務1.6實作前補進本檔，在此之前不算固定。`records128`的重複鍵在文字解析與package重開時回duplicateKey；經API傳入時以解碼後的內容驗證。Nullable欄位（`slope`、`effective.curve`等）必須出現，值可為null。`interpolation`為`linear`或`hermite`；linear的slope全為null，hermite全為有限值。

### 4.3 驗證

`playbackMap`依下列順序檢查，第一個失敗即為結果：

1. 須為物件，且有整數`formatVersion`；否則invalidDefinition。1回unsupportedCapability，不看其餘欄位；不是1或2回unsupportedVersion。
2. 結構：四個欄位；Ref的recordVersion為1或2、digest為64個小寫十六進位字元；`legacyRecords`為物件，內容不驗；每個record的recordVersion為2、tag在封閉集合內、numericVersion為`module-wide-map-v1`、payload欄位齊全且沒有多餘欄位。tag為`linkedTransportV2`時不驗payload。不符為invalidDefinition。
3. 上限：record數與各曲線點數，回resourceLimit，名稱為`clockRecords`與`curvePoints`。
4. 跨表重複digest與old→new，回invalidDefinition。
5. 任何Ref的recordVersion為1，或`legacyRecords`非空，回unsupportedCapability；不檢查該digest是否存在。
6. 任何record的tag為`linkedTransportV2`，回unsupportedCapability。任務1.6完成時移除本步並補上payload驗證。
7. key等於重算digest、沒有缺少、不可達或循環，否則invalidDefinition。
8. 由prior往root重建：contentSpan須0<=start<end；rate與曲線符合short-main-wide-time-v1.md §3的範圍，曲線不得被engine正規化改動；durationScale128的contentSpan須等於prior的contentSpan，targetDuration須>0；duration須與重算值完全相等。不符為invalidValue。

診斷都含node id，與record有關時再含其digest。

補充（實作時確認）：

- `formatVersion`為小數、負數或超出u64，屬第1步的invalidDefinition。
- 非canonical的Time128／Ratio128字串、未知的`interpolation`，屬第2步的invalidDefinition。linear帶slope、hermite缺slope，屬第8步的invalidValue。
- 第3步的record數為`records128`與`legacyRecords`合計。
- source.video的`resourceId`不存在回danglingBinding，kind不是`blob`回typeMismatch；未知的`colorInterpretation`回invalidDefinition。

`maxClockRecords`（預設64）限每個envelope的record數；`maxCurvePoints`（預設256）限每條curve的點數，含leafTiming、rawSpeedCurve與effective.curve。兩者為Limits新欄位。上限不進canonical，之後可調高。Prior鏈以迭代走訪，不得遞迴到爆棧。

Definition大小只以canonical長度為準，含records128的canonical bytes，上限`maxDefinitionBytes`；草稿建立、驗證與重開使用同一檢查。文字解析前的長度檢查只作防護，上限用`maxPackageBytes`，超過回resourceLimit，名稱為`packageBytes`。

`definition_call()`納入`compound.timedCall`；循環、深度、closure、展開次數、授權、打包與qualified surface不需另外處理。node output綁到surface邊長時，尺寸在prepare以該occurrence的實際值求出。

### 4.4 重開

含兩個節點的definition經建立、驗證、發布、打包、重開後，definitionDigest、每個record digest與重建的clock結果都須相同。

## 5. 動態、遮罩、圖片與文字節點（切片5）

分兩片交付。5A：`phase.module`、`scalar.curve`、`phase.stagger`、`visibility.window`、`picture.opacity`、static-required檢查（§5.2）、逐kind schema與未知kind診斷（§5.5）。5B：`picture.shapeMask`、`effect.motionBlur`、`source.image`、`text.basic`。逐kind schema的機制與既有各kind在5A完成；每片為自己加入的kind補schema、說明與canonical golden。本切片只做型別、驗證、canonical與IR；逐sample求值在任務1.3，解碼與像素在第2組。

### 5.1 節點

| kind@version | 欄位（依canonical順序） | 輸出port `value` |
|---|---|---|
| `phase.module`@1 | 無 | Scalar(fraction)，值域[0,1] |
| `scalar.curve`@2 | `unit`、`keys`、`inputs`：`phase`選填 | Scalar(`unit`)，值域為keys的最小與最大value |
| `phase.stagger`@1 | `inputs`：`phase`、`index`、`delay`、`span`，皆必填 | Scalar(fraction) |
| `visibility.window`@2 | `inputs`：`picture`、`start`、`end`必填，`phase`選填 | 與`picture`相同surface的Picture |
| `picture.opacity`@1 | `inputs`：`picture`、`amount`，皆必填 | 同上 |
| `picture.shapeMask`@1 | `shape`（str）、`invert`（bool）、`inputs`：`picture`、`centerX`、`centerY`、`width`、`height`、`rotationDeg`、`feather`、`roundness`，皆必填 | 同上 |
| `effect.motionBlur`@1 | `inputs`：`picture`、`length`、`angleDeg`，皆必填 | 同上 |
| `source.image`@1 | `resourceId`（str）、`colorInterpretation`（str） | 該節點自己的原生尺寸Picture |
| `text.basic`@1 | `surfaceId`（str）、`surface`（Binding）、`content`（str）、`fontIds`（array of str）、`align`（str）、`overflow`（str）、`inputs`：`x`、`y`、`width`、`height`、`fontSize`、`lineHeight`、`fill`，皆必填 | Picture<surfaceId> |

編碼：`unit`沿M1的單byte編號（unitless 0、px 1、fraction 2、deg 3）；array先寫u64 LE元素數，再依序寫元素；bool為單byte 0或1；f64沿M1，-0寫成+0；其他標str的欄位寫wire名稱。`inputs`沿M1的map編碼，省略的`phase`不寫入。

JSON：九個kind都先讀`kind`、`id`與`version`，再依version檢查其餘欄位。巢狀物件同樣不得缺欄位或有多餘欄位，例如`linear`不得帶控制點。`scalar.curve`省略`phase`時`inputs`寫`{}`；`phase.module`沒有`inputs`欄位。

`scalar.curve`@1、`visibility.window`@1與任何version的`phase.root`，比照§4.1的舊版節點，在每條路徑都回located unsupportedCapability；其他不在表中的version回unsupportedVersion。@1從未發布，@2明示接上`phase`時語意相同，因此不另外支援。`phase.root`不列入registry。

這九個kind的檢查順序，第一個失敗即為結果：

1. version。
2. 結構與closed enum：invalidDefinition。
3. 數量上限：resourceLimit。
4. 參照存在：danglingBinding。
5. 型別與單位：typeMismatch。
6. static-required：unsupportedCapability。
7. 整數保證、上下界與值域：invalidValue。`keys`內容不合、`fontIds`為空或重複、`content`含禁用字元都屬本步。

Call binding的值域或整數保證不符，維持既有的typeMismatch；但static-required先於它們檢查。既有節點的錯誤碼與順序不變。

選填的`phase`省略時使用modulePhase。省略與明示接上`phase.module`的結果相同，但digest不同。

四個收Picture並回同surface的節點也收原生surface的Picture，輸出仍是該原生surface，因此同樣不能當definition output。同一surface經過不同處理後的Picture，surface identity相同但像素不同；IR的每個Picture來源須記下產生它的node與port，不得只留surface identity。

### 5.2 隨sample改變的判定

下列輸出隨sample改變：`phase.module`；未接`phase`的`scalar.curve`；任一純量輸入隨sample改變的純量節點。子呼叫的輸出在兩種情況下隨sample改變：body內該輸出本身會改變，或它依賴的參數在呼叫端綁到會改變的值。固定值接上`phase`的curve仍是固定值。Repeat的index在每個occurrence內是固定值。

每個definition求出兩項摘要：哪些參數是static-required；每個純量輸出是否隨sample改變，以及它依賴哪些參數。目前沒有節點能產生隨sample改變的顏色。摘要由子definition往上算，每個definition只算一次。違反static-required回unsupportedCapability，訊息含node id、input名稱與參數id；definition驗證時即拒絕，不等到prepare。

對每個call binding，先檢查static-required，再檢查整數保證與值域，因此把曲線綁到`count`或surface邊長也回unsupportedCapability，不會被整數規則先擋成typeMismatch。`phase.module`、`scalar.curve`與`phase.stagger`的輸出都不視為保證整數。負例涵蓋count、surface邊長、start與end四種位置，各含直接綁定與經兩層呼叫。

`resolve_ir`與`qualified_surfaces`遇到隨sample改變的值不得失敗，不得把它當成固定值，也不得當成沒有值；查詢結果須能區分固定值、隨sample改變與不存在。

### 5.3 逐節點規則

**phase.module**：值為(moduleTime-a)/(b-a)，先以checked rational算出精確值，再RN成binary64。精確值小於1而RN得到1時，取小於1的最大binary64，否則最後一個sample會被`[start,1)`誤判為不可見。算式不可表示時回numericRepresentability。`compound.call`沿用呼叫端的clock，`compound.timedCall`用自己的clock。

**scalar.curve**：`keys`為非空array，每項`{"at","value","ease"}`；`at`在0到1且嚴格遞增，`value`有限，相鄰value的差須有限。`ease`為`{"tag":"linear"}`或`{"tag":"bezier","x1","y1","x2","y2"}`，四個值都在0到1；此時x隨參數單調，不需要x1<=x2。`ease`控制進入該key的那一段，所以第一個key的`ease`不起作用。Canonical每項寫f64 at、f64 value、str tag，bezier再寫四個f64。keys數受`maxCurvePoints`限制，超過回resourceLimit，名稱`curvePoints`。輸出不視為保證整數。求值沿用現有`curve_value`：區間外取端點值，剛好命中key時回該value。`phase`為fraction，不限0到1。

**phase.stagger**：值為(phase-index*delay)/span。四個輸入各取其binary64的最短十進位（規則同Dec128）作精確有理數，以checked rational算出精確值，最後只RN一次；精確值小於1而RN得到1時，取小於1的最大binary64。不可表示時回numericRepresentability。直接用binary64計算會讓落在影格上的邊界早晚差一格。`phase`與`delay`、`span`為fraction，`index`為unitless且保證整數；`index`與`delay`的下界須>=0，`span`的下界須>0，四者都須有上下界。輸出值域以同一算式取16個端點組合的最小與最大值，任一結果不可表示即拒絕。輸出可小於0或大於1；它不隱藏畫面，也不改變影片時間。

**visibility.window**：`start`與`end`為fraction，只收literal與parameterRef，屬static-required。phase在[start,end)內回原圖，否則回同surface的全透明。`start`可能的最小值大於`end`可能的最大值時，definition驗證即拒絕；其餘在prepare以實際值檢查start<=end，不符回invalidValue。兩者相等時永遠透明。

**picture.opacity**：`amount`為unitless，值域須在0到1內。Premultiplied RGB與alpha各乘一次。

**picture.shapeMask**：`shape`為`linear`、`mirror`、`circle`、`rectangle`、`heart`、`star`。`centerX`、`centerY`、`width`、`height`、`feather`為px，`rotationDeg`為deg、順時針為正，`roundness`為unitless。`width`、`height`的下界須>0，`feather`的下界須>=0，`roundness`值域須在0到1內。換算到既有`ShapeMask`時，W、H為該Picture的surface尺寸，S=min(W,H)：x=(centerX-W/2)/W，y=(centerY-H/2)/H，width、height與feather各除以S。最小邊緣寬度`pixel`固定為1/S，也就是該Picture自己的1px，與placement無關；因此硬邊寬1px，`feather`小於2px時沒有差別。換算後的值轉成f32須有限，否則回invalidValue；固定值與已知的上下界在prepare檢查，隨sample改變且沒有上下界的值在求值時檢查。

- 依既有公式，柔邊的總寬度是`feather`的一半，以邊緣為中心；要20px寬的柔邊須填40。長寬不同的`heart`與`star`，柔邊在長軸方向會更寬。
- `feather`大於S時既有公式會夾到上限，因此在prepare檢查：固定值用實際值，隨sample改變的值用推導上界，大於S或沒有上界回invalidValue。推導上界取遮罩所在definition內該輸入的靜態上界，例如參數宣告的`max`，不看呼叫端實際綁的曲線最高到多少；作者要放寬時調低該參數的`max`。原生surface的S在任務2.1取得尺寸後檢查，但隨sample改變且沒有上界的`feather`在prepare即拒絕，因為任何尺寸都不會通過。Definition驗證只拒絕surface取可能的最大邊長時仍不可能通過的情形。
- `width`或`height`小於S的0.0002倍時，沿用既有公式的下限，誤差最多0.0002*S。

**effect.motionBlur**：固定使用`concat.motion-blur`的effect version 2，沒有欄位可選其他effect。`length`為px，值域須在2到60內；`angleDeg`為deg，值域須在-90到90內。`length`是高斯分布的sigma，不是拖尾總長。`angleDeg`以逆時針為正，與placement及遮罩的順時針相反。讀到Picture邊緣之外時沿用既有取樣器，視為最外圈像素的延伸，不是透明；輸出仍裁在原surface內。

**source.image**：`resourceId`的規則與錯誤碼同source.video，原生surface的型別規則也相同。`colorInterpretation`為`metadata`或`srgb`：`metadata`要求檔案自己標記為sRGB；`srgb`由呼叫端替未標記的檔案指定，檔案已有不同標記即拒絕。只支援PNG與JPEG。檔案格式、標記的判讀方式與JPEG方向標記的處理，在任務2.1實作前固定。

**text.basic**：`surface`規則同`composite.ordered`；唯一差別是`surface`填了超出範圍的literal顏色時，依§5.1的七步順序回typeMismatch，既有的`composite.ordered`仍回invalidValue。`content`的長度由`definitionBytes`限制，`fontIds`的數量由`resources`限制，不另設上限。`content`原樣保存，不做Unicode正規化；`\n`是硬換行，其他控制字元（U+0000到U+001F、U+007F到U+009F）以及U+2028、U+2029回invalidValue；空字串合法，輸出全透明。`fontIds`為非空array，依序為主字型與備援字型；id不存在回danglingBinding，kind不是`fontFace`回typeMismatch，空array或重複回invalidValue。`align`為`left`、`center`、`right`，`overflow`為`wrap`、`clip`、`error`。`x`、`y`、`width`、`height`、`fontSize`為px，`lineHeight`為unitless，`fill`為Color；`width`、`height`、`fontSize`、`lineHeight`的下界須>0。文字框左上角在(x,y)，行由頂端往下排，行距為fontSize*lineHeight；行內基線位置在任務2.1實作前固定。缺字、溢位與不支援的variation在任務2.1檢查。

### 5.4 IR

每個occurrence帶出該節點求值所需的全部欄位：curve的unit與keys、visibility的start與end、mask的shape與invert、image的resourceId與colorInterpretation、text的全部靜態欄位，以及每個輸入的來源。來源為三者之一：

- 固定值。
- 隨sample改變：產生它的occurrence identity與port。
- modulePhase：提供clock的occurrence identity，root另標。

`PlacedItem`的七個placement值、mulAdd的輸入與所有call binding都用這個表示，因此曲線可以驅動`picture.place`。顏色輸入（rectangle與text的`fill`）也帶入IR。

### 5.5 逐kind schema、說明與錯誤訊息

`node_schema(kind)`是操作者唯一能查到欄位的地方，須回傳該kind的完整JSON schema：每個欄位的名稱、型別、是否必填、closed enum的值、單位與值域。巢狀結構一併展開，含Binding的四種寫法、Unit、Placement、Interval、Time128、keys、ease、leafTiming、Envelope2與items。涵蓋registry的全部kind，含既有七個；也列出輸出port名稱與輸出型別。另接受`definition`與`editOps`兩個名稱，回傳definition外層各欄位與全部編輯指令的schema。

Schema由單一來源產生，不得與解析器各寫一份。測試對每個kind證明：有效範例兩邊都接受；拿掉任一必填欄位、在任一層多一個欄位，或把任一值換成別的JSON型別，兩邊都拒絕。回覆大小沿用既有測試的上限。

JSON寫法只有一種：tag、`kind`、`unit`與其他closed enum只收字串，不收整數或物件；物件不收array代替。這適用於definition的每一層（含既有節點）、編輯指令、資源descriptor與package的外層欄位；canonical bytes與digest不受影響。

Schema無法表達、但會讓輸入被拒絕的規則也寫進description：速度曲線至少2點、首尾為0與1、嚴格遞增、速度1/16到16、最多256點；`moduleStart`不得小於0；`keys`最多256個；各種id非空、唯一、前後沒有空白且不含控制字元；`compound.repeat`須綁定每個surface參數；用作surface邊長、`count`、`start`或`end`的參數不得綁會隨sample改變的值。

Record的key由伺服器計算後告知：key與內容不符時，訊息除了填寫的key，也給出由內容重算的正確digest，並說明要同時用在key與引用它的Ref。操作者因此不需要自己算canonical bytes；`playbackMap`的description寫明這個做法。

`node_schema`在MCP另接受`operations`，列出`module_author`每個operation的必填與選填參數、型別與說明，由API的請求型別產生。至少說明：`attach`的整個回覆就是`handle`；`evidence`是`validateDraft`的整個回覆；`audience`的可用值；`scope`是label的命名空間，不控制誰能讀；同一`operationId`只能用於同一個意圖。缺少參數時，一次列出全部缺少的名稱；不認得的參數名稱也拒絕，並列出該operation可用的名稱，避免選填參數拼錯而沒有提示。

下列各項會通過驗證但結果常和預期不同，必須寫進對應欄位的description：

| 位置 | 說明 |
|---|---|
| `visibility.window`的`end` | phase達到`end`就消失。`phase`接stagger且`end`為1時，元素會在進場完成的那一刻消失；要留在畫面上，`end`須大於stagger可能的最大值 |
| 所有fraction欄位 | 是模組長度的比例，不是秒數。`start`、`end`與curve的`phase`不限0到1 |
| 省略`phase`、`phase.module` | 使用所在模組的進度。`compound.call`與repeat的body沿用呼叫端的clock，不從0重新開始；要獨立的clock須用`compound.timedCall` |
| 第一個key的`ease` | 不起作用 |
| 遮罩與模糊的px | 以該Picture自己的surface計算；之後縮放畫面，效果跟著縮放 |
| 遮罩`feather` | 柔邊實際寬度是一半 |
| 遮罩`shape` | `linear`保留中心線上方，再依`rotationDeg`順時針轉，不看`width`與`height`；`mirror`不看`width`；`roundness`只對`rectangle`有效 |
| 遮罩`width`、`height` | 不能為0，極小值仍留下約一個像素；要完全隱藏須用`visibility.window` |
| `effect.motionBlur` | `angleDeg`逆時針為正；`length`是sigma；最小為2，不能淡到0 |
| `compound.timedCall`的`callerStart` | 可為負，也可在父層範圍外 |
| `picture.place` | 只有`compound.repeat`會產生`composite.list`需要的List；要讓單一元素的位置隨時間改變，把它放進輸出CompositionItem的definition，用`count`為1的repeat呼叫 |

未知kind回`unknownNodeKind`，訊息含node id與截短後的kind，取代原本的invalidDefinition；文字解析、AddNode與package重開相同。`node_schema`查未知名稱也回同一錯誤。

在API與MCP，definition本身的錯誤維持錯誤碼`invalid`，unsupportedCapability維持`refused`；訊息開頭為ModuleError的code名稱，並含node id；resourceLimit例外，只含名稱與上限值。單一definition或其closure的上限（例如nodes、curvePoints、clockRecords、definitionBytes、expandedOccurrences）回`invalid`，訊息含名稱與上限值；只有workspace的容量（snapshots、staging、published、operations、totalResourceBytes）回`busy`。訊息不得含其他主體的資料。

訊息長度適用於全部kind與definition外層欄位：引用的輸入內容與node id各自超過128 bytes時省略中段；node id不超過128 bytes時完整保留；縮短只作用於引用的內容，不得切掉呼叫路徑或record digest；整則訊息不超過4 KiB。這只影響訊息，不限制node id本身的長度。

版本檢查在每條路徑（文字解析、AddNode、API解碼、草稿、驗證、發布、重開、prepare）都依node在陣列中的順序，先於其他跨node檢查；同一份輸入有多個版本錯誤時，各路徑回報同一個。

### 5.6 重開

每片為自己的節點建立canonical digest golden；含這些節點的definition經建立、驗證、發布、打包、重開後digest與IR相同。既有golden不變。
