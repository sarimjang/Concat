# sample-evaluation-v1 — 逐sample求值與選幀

本檔固定任務1.3與1.4的行為。節點的欄位與公式見node-wire-v1.md，時間算術見short-main-wide-time-v1.md；兩者與本檔衝突時停下回報，不自行選擇。

本檔的context、evidence與結果是程序內型別，不是wire格式；JSON欄位與版本在任務3.1前固定，之前可追加欄位（6B加`maxTemporalError`與修正紀錄，1.6加trace，2.1加原生寬高、色彩標記與demuxer版本）。任何中間運算不可表示一律回numericRepresentability。

## 1. 切分

| 切片 | 內容 | 任務 |
|---|---|---|
| 6A | 取樣context、取樣點、逐sample求值、等速影片的時間、presentation evidence與選幀 | 1.3 |
| 6B | Clock取樣的終點修正、誤差界與temporal budget、inverse的誤差界、改速與巢狀的完整測試（§8） | 1.4 |

6A只算數字與選哪一格，不解碼、不畫圖、不讀檔。Presentation evidence用合成資料；真實檔案在任務2.1。

## 2. 取樣context

| 欄位 | 型別 | 規則 |
|---|---|---|
| `profile` | str | 只收`sdr-rgba-module-time-v3`，其他回unsupportedCapability |
| `output` | str | root definition的output id；不存在回danglingBinding，型別不是Picture回typeMismatch |
| `bindings` | parameter id→literal Scalar或Color | root參數的值；見下 |
| `seed` | u64 | 目前沒有節點讀取，只列入context |
| `callerPlacement` | Time128 | 模組在輸出時間軸的起點；可為負，不對齊影格 |
| `playbackMap` | Envelope2 | root的clock；檢查同node-wire-v1.md §4.3，contentSpan即root模組的content |
| `outputRate` | Ratio128 | 每秒影格數，須>0，否則回invalidValue |
| `maxTemporalError` | Time128 | 時刻誤差的上限，見§8.4 |
| `extent` | [u32, u32] | 須與output的surface寬高完全相等，否則回invalidValue；不縮放、不裁切。寬高取該output實際Picture的qualified surface：root可以直接輸出子呼叫的Picture，不得以`surfaceId`在root查找 |

`bindings`只收literal，規則同`compound.call`：未知參數回danglingBinding，型別或unit不符、超出參數值域、`integerOnly`給非整數都沿用既有錯誤碼。未綁的參數用definition的預設值，沒有預設值則照既有規則拒絕。Root仍不得有`surfaceRef`參數，在下列第8步拒絕。Binding不是literal回typeMismatch，非有限值沿用既有的nonFinite。改變binding不改definition digest，但不同bindings是不同的root invocation。

Prepare收context、definition與全部evidence，一次檢查完並固定；取樣只接受n，不再接受evidence。依下列順序檢查，第一個失敗即為結果：

1. `profile`。
2. Definition驗證。
3. `output`。
4. `bindings`，依parameter id遞增。
5. `playbackMap`。
6. `outputRate`，再`maxTemporalError`。
7. `callerPlacement`加root duration，與§3的取樣範圍。
8. 以實際bindings展開IR。`resolve_ir`既有的檢查涵蓋全部occurrence，包括用不到與inactive的。
9. `extent`。
10. Output用得到的`source.video`中有`leafTiming`為曲線者：located unsupportedCapability，任務1.6交付後移除。
11. Evidence對應（§6）。
12. Span coverage（§6）。

第10到12項各依IR的occurrence順序，且只看output用得到的。

「Output用得到」指從該output的Picture沿Picture輸入、composite的items與純量輸入往回走會到達的occurrence，不看任何sample的值；每個occurrence只走一次。Call binding只在內部某個用得到的input用到它時才算。用不到的occurrence不參與求值，也不需要evidence。

## 3. 取樣點

第n個輸出時刻為`n/outputRate`，n為從0起的整數，以checked rational計算，不轉binary64。Root的有效區間是`[callerPlacement, callerPlacement+D)`，D為root clock的duration。

