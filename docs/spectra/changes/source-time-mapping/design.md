## Context

- 現況只有「時間軸 → 素材」：`concat_core::Clip::source_time_at`（`concat-core/src/timeline.rs`）。
  - 曲線變速時用 `SpeedCurve::consumed`（`concat-core/src/retime.rs`），曲線的份額以 `Rational::approximate` 取整到微秒。
  - 常速時是精確的 Rational 算式。
- 「素材 → 時間軸」不存在。
  - BOUNDARIES a2.1 規定由本 change 唯一定義，名稱是 `mapSourceTime(mediaId, sourceTime) → [timelineTime…]`。
  - DD-4 定了多處命中與被剪掉時的行為。
- **本 change 要收編的 GUI 換算**（時間軸瞬間 → 素材瞬間）：
  - `CaptionsPane` 放置轉錄結果時用 `subject.start + segment.start / subject.speed`。`Subject` 只記 `start` 與 `speed`，曲線時 `speed` 是平均值。
  - `Studio::source_at_playhead` 用 `source_start + clamp(playhead − start, 0, duration) * speed`。呼叫它的有四處：
    - 自訂 `cutout-matte` 筆刷修正要記在哪個時間；
    - `cutout-matte` 的空白提示要檢查哪一格；
    - 筆刷點要套哪一個穩定化校正；
    - Enhance 的「預覽這一格」要取哪一格。
  - `Studio::freeze_at_playhead`（GUI 的 Freeze frame）取凍結畫格時，用同樣的常速算式自己算素材時間。
- **不在範圍內的瞬間換算**（各有 bd 追蹤，或屬其他 capability）：
  - GUI 拖曳 head trim 時的即時回饋：用 `source_start + delta × speed`，可往左延伸的界線用 `start − source_start / speed`。曲線 clip 上，拖曳中的畫面與放開後的結果略有差異；放開後由指令依曲線計算。由 concat-egy.3.12 追蹤。
  - GUI 時間軸上 clip 的波形與濾鏡條：
    - 波形（`wave`）把 clip 內的時間軸秒數直接加到 `source_start`，完全沒乘 speed，常速也錯；
    - 濾鏡條（`cut_of`／`strip_of`）用 `duration × speed` 的線性窗口挑格，曲線時等於用平均速度。
    - 兩者由 concat-egy.3.13 追蹤。
  - 輸出轉場的 handle 與定格：
    - 常速 clip 的 handle 依常速計算，是精確的；
    - 曲線 clip 不給 handle；
    - `last_frame_held` 用 `SpeedCurve::new` 重建曲線，忽略平滑曲線的 slope，由 concat-egy.3.14 追蹤。
  - clip-timing 的編輯規則：head trim、split 的 `split_source`、FreezeFrame 指令的切分（曲線時都經 `rewindow_clip` 依曲線計算），以及 MergeClips 的接續檢查。這些由 spec clip-timing 定義，本 change 只引用。
  - 輸出的聲音：曲線 clip 先切成小段，每段的素材起點用同一個 `consumed` 算式求出（`concat-export` 的聲音分段），再交給 `concat-media` 的混音，以常速處理每一段。
- **素材長度，不是瞬間換算**（BOUNDARIES a2.2 的變速語意）：
  - 以 `source_start + duration × speed` 表示 clip 涵蓋的素材範圍，例如 `concat-host` 的 cutout、穩定化與媒體分析範圍，以及 `concat-export` resolve 的素材範圍。
  - 指令產生的 clip，其 `speed` 是曲線平均，所以這個長度等於引擎的 `source_duration`（在取整誤差內），不算繞道。
- 型別與現有轉換：
  - 專案 clip（`concat_project::model::Clip`，f64 欄位）與引擎 clip（`concat_core::Clip`，Rational 欄位）是兩個型別。
  - `concat_project::speed::curve_of` 已能把 `SpeedPoint` 轉成引擎的 `SpeedCurve`，與輸出組曲線的方式相同：只有每個點都有 slope 時才是平滑曲線。
  - `concat_core::MediaRef` 沒有預設值，只能用 `MediaRef::new(path)` 建立。
  - lane 的儲存順序是由下往上：`tracks` 的最後一個是畫在最上層的 lane（`commands/tracks.rs` 的 AddTrack；輸出端也寫明 index 0 是最底層）。`model.rs` 裡 `Timeline.tracks` 的文件註解寫成「top to bottom」，與程式碼相反。
