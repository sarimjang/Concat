# picture-output-v1 — 畫面輸出

本檔規定v3 profile的Picture如何變成像素。色彩與alpha的來源規則沿用runtime-profile-v1.md「Leaf color and alpha interpretation」，placement矩陣沿用contract-v2（§3的矩陣），本檔補上原本沒有規定的部分：邊緣、取樣、精度、資源上限與錯誤。取樣（哪個時間、哪些值）由sample-evaluation-v1.md規定，不在此重述。

## 1. 切片與範圍

| 片 | 節點 | 任務 |
|---|---|---|
| 7A（本檔§2–§8） | 7B到7E以外的全部kind，含所有純量、時間、參數與surface節點 | 2.2 |
| 7B | `source.image`（bytes輸入、格式與色彩標記、JPEG方向） | 2.1 |
| 7C | `text.basic`（固定字型bytes、baseline、溢位） | 2.1 |
| 7D | `source.video`（指定stream、原始PTS、真實檔案的presentation evidence） | 2.1 |
| 7E | `picture.shapeMask`、`effect.motionBlur` | 2.3 |

7B見§9；7C以後各自在實作前補一節。本片不做：PNG檔、API／MCP入口（任務3.1、3.2）、跨影格的快取與排程（2.4、2.5）。`modules::capabilities().evaluation`與兩個evaluator旗標維持false。

先做7A的理由：它不需要讀任何外部檔案，而隔離群組、色彩與幾何的規則是其餘各片的基礎。7A完成後，2026-12-22盲測的兩個模組即可出圖。

## 2. 資料與分工

```text
Prepared ──plan(n)──▶ PicturePlan ──render──▶ Rendered（working像素）──▶ sRGB 8-bit RGBA
concat-project         concat-core            concat-render
（哪些圖、放哪裡）     （純資料與純計算）     （GPU）
```

`concat-core`新增`picture`模組，只有std：

- `PicturePlan { size: [u32; 2], pictures: Vec<Picture>, output: Option<usize> }`。`output`為None表示整張透明。
- `Picture { size: [u32; 2], layers: Vec<Layer> }`：一塊固定大小、全透明的畫布，依序以source-over疊上各層。
- `Layer { source, placement, opacity: f64 }`；`source`為`Fill { size: [f64; 2], color: [f64; 4] }`或`Picture(usize)`。`color`是作者寫的值：RGB為sRGB編碼、alpha未預乘。
- `Placement { position, pivot, scale: [f64; 2]各一, rotation_deg: f64 }`。

`Picture(i)`只能指向陣列中較前面的項目，因此沒有循環。同一張圖被多處使用時只有一個項目，也只畫一次。

下列任一情形的plan不合法：來源編號不小於自己的編號、`output`超出範圍或其大小不等於`size`、任何邊長為0、任何數值非有限、Fill的size不大於0、opacity或顏色分量不在0到1。檢查是`concat-core`的函式，renderer在配置任何資源前呼叫。

各節點的對應：

| 節點 | 結果 |
|---|---|
| `shape.rectangle` | surface大小的Picture，一層Fill：size為[width, height]，position為[x, y]，不縮放、不旋轉 |
| `composite.ordered`、`composite.list` | target surface大小的Picture，每個item一層，依item順序，opacity為1 |
| `picture.opacity` | 與輸入同大小的Picture，一層：identity placement，opacity為`amount` |
| `visibility.window`（顯示中）、`compound.timedCall`（作用中）、`compound.call` | 直接沿用裡面那張Picture，不多畫一次 |
| `picture.place` | 沒有自己的Picture，是`composite.list`的一層；`compound.repeat`只提供list的各個item |
| 取樣結果標為transparent的節點 | 沒有Picture；用到它的那一層略去 |
| 每一層都被略去的Picture | 同上，視為全透明 |

`concat-project`提供`Prepared::plan(n) -> Result<Option<(Sample, PicturePlan)>, VisualError>`，`None`的條件與`sample(n)`相同。