- 取樣點是所有落在該區間的n。first=max(0, ceil(callerPlacement*outputRate))，end=max(first, ceil((callerPlacement+D)*outputRate))，數量為end-first。
- 數量可以是0，不是錯誤，也不補一格。First、end須能以u64表示，否則回numericRepresentability。數量上限屬任務2.4。
- 查詢區間外的n得到「不在範圍」，不是錯誤，也不求值。

例：起點1/7、長2、30fps得n=5到64，共60格；區間[1/100,2/100)、30fps得0格。

## 4. 一個sample的求值

一個sample的結果只由prepared結果與n決定；與先前取過哪些n、取樣順序及節點求值順序無關。

### 4.1 時間

1. Root：u=n/outputRate-callerPlacement，moduleTime=root clock.sample(u)。
2. `compound.timedCall`：以父層的moduleTime判斷是否在`[callerStart, callerStart+duration)`內，先比較再相減。不在內則該call inactive，內部沒有moduleTime。
3. `compound.call`與`compound.repeat`的內部沿用呼叫端的moduleTime與content span。
4. Clock取樣在終點因捨入超出content時，6A維持回numericPrecisionLimit；6B改為§9.2的修正。

### 4.2 求值範圍

從output的Picture開始，只求值需要的occurrence。每個occurrence（Picture與純量）在一個sample至多求值一次，之後沿用結果；只要有一條路徑需要它就求值。

- Inactive的timedCall輸出全透明，內部與它的bindings完全不求值。Picture可能由更內層的節點產生，再經一層以上的call轉交；使用前須確認從使用端到產生端之間的每個timedCall都active。
- `source.video`不在自己的有效區間時輸出全透明，不查evidence。
- `visibility.window`先求`phase`；不在`[start,end)`時輸出全透明，其`picture`輸入不求值。
- Call binding不單獨求值：只有內部某個被求值的input用到它時，才在呼叫端的clock下求值。
- 除此之外沒有其他捷徑。Opacity為0、scale為0、遮罩完全遮住、被上層蓋住的Picture照常求值，錯誤也照常回報。

因此沒有顯示的部分不會讓該格失敗；同一個模組在不同的n可以一格成功、一格失敗。輸出整段影片時任一格失敗即整體失敗，由任務3.1處理。

全透明不是錯誤，也不等於沒有該Picture：下游的placement、遮罩等照常求值，結果須能分辨「求值過、全透明」與「未求值」。原因為`callInactive`、`videoInactive`或`windowClosed`，只記在造成它的occurrence，不往下游傳。

### 4.3 純量

公式與捨入依node-wire-v1.md §2與§5.3；`phase.module`用其所屬clock的moduleTime與content span。固定值直接沿用prepare時算好的值，不重算。

每個求出的值都要檢查：非有限回numericRepresentability；不在使用它的input所宣告的值域、或該input要求整數而值不是整數，回invalidValue。靜態推導正確時不會發生，這是防護，不得以夾限代替。`picture.shapeMask`在surface尺寸已知時於此時完成換算，錯誤碼依§5.3；原生尺寸留給任務2.1。

同一sample有多個錯誤時，回報從output起深度優先遇到的第一個：先該節點自己的純量，依node-wire-v1.md各節點表列的input順序；再依輸入順序走各Picture，composite的items依陣列順序。TimedCall先算自己的clock，再進內部。

每個錯誤都含n與位置：

- 同一節點的純量依input順序全部取得後，才做該節點自己的換算（例如遮罩轉成f32），因此來源算不出時先於換算錯誤。
- 公式結果非有限時，錯誤在使用它的節點；`scalar.curve`內部算不出時沿用numericPrecisionLimit。靜態推導已排除這兩種情形，只是防護。
- 時間或映射算不出時，訊息列出當時的moduleTime、速度與content；取樣時刻本身算不出時，列出outputRate與callerPlacement；模組進度算不出時只註明module phase；presentation evidence的錯誤列出stream、格的索引與PTS。
- 公式算不出時，是該公式所在的節點；訊息列出它的全部input與值，因為無法歸給單一input。
- 值不合使用端的規定時，是使用它的節點與input。
- 模組進度算不出時，是使用它的節點與實際的input名稱（不一定是`phase`，例如`gain`），並註明module phase。
- 影片時間算不出時，是該影片與`leafTiming`。
- TimedCall的clock錯誤是該call與`playbackMap`；root clock是`root`與`playbackMap`。

