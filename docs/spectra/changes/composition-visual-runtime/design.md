## Context

依contract-v3、A-short-main-wide-time實測後規劃範圍及reviewed/M0、M1；不把planned介面當已實作。M1初始node-v1的constraints、call-qualified surfaces、atomic draft construction及redistribution權限不可改名。

已讀來源：render plan Geometry::of會contain-fit/置中/clamp；gpu.rs使用premultiplied working storage與最終straight-alpha resolve；host titles提供文字/shape raster但字體按path載入；export flatten/preview有missing-source或decode失敗容忍。這些接縫可重用，但不直接作strict module runtime。

## Goals / Non-Goals

Goal：generic Tile→Pair→第三層真正可出圖、不同bindings不串畫面，提供有界standalone pixel artifacts。Non-goals：M3 Project writer或timeline instance、M4字形動作、M5executor、cutout分析、任意code、HDR或改非模組既有時間政策；包含新module clock/正向固定與曲線改速，不含reverse/freeze/音訊保音高。

## Decisions

### 新版寬時間與相容分界

本次交付目標改為sdr-rgba-module-time-v3，規範見short-main-wide-time-v1.md。下文及runtime-profile-v2/temporal-wire-v1保留其歷史版本語意，不能用outer envelope重解舊record；共同非時間規則繼續適用。新wire2、Time128 fields、mixed Ref矩陣、新rateRational/curveWideF64/durationScale128/linkedTransportV2、wide core trace、sample與downstream adapter bounds依新supplement；舊time-bearing node不得默默接受新fields。

選core-owned wide execution而非storage-only：所有操作checked、數值/資源超界明確fail，不保證任何可存值都可render。New constant的explicit rational duration可保持原始frame fraction；wide curve仍是明示另版F64積分/derived duration，不假稱兩者相同。舊普通Rational/Clip API與source_map不改。

新module-main envelope以checked wide arithmetic和明示exact1/60 floor限定在parent內；零endpoint request可floor展開，但parent duration/underlying reversible span須正。舊legacy-main floor/eligibility保持，new feature ordinary clips之持久與export交M3。Legacy/typed endpoint provenance、codec source、curve conversion、PTSvstimebase與video/audio local終點均有版本/範圍檢查，不用近似兜底。

Parent已實跑並核對兩輪candidate spike及2332 envelope/139920 membership probe；最後8個all-i64-input案例persistent結果仍超界，證明僅寬中間值不足。這不是Time128 codec/core已實作證據；完整vectors與真render/audio/mux仍是gates。前一版審查結論只適用其已保存快照。

### 保留結構的IR與registry

Canonical graph→strict runtime readiness→resolved Picture IR/source map→isolated passes→output resolve。原M1七種node-v1不改schema，只註冊evaluation實作；新增可信entries為basic text/image/video、Curve/Stagger/VisibilityWindow、bounded Repeat、Picture opacity、composition-surface shape-mask及唯一首期effect wrapper（concat.motion-blur）。不允許任意effect/shader id；無支援實作整體拒絕。

每個IR node保留definition/node/port、call path（repeat含index）、有效binding與resource來源。M1qualified identity在一次root invocation中解析；不同root invocation的provenance分開，pixel cache使用全部語意context，不只definitionDigest。Source map是創作來源定位，不是sourceTime換算。

新增node的完整version-1 signatures、constraints、range推導、Repeat body/index/order、Curve插值與duplicate-key規則、leaf參數及coverage，固定於本change的runtime-profile-v2.md；非時間條款明列引用v1的範圍，舊時間預設不隱式升版。新Curve逐sample輸出M1既有Scalar(U)而非隱式Signal cast，只有值域符合target才可接既有shape.rectangle等binding；static-required欄位在runtime profile拒絕動態來源。新descriptor不改M1舊node-v1，未知node/version不執行。

### Isolated Picture、幾何與色彩

每個Picture先在固定透明composition-surface求值/裁切。OrderedComposite source-over依array順序合成；group opacity/mask/effect只作用於該合成結果一次，不讀parent backdrop或兄弟stack。

