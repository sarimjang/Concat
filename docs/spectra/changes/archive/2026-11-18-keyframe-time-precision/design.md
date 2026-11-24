## Context

固定比例 KEY_EPSILON 同時用於 Clip、AppliedFilter 與 GUI。Clip 有 duration 但沒有 FPS，AppliedFilter 兩者皆無；commands 持有 timeline，GUI 可直接讀 video.rate() 的 f64。Doc tidy 的 sort_keys 不依距離去重，但 Editor::upgrade_links 將舊遮罩的 key 逐一 set_key，會意外套用互動合併門檻。

## Goals / Non-Goals

In scope：ClipKey／ParamKey 的半幀識別，所有編輯／查詢／rewindow／GUI對應，以及密集 key 讀寫保護。
Out of scope：proposal 所列內容；不改 core interpolation、SpeedPoint epsilon、儲存格式或引入新的剪裁端點去重規則。

## Decisions

### 顯式 KeyTolerance 與唯一比較規則

新增 Copy 型別 KeyTolerance，私有 clipFraction epsilon，沒有 Default。建構以 duration_seconds 與 fps f64 計算 (0.5/fps)/duration，分數上限1。非有限／非正輸入，或結果非有限時採 exact-only（epsilon0），不猜30fps，不以無限門檻合併整段。提供明確 exact-only 用途給匯入，不讓呼叫端自行硬編碼0.002。

同property／同parameter且 abs(at-requested)<=epsilon 可匹配；選最近一個，距離完全相等時較早at，再原索引優先。set/clear只處理一個；neighbour排除整個inclusive band。使用 f64 的 timeline.video.rate()，不透過 GUI frame_rate() 的 f32 或整數round。

### 先擴充再搬移呼叫端

先增加帶 KeyTolerance 的contextual variants，舊簽名暫時用舊值轉接，保持各階段可編譯。依序搬commands/model、讀檔、GUI，再刪除舊常數與無context轉接。中途不能宣稱使用者功能已完成；完成後搜尋所有 KEY_EPSILON／0.002 key判斷確認不再使用舊門檻。

### 正確時長與不變的儲存

commands在mutable borrow前擷取timelineFPS；效果key先取所屬clip duration再借effect。rewindow依傳入old duration計epsilon，不能因clip.duration已改成新值而錯用。absorb合併時用目的片段的新duration。裁剪近邊界key與合成edge key依目前rewindow順序產生並排序，容許既有相同端點，不新增勝者／去重政策。

Doc讀寫仍filter/clamp/sort、不距離合併；legacy遮罩升級沿用既有參數轉換，直接附加轉換後key再sort，不經互動set_key。保留合法key數量、at與ease，以及按原轉換規則得到的value。舊文件版本不變，也不承諾找回歷史上已被覆蓋的key。

### GUI 與命令使用同一身份

將context傳入key_commands、write_keyable、adjust_rows、clip_commands、effect rows及stage/chains/inspector呼叫。key差異計算採一對一匹配，exact at先匹配，再依同一最近規則，避免兩個新key同時被視為對應同一舊key；測試重播產生的command batch後得到目標keys。合法舊文件可能含半幀內的多個key，現有互動指令未必能重建任意移動後的密集組合；產生batch後必須先在暫存副本重播核對，若不能得到目標keys，整批拒絕並顯示原因，不能偷偷合併或先套用部分指令。不增加通用整片段覆寫來繞過檢查。

繪圖可以用f32，但選取既有key、ease、移動與刪除應由row/index/id對應回原始f64位置；不得拿畫面round後的mark.at當唯一身份。ruler aggregation/dedup、前後步進與drag都套同一半幀context；不同property的同時間聚合不改它們各自資料。

### GUI 導航時間保留到 f64

實機在10000秒/30fps片段，從5000秒跳下一幀，GUI時間碼仍是01:23:20:00，Scale讀199而非200。原始key handle雖保留f64，後續seek/Studio.playhead/place_in/preview_time仍縮成f32；另外時間碼NumberField會將frame count先除成f32秒再乘回去。這是已完成2.1之後發現的補償工作，不回寫其完成歷史。