- MCP 與舊版視窗：
  - MCP `captions_add` 在 MCP 端把字幕組成 `addTextClip` 批次。工具的 `run()` 拿得到 backend，可以發多次請求，`export_wait` 已經這樣做。
  - 同一個工具裡，`offsetY`、`style` 的值是 `null` 時當成沒給。
  - 視窗模式的 MCP 可能連到舊版視窗。上一個 change 已建立 `Backend::serves(capability)`，以及 export 專用的 `too_old` 訊息。

## Goals / Non-Goals

**Goals:**

- 引擎有唯一的素材 → 時間軸反函式。它和正向函式放在一起，使用同樣的半開區間。
- 以下換算都經由引擎的映射，不另寫算式：
  - 本 change 新增的換算：RPC、MCP、GUI 轉錄；
  - GUI 讀 playhead 下的素材時間，含 Freeze frame 的凍結畫格。
- AI 能用素材時間放字幕，也看得到一段素材在時間軸上的每一次出現。
- GUI 在曲線變速 clip 上的轉錄字幕，以及 playhead 下的素材時間，都依曲線計算；clip 對齊幀格時和輸出一致。

**Non-Goals:**

- 轉錄或 SRT 進 API／MCP。
- 字幕綁定素材。
- 倒轉副本的映射。
- 改變 `source_time_at` 的算法。輸出逐位元不變。
- 改 `concat-export` 的 flatten。它已經帶著曲線進引擎。
- Context 列出的「不在範圍內的瞬間換算」。
- 字幕跨過看不出來的剪點時延伸到下一段，以及相鄰 clip 交界的相接容差（見 Risks）。

## Decisions

### 反函式放在引擎的 Clip 上，專案層組出引擎 Clip 再呼叫

`concat_core::Clip` 新增 `timeline_time_of(source: Rational) -> Option<Rational>`，放在 `source_time_at` 旁邊。

`concat-project` 新增模組 `source_map`（`concat-project/src/source_map.rs`），放 `engine_clip` 與 `map_source_times`。不放進 `speed.rs`，因為映射不屬於變速。`engine_clip(clip: &model::Clip) -> concat_core::Clip` 的組法：

- `start`、`duration`、`source_start`、`speed` 以 `Rational::approximate` 轉成 Rational（微秒）；
- `retime` 用 `speed::curve_of`，曲線與輸出路徑完全相同；
- `hold` 為 false；
- media 用 `MediaRef::new("")`，因為映射與 playhead 都不解碼，不需要路徑。

映射與 GUI 的正向查詢都透過它。和輸出建出的引擎 Clip 相比，曲線完全相同，但輸出會把 `start`、`duration`、`source_start` 各自四捨五入到時間軸的幀格。常速 clip 在同一個時間軸時刻取到的素材時間，最多差 `(0.5 + 0.5 × speed)` 幀。這個上界沒有計入長度取整：曲線依 clip 長度攤開，長度一取整整條曲線都會伸縮，所以曲線 clip 可能超過它，差多少沒有在輸出上實測。clip 對齊幀格時沒有差別。（驗收後補：原本漏了 `duration`，見 concat-egy.3.15。）

被否決的替代方案：

- A：在 `concat-project` 用 f64 另寫一份反解。否決：違反 a2.1 的「唯一定義」，兩份數學遲早會對不上。
- B：把正反兩向抽成 f64 的自由函式，`Clip::source_time_at` 也改用它。否決：會改到輸出路徑的 Rational 算術，golden 有逐位元變動的風險，而本 change 不需要改輸出。

### 曲線用二分搜尋反解

`SpeedCurve` 新增 `fraction_at_consumed(c) -> f64`：

- 在 `[0, 1]` 上對 `consumed(x) = c` 做二分搜尋，輸入夾在 `[0, consumed(1)]`。
- 區間寬度小於 1e-15、或不再縮小時就停，最多呼叫 64 次 `consumed`。
- 停止條件與 clip 長度無關。即使是最長 360000 s 的 clip，二分本身的誤差也小於 0.001 µs。

**解為什麼唯一**：`consumed` 嚴格遞增，所以解唯一，二分一定收斂。成立的原因有兩個：

- 各點的速度被夾在至少 `MIN_SPEED = 0.0625`，直線段在兩點之間做線性內插。
- 平滑段經過 `monotone()` 的 Fritsch–Carlson 限制，每段的速度都落在兩端點之間：
  - 與割線方向相反的 slope 歸零；
  - 平坦段的 slope 歸零；
  - α² + β² > 9 時等比縮小 slope。