`Prepared::check_drawable()`檢查輸出會用到的**全部**節點，不只某一格顯示的；有任何一個是未支援的kind，依occurrence順序回第一個，錯誤碼unsupportedCapability，訊息含節點的呼叫路徑與kind。本片未支援的kind只有`source.image`、`source.video`、`text.basic`、`picture.shapeMask`、`effect.motionBlur`。`plan`一開始就呼叫它，即使`n`在範圍外；任務3.1的prepare也必須呼叫，讓未支援的節點在prepare階段就被回報。

**略去一層**的條件只寫在`concat-core`的一個純函式，`plan`用它傳遞透明，renderer對收到的plan也用它：來源透明、opacity為0、Fill的alpha為0、§3的空覆蓋，或放置後的外接矩形向外擴0.5 px後與父畫布沒有交集。

`concat-render`提供`PictureRenderer`，與既有`WgpuCompositor`共用選擇adapter與開啟device的程式，不另寫一份。既有合成器、timeline匯出與預覽的程式路徑不變。

## 3. 幾何

- Placement矩陣為`T(position)·T(pivot)·R(rotationDeg)·S(scale)·T(-pivot)`，y向下、角度順時針。不置中、不fit、不夾住scale；負的scale為鏡射。
- 像素(i, j)的中心在(i+0.5, j+0.5)。1個logical px就是1個輸出px。
- 旋轉先對360取餘數；餘數為0、90、180、270（含負角度的對應值）時sin與cos取精確的0、1、-1，其餘用`sin_cos`。`affine_from_placement`改用同一個函式。
- 每張Picture以自己surface的大小光柵化，超出的部分裁掉；再放到父畫布，超出父畫布的部分再裁掉。巢狀的非等比縮放加旋轉因此保留shear，不需要分解矩陣。
- 由取樣值算出的矩陣或§4、§5的係數有任何非有限值時，`plan`回numericRepresentability並標明節點。來源在這一格全透明時只檢查矩陣：係數與來源大小有關，而那張圖此時沒有畫出來。
- 放置後的寬（來源寬×|scaleX|）或高（來源高×|scaleY|）小於1/65536 px時視為空覆蓋，略去該層；scale為0包含在內。此時最大的覆蓋率乘上最陡的sRGB斜率也不到0.06個8-bit級距。

## 4. 邊緣覆蓋率

矩形與放置後的Picture使用同一個公式。令l、r、t、b為像素中心到來源左、右、上、下邊的有號距離，單位是輸出px，在內側為正：

```text
overlap(p, q) = clamp(min(0.5, p) + min(0.5, q), 0, 1)
coverage      = overlap(l, r) × overlap(t, b)
```

- 邊與軸平行時，這就是該像素被覆蓋的精確面積；寬度不到1 px的細線也正確。旋轉後的邊是一條垂直於邊、寬1 px的斜坡，這是近似。
- 距離的算式：令(dx, dy)為像素中心減position再減pivot，`l = |scaleX|·pivotX + sign(scaleX)·(dx·cos + dy·sin)`，`r = |scaleX|·(來源寬 - pivotX) - sign(scaleX)·(dx·cos + dy·sin)`；r不得由來源寬減l算出，scale極大時會失去位置。t與b同理，用scaleY與`(dy·cos - dx·sin)`。不經過除法，scale極大時仍有限。
- l、r、t、b與§5的來源座標都寫成像素中心座標的一次式`k0 + kx·x + ky·y`。係數全部在CPU以f64算完並合併，最後才轉成f32交給shader；不得把position與pivot各自轉成f32後在shader相減，那會讓整數搬移不再逐像素相同。只有l、r、t、b的k0夾在±2^20，不影響覆蓋率。
- 這一層的premultiplied顏色與alpha一起乘coverage與opacity。coverage不大於0時shader直接輸出0，不取樣。

已知限制：兩片圖形共用一條落在像素中間的邊時，接縫會透出一點底色，這是逐層覆蓋率合成的固有現象。寫入`shape.rectangle`與`picture.place`的說明：共用的邊放在整數px。

## 5. 取樣

Fill沒有取樣。放置Picture時，對每個輸出像素，沿**來源**的兩軸分別計算：