Placement嚴格沿contract矩陣順序與y-down/deg語意；新增explicit affine pixel-space geometry，不沿用Geometry::of的contain/clamp。child先裁切再placement，parent最後裁切。Nested非等比scale/rotation產生的shear不得分解丟失；後端不支援則拒絕。有限的零scale為空覆蓋，不除以零；非有限矩陣拒絕。Reflection保持明示矩陣語意。

歷史v2的色彩契約（v3沿用相同非時間規則；本輪執行target為v3）：輸出sRGB straight-alpha RGBA PNG，working surface為宣告的linear/premultiplied格式，leaf進入時只轉換一次；isolated pass保留working狀態，最後才unpremultiply/encode。Group opacity同乘premultiplied RGB與alpha。非此profile的HDR/色彩資料須拒絕，不偷偷tone-map。各leaf input transfer/primaries/alpha association、未標記資料的顯式interpretation與灰階/透明邊緣oracle依runtime-profile-v2.md引用的空間/色彩條款；Color(.5)是sRGB encoding，不當linear .5。Exact output extent必須等於resolved root surface，1:1 logical-to-raster；不接受implicit root fit/stretch或未實作的reduced preview profile。Vetted effect若要求不同表示，使用明示且經透明邊緣oracle驗證的adapter，不重複gamma。

Analytical oracle：兩opaque rectangles的group opacity .5，重疊和非重疊覆蓋區working alpha皆.5，而非.75。CPU reference只作其能表達的幾何/alpha對照，不能宣稱CPU已執行所有GPU effects。

### 同一取樣context與strict資源

Standalone context指定root snapshot/output port、effective bindings/seed、canonical rational caller placement、moduleContentSpan/playbackMap、positive rational output rate/sample index、extent與profile。依runtime-profile-v2取半開區間中的rational output instants；不round canonical placement/duration，也不重新定義既有clipFraction。Module duration由content span及speed mean導出；影片、字卡、mask/motion同用resolved module clock。普通clip的GUI/API/export時間格差異不因此宣稱已解。

### 完整視覺模組改速與選幀

以L/mean求playback duration；core Hermite consumed/inverse組成finite正向clock，不normalize成mean1。Parent先child後、inverse反序；M1 call透明繼承，獨立clock用新timedCall。phase.module及新版Curve/Visibility defaults不覆寫舊v1意義。Playback speed/duration與content-span edit為不同intents。

以下leaf接線僅為historical v2：Leaf建立module-clock-domain engine Clip後呼叫source_time_at，再按versioned native PTS intervals選frame。允許mixed FPS、VFR與慢放repeat/drop，不是interpolation；來源timestamp ambiguity/coverage失敗拒絕。新增native-PTS decoder seam，不以既有ReaderPool nominal index/pacing slack證明exact。

以下floor/import與wire細則僅為historical v2 handoff；v3必改用short-main-wide-time-v1.md的雙policy與wide core trace。Historical M3 handoff為F_new=F_old∘H_inverse；H使用continuous before/after engine maps，先正規化來源coverage再inverse、TOUCH範圍單側導數延伸，最後對齊由適用endpoint策略及原floor算式得到的canonical start/duration envelope，legacy raw end另存provenance。保留linkage成員/最短長度與普通片段行為；floor/rounded bounds/TOUCH/source-span adjustment明示，不冒充未調整的footage時刻完全一致。不得只縮放duration或重warp內部keys。完整閉合record、caller-local/absolute平移、persisted duration/assertions、legacy-main/module-main endpoint策略與canonical placement+duration authority見temporal-wire-v1.md。該檔固定checked RN rational adapter、interval/derivative/inverse error acceptance、engine-trace near-terminal accommodation、terminal-duration evidence及backend selection；不能只用finite check或未指定tolerance。runtime-profile-v2.md為其概覽，numeric版本變更須明示migration。