節點以occurrence identity（完整呼叫路徑）表示。

### 4.4 結果

| 內容 | 說明 |
|---|---|
| n、輸出時刻、root moduleTime | 時刻為精確Time128 |
| 求值過的occurrence | moduleTime、是否全透明與原因、每個純量input的值。只列產生或處理Picture的節點、`picture.place`、timedCall，以及值隨sample改變的純量節點；只轉交的節點與固定值節點不列；`phase.module`也不列，它的值出現在使用它的input。TimedCall自己的moduleTime是呼叫端的 |
| `picture.place`與composite的每個item | placement的七個數值；`composite.ordered`的item取自definition的固定placement，其`scale`同時填入scaleX與scaleY |
| 有效且需要的`source.video` | sourceTime（精確Time128）、選到的格序號、該格原始PTS ticks、該格的起訖時間、resource的`blobDigest`、streamIndex |
| surface尺寸已知的遮罩 | 換算後的`ShapeMask`與`pixel` |
| 本sample需要的影格 | (`blobDigest`, streamIndex, 格序號)去重後，依IR順序中第一次出現排列 |

順序與IR的occurrence順序相同。結果以occurrence在IR中的索引表示，不逐格複製identity字串。

IR須補上：

- 以root bindings展開（現在固定用預設值）。
- Root output對應的Picture來源。
- `composite.ordered`各item的placement。
- 每個occurrence所屬的clock：root或某個timedCall。
- 影片的`blobDigest`。

動畫不改變影片時間：`phase.stagger`與曲線只影響數值，`source.video`的sourceTime只由所屬moduleTime與自己的欄位決定。

## 5. 等速影片的時間

6A在`concat-core`建立`module-wide-source-v1`的等速入口，只回active判定與精確sourceTime；trace欄位與曲線在任務1.6加入。`concat-project`呼叫它，不另寫公式。

有效區間為`[moduleStart, moduleStart+leafDuration)`，以精確值比較。在內時`sourceTime = sourceSpan.start + (moduleTime-moduleStart)*rate`，全程checked rational，不經binary64，也不捨入到微秒。結果必在`[sourceSpan.start, sourceSpan.end)`；若不在，屬程式錯誤，回numericRepresentability，不修正。

`sourceSpan`的0是該串流第一個可呈現影格的時刻，不是容器時間0（§6）。

## 6. Presentation evidence

每個影片串流一份，由解碼端提供，建構時一次驗完；建構後選幀只做二分搜尋，不重驗整張表。

| 欄位 | 規則 |
|---|---|
| `blobDigest`、`streamIndex` | 對應節點用的鍵 |
| `timeBase` | Ratio128，須>0，否則回presentationEvidence |
| `frames` | 依解碼順序的PTS（i64 ticks，可缺）。任一格缺PTS、有重複值，或沒有任何格，回presentationEvidence |
| `edit` | `none`，或單一連續segment `{startPts: i64 ticks, length: Time128>0}`；`startPts`須等於某格的PTS。多段、空段、從一格中間開始都回presentationEvidence |
| `terminal` | 整個串流呈現順序最後一格的duration證據，零份以上；每份含來源（`sampleTable`或`decodedFrame`）與正整數ticks。多份不一致、非正值回presentationEvidence |
| `decoder` | `hardware`或`software`，加正的thread數 |

- 影格依PTS排序成呈現順序，所以B-frame的解碼順序不影響結果。有segment時，只列入`startPts<=pts`且`(pts-startPts)*timeBase<length`的格。格序號是列入後的呈現順序，從0起。
- Origin是第一個列入的格的PTS；第i格的時刻P_i=(pts_i-origin)*timeBase，精確計算，P_0=0。
- **證據終點**：列入的最後一格之後還有被截掉的格時，為下一格的時刻；否則為P_last加`terminal`的duration；兩者都沒有則不存在。
- **Coverage end**：有證據終點時為min(證據終點, segment length)，沒有segment就是證據終點；證據終點不存在時為P_last，最後一格不可取。Segment只能縮短coverage，不能延長，也不能代替證據。Coverage end為0（只有一格又沒有證據）回presentationEvidence。
- 容器總長、其他串流的終點、估計長度與平均影格率不是證據，型別上不提供這些選項。
- 選幀：P_i<=q<P_(i+1)取第i格；剛好等於PTS取新的一格。最後一格的上界是coverage end。不內插、不取最近、不延長最後一格。