1. 像素中心換到來源座標：`sx = l / |scaleX|`、`sy = t / |scaleY|`（係數依§4的規則在CPU算）。
2. 每軸取寬`w = max(1, 1/|scale|)`的區間[s - w/2, s + w/2]，再裁到來源範圍，得[lo, hi]。
3. 每個來源像素的權重是它與[lo, hi]重疊的長度除以(hi - lo)。hi不大於lo時取最外圈的像素，權重1。
4. 某軸的`min(w, 來源邊長W)`大於128時，先把來源畫到一張暫存畫布：該軸變成`M = floor(128·W / min(w, W))`格，每格寬W/M（可為小數），值為它蓋到的來源像素的面積平均；另一軸若不超過128就維持原大小。再對暫存畫布依步驟2、3取樣，座標與w都乘M/W。這一步沿用同一支shader：每格就是一個`w = W/M`、完全覆蓋的輸出像素。每格最多蓋128 px；來源邊長超過16,384而一次縮不到時重複這一步（模組的surface上限是4096，用不到）。
5. 結果是兩軸權重相乘後，對premultiplied working值的加權和。先加總每一列再加總各列，以免f32累加大量小數時失準。邊緣是否可見只由§4決定。

性質：不縮放且移動整數px時逐像素相同；旋轉90度的倍數與鏡射，只要像素中心對到像素中心也相同；縮小到1/k（k為整數，對齊像素格）時為k×k平均；放大時為雙線性，畫面會變軟。結果隨縮放與位置連續變化，縮放動畫不會在某個倍率突然變亮或變糊，縮到幾px的圖移動時亮度也不會閃動。

兩段式的理由：不分段時，縮到一兩px的大圖會讓單一像素讀上百萬次，這種工作無法平行，2026-12-23實測在M5 Pro上會使GPU當機。改成少取幾個點則會讓總亮度隨位置閃動。分段後每個像素每軸最多讀129個，兩軸16,641次；總亮度與精確面積相差0.04%以內，單一像素在每軸最多差1/256（約3.9e-3，最壞是黑白相間的細條紋；固定2,205例實算最大3.6e-3，獨立驗收的反例為3.906e-3）。只有縮小超過128倍時才分段，這時整張圖在該方向最多剩32 px。

以`textureLoad`讀像素、在shader中用f32計算，不用硬體的線性取樣器：硬體取樣器的小數位只保證到1/256，暗部會差到數個8-bit級距，而且各顯示卡不同。

## 6. 色彩與輸出

- Working格式為linear、premultiplied、`Rgba16Float`。device不能對此格式繪製並混合時，回unsupported；不退到8-bit格式。
- Fill的顏色在CPU以f64由sRGB解碼一次、乘alpha一次。之後各層都不再轉換。
- `Rendered`含大小與f32的working像素（由16-bit讀回）。最後編碼是`concat-core::picture`的純函式：
  - alpha：`round(alpha × 255)`。
  - alpha的byte為0時RGB為0。原本CPU參考只在working alpha<=0時歸零，會留下「alpha為0但RGB不為0」的像素，一併改用此函式。
  - 其餘：RGB除以alpha、夾在0到1、以分段sRGB編碼、`round(×255)`。
- sRGB曲線用分段公式（0.04045／0.0031308），不是既有合成器的2.4次方。兩者不混用。
- 轉換函式只留一份，放在`concat-core::picture`，`visual_runtime`改為使用它。

## 7. 資源與錯誤

繪製順序、配置與工作量由`concat-core`的一個純函式事先算出，renderer照著執行。

**順序**：從output開始。畫一張Picture時，對每一層依序：來源還沒畫就先畫來源；自己還沒有畫布就配置；疊上這一層；來源的剩餘使用次數減1，為0就釋放。不得先畫完全部來源再開始疊。使用次數只計output可到達的圖，同一張圖每出現一層計一次。

**記憶體**：每px 8 bytes，checked運算。GPU在一次送出（submission）完成前不會真正收回texture，因此：