只由M1 verified immutable bytes/pins取得資源，font固定blob/face/variation；不重開locator、不依system family fallback。Exact字型缺字、variation不支援、missing effect/source、decode/device錯誤整體失敗；diagnostic placeholder是獨立標記的diagnosticOnly結果，不得交為exact。

### Prepared jobs、cache與資源admission

準備前先驗caller/workspace epoch與read/use/preview/artifact scope；server prepared handle綁canonical intent、root/bindings/context、registry/runtime/resource fingerprint，不信caller validated聲明。初始strict preflight驗全部將執行節點，不沿flatten/preview的容錯skip。

有限配置包含expanded graph、surface pixels/live bytes、decoder數與記憶體、map records/depth/knots/inverse work、PTS scan/index bytes、discarded decode work/GOP/seek/reorder、slow-motion輸出sample數、CPU/GPU slots、cache bytes、prepared/jobs、artifact count/encoded bytes/TTL；checked arithmetic在配置前拒絕超額。依stage有界排程，不能持某資源等待另一無界資源。遵守現有GPU backend thread/queue ownership。

Cache identity含definition closure、qualified occurrence/clock path與有效bindings、content span/composed map、rational sample、PTS origin/index/terminal bound、selector/adapter、seed、extent/profile/quality、資源/字體face與runtime/compiler版本。Decoded-frame cache不同於composition pixels；同video frame不代表文字/mask相同。不同principal資料不提供可觀測的跨ACL命中；讀cache與交付仍重驗授權。In-flight pins與permits到實際decoder/thread/GPU fence結束才釋放；cancel/lost只先禁止交付並進draining，不能超賣。

### 真正的standalone artifact介面

沿generic薄index增加prepare、preview、render、operation/cancel、artifact-read。prepare回server handle及runtime readiness；preview只一個sample，render為有界連續PNG sequence＋manifest，不是legacy Project export或影片encoder承諾。兩者共用同resolved IR/sample adapter；M3才接timeline instances。

Preview在M2只實作exact profile，尺寸必須等於root surface；reduced/proxy/nearest profiles明列unavailable，不提供未定義的降級。Exact sequence不允許proxy/nearest/placeholder。同一exact context的pre-encoding結果須通過固定backend的宣告數值容差，不能用過寬容差掩蓋alpha/幀選取錯誤。

所有preview/sequence frames先寫private bounded staging。M2新增artifact commit-record（不是假設M1 definition publication已自動涵蓋）：在同workspace authority序列點重驗grant/cancel/task revoke/context，先預留metadata/receipt容量，再原子安裝artifact identity、完整manifest references、ACL與最小terminal outcome，讀者只經已commit record取資料。可恢復失敗在commit前不可見；commit後丟reply可由record/已預留ledger對帳。Cancel先接受不publish；commit先完成operation cancel回alreadyCommitted；後續task/read revoke可阻交付但不假裝已commit結果不存在。Restart換epoch，清理未提交staging，不宣稱跨crash exactly-once。

staging、committed、expired-but-not-deleted檔案的實際bytes/count都占quota，cleanup成功才釋放；TTL只撤可見性/讀權，不代表磁碟已回收。Cleanup backlog有限，失敗仍計帳且滿額拒新，不用取消風暴繞過容量。GPU/decoder permit與磁碟quota是不同資源。

artifact-read為受權分塊，不回host檔案路徑。M0/M1 canonical intent ledger-first、terminal identity、reserved same-channel control與outcome-read不變；artifact TTL後matching retry只回原最小結果（artifact可已expired），不暗中重render或恢復影像讀權。

### Apply 階段決定（2026-12-22）

依 user 同意與兩份唯讀稽核（1.2–1.6 共 188 條子句，稽核時 33 條已有實作與測試；報告在本機 `~/.local/state/concat-m2-logs/audit-2026-12-22/`）訂定。fresh critic 報告在同目錄的 `critic-2026-12-22/`。