沒有這個限制器時，Hermite 段可能低於下限，甚至變成負數。task 1.1 用 property test 鎖住這個前提，日後有人改動 `monotone()`，測試會擋下來。

`concat-core` 刻意不帶任何依賴，所以 property test 的隨機曲線在測試裡用固定種子的 xorshift 產生，不新增依賴。

**被否決的替代方案**：逐段求解析解（直線段是二次方程式，平滑段是四次）。否決的原因是四次式數值不穩，程式碼也長。

**取整**：`t = start + o`，其中 `o` 是 `x × duration` 取整到微秒，和正向對曲線份額的取整方式對稱。如果取整後 `o` 達到或超過 `duration`，改用小於 `duration` 的最大整數微秒（`ceil(duration 的微秒數) − 1`），確保 `t` 落在 `[start, start + duration)` 內。

`duration` 不一定是整數微秒：輸出路徑建出的引擎 Clip，長度在幀格上，例如 62/30 s。這時取整的結果可能超過 `duration`，而不只是剛好等於它。

**誤差**：

- `t` 與精確解最多差 0.5 µs；需要往回移的情況，最多差 1 µs。
- 正向會再取整一次，所以往返誤差的上限是 `v × 1 µs + 0.5 µs`，`v` 是曲線上的最高速度。
- 實算結果（逐微秒或抽樣掃過整個素材區間，並加測最後 50 µs）：
  - 1→3 範例曲線（duration 2）：往返誤差最大 2 µs，出現在 s = 3.999999。這一點如果不往回移，會取整到 clip 終點 2 s，正向回 none。
  - 1→16 直線曲線（duration 1）：最大 15 µs，出現在最後一個微秒；不在終點附近的點，最大 8 µs。
  - 0.0625→16（duration 3）：最大 15 µs。
  - 1→16、duration 62/30：s = 17.566666 的精確 offset 是 2.066666625，取整得 2.066667，超過 duration；退到 2.066666，往返誤差 10 µs。
  - 以上都在 `(v + 0.5)` µs 之內，而且結果都落在 `[start, start + duration)`。

**常速 clip** 用精確的 Rational 解 `start + (s − source_start) / speed`，往返沒有誤差。

### 半開區間與定格（hold）

- 素材區間是 `[source_start, source_start + source_duration)`。`source_duration` 用引擎既有的 `Clip::source_duration`，與正向的 `[start, start + duration)` 對齊。
- `hold` 是輸出為轉場 pre-roll 補的定格 clip，每個時間點都對到同一個素材時間，所以反函式沒有定義，回傳 none。它和 GUI 的 Freeze frame 是兩回事。
- 專案 clip 沒有 `hold`，這個分支只保護引擎內部的呼叫者。

### 命中規則：影片與音訊，加上增強副本

`map_source_times(timeline, media_id, sources: &[f64]) -> Vec<Vec<SourceHit>>` 先篩出播放這個素材的 clip，並組好它們的引擎 Clip，再逐一換算每個時間。每個請求只篩選一次。

- **播放這個素材**：`Video`／`Audio` clip 的 `media_id == media_id`，或 `clip.enhanced` 的 `original == media_id`。
  - 增強副本與原檔逐格對應，`ReplaceClipMedia` 的說明就是這樣定義的。
  - `SetClipEnhanced{on:false}` 會把 `media_id` 設回原檔，所以關掉增強時，由第一個條件命中。
  - 用增強副本自己的 id 查詢，只會找到目前開著增強、正在顯示這個副本的 clip。
- **倒轉副本不算**：它播放的是另一個檔案，時間也反過來，用原素材的 id 查不到。
- **取整與範圍**：每個時間先取整到微秒，進入引擎的時間都是如此。超過 6 120 000 s 的值，任何 clip 都到不了（素材起點最多 360000 s，加上 360000 s 以 16 倍速播放），直接判為沒有命中，不做轉換，也就不會碰到 `Rational::approximate` 的數值上限。
- **命中的欄位**：
  - `timelineTime`、`clipStart`、`clipEnd`：都是時間軸秒數，不是素材秒數，而且取自同一個引擎 clip，分別是換算出的時刻、clip 的起點和終點（專案的 `start`、`duration` 取整到微秒後的值）。這樣 `timelineTime` 一定落在 `[clipStart, clipEnd)` 內；它們和專案檔裡的 f64 值最多差 1 µs。
  - `hidden`：clip 所在的 lane 隱藏（`visible: false`）時為 true。隱藏只把畫面排除在合成之外，不會讓聲音靜音。隱藏的 lane 仍然回報，讓呼叫端看得到素材用到的每一處。