- 釋放的texture先留著，同一次送出之內可給同尺寸的Picture重用；重用前清成透明。
- 需要配置而總量會超過上限時，先送出目前的工作並等待完成，丟掉留著的texture，再配置。仍超過就拒絕。這些送出點在純函式中就決定，拒絕發生在配置任何資源之前。
- 總量含讀回用的buffer，當成最後一次配置；output在讀回後才釋放。每層96 bytes的參數buffer不計入，只檢查device上限。不含讀回後的CPU像素（每px 16 bytes），由任務2.4計入。
- 分段縮小的暫存畫布與其他畫布同樣計入，用完立即釋放；配置在來源畫好之後、自己的畫布之前。
- 本片不跨影格重用texture，留給任務2.4。

**工作量**：每一層計`外接矩形像素數 + 覆蓋像素數 × 每px讀取數`。外接矩形裁到父畫布；覆蓋像素數取外接矩形像素數與`(min(來源寬·|scaleX|, d) + 3)·(min(來源高·|scaleY|, d) + 3)`的較小者，d為父畫布的對角線長；每軸讀取數為`ceil(w) + 1`，且不超過來源該邊的px數，兩軸相乘。Fill的讀取數為0。§5的分段縮小另計一層：暫存畫布的px數加上它的讀取數。整張plan的總和超過`render`參數給的上限時，在配置前拒絕。單次送出累計超過2^28時也先送出，避免作業系統因單次工作太久而重置顯示卡。單獨一層的最壞情況約1.7e8（來源與畫布都是4096²、縮放略小於1），不會超過這個值。

**單一工作的長度**：顯示卡把畫面分成小塊（Apple為最多32×32 px），一個繪圖pass內落在同一小塊的所有讀取是一件不能中斷的工作，太久會被判定當機。只限制單一像素的讀取數不夠：4096²縮到32²時，每px只讀128²，但一小塊要讀約1,700萬次（實測單格13 ms）。因此：

- 一個pass內，對任一格的讀取數上界不得超過2^21。「格」指畫布上從(0, 0)起對齊的32×32 px區域。每一層的上界為`每px讀取數 × min(1024, 外接矩形像素數)`，同一pass內各層相加。
- 相加後會超過時，結束目前的pass，另開一個並保留已畫的內容。
- 單獨一層就超過時，把每一格分成邊長16或8的方塊（取不超過上限的最大者；每px最多129²，所以8一定夠），分別是4塊或16塊。第k個pass畫每一格的第k塊，所以一層最多16個pass，與外接矩形的大小無關。每塊以scissor限制在外接矩形內；沒有交集的不畫，整個pass都沒有交集時不開那個pass。方塊互不重疊，結果與不切時逐位元相同。
- 切過的一層，其最後一個pass的累計以該層的方塊計，後面的層可以接著用。
- 單次送出累計超過1,024個pass與上傳時，也先送出：wgpu的每個pass約用兩個Metal command buffer，未送出的達到4,096個時會直接回報device遺失。這會多出送出點，但不改變讀取總數與圖層順序。一層最多16個，所以沒有需要因此拒絕的情形。
- pass的界線與送出點都在`schedule`中決定，renderer照著執行。

2^21是由上述實測推估的保守值（約2 ms），不是已知的系統門檻；當機的確切原因未證實。

**上限的來源**：`render`的參數含最大bytes與最大讀取數，超過時的訊息含需要的與允許的數值。畫布邊長或讀回buffer超過device上限時同樣事先拒絕；整張透明的影格也檢查，否則模組會到有畫面那格才被拒絕。預設值、discovery與prepare階段的保守上界由任務2.4決定；2.4之前沒有對外入口會用到它。

**確認真的做完**：Metal會中止它認為當掉的工作，而wgpu回報的仍是完成（wgpu #9545，到31.0.1仍未修正）。每次送出都在最後寫一個編號，讀回來不符就視為device失敗。

**這個編號不足以證明畫面正確**（2026-12-23實測）：wgpu把每個pass放進各自的Metal command buffer，編號在另一個裡面，前面的pass被中止時編號仍會寫入，曾因此把錯誤的畫面當成功回傳。必須讀到每個command buffer的實際狀態，任一個失敗即為device失敗。wgpu 30沒有公開的方法，做法待Owner決定（design.md決定25）；完成之前，本節「整體失敗」的保證不成立，任務2.2不得視為完成。