權威Studio.playhead改f64，新增或調整精確seek/preview getter，來源時間原本f64亦不先縮小；f32只留在Slint繪圖座標與指標輸入的邊界。明確key導航與屬性評估、FrameSpec時間不能經f32。所有播放時鐘賦值保留f64；普通tick不因此新增preview結構generation。其他編輯若使用播放頭時間，直接取權威f64，不為消除編譯錯誤再縮回f32。

時間碼需真正接到畫面：不可只新增Rust formatter而讓Slint沿用失真的seconds round-trip。由Rust提供精確格式化字串或frame count，保持既有non-drop-frame表示（以實際rate計frames，名義整數rate切欄位）；輸入/一幀步進也在Rust以f64處理。可增加窄用途時間碼元件/內部callback，不改通用NumberField其他用途或公開RPC。f64乘法接近整數的ULP級誤差可在格式化邊界修正，不能用可見時間偏移或next_up偏移實際播放頭。

## Implementation Contract

1. 10000秒、30fps：epsilon=1/600000 clipFraction；於0.5及0.5+1/300000的同property keys保持兩個。24/30/60及30000/1001都測試一幀間距、半幀內替換、inclusive邊界及帶明確正差的邊界外，clip/effect結果一致。tie用可精確表示的0.25/0.75查0.5，1fps/2秒片段回較早key。
2. invalid fps/duration（0、負數、NaN、Infinity）只精確匹配；非有限request仍沿用既有指令拒絕。小於半幀的短clip採最多1的fraction band，不改MIN_CLIP_DURATION。set/clear/nearest/neighbours各有測試。
3. command從active timeline取得FPS，含framing write_at及所有key variant；wire schema與at/value名稱不變。undo/redo與applied/noop保持既有規則。SpeedPoint、速度曲線at的儲存/epsilon不改。
4. current文件及legacy mask fixture保存/重開不壓掉密集有效key；精確比對at/value/ease與數量。rewindow、split、freeze、merge、chapter-overlay裁尾及effect keys涵蓋old/new duration；同端點順序保持原演算法。
5. GUI/API相同選取/替換/刪除，f32顯示座標碰撞時仍可透過原始f64身份操作指定key；keyboard stepping、ease、key-diff replay與多選moves有回歸，不以只測預設struct代替接線。
6. 最後移除舊constant與compat wrappers，所有相關Rust呼叫都編譯；schema快照無不必要擴張。實際headless引擎建立10000秒文字clip與效果keys，核對一幀相鄰key保存、清除指定key、undo與save/reopen，不需長時間輸出或真實素材。
7. cargo從src、scratch HOME、既有CARGO_HOME、nice19、offline/locked、j4；unit先RED再GREEN，workspace可允許loopback；no download、no commit/push。隔離GUI檢查長片marker/keyframe區分及dense key選取；無法驗證則明記限制。

8. 補償案例：10000秒/30fps，Scale at0.5=1、at(0.5+1/300000)=2；NextKey後權威時間與FrameSpec皆為原始f64目標，GUI顯示01:23:20:01與Scale200，PreviousKey還原01:23:20:00與Scale100。測試必須經實際導航/格式化/預覽取值的共用函式，不能只重測handle bits。加29.97fps non-drop、輸入一幀、普通scrub/播放/來源/marker回歸，保存key at完全不變。

## Risks / Trade-offs

- f64/浮點邊界 → 用精確輸入與稍內/稍外案例分別測，不任意加可見的安全padding。
- 有幀率變更的timeline → 之後互動使用新FPS；不重寫已有key或調整其at。
- 新半幀容差在極短clip上可能比舊比例大 → 這是時間門檻的既定語意，不用隱藏floor保留舊比例。
- 讀檔升級既有資料 → 直接保留轉換後key，與互動nearest matching分開。

## Open Questions

無新產品決策。D-4已定clipFraction儲存及半幀；重疊端點不另訂去重優先序，保留既有行為。