**對應**：以(`blobDigest`, `streamIndex`)查evidence。Output用得到的影片查不到，或同一鍵給了兩份，回presentationEvidence；多出來的忽略。

**Span coverage**：output用得到的每個`source.video`，其完整`sourceSpan`須在`[0, coverage end)`內，即`sourceSpan.end<=coverage end`，否則prepare回coverage。父層只播放其中一段、或影片因不可見而沒取樣，都不能當理由。

**Decoder**：prepared結果提供檢查：給定串流與執行時回報的decoder，backend或thread數任一不同，或該串流不在prepared結果用到的範圍，即回presentationEvidence，不自動改用另一種；要換須重新prepare。

## 7. 必測

| 項目 | 輸入 | 期望 |
|---|---|---|
| 取樣點 | §3兩例 | 60格、0格 |
| 負的起點 | 起點-1/2、長2、30fps | n=0到44共45格；n=0的moduleTime為1/2 |
| 非整數影格率 | 30000/1001fps的n=1 | 1001/30000 |
| 選幀 | PTS 0/.04/.10/.15、terminal .20，q=.039/.04/.099/.10 | 0/1/1/2；.20在coverage外 |
| 非零origin | timebase 1/90000，ticks 3600/7200/12600/17100，duration 4500 | 同上 |
| B-frame | 解碼順序0,3,1,2,4，timebase 1/25，q=.06 | 第1格 |
| 24→30fps | 24fps內容[0,1) | 30格，前10格為0,0,1,2,3,4,4,5,6,7 |
| 慢放且起點不在格上 | 24fps內容[0,1)、0.5倍、起點1/7、30fps輸出 | n=5到64共60格，前10格為0,0,1,1,1,2,2,3,3,3，最後為23；起點保持1/7 |
| leaf | moduleStart 1/12、rate 2、source [5,6)、moduleTime 1/6與7/12 | 31/6；7/12剛好在終點，inactive |
| timedCall終點 | 父層moduleTime為callerStart+duration | inactive，不是錯誤 |
| Stagger不改影片時間 | phase 1/20、index 1、delay 1/10、span 1/2；[0,8)、1倍、t=2/5 | stagger -1/10，curve取第一個key，影片仍為2/5 |
| 可見性 | [0,8)、2倍、可見[.25,.5) | t=1可見、t=2不可見 |
| root binding | 寬度預設100，context給120，extent寬120 | surface與矩形皆120；extent給100回invalidValue |
| 不求值 | 不可見的window上游，以及inactive的timedCall內，各放一個會失敗的stagger：`phase`接curve（fraction，keys (0,0)、(1,1e-25)，linear，省略phase），index 0、delay 0、span 1；輸出接到內層window的`phase` | 不可見或inactive的格成功；可見且modulePhase為1/3的格回numericRepresentability，1/2的格成功 |
| 不可見仍要coverage | 不可見的影片，evidence缺最後一格的duration，`sourceSpan.end`為1（24fps、24格） | prepare回coverage；`sourceSpan.end`為23/24則成功 |
| 重複引用 | 254個`composite.ordered`，每個的兩個item都指向前一個 | 正常完成，每個occurrence只求值一次 |
| Evidence不合 | 缺PTS、重複PTS、沒有格；兩份duration不一致、非正值；streamIndex或digest查不到；同一鍵兩份；decoder的backend或thread數不同 | presentationEvidence |
| Segment | ticks 0,1,2,3、timebase 1，segment從0長3 | 列入0到2，coverage end 3 |
| Segment晚於證據 | 24fps、100格，segment長4167/1000，最後一格有duration | coverage end 25/6 |
| Segment無證據 | 同上但沒有duration | coverage end為99/24，第100格不可取 |
| Segment從中間開始 | `startPts`不等於任何格 | presentationEvidence |
| Repeat內的影片 | count 3，同一影片同一時刻 | 3筆影片結果，1個需要的影格 |
| 子呼叫直接輸出 | root有`s` 100×100，輸出timedCall的Picture，其`s`為200×100 | extent須為200×100 |
| 錯誤順序 | `picture.place`的`positionX`與`pivotX`各接一個會失敗的來源 | 先報`positionX`的來源 |
| 順序無關 | 同一prepared結果以正序、倒序、亂序取樣 | 逐格相等 |