**整體失敗**：沒有可用的device、驗證錯誤、記憶體不足、等待逾時（沿用`DEVICE_WAIT`）與device遺失都回錯誤，不回黑格、不回部分畫面。device發生任何錯誤之後，同一個renderer一律回錯誤，與既有合成器的做法相同；要繼續就另開一個。錯誤型別可區分：沒有device、不支援、超過上限、plan不合法、device失敗。

## 8. 驗證

單位測試（不需GPU）：plan的節點對應、共用Picture只出現一次、透明的傳遞、未支援節點的拒絕與順序、不合法的plan、繪製順序與送出點、最大bytes與讀取數、一次式係數、編碼函式。其中100張1920×1080的圖放進一個composite，texture用量不超過兩張。

GPU測試（沿用既有`gpu()`：沒有adapter時跳過並說明，`CONCAT_REQUIRE_GPU`時失敗）。期望值一律是算式或測試內另寫的f64參考，不是先前輸出的存檔。凡容差不為0的列，測試色須讓「錯開半個像素」「重複預乘」「左右或上下顛倒」都造成至少0.05的差；接近黑色的顏色在working值上差距太小，不能用來證明。某種錯誤在該列的畫面上本來就看不出來時可略過，測試的註解須說明原因：例如整張同色看不出位移，縮小百倍後來源的半個像素小於輸出的1/200 px。

| # | 情境 | 期望 | 容差 |
|---|---|---|---|
| 1 | 兩個重疊的不透明矩形成組，opacity .5 | 重疊與不重疊處working alpha皆.5，其餘0 | 1e-6 |
| 2 | Color(.5,.5,.5,1) | 128（16-bit儲存後得到127屬正常） | 8-bit 1級 |
| 3 | n/255的灰階256級，不透明 | 原值 | 0 |
| 4 | 半透明圖形經兩層composite | 與只經一層時相同（沒有重複預乘） | 0 |
| 5 | 四邊各落在不同小數位置（例如.25、.6）的矩形 | alpha等於覆蓋面積，RGB仍是原色（沒有黑邊） | 1e-3；8-bit 1級 |
| 6 | 100×100放在200×200的x=80與x=150 | 不縮放；後者只裁掉超出的部分 | 0 |
| 7 | 比自己surface大的矩形，再縮小放置 | 不超出子surface放置後的範圍 | 1e-3 |
| 8 | 每px不同色的圖：移動整數、90／180／270度、兩軸鏡射、pivot不在原點且帶小數 | 逐像素搬移 | 0 |
| 9 | 縮小1/2、1/4 | 2×2、4×4平均 | 1e-3 |
| 10 | 非等比縮放後再旋轉30度（巢狀shear）、任意角度、放大、縮小0.3 | 與f64參考相同 | 2e-3 |
| 11 | scale為0、1e-9、1e300、-1e300；position為1e39與-1e39 | 0、1e-9與兩個position不影響底圖；兩個極大值有限且與參考相同 | 1e-3 |
| 12 | 群組放在有底色的父畫布上 | 結果等於先算群組再疊上；換底色不改變群組本身的像素 | 2e-3 |
| 13 | 三層（Tile→Pair→第三層）、同一definition不同參數 | 每個位置是自己的顏色 | 1e-3 |
| 14 | timedCall未作用、window關閉、整張透明 | 全部為0 | 0 |
| 15 | 影格亂序、重複、換另一個模組再換回來；同尺寸texture在同一影格內重用 | 與單獨畫時逐位元相同 | 0 |
| 16 | 超過bytes、超過讀取數、超過邊長、不合法的plan | 對應的錯誤，且未配置任何資源 | — |
| 17 | 1 px白線，縮放在1、1/2、1/3的前後各1e-6 | 前後相差不超過容差 | 1e-3 |
| 18 | 帶透明邊的圖（100 px與3000×4096）縮到1 px與2 px，在0到1 px之間移動 | 總亮度不變 | 相對1% |
| 19 | 上限壓低到必須中途送出，含有分段縮小的影格 | 與不需中途送出時逐位元相同 | 0 |
| 20 | 4096 px的圖縮小略少於與略多於128倍、1000倍，只有一軸或兩軸超過128，含旋轉 | 與精確面積的f64參考相同 | 1e-2 |
| 21 | 任何合法的plan | 每個繪製步驟中，單一像素的讀取數不超過129²；每個pass對任一格的讀取數上界不超過2^21；每次送出不超過1,024個pass與上傳（檢查schedule，不需GPU） | — |
| 22 | 需要切塊或分成多個pass的影格：大幅縮小、旋轉、同一畫布上許多縮小的圖層 | 方塊剛好蓋滿外接矩形且不重疊、層的順序不變（檢查schedule）；與f64參考相同 | 同第10、20列 |
| 23 | 任一command buffer失敗 | 回device失敗，不回畫面 | — |