| # | 決定 | 理由與落點 |
|---|---|---|
| 1 | 不實作歷史 pure-time-v1 evaluator | 目前沒有任何 v1 record；規格本就允許它獨立標為 unavailable。見 short-main-wide-time-v1.md §9.5 |
| 2 | M1 參數型別追加 `surfaceRef` | Repeat body 無法取得父 surface。見 families/modular-creation/amendments/A-20261222-surface-parameter.md |
| 3 | 任務 1.2 交付 Envelope2 的 wire 型別、編碼、結構驗證與三種 primitive 的完整重建；1.6 做 linkedTransportV2 | timedCall@2 的 package reopen 需要可序列化的 playbackMap |
| 4 | 任務 1.3 只用合成 presentation evidence 與等速 leaf；曲線 source trace 歸 1.6，真實媒體歸 2.1 | 三者相依方向不同，分開才能各自驗收 |
| 5 | 新節點加入 authoring registry（authorable、非 executable）；`modules::capabilities().evaluation` 維持 false，執行能力在任務 3.2 併入 discovery | 還不能渲染時不宣稱可執行 |
| 6 | `compound.call@1` 維持只收 literal 與 parameterRef；只有 timedCall@2、repeat@1 收 node output（surfaceRef 只有 repeat@1 可綁） | 不改 node-v1 語意 |
| 7 | image/video/font 以 `resourceId` 引用 definition 既有 resources，不新增 ResourceKind；bytes 的實際格式在任務 2.1 解碼時驗證 | 少一個核心 schema 變更 |
| 8 | 終點捨入在 clock 與曲線 leaf 用同一條 offset-domain 修正，不直接拒絕 | 曲線片段在常見幀率下會有落在真正終點的影格；只修一邊仍會失敗。見 short-main-wide-time-v1.md §9.2、§9.3 |
| 9 | 新節點的JSON欄位與canonical順序集中在 node-wire-v1.md，各切片實作前先補；Repeat不另設count上限，受 `maxExpandedOccurrences` 限制 | 格式發布後不能改，不由實作者各自決定；每次重複都算一個occurrence，另設上限沒有作用 |
| 10 | `scalar.curve@1`、`visibility.window@1`與`phase.root@1`一律回unsupportedCapability，不支援「@1明示接phase」的用法 | 從未發布過，沒有舊資料；@2明示接phase時語意相同，少一組重複路徑。見 node-wire-v1.md §5.1 |
| 11 | 遮罩柔邊與模糊角度沿用既有引擎公式，在schema說明實際意義，不改公式 | 柔邊實際寬度是`feather`的一半；模糊角度逆時針為正，和其他角度相反。改公式會和既有遮罩、特效不一致 |
| 12 | 曲線的bezier控制點只要求四個值在0到1，不再要求x1<=x2 | 四個值在0到1時曲線本來就單調；原限制會擋掉常用的緩入緩出，例如(0.65,0,0.35,1)。合併前列給user確認 |
| 13 | `phase.stagger`以精確有理數計算、最後只捨入一次 | binary64計算會讓元素早晚差一格；手選的3,745個邊界案例中有703個出錯，改後為0 |
| 14 | 影片的edit segment只能縮短可用範圍：終點切在一格中間時，可用範圍到segment終點為止；起點切在一格中間仍拒絕 | temporal-wire-v1.md §6 把「裁入frame中途」一律列為不支援，但MP4的segment長度常以1/1000秒記錄，終點幾乎都不會剛好落在格上，照字面會拒絕一般檔案。縮短不會用到沒有證據的畫面。見 sample-evaluation-v1.md §6 |
| 15 | Clock的inverse只提供閉區間求值與誤差界，不做取樣用的終點修正 | M2沒有以inverse取樣的用途；先做會沒有使用者可驗證。見 sample-evaluation-v1.md §8.6 |
| 16 | 自己發布的模組可直接引用，新模組的可讀對象不得更廣；別人的與未發布的拒絕 | Owner於2026-12-23選定；沒有這條，正式入口無法組合模組。見 dependency-rights-v1.md |
| 17 | 改「內容長度」（content span）的編輯操作由M3承接；M2只保證改速不會動到內容長度 | M2沒有任何改速或改內容長度的編輯操作，只有求值；M3已有對應要求「Deterministic content-span replacement」。規格「Content-span edits SHALL be separate intents」在M2由clock不改span的測試佐證，操作本身在M3驗證 |
| 18 | `discovery_json`分開列出`pureTimeV1Evaluator`與`pureTimeV3Evaluator`，兩者目前都是false；接到`module.discover`留在任務3.2（同決定5） | 規格要求歷史evaluator獨立標示為不可用；目前對外的discovery還沒有任何profile資訊，一併在3.2接上 |
| 19 | 第2組（畫面輸出）先做，1.5與1.6移到3.4之前完成；工作不取消。在1.6完成前，`leafTiming`為曲線的影片維持located unsupportedCapability | Owner於2026-12-23選定。渲染用不到連動改速，先看到實際畫面能早點發現設計問題；3.4要提供M3的接縫，所以3.4改為同時依賴1.6 |
| 20 | MCP `module_author`的inputSchema列出全部操作的全部參數，由操作定義產生；空間由縮短重複說明取得，140,000上限不變 | Owner於2026-12-23選定。只照schema送參數的用戶端原本送不出resolver、ops等9個參數 |
| 21 | 第2組先做2.2（矩形、組合、位置、透明度），再做2.1（圖片、文字、影片），最後2.3（遮罩、模糊） | 2.2不需要外部檔案，是其餘各片的基礎，也最早看到畫面；圖片與影片的色彩標記檢查隨之移到2.1。見 picture-output-v1.md §1 |
| 22 | 另寫一個小型GPU繪圖器，不改既有合成器；每張圖都是「固定大小的透明畫布加上依序的圖層」 | 既有合成器只能往底圖上疊，無法先算群組再套透明度，中間結果也只有8-bit。共用選擇顯示卡與開啟device的程式。見 picture-output-v1.md §2 |
| 23 | 邊緣用覆蓋面積；放置用雙線性，縮小時取來源區塊的加權平均；sRGB用分段公式 | 原規格沒有規定邊緣與取樣。原尺寸逐像素相同，縮小到整數分之一時是精確平均，結果隨縮放與位置連續變化，不會突然變亮或變糊。見 picture-output-v1.md §4–§6 |
| 24 | 圖片只收PNG與JPEG、只收sRGB、邊長最多4096；JPEG依EXIF自動轉正；能由檔案結構或校驗碼看出殘缺的一律拒絕 | 格式、色彩與邊長的範圍來自既有規格；方向與殘缺檔的處理原本留到2.1決定。影響：iPhone的Display P3照片、2400萬畫素照片、帶螢幕描述檔的截圖預期會被拒絕，要先轉換。JPEG沒有校驗碼，無法保證查出所有殘缺。見 picture-output-v1.md §9 |
| 25 | **待Owner決定**：讀到Metal每個command buffer的實際狀態 | 建議在`src/patches/`加入`wgpu-hal` 30.0.1的複本（約2.3 MB，沿用既有兩個修補套件的做法），只加「記下失敗次數」，不改變既有行為；畫面輸出與既有匯出都檢查它。不採上游PR #10875的整套做法（失敗即遺失device）：它尚未合併，且會改變App視窗在當機後的行為。見 picture-output-v1.md §7 |