- **排序**：依 `timelineTime` 排序；同一時間時，依 lane 由上往下，畫在最上層的 lane 在前，也就是 `tracks` 中位置越後面越前（`tracks` 由下往上儲存）。
  - 分離聲音之後，靜音的影片 clip 與它的聲音 clip 會在同一時間各有一個命中。聲音通常放在影片的上一層，所以通常排在前面。
  - task 2.1 順手更正 `Timeline.tracks` 的文件註解，以免之後的人照錯的註解寫出相反的排序。

### RPC 一次換算多個時間

`timeline.mapSourceTime` 收 `sourceTimes` 陣列，回傳對應的陣列，上限 10000 個。

- **值的檢查**：負數或非有限值回 `Invalid`。沒有上限：超過任何 clip 能到達的範圍時，回應沒有命中（見「命中規則」）。
- **回覆的 `sourceTime`**：照呼叫端送來的值原樣回傳，不是取整後的值，方便呼叫端對照。
- **為什麼一次送多個**：`captions_add` 一批有幾百筆字幕，每筆有起訖兩個時間。視窗模式下每次往返都經過 TCP，一次送完比較快，也比較容易做到「全部驗證後才套用」。
- **名稱**：仍用 a2.1 的 `mapSourceTime`。
- **不影響未存判定**：不加進撤銷歷史，也不碰 session 的 revision，所以不影響上一個 change 的「未存」判定。

### captions_add 的終點留在同一個 clip

**起訖怎麼決定**：

- 起點：取第一個不在隱藏 lane 上的命中；如果全部都在隱藏 lane 上，就取第一個命中。這是 DD-4 的「預設取第一個命中」再加上可見優先。
- 終點：只在起點所在的 clip 裡換算。如果終點不在那個 clip 的素材區間內，就截在 clip 結尾（命中的 `clipEnd`）。理由是一句話被剪接切斷時，字幕應該在剪點結束，而不是跳到同一段素材的另一次出現。
- 長度下限：0.2 s，與 GUI 轉錄相同。起點落在 clip 最後幾微秒之類的退化情況，也能得到看得見的字幕。

**取捨**：

- 一個 clip 如果只是切開、沒有刪掉內容，下一段會在同一個 lane 上接著播同一段素材，畫面上看不出剪點，但字幕仍會在剪點結束。要延伸到接續的 clip，必須知道每個 clip 的素材區間，以及它們是否接續，所以由 concat-egy.3.11 追蹤。本 change 先把這個行為寫進 spec 的 scenario。
- 「可見優先」看的是 lane 的畫面是否隱藏。字幕對的是語音，但聲音 clip 所在的 lane 即使隱藏也聽得到，而靜音的影片 clip 仍算可見。目前接受這個簡化；需要依聲音選擇時，呼叫端可以先用 `timeline_map_source` 查，再用時間軸秒數放字幕。

**每一筆的檢查**：

- 值為 `null` 的鍵視同不存在，包括 `mediaId`。這與 `offsetY`、`style` 的處理一致，也照顧會把選填欄位填成 `null` 的 MCP client。
- 一筆只能帶 `start`、`end`、`sourceStart`、`sourceEnd`、`text` 這五個鍵。
- 出現 `start` 或 `end` 就算時間軸組；出現 `sourceStart` 或 `sourceEnd` 就算素材組。兩組都有，或某一組缺了一個鍵，都拒絕。
- 其他鍵一律拒絕。原本會被忽略，例如 `sourceTime` 不起作用，字幕仍放在 `start`。
- 沒有任何一筆用素材時間，卻帶了 `mediaId`，也拒絕。
- 為什麼先嚴格：之後要放寬，不會破壞既有的呼叫端；反過來先寬鬆再收緊，就會破壞。

**換算流程**：