## 8. Clock取樣的誤差界與終點修正（6B）

落實short-main-wide-time-v1.md §9.2與§9.4，只管取樣；closed的`forward`／`inverse`（編輯用）與record重建不變。

### 8.1 帶誤差的時刻

取樣路徑上的每個moduleTime都是`{time, error}`：`time`為實際使用的精確Time128，`error`為有限且>=0的binary64秒數，保證參考真值與`time`的差不超過它。`error`為0即exact witness。

**參考真值**：以同一組輸入（record中的points、slopes、contentSpan與已捨入的duration）用實數計算的結果，不是重新推導一個未捨入的duration。參考輸入落在[0,D]外時，以該端的速度直線延伸。輸出時刻與`callerPlacement`是精確值，root的輸入誤差為0。

閉端點的對應是定義，不是實數計算的結果：content的起點對應caller時刻0，終點對應duration，兩者都沒有誤差。以實數計算時，曲線的終點與duration會有很小的差距，因為duration已捨入；通常約1 ulp，終點速度遠低於平均速度時會放大（獨立驗收的隨機案例最大3e-10秒）。

輸入誤差為E、輸入時刻為u時：

| Clock | 時刻 | error |
|---|---|---|
| rate | 精確算式 | rate*E |
| curve，u=0 | contentSpan.start | V*E |
| curve，其餘 | a+Dec128(c)，c=RN(D)*consumed(RN(u/D))，運算順序同現況 | 區域誤差+V*E |
| durationScale，再進prior | u*Dprior/Dnew，精確 | (E*Dprior)/Dnew，先乘後除 |
| timedCall的起點平移 | 精確相減 | 不變 |

- 所有error的運算都向上取整：每個binary64運算的結果再取下一個較大的binary64。精確有理數轉error時同樣向上。E為0時，V*E、rate*E等乘積為0，不向上取整；與其他誤差相加時照常保留另一項。
- V是曲線速度的上界：每段的Bernstein控制值v0、v0+w*m0/3、v1-w*m1/3、v1（w為段寬），線性段取兩端，以§8.2的區間運算求最大上界。
- 速度下界Vmin以同樣方式求最小下界，須>0，否則回numericPrecisionLimit。

**區域誤差**：以§8.2的區間重算同一組運算得到[lo,hi]，區域誤差為max(hi-c, c-lo)再加c的一個ulp（涵蓋Dec128(c)與c的差）。

### 8.2 區間運算

區間端點為binary64。每個加、減、乘、除先以一般捨入算出結果，下界再取下一個較小的binary64、上界取下一個較大的；乘除取四個端點組合的最小與最大。除數區間須不含0。結果非有限回numericPrecisionLimit。

精確有理數進入時，可精確表示就是單點，否則為包住它的兩個相鄰binary64。`points`與`slopes`是單點。

`consumed`的區間版與純量版用同一段公式與加總順序；區間跨過knot時，對碰到的每一段都算，段內位置夾在[0,1]。區間上界<=某段起點時，該段與其後都不算。

不得以「在最後結果上加一個固定量」代替逐步區間，也不得使用FMA或改變運算順序。

### 8.3 終點修正

曲線的c換算後若Dec128(c)>=L（L為content長度），表示內側的sample被捨入到終點或之外：

1. p為滿足Dec128(p)<L的最大binary64，以精確有理數比較；沒有正的p回numericPrecisionLimit，p的十進位無法以Time128表示時回numericRepresentability。
2. `time`改為a+Dec128(p)，`error`再加上Dec128(c)-Dec128(p)（向上取整），記`clockEnd`與這個修正量。

這是唯一的修正。下側不會越界，因為c>=0；rate與scale的精確算式不會越界，若發生屬程式錯誤，回numericRepresentability。u=0與inactive不修正。

既有測試`interior_samples_never_leave_the_content_span`斷言三處回numericPrecisionLimit，在6B改為修正後的值；這是規格改變，不是放寬斷言。

### 8.4 上限