另以盲測的兩個模組從JSON文字經prepare、取樣到像素走完一次：抽驗的影格由測試依參數另算每個矩形的位置與透明度，逐像素比對，working容差2e-3、8-bit 1級。

量測並回報（不設門檻）：1920×1080下盲測模組A單格的plan、GPU與編碼時間，release build。

容差在working值上比較；標0者為逐位元相同。1e-3的來源：16-bit浮點在0.5到1之間的間距約4.9e-4，再加上座標以f32計算的誤差約5e-4 px；經過多次儲存的列放寬到2e-3，因為部分後端轉16-bit時朝零捨入。

## 9. 圖片（切片7B，`source.image`）

### 9.1 流程

```text
已授權讀取的發布紀錄 ─▶ 紀錄內凍結的bytes ─▶ 解碼（concat-host，CPU）─▶ RasterImage
                                                                        │
                       renderer上傳 ◀─ plan ◀─ Prepared（尺寸、像素）◀──┘
```

- Bytes只從`read_published`回傳的`PublishedRecord.resources`以blobDigest取得，授權在取得紀錄時已完成；拿到的是凍結的複本，發布時已驗證digest。未發布草稿的預覽由任務3.1決定。
- 解碼在`concat-host`，用`png`、`zune-jpeg`、`moxcms`，三者都已在`Cargo.lock`。不用既有的`Decoder::open`：它只收路徑、不回報色彩標記，也不拒絕殘缺的檔案。
- `RasterImage`在`concat-core::picture`：寬高，以及8-bit或16-bit的sRGB、alpha未預乘的RGBA像素。建立時檢查邊長不為0且像素數相符，之後不可變，以`Arc`共用。`Debug`只印寬高與位元深度。
- `Picture`的內容分為兩種：圖層（§2），或一張`Arc<RasterImage>`。後者的尺寸就是圖片尺寸，不讀其他Picture。其餘規則（取樣、分段縮小、釋放、重用、工作量、邊長上限）對兩種相同，不另設來源種類。
- `Prepared::new`多收一個函式參數：給它blobDigest與`colorInterpretation`，回傳`Arc<RasterImage>`或`VisualError`。
  - 只對輸出會用到的圖片呼叫，依occurrence順序；同一組（blobDigest、`colorInterpretation`）只問一次。錯誤以`VisualError::at`加上節點路徑，resourceLimit依既有慣例不帶路徑。
  - 放在`Prepared::new`所有既有檢查之後，因為解碼最貴。
  - 同一blobDigest只保留一份像素：兩種解讀都接受時，像素相同。
- `ResolvedImage`增加`blob_digest`。取得尺寸後，把尺寸寫回套在原生圖片上的遮罩，再做node-wire-v1.md §5.3的尺寸與`feather`檢查；只查輸出會用到的遮罩。
- `check_drawable`改為接受`source.image`。`plan`中同一張圖只有一個Picture，不論用了幾次。原生圖片不能是definition output（M1既有規則），所以輸出一定有自己的畫布。

### 9.2 格式

以檔頭的bytes判斷，不看名稱。

| 情形 | 錯誤碼 |
|---|---|
| 不是PNG或JPEG；或屬於下面「不支援」的項目 | unsupportedCapability，訊息說明偵測到什麼、支援什麼 |
| 損壞或不完整 | invalidValue |
| 邊長超過`maxSurfaceDimension`（4096） | resourceLimit，名稱`surfaceDimension`，加進`Limits::named` |
| 解碼後像素的總bytes超過呼叫端給的上限 | resourceLimit，名稱`decodedImageBytes` |