- 由 MCP 端完成：先送 `timeline.mapSourceTime`，帶上所有的 `sourceStart` 與 `sourceEnd`，再組成與現在相同的 `addTextClip` 批次。
- 值超過 10000 個時，分成多次請求，每次最多 10000 個。全部查完才送編輯，所以仍然全有或全無。
- 未知的 `mediaId` 或沒有命中，就在送出編輯之前整批拒絕。錯誤一律以字幕的序號指出是哪一筆，不會出現 RPC 攤平後的陣列位置。

**可測性**：流程拆成兩個純函式，`run()` 只負責在兩者之間送 RPC。

- 第一個讀參數，並把兩種時間分開，不需要 backend。
- 第二個由命中算出每一筆的起訖。

既有的 sample round-trip 測試繼續用時間軸秒數的 sample；素材時間的 sample 改測 schema 與這兩個純函式。

**schema**：

- 每一筆的 `required` 只留 `text`，新增 `sourceStart`、`sourceEnd`，並設 `additionalProperties: false`。
- 最上層新增 `mediaId`。
- 說明文字寫明兩組時間擇一。
- 工具描述同步更新。

**被否決的替代方案**：新增一個引擎層的 `addCaptions` 指令，在專案內一次完成換算與加入。否決：字幕放置不屬於 clip-timing 的編輯指令，不需要新的 Command；MCP 端分兩步就能做到全有或全無。

### GUI 轉錄記住整個 clip

`Subject` 改記轉錄當下的引擎 `Clip`，取代原本的 `start` 與 `speed`。

- 片段的位置由 `captions.rs` 裡的純函式 `caption_span(clip, a, b) -> Option<(start, duration)>` 算出，方便測試。
- 轉錄的素材窗口長度改用引擎的 `source_duration`，讓窗口與映射用同一個定義。對指令產生的 clip，數值和現在相同：`speed` 維持為曲線平均，所以 `duration × speed` 本來就等於曲線消耗的素材長度（在取整誤差內）。手改的專案檔可能不一致，改用 `source_duration` 正好避開這個問題。
- 行為變更：起點落在 clip 素材區間外的片段會被略過；終點在區間終點或之後時，截在 clip 結尾。常速 clip 也適用（舊公式沒有這兩條）。

### source_at_playhead 經由引擎

`source_at_playhead` 會把 playhead 夾在 clip 內：

- 在開頭之前，讀 `source_start`；
- 在結尾或之後，讀 `source_start + source_duration`；
- 其餘情況，呼叫 `engine_clip` 的 `source_time_at`。

夾限的規則抽成 `studio.rs` 裡的純函式，方便測試。

`freeze_at_playhead` 改用它取得凍結畫格的素材時間。凍結只在 playhead 位於 clip 內部時才動作，所以夾限不影響它。凍結畫格的快取檔名帶素材時間的毫秒數（`freeze-<clip id>-<ms>.jpg`），可以直接觀察取到哪一格。

### 版本能力 `source-time`

`CAPABILITIES` 加上 `"source-time"`。MCP 在視窗模式下用 `Backend::serves("source-time")` 判斷；只有用到素材時間的呼叫才需要這個判斷。

- **為什麼要事先判斷**：舊視窗收到 `timeline.mapSourceTime` 時，會以 `Invalid` 拒絕，訊息是「unknown variant …」，AI 很難從中看出原因。事先判斷可以給出明確的說明。字幕不會被放錯位置：素材時間由新版 MCP 換算，舊視窗從來看不到 `sourceStart`。
- **錯誤訊息**：新增一個獨立的函式，依工具給不同的建議。
  - 錯誤碼都是 `Invalid`，說明視窗是缺少 `source-time` 的舊版，並建議更新 Concat。
  - `captions_add` 另外建議改用時間軸秒數；`timeline_map_source` 沒有替代做法。
- **不改 `too_old`**：它寫死了 `export-queue` 和 export 的建議，屬於 export-pipeline 定義的行為。

## Implementation Contract

**Behavior**

- 呼叫端可以問「素材 M 的第 s 秒在時間軸的哪裡」，得到 0 到多個位置，每個位置都標示是否在隱藏的 lane 上。被剪掉時是空的；用了兩次時有兩個。
- AI 可以直接用轉錄或 SRT 的素材時間碼放字幕，位置由引擎決定。有一筆對不上，就整批都不放。
- GUI 在曲線變速 clip 上轉錄時，字幕對得上語音。
- playhead 下的素材時間和引擎的映射一致，包括 `cutout-matte` 筆刷修正、空白提示、穩定化、Enhance 預覽和凍結畫格。clip 對齊幀格時，和輸出取同一格。
- 時間軸 → 素材的輸出路徑完全不變。

