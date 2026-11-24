## Context

依contract-v1及reviewed/M0、M1；不把planned介面當已實作。M1初始node-v1的constraints、call-qualified surfaces、atomic draft construction及redistribution權限不可改名。

已讀來源：render plan Geometry::of會contain-fit/置中/clamp；gpu.rs使用premultiplied working storage與最終straight-alpha resolve；host titles提供文字/shape raster但字體按path載入；export flatten/preview有missing-source或decode失敗容忍。這些接縫可重用，但不直接作strict module runtime。

## Goals / Non-Goals

Goal：generic Tile→Pair→第三層真正可出圖、不同bindings不串畫面，提供有界standalone pixel artifacts。Non-goals：M3 Project writer或timeline instance、M4字形動作、M5executor、cutout分析、任意code、HDR或新時間政策。

## Decisions

### 保留結構的IR與registry

Canonical graph→strict runtime readiness→resolved Picture IR/source map→isolated passes→output resolve。原M1七種node-v1不改schema，只註冊evaluation實作；新增可信entries為basic text/image/video、Curve/Stagger/VisibilityWindow、bounded Repeat、Picture opacity、composition-surface shape-mask及唯一首期effect wrapper（concat.motion-blur）。不允許任意effect/shader id；無支援實作整體拒絕。

每個IR node保留definition/node/port、call path（repeat含index）、有效binding與resource來源。M1qualified identity在一次root invocation中解析；不同root invocation的provenance分開，pixel cache使用全部語意context，不只definitionDigest。Source map是創作來源定位，不是sourceTime換算。

新增node的完整version-1 signatures、constraints、range推導、Repeat body/index/order、Curve插值與duplicate-key規則、leaf參數及coverage，固定於本change的runtime-profile-v1.md。新Curve逐sample輸出M1既有Scalar(U)而非隱式Signal cast，只有值域符合target才可接既有shape.rectangle等binding；static-required欄位在runtime profile拒絕動態來源。新descriptor不改M1舊node-v1，未知node/version不執行。

### Isolated Picture、幾何與色彩

每個Picture先在固定透明composition-surface求值/裁切。OrderedComposite source-over依array順序合成；group opacity/mask/effect只作用於該合成結果一次，不讀parent backdrop或兄弟stack。

Placement嚴格沿contract矩陣順序與y-down/deg語意；新增explicit affine pixel-space geometry，不沿用Geometry::of的contain/clamp。child先裁切再placement，parent最後裁切。Nested非等比scale/rotation產生的shear不得分解丟失；後端不支援則拒絕。有限的零scale為空覆蓋，不除以零；非有限矩陣拒絕。Reflection保持明示矩陣語意。

首期profile為sdr-rgba-v1：輸出sRGB straight-alpha RGBA PNG，working surface為宣告的linear/premultiplied格式，leaf進入時只轉換一次；isolated pass保留working狀態，最後才unpremultiply/encode。Group opacity同乘premultiplied RGB與alpha。非此profile的HDR/色彩資料須拒絕，不偷偷tone-map。各leaf input transfer/primaries/alpha association、未標記資料的顯式interpretation與灰階/透明邊緣oracle依runtime-profile-v1.md；Color(.5)是sRGB encoding，不當linear .5。Exact output extent必須等於resolved root surface，1:1 logical-to-raster；不接受implicit root fit/stretch或未實作的reduced preview profile。Vetted effect若要求不同表示，使用明示且經透明邊緣oracle驗證的adapter，不重複gamma。

Analytical oracle：兩opaque rectangles的group opacity .5，重疊和非重疊覆蓋區working alpha皆.5，而非.75。CPU reference只作其能表達的幾何/alpha對照，不能宣稱CPU已執行所有GPU effects。

### 同一取樣context與strict資源

Standalone context指定root snapshot/output port、effective bindings/seed、rootStartFrame/rootFrameCount、rateNum/rateDen、sample index、output extent與profile。整數frame表示換成既有timelineTime/clipFraction，不改其儲存語意；上層若從秒數建context，必須驗明對齊而不暗中round。k範圍[0,rootFrameCount)，root end不取樣。既有GUI/API的時間格差異不因此宣稱已解。

Nested definition無獨立duration，共用root p=k/rootFrameCount。Stagger q=(p-index×delay)/span，Curve域外hold；VisibilityWindow半開，不隱含loop/隱藏。MediaSource建立明示root-span engine Clip，以Clip::source_time_at取得sourceTime；q不得介入。Media boundaries/source-in須符合output grid profile；初期Video只接受經驗證gap-free CFR且FPS與root相同，speed=1、hold=false、無reverse/speedCurve，按engine映射選對應source index。24fps→30fps、VFR、PTS gaps/duplicates在此profile拒絕，不用nearest/floor猜測；不改既有timeline decoder。不對齊或超出已授權固定source span也拒絕。