**Supersedes**：決定 1 取代任務 1.4 原本的「historical pure-time-v1 evaluator conformance」向量組與任務 1.6 的「old hashes」驗證。這些工作是取消，不是完成；日後若出現 v1 record 再另案處理。決定 10 取代 runtime-profile-v2.md 中「@1 只有明示 phase wiring 可用」的部分；決定 12 取代 runtime-profile-v1.md scalar.curve 列的「x1<=x2」。兩份 profile 是歷史文件，不改原文。

### M0/M1 介面漂移登記

| # | 漂移 | 處置 |
|---|---|---|
| K01 | M2 假設有 image/video/Font ResourceRef；M1 只有 Blob 與 FontFace 描述 | 決定 7 |
| K02 | M1 設計提到 surface 變數代入，參數型別卻沒有 surface | 決定 2，任務 1.2 |
| K03 | `compound.call@1` 不收 node output | 決定 6 |
| K04 | package 文字上限 4 MiB、資源以 hex 存放，實際資源總量不到 2 MiB | 上限不變；影片走 publish，package fixture 用小檔；任務 3.2 的 discovery 說明 |
| K05 | JSON 讀回部分 F64 差 1 ULP，package 重開後 digest 改變 | 任務 1.2：workspace 的 serde_json 開 `float_roundtrip`，附迴歸測試 |
| K06 | `node_schema` 只列 kind/id/version，照它驗證會拒絕有效節點 | 任務 1.2：回傳逐 kind 的實際 schema |
| K07 | 未知 node kind 回 invalidDefinition，`UnknownNodeKind` 從未使用 | 任務 1.2 |
| K08 | discovery 只公布 20 項 limits 中的 8 項（登記當時是 18 項中的 6 項） | 任務 3.2 |
| K09 | M0 規格的 ledger key 含 authorityKind，程式沒有 | 任務 3.1 接 artifact ledger 前補上 |
| K10 | canonical digest 沒有 golden | 任務 1.2：golden 涵蓋七種 node-v1、舊參數型別與值、舊輸出型別 |
| K11 | 已 parked 的 M3 文件仍寫「M2-retime evaluator」與 v1 的 `legacyResult` 欄位 | M3 恢復時改為 wire2／M2-wide 與 linkedTransportV2 欄位；本 change 不改 M3 |
| K12 | JSON 只剩一種寫法：tag、`kind`、`unit` 等只收字串，物件不收 array；既有七個節點也因此變嚴 | 任務 1.2，見 node-wire-v1.md §5.5；canonical bytes 與 digest 不變 |
| K13 | definition 或其 closure 超過上限時，API 錯誤碼由 `busy` 改為 `invalid`；只有 workspace 容量才回 `busy` | 任務 1.2，見 node-wire-v1.md §5.5 |