**Interface / data shape**

- `concat_core::SpeedCurve::fraction_at_consumed(&self, consumed: f64) -> f64`，輸入夾在 `[0, consumed(1)]`。
- `concat_core::Clip::timeline_time_of(&self, source: Rational) -> Option<Rational>`。
- `concat_project::source_map`（新模組 `concat-project/src/source_map.rs`）：
  - `engine_clip(clip: &model::Clip) -> concat_core::Clip`；
  - `map_source_times(timeline: &model::Timeline, media_id: &str, sources: &[f64]) -> Vec<Vec<SourceHit>>`；
  - `SourceHit { clip_id, track_id, timeline_time, clip_start, clip_end, hidden }`。
- RPC：
  - `timeline.mapSourceTime { path, mediaId, sourceTimes: [f64], timelineId? }`；
  - 回傳 `{ times: [{ sourceTime, hits: [{ clipId, trackId, timelineTime, clipStart, clipEnd, hidden }] }] }`；
  - 新增的 variant 是 `Request::TimelineMapSourceTime`、`Reply::SourceTimes`（符合 e5）。
- MCP：
  - 新工具 `timeline_map_source`，唯讀，參數與 RPC 相同；
  - `captions_add` 新增最上層的 `mediaId`，以及每一筆的 `sourceStart`／`sourceEnd`。
- GUI：`captions.rs` 的 `caption_span`；`studio.rs` 的 playhead 夾限純函式。
- `version.capabilities` 含 `"source-time"`。

**Failure modes**

- `NotOpen`：專案沒開。
- `NotFound`（訊息帶出問題的值）：
  - 未知的 `mediaId` 或 `timelineId`（含 id）；
  - `captions_add` 的未知 `mediaId`；
  - `captions_add` 的素材時間沒有命中（含第幾筆與秒數）。
- `Invalid`，`timeline.mapSourceTime`：
  - `sourceTimes` 是空的，或超過 10000 個；
  - 有值是負數或非有限值（含 index）。
- `Invalid`，`captions_add`：
  - 未知的最上層欄位；
  - 一筆帶了五個鍵以外的鍵（含鍵名與第幾筆）；
  - 一筆不是恰好一組完整的時間（含第幾筆）；
  - 範圍不合法；
  - 用到素材時間，卻沒有 `mediaId`；
  - 帶了 `mediaId`，卻沒有任何一筆用素材時間。
- 舊版視窗：用到素材時間時，以 `Invalid` 拒絕，訊息說明缺少 `source-time`，不送出映射或編輯請求。
- 所有失敗都不改動專案。

**Acceptance criteria**

- `concat-core`：
  - spec 範例表的每一列，含 duration 62/30 的一列；
  - 往返誤差 ≤ `(v + 0.5)` µs，直線、平滑、多段曲線各一，含 1→16 曲線；
  - 固定案例：s = 3.999999 回傳 1.999999；duration 62/30、1→16 曲線的最後 50 µs，結果都 < start + duration；
  - `hold` 回傳 none；
  - property test（固定種子）：平滑曲線的速度不低於下限，`consumed` 嚴格遞增。
- `concat-project`：
  - 「hits on a timeline with clips A and B」範例表的每一列；
  - 增強副本命中，關掉增強後仍命中；
  - 圖片和文字 clip 不命中；倒轉副本不命中；
  - 隱藏 lane 的 `hidden`；
  - 分離聲音時的兩個命中，聲音在上層時排在前面；
  - 超過 6 120 000 s 的值沒有命中，也不 panic；
  - `engine_clip` 對常速與曲線 clip 的 `source_time_at`，與直接寫出的預期值一致。
- `concat-api`：
  - 一次查詢兩個時間；回覆的 `sourceTime` 是原值；
  - 未知的 media 與 timeline；
  - 非法值：負數、非有限值（直接呼叫 `dispatch`，因為 JSON 無法表示 NaN）；
  - 查詢前後，文件、撤銷歷史、未存狀態都不變；
  - `version` 含 `source-time`。
- `concat-mcp`：
  - spec 中 `captions_add` 的每個 scenario；
  - 超過 10000 個值時分批送出；
  - 舊版視窗拒絕：錯誤碼 `Invalid`，訊息含 `source-time`、不含 `export-queue`；
  - schema 接受素材時間的 sample；
  - `tests/e2e.rs` 有一個用素材時間上字幕的流程。