Context追加`maxTemporalError`（Time128），須在0到1/1000000之間（含），預設1/1000000，超出回invalidValue；檢查順序在`outputRate`之後。0表示只接受exact的時刻。此值保留在prepared的context；任務2.5建立cache identity時必須列入。

每個clock算出的`error`（含修正）與影片sourceTime的error都須<=此上限，否則該sample回numericPrecisionLimit，位置依§4.3。比較時以精確值比。

### 8.5 靠近邊界的紀錄

是否active、選哪一格，一律只用`time`精確比較，不因`error`改變。當`time`與被比較的邊界相差不超過`error`、且`error`>0時留下紀錄。兩者的差無法以Time128表示時改用§8.2的區間判斷，只要可能相差不超過`error`就記錄，所以這種情形可能多記、不會漏記。兩種分開：

- `clockBoundarySensitive`：起訖判定，即timedCall的`callerStart`與終點、影片的`moduleStart`與終點。
- `boundarySensitive`：影片所選格的起訖時間。

`visibility.window`的邊界不記錄。

子層因父層修正後的`time`達到自己的終點而inactive時，照常輸出透明並記錄，不是錯誤，也不提升。

影片的sourceTime為精確算式，error為rate*E，其中E是所屬moduleTime的error。

§4.4的結果追加：root與每個求值過的timedCall的`error`、修正種類與修正量；timedCall的`clockBoundarySensitive`；影片的error與上述兩種紀錄。Root沒有`clockBoundarySensitive`，因為輸出時刻是精確值。

### 8.6 Inverse的誤差

`Clock::inverse`的數值不變，另提供帶誤差的版本供編輯與M3使用：輸入content時刻m與其誤差E，回傳caller-local時刻與error。它是閉區間求值，可以回傳duration，因此不用來判斷是否active，也不套§8.3。

| 情形 | 時刻 | error |
|---|---|---|
| rate | 精確算式 | E/rate |
| curve，m在起點 | 0 | E/Vmin |
| curve，m在終點，E=0 | duration | 0 |
| curve，m在終點，E>0 | duration | (G+E)/Vmin，G為以區間求得的abs(D*consumed(1)-L)上界 |
| curve，其餘 | Dec128(r)，r=RN(D)*x，x為現有演算法回傳的分數 | 換算誤差+(D*R+E)/Vmin |
| durationScale | 乘以Dnew/Dprior | (E*Dnew)/Dprior，先乘後除 |

- 換算誤差：以區間D*x得[lo,hi]，取max(hi-r, r-lo)再加r的一個ulp。
- R：以區間求consumed(x)與t=(m-a)/D，取兩者之差的最大絕對值。它除以最小斜率即為x的誤差界，已包含二分搜尋沒有收斂完的部分。
- 巢狀時由子層往父層逐層傳遞error，起點平移不變。平移後超出父層content端點時，若超出量加上當時的error（向上取整）不超過1/1000000秒，取該端點，並以這個和為新的error；否則回coverage。這依short-main-wide-time-v1.md §9.2的閉區間求值，但有兩點不同：上限固定為1/1000000秒，不隨`maxTemporalError`改變，因為這裡沒有取樣context；錯誤碼為coverage，因為子層本來就可以放在父層之外，超出不代表精度不足。子層剛好填滿父層時，子層的duration可比父層終點多約1 ulp，所以沒有這條規則就無法從子層的精確終點回推。
- 巢狀時每一層算完後，error超過1/1000000秒即回numericPrecisionLimit。慢速clock與durationScale會把error放大，只在取端點時檢查並不夠。
- 有答案不代表會播放：剛好放在父層終點之後不到1/1000000秒的子層從不active，回推仍可能得到父層端點。是否播放只能由取樣判定，M3不得以inverse是否成功代替。

本change沒有以inverse取樣的用途，因此short-main-wide-time-v1.md §9.2第3點的inverse取樣修正不在此實作，等有使用者時再加。

### 8.7 必測