## Implementation Contract

Discovery分structural-valid、runtime-available、request render-ready；所有limits與profile可查。資料面與control面有界，所有decode/IO離開UI。新API/schema/工具只追加，tools/list total<150000、entry<36000 bytes。Private diagnostics不含locator/credential/resource內容。

## 因果鏈

- flat child opacity會改overlap→isolated working surface→group alpha .5；若overlap .75或parent backdrop影響child effect即反證。
- contain-fit/不完整cache→explicit affine＋qualified binding context→不同call的尺寸/顏色不串圖；交換求值順序、反射/shear/clip案例反證。
- 分開取樣/字體fallback→同SampleContext＋engine map＋frozen faces→preview/exact同幀；source ID不同或換原path改變已準備像素即反證。
- cancel只改狀態→draining持permit與交付重驗→無資源超賣/晚交付；取消風暴在blocking decoder/GPU barrier下驗。

## Risks / Trade-offs

隔離surface峰值、alpha/color adapter、字體固定載入與GPU completion是高風險接縫。新版只支援明示正向maps/profile/有限effect，是有意限制，不以近似換通過。既無module亦無retained timing feature的legacy-only路徑不改；不把CPU reference或artifact API存在當作渲染已正確。

## Migration Plan

本輪先通過wide-time新版本契約review，保留舊hash並要求explicit migration/semantic diff；M3須完成retained timing與所有indirect writer/export責任後才能宣稱short-main全流程支援。不得拿spike的extra tags、暫代errors或test-only duplicate當正式介面。

本輪按三Plan→parent整合→freshcritic重審，舊reviewed/M2及hash保留不覆寫。M1 archive/介面drift後才apply；先IR/profile/adapters，再GPU與resource manager，最後實際artifact/MCP。既有timeline writer/export不換路徑。嚴格交接資料供M3使用，後繼不能改M1schema或M2profile而不升版/重審。