最後兩項都在配置像素之前檢查。第四項是必要的：純色的大圖壓縮後極小，只限制檔案大小擋不住。上限的數值由任務2.4決定，本片由呼叫端傳入。

**PNG**

- 解碼前先自行走一遍區段，只讀長度、類型與內容，記下cICP、iCCP、sRGB、gAMA、cHRM、eXIf、acTL是否存在與原始bytes。必須以IEND結束；之後多出的bytes略過。未知的關鍵區段為損壞。
- 接受所有色彩型別與1到16 bit、調色盤、tRNS、交錯。不支援：動畫（有acTL）、eXIf方向存在且不是1。
- 解碼用`Decoder::new_with_options`，設`set_skip_ancillary_crc_failures(false)`與`set_ignore_text_chunk(true)`；轉換用`EXPAND`，不用`STRIP_16`。讀完像素後必須呼叫`finish()`。

**JPEG**

- 解碼前先自行走一遍標記，從SOI到第一張圖的EOI；找不到EOI為損壞。只把這段bytes交給strict模式的`zune-jpeg`，之後的略過（手機照片常附其他資料）。
- 以SOF判定：接受SOF0、SOF1、SOF2，精度8 bit，分量數1或3。不支援：其他SOF、其他精度、4分量（CMYK與YCCK）。
- SOF0、SOF1有一個以上的SOS時不支援：`zune-jpeg` 0.5.15對這種檔案回報成功，但顏色全錯（獨立審查實測平均差122級）。升級該套件時重測。
- 必須用strict模式：非strict會把截斷的檔案補滿後回報成功。
- JPEG沒有校驗碼。資料中段缺漏而後面標記完整的檔案，不保證查得出；這是格式的限制，不宣稱能擋下。

### 9.3 色彩標記

每個檔案判定為「sRGB」「沒有標記」「其他」三者之一，取表中第一個存在的項目。**是否存在以§9.2自行走訪的結果為準**：套件會把壞掉的標記當成不存在，照它的回傳判斷會放行。

| 順序 | PNG | JPEG |
|---|---|---|
| 1 | cICP：內容恰為(1, 13, 0, 1)是sRGB，否則為其他 | ICC，見下；分段缺少、重複或數目不符為其他 |
| 2 | iCCP，見下；解壓失敗為其他 | EXIF ColorSpace：1為sRGB，其餘值為其他 |
| 3 | sRGB：sRGB | — |
| 4 | 只有gAMA或cHRM：與規定值（45455；31270、32900、64000、33000、30000、60000、15000、6000）各相差不超過100，視為沒有標記，否則為其他 | — |

- ICC視為sRGB的條件：色彩空間為RGB；沒有perceptual、colorimetric、saturation任一A2B表；有三條曲線；三個原色的XYZ各分量與sRGB相差不超過0.002；三條曲線以`make_linear_evaluator()`在i/255取值，再以sRGB編碼後相差不超過1/255，任何非有限值即不符。其餘皆為其他，包括無法解析與灰階描述檔。不比對名稱。
- ICC超過64 KiB或標籤重複時不交給`moxcms`，直接為其他：重複標籤的24 KB檔案實測要解析1.58秒。iCCP解壓也以64 KiB為限。
- `metadata`只接受「sRGB」；`srgb`接受「sRGB」與「沒有標記」。「其他」兩者都拒絕。
- 拒絕時回unsupportedCapability，說明偵測到什麼，並說明把圖片轉成sRGB後重新匯入；「沒有標記」而用`metadata`時，說明可改用`srgb`。描述檔名稱是檔案內容：控制字元先換成空格，再縮短到128 bytes。

門檻的依據（實測）：sRGB描述檔的原色差0.0002、曲線最多差0.4級；ITU-709與「gamma 2.2配sRGB原色」的原色相同，靠曲線差15.8與8.5級擋下；Display P3的原色差0.093。

### 9.4 EXIF與方向