| 項目 | 期望 |
|---|---|
| content[0,100/240)、mean 2（smooth 1到3）、24fps、n=5 | active，記`clockEnd`，`time`<100/240且大於n=4的值 |
| content[0,16/240)、等速1曲線、30fps、n=2；content[0,348/240)、線性1到2、30fps、n=29 | 同上，`time`嚴格小於終點 |
| 父層content[0,56/240)等速1曲線、30fps、n=7；子層線性1到2、content長84/240 | 父層`clockEnd`，子層inactive並記`clockBoundarySensitive` |
| 上列各曲線直接以u=duration取樣 | inactive，不修正 |
| 改用rate：100/240以2倍、16/240以1倍、348/240以3/2倍 | 原本的n剛好等於精確duration，inactive；前一格error為0、沒有修正 |
| u=0、E=0 | 恰為contentSpan.start，error為0 |
| 父層1倍、子層起點1/3 | 父層時刻1/3時active，1/3減10^-30時inactive，子層終點inactive |
| content[0,8)以2倍播放 | duration 4；content 2對應1 |
| smooth 1到3、content[0,8)、u=2 | 11/4 |
| 父層2倍、子層起點2、0.5倍 | root 3得2；帶誤差的inverse得3，error為0 |
| smooth 1到3、content[0,7/3)、u=3/11 | 29905057147118513/10^17；歷史absolute-F64順序得到0.299050571471185，兩者不同 |
| 起點10^18、長1/240的曲線 | 成功，error與起點為0時相同；v3不把起點轉成binary64，所以不需拒絕 |
| 相鄰1 ulp的knot（0.5與下一個binary64，速度1與16）、content[0,8)、u=D/2 | 成功，error涵蓋參考真值 |
| smooth 1到3、長10^9秒、中點 | numericPrecisionLimit |
| root為smooth 1到3、content[0,1)、30fps、n=5，其內第k層timedCall為16倍速、content[0,16^k) | 第7層成功，第8層numericPrecisionLimit，位置為第8層 |
| durationScale接在有誤差的父層之後 | error先乘Dprior/Dnew，再乘V |
| `maxTemporalError`為0、1/1000000、2/1000000、負數 | 0時曲線內側拒絕而rate成功；1/1000000成功；後兩者invalidValue |
| 區間正確性 | 以精確有理數積分算出參考真值，每個測點都在[lo,hi]內，且`time`與參考真值的差<=error |
| inverse內側 | smooth 1到3、content[0,8)、m=11/4：結果與2的差<=error |
| inverse終點 | content[0,16/240)、等速1曲線、m=1/15：E=0時恰為duration、error為0；E=10^-18時，error涵蓋對應m-E的參考真值 |
| 巢狀inverse | 父層與子層content都在7/30結束，子層等速1曲線，m=7/30與7/30-10^-20：都取父層端點並計入error，不回coverage |
| 巢狀inverse的容許量 | 超出量加error略小於1/1000000秒時取端點，略大於時回coverage；超出量恰為1/1000000秒而error為0時，因向上取整也回coverage |
| 巢狀inverse的上限 | 經1/16倍後error超過1/1000000秒即numericPrecisionLimit，含第二層才超過、超出量被放大、子層終點與其前10^-15秒四種情形 |

試算程式在本機`~/.local/state/concat-m2-logs/slice6b-proto.py`，只供審查對照，不是fixture來源。

### 8.8 成本

曲線clock每次取樣都要另算一次區間，比等速clock慢，這是誤差界的代價，接受。上限由prepare換算成binary64一次，等速clock不得因誤差檢查變慢。獨立驗收在release與加入誤差界前的版本交替量測（每格最短時間，15核機器）：

| 形狀 | 每格 | 倍數 |
|---|---|---|
| 等速，輸入精確（一小時60fps、200個等速timedCall） | 1.4 µs、148 µs | 1.0–1.1 |
| 254個composite、511×256節點 | 28.6 µs、29.3 ms | 1.2 |
| 200個並排的六點曲線timedCall，只有卡片 | 0.5–1.6 ms | 1.8 |
| 200個並排的曲線timedCall，root也是曲線，各帶一支影片 | 4.4 ms | 3.9 |
| root是曲線，其下200個等速timedCall，只有卡片／各帶一支影片 | 1.0 ms／2.7 ms | 7.1／9.3 |

等速clock只在輸入精確時與先前相當；在曲線之下，輸入已帶誤差，每一層與每支影片都要傳遞。日後要加速，先改`Time128::enclosure`。