只由M1 verified immutable bytes/pins取得資源，font固定blob/face/variation；不重開locator、不依system family fallback。Exact字型缺字、variation不支援、missing effect/source、decode/device錯誤整體失敗；diagnostic placeholder是獨立標記的diagnosticOnly結果，不得交為exact。

### Prepared jobs、cache與資源admission

準備前先驗caller/workspace epoch與read/use/preview/artifact scope；server prepared handle綁canonical intent、root/bindings/context、registry/runtime/resource fingerprint，不信caller validated聲明。初始strict preflight驗全部將執行節點，不沿flatten/preview的容錯skip。

有限配置包含expanded graph、surface pixels/live bytes、decoder數與記憶體、CPU/GPU slots、cache bytes、prepared/jobs、artifact count/encoded bytes/TTL；checked arithmetic在配置前拒絕超額。依stage有界排程，不能持某資源等待另一無界資源。遵守現有GPU backend thread/queue ownership。

Cache identity含definition closure、qualified occurrence與有效bindings、root sampling context、seed、extent/profile/quality、資源/字體face與runtime/compiler版本。不同principal資料不提供可觀測的跨ACL命中；讀cache與交付仍重驗授權。In-flight pins與permits到實際decoder/thread/GPU fence結束才釋放；cancel/lost只先禁止交付並進draining，不能超賣。

### 真正的standalone artifact介面

沿generic薄index增加prepare、preview、render、operation/cancel、artifact-read。prepare回server handle及runtime readiness；preview只一個sample，render為有界連續PNG sequence＋manifest，不是legacy Project export或影片encoder承諾。兩者共用同resolved IR/sample adapter；M3才接timeline instances。

Preview在M2只實作exact profile，尺寸必須等於root surface；reduced/proxy/nearest profiles明列unavailable，不提供未定義的降級。Exact sequence不允許proxy/nearest/placeholder。同一exact context的pre-encoding結果須通過固定backend的宣告數值容差，不能用過寬容差掩蓋alpha/幀選取錯誤。

所有preview/sequence frames先寫private bounded staging。M2新增artifact commit-record（不是假設M1 definition publication已自動涵蓋）：在同workspace authority序列點重驗grant/cancel/task revoke/context，先預留metadata/receipt容量，再原子安裝artifact identity、完整manifest references、ACL與最小terminal outcome，讀者只經已commit record取資料。可恢復失敗在commit前不可見；commit後丟reply可由record/已預留ledger對帳。Cancel先接受不publish；commit先完成operation cancel回alreadyCommitted；後續task/read revoke可阻交付但不假裝已commit結果不存在。Restart換epoch，清理未提交staging，不宣稱跨crash exactly-once。

staging、committed、expired-but-not-deleted檔案的實際bytes/count都占quota，cleanup成功才釋放；TTL只撤可見性/讀權，不代表磁碟已回收。Cleanup backlog有限，失敗仍計帳且滿額拒新，不用取消風暴繞過容量。GPU/decoder permit與磁碟quota是不同資源。

artifact-read為受權分塊，不回host檔案路徑。M0/M1 canonical intent ledger-first、terminal identity、reserved same-channel control與outcome-read不變；artifact TTL後matching retry只回原最小結果（artifact可已expired），不暗中重render或恢復影像讀權。

## Implementation Contract

Discovery分structural-valid、runtime-available、request render-ready；所有limits與profile可查。資料面與control面有界，所有decode/IO離開UI。新API/schema/工具只追加，tools/list total<150000、entry<36000 bytes。Private diagnostics不含locator/credential/resource內容。

## 因果鏈

- flat child opacity會改overlap→isolated working surface→group alpha .5；若overlap .75或parent backdrop影響child effect即反證。
- contain-fit/不完整cache→explicit affine＋qualified binding context→不同call的尺寸/顏色不串圖；交換求值順序、反射/shear/clip案例反證。
- 分開取樣/字體fallback→同SampleContext＋engine map＋frozen faces→preview/exact同幀；source ID不同或換原path改變已準備像素即反證。
- cancel只改狀態→draining持permit與交付重驗→無資源超賣/晚交付；取消風暴在blocking decoder/GPU barrier下驗。

## Risks / Trade-offs

隔離surface峰值、alpha/color adapter、字體固定載入與GPU completion是高風險接縫。v1只支援明示profile/有限effect，是有意限制，不以近似換通過。No-module legacy路徑不改；不把CPU reference或artifact API存在當作渲染已正確。

## Migration Plan

M1 archive/介面drift後才apply；先IR/profile/adapters，再GPU與resource manager，最後實際artifact/MCP。既有timeline writer/export不換路徑。嚴格交接資料供M3使用，後繼不能改M1schema或M2profile而不升版/重審。