- GUI：
  - `caption_span` 通過 spec 的兩個情境；
  - playhead 夾限函式通過 spec 的情境；
  - task 5.3 的人工檢查。
- verify-concat：
  - 一個 journey 在剪接加曲線變速的時間軸上，用 `sourceStart` 上字幕，並以 `timeline_read` 確認位置；
  - golden 7/7 逐位元相同：與改動前 build 擷取的 v0 比對，每個情境的 `identicalFrames` 等於總格數，音訊 md5 相同。

**Scope boundaries**

- 範圍內：
  - 上述引擎、專案、API、MCP 的改動；
  - GUI 轉錄、playhead 與凍結畫格的換算；
  - 文件：`docs/MCP.md`、MCP 的 server 說明、`VersionInfo.capabilities` 的說明、`Timeline.tracks` 的文件註解；
  - spec 同步；
  - BOUNDARIES 的註記（本 change 的狀態、a2.1、DD-4），屬 human-verify，由 user 核准後才寫入。
- 範圍外：
  - SRT 匯入。GUI 仍用時間軸秒數，spec「SRT import and export use timeline seconds」不變。
  - 字幕綁定、倒轉副本、輸出算法、章節與 OCR；
  - Context 列出的「不在範圍內的瞬間換算」；
  - 字幕跨剪點延伸，以及相鄰 clip 交界的相接容差。

## Risks / Trade-offs

- **[GUI 行為改變]** 曲線變速 clip 上，`cutout-matte` 筆刷修正、空白提示、穩定化、Enhance 預覽與凍結畫格取用的素材時間會改變，改成和輸出一樣依曲線計算（clip 對齊幀格時取同一格）。這是修正，但使用者會看到和以前不同的結果，所以在 task 5.3 安排人工檢查。
- **[微秒取整]** 曲線的反解會取整到微秒，往返誤差上限是 `(v + 0.5)` µs，由測試鎖住。常速沒有誤差。
- **[相鄰 clip 的交界]** 專案層把每個 clip 的 `start`、`duration`、`source_start` 各自取整到微秒。clip 在不落在微秒格的時間點切開、速度又不是 1 時，前段素材區間的終點與後段的起點可能差 1 µs，會發生下面兩種情況：
  - 落在縫裡的那個微秒沒有命中。`captions_add` 會整批 `NotFound`，訊息指出是第幾筆、哪一秒，呼叫端可以把那一筆移開 1 ms 再送。
  - 落在重疊處的那個微秒兩段都命中，字幕可能只有 0.2 s 的下限長度。
  - 兩者都只發生在素材時間剛好等於交界那一個微秒時。容許相接誤差（`touchEpsilon`）的命中判定，由 concat-egy.3.11 一併處理。
- **[熱點檔案]** `message.rs`、`concat-api/src/lib.rs`、`tools.rs` 都是 BOUNDARIES e5 的熱點。
  - 除了新增 variant、tool、欄位之外，`tools.rs` 還必須就地修改 `captions_add` 自己的函式、schema 與描述，以及 `run()` 的分派。
  - `message.rs` 的 `VersionInfo.capabilities` 文件註解要就地補上 `source-time`。
  - 不改名、不重排，也不動其他項目。
  - 目前沒有其他進行中的 change 改這些檔案；每個 apply session 開始前先 rebase。
- **[兩步不是原子操作]** MCP 先查映射，再送編輯；兩步之間只隔一次往返。如果這段時間內有人改動了時間軸，或在視窗切換了 active 時間軸，字幕會依照舊的映射放置，可以用 undo 復原。這個機率很低，可以接受。
- **[字幕在看不出來的剪點結束]** 見「captions_add 的終點留在同一個 clip」；延伸到接續 clip 的功能由 concat-egy.3.11 追蹤。
- **[可見優先只看畫面]** 見「captions_add 的終點留在同一個 clip」的取捨。
- **[拖曳 head trim 的即時回饋]** 曲線 clip 上，拖曳過程的畫面用平均速度，放開後才正確。不在本 change 範圍，由 concat-egy.3.12 追蹤。
- **[10000 上限]** 這是估計值，沒有量測過：一集 1 小時的影片約有 600–900 句字幕，每句兩個時間點，遠低於上限。`captions_add` 超過時會自動分批；直接呼叫 RPC 的呼叫端，錯誤訊息會說明上限，可以自行分批。