- JPEG取第一個以`Exif\0\0`開頭的APP1，PNG取eXIf，依其位元組序讀取。方向0x0112只看IFD0；ColorSpace 0xA001在0x8769指向的IFD。所有位移都要檢查範圍，無法解析時視為沒有EXIF。
- JPEG方向2到8照標準轉正，寬高為轉正後的值；沒有、1或超出範圍時不轉。因此作者看到的寬高與一般看圖程式相同。

### 9.5 轉換與上傳

- 每個RGB分量除以255或65535，以§6的函式轉為linear，再乘alpha。灰階展開為RGB；JPEG的alpha為1。轉換是`concat-core`的純函式，輸出f32；`concat-render`用`half`轉成16-bit。可以用查表，結果須與函式逐位元相同。
- 上傳用自己建立的buffer加`encoder.copy_buffer_to_texture`，與繪圖在同一個encoder內依序執行。**不得用`queue.write_texture`**：它一律排在該次送出的所有繪圖之前，而§7允許同一次送出內重用畫布，會蓋掉還要讀的內容。
- 圖片的畫布與其他畫布同屬一個池，texture用途增加COPY_DST。上傳用的buffer以`row_bytes(寬) × 高`計入§7的總量，到下一次送出完成前都占用，並檢查`max_buffer_size`。
- 第一次用到時上傳，最後一次用到後釋放；同一張圖在一次render中只上傳一次。跨影格重用與CPU像素的計帳由任務2.4處理，本片每次render都重新上傳。

### 9.6 驗證

分兩步實作。**7B-1**：`RasterImage`、`Picture`的新內容、`Prepared`、`plan`、上傳，測試直接給像素，不需要解碼。**7B-2**：`concat-host`的解碼與完整流程。

| 步 | 情境 | 期望 |
|---|---|---|
| 1 | 8-bit與16-bit、含透明度的圖以原尺寸放在整數位置 | 逐像素等於轉換後的16-bit值 |
| 1 | 透明像素藏有顏色，放大並移動半個像素 | 邊緣沒有那個顏色 |
| 1 | 旋轉、鏡射、縮小超過128倍的圖 | 與§8的f64參考相差在同一容差內 |
| 1 | 同一張圖用在多層；不同圖大小相同而重用同一塊畫布，且在同一次送出內 | 只上傳一次；畫面正確，不互相覆蓋 |
| 1 | bytes上限剛好與少1；`max_buffer_size`不足；邊長超過裝置上限 | 剛好時成功，其餘在配置前拒絕 |
| 1 | 函式的呼叫次數、順序、只問用到的；函式回錯誤；其他檢查先失敗 | 如§9.1；其他檢查失敗時不呼叫 |
| 1 | 圖片套在遮罩裡而`feather`超過短邊 | prepare拒絕（遮罩本身仍屬7E） |
| 2 | PNG每種色彩型別與位元深度，含調色盤、tRNS、交錯 | 每個像素等於由輸入值直接算出的值 |
| 2 | 漸層與四角不同色的JPEG：灰階、4:4:4、4:2:2、4:2:0、4:4:0，baseline與progressive，含奇數邊長 | 與獨立解碼器的結果相差不超過4級 |
| 2 | 8種EXIF方向 × 兩種位元組序 | 四角位置與寬高正確 |
| 2 | §9.3每一列各三種結果 × 兩種`colorInterpretation`；壞iCCP加sRGB區段；ICC分段數不符；標籤重複的ICC | 如規則；壞標記不得落到下一項；訊息指出原因與做法 |
| 2 | 多段掃描的baseline、檔尾少1到10 bytes、缺EOI的baseline與progressive、PNG各區段的CRC錯、動畫、4分量、12-bit | 依§9.2的錯誤碼拒絕 |
| 2 | Adobe標記為RGB且分量編號為1、2、3 | 接受，顏色正確 |
| 2 | 檔頭宣告65535×65535而資料很小；解碼總bytes上限剛好與少1 | 配置像素前拒絕；剛好時成功 |
| 2 | 沒有讀取權的呼叫者 | 解碼前即拒絕 |
| 2 | 從匯入、發布、讀取到像素的完整流程 | 像素正確 |

測試檔由測試自行編碼，或為自製的小檔並附產生方式；不用網路素材。
