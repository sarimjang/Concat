## Context

現況（2026-11-02，main 94cbae17）：

- `SetClipSpeed` 與 `SetClipSpeedCurve` 保持素材範圍不變、重算 `duration`，再呼叫 `make_room`（`concat-project/src/commands/properties.rs`）。`make_room` 只拿到改速 clip 的舊 end：同 lane 的後續 clip 移動 `moved = new_end - old_end`，並把主軌的變化交給 `clips::follow_main`：加速 = `Ripple::Removed[(old_end + moved, old_end)]`，減速 = `Ripple::Inserted { at: old_end, length: moved }`。觸發條件是 `(ripple && moved != 0) || pushed`。
- `follow_main`（`concat-project/src/commands/clips.rs`）只在 `linkage` 開、且被編輯的 lane 是主軌（`Timeline::background_lane()`，編輯前）時作用。`Removed` 先刪掉完全落在被移除範圍內的 `Text` clip，再把起點在範圍之後的 clip 往回移；起點在範圍內的落到剪點；跨越變更點的不動。這就是 concat-egy.3.16 刪掉第二條字幕、第一條不動、第三條移到 2.5 s 的原因。
- 引擎的時間對應（spec time-mapping）：`concat_core::Clip::source_time_at`（時間軸 → 素材，半開區間 `[start, start + duration)`）與 `timeline_time_of`（反向，同樣半開）。專案 clip 經 `source_map::engine_clip` 轉成引擎 clip，不另寫算式。
- keyframe（`ClipKey.at`、`ParamKey.at`）與 `SpeedPoint.at` 都是 clip 時間軸長度的比例 0..=1（spec keyframes；BOUNDARIES 第 237 行：本 change 不得改 `at` 的語意）。
- 熱點檔案（BOUNDARIES e5）：`concat-mcp/src/tools.rs`、`concat-project/src/commands/mod.rs` 只能新增。g2：新能力優先放新檔，少改上游核心邏輯；`make_room`／`follow_main` 的改動日後要整理成 upstream PR（g2.3）。

## Goals / Non-Goals

**Goals:**

- linkage 開啟時，主軌 clip 改速後，其他 lane 上完全落在它舊範圍內的 clip 跟著畫面走，且不被刪除；3.16 情境修好後字幕在 0.25–0.75、1.25–1.75 s，第三條照上游移到 2.5 s。
- 跨越變更點的 clip、之後的 clip、非主軌改速、linkage 關閉：行為與改動前相同（既有測試不改斷言）。
- 改速加重映射是一個 undo 步驟。
- agent 從 `clip_speed` 的說明就知道 linkage 下範圍內的 clip 會跟著重映射。

**Non-Goals:**

- 每個指令的 `rippleScope`（作廢；linkage 就是開關）。
- 改上游 ripple delete、trim、freeze、加 clip 的 linkage 規則；`follow_main` 本身不改。
- 跨越變更點的 clip 的處理（沿用上游規則，見 Risks），以及它與重映射後的 clip 在同一 lane 上可能重疊（見 Risks）。
- marker 位移（→ timeline-markers-chapters #8）；`moveClips` 語意。
- `timeline_read` 摘要回報 linkage 狀態（不在 BOUNDARIES b 表 clip-timing ② 的範圍；列為回報的未解事項）。
- 改 `at` 的語意或 `KEY_EPSILON`（keyframe-time-precision #7）。
- 合併 `placement::TOUCH` 與 `JOIN_EPSILON`。

## Decisions

### 資料形狀：舊→新時間對應 `Retime`

新檔 `concat-project/src/commands/linked_retime.rs`：

```rust
pub(super) struct Retime {
    before: concat_core::Clip, // 被改速 clip 改動前，engine_clip(快照)
    after: concat_core::Clip,  // 改動後
    start: f64,                // 兩者共同的 start（改速不動 start）
    old_end: f64,
    new_end: f64,
}
impl Retime {
    fn at(&self, t: f64) -> f64; // 舊時間軸秒數 t ∈ [start, old_end] → 新秒數 ∈ [start, new_end]
    fn constant(&self) -> bool;  // 兩側都沒有曲線
}
```

`at(t)`：`t <= start` 回 `start`；`t >= old_end` 回 `new_end`（引擎兩個方向都是半開區間，end 本身沒有對應，必須明確處理，否則剛好落在變更點的字幕會失準）。兩側都是常速時回 `start + (t - start) * (new_end - start) / (old_end - start)`，即比例縮放，端點精確。否則 `s = before.source_time_at(t)`，`after.timeline_time_of(s)`；任一步沒有答案（例如 `MIN_CLIP_DURATION` 讓素材範圍不再相同）時回 `new_end`；結果夾在 `[start, new_end]`。

- 不採自寫曲線算式：time-mapping 規定時間對應只能有一個定義（引擎）。
- 常速不走引擎：引擎把時間取整到微秒，比例縮放可以完全精確（0.5 → 0.25），測試與 agent 讀到的數字乾淨。

### 選取判準：完全落在舊範圍內的其他 lane clip

clip 被重映射，當且僅當：linkage 開、被改速 clip 的 lane 是主軌（編輯前的 `background_lane()`）、clip 不在主軌、`clip.start >= start - TOUCH` 且 `clip.start + clip.duration <= old_end + TOUCH`。`TOUCH` 用 `placement::TOUCH`（1e-6，BOUNDARIES 的 `touchEpsilon`），與 `make_room` 判斷同 lane 後續 clip 用的是同一個常數。

- 不合併 `placement::TOUCH` 與 `clips.rs` 的私有 `JOIN_EPSILON`：兩者同值，合併要改上游多處，與本 change 的行為無關，徒增 upstream PR 的雜訊。

### 觸發條件與上游 linkage 相同

只在 `make_room` 讓其他 lane 跟著動時重映射：`(ripple && moved != 0) || pushed`。

- 不採「linkage 開就一律重映射，不看 ripple」：GUI 的貼上（`concat/src/studio.rs` 的 `copy_commands`）先把整段素材放在主軌一段空位，再以 `ripple: false` 送 `SetClipSpeed`；若一律重映射，那段空位上方原有的字幕會被一段剛放下、之後就移走的素材拉動。保持「`ripple: false` 時其他 lane 不動」的上游約定（除了推開時，上游本來就會動）。
- 代價：`ripple: false` 的加速，以及平均速度不變的曲線改形（`moved == 0`），範圍內的 clip 不跟著畫面（列入 Known Gaps 與回報的未解事項）。

### 順序：加速先重映射再交給上游，減速先交給上游再重映射

`follow_main` 不改。`make_room` 在加速時先重映射、再呼叫 `follow_main(Removed)`；減速時先 `follow_main(Inserted)`、再重映射。

- 加速：重映射後的 clip 起點嚴格小於 `new_end`（clip 長度至少 1/60 s，倍率至多 256），不會落在被移除範圍 `[new_end, old_end]` 內，所以不會被刪，也不會再被往回移。
- 減速：範圍內 clip 的起點嚴格小於 `old_end - TOUCH`，`Inserted` 不會移它；若先重映射，落到 `old_end` 之後的 clip 會被 `Inserted` 再移一次。
- 不採「`follow_main` 加一個排除清單」：要改上游三個條件式，upstream PR 較大；順序已足以保證互不重疊處理，並各有測試（剛好結束在變更點的字幕加速、重映射後超過 `old_end` 的字幕減速）。

### 各種 clip 的處理

所有種類都重映射起點與終點：`start' = at(start)`、`end' = at(end)`、`duration' = max(end' - start', MIN_CLIP_DURATION)`；倍率 `r = duration' / duration`。

- `Text`、`Shape`、`Layer`、`SoundLayer`、`Image`：沒有素材時間，只改上述欄位（加上 fade、key）。
- `Video`、`Audio`（例如被改速 clip 拆出的聲音、另一 lane 的 B-roll）：若只改長度不改速度，等於 trim，違反 clip-timing 的 `duration = source / speed`。因此 `speed` 乘上 `1 / r`，自己的 `speed_curve` 每個點的 `speed` 與 `slope` 也乘上 `1 / r`（曲線形狀不變，平均值同步），素材範圍不變。任何一個值超出 0.0625–16 時，這個 clip 不重映射，改走上游規則（不刪除非 Text，起點在被移除範圍內的落到剪點）。曲線對應下，這類 clip 得到的是平均倍率：兩端對齊畫面，中間是近似（列入 Risks）。
- 不採「`Video`／`Audio` 一律走上游規則」：被改速 clip 拆出的聲音（`detached_from`）正好完全落在範圍內，走上游規則會在加速後繼續播 4 s，壓到下一段畫面；重映射讓它和畫面同步。

### fade 與最小長度

`fade_in' = min(fade_in * r, duration')`，`fade_out' = min(fade_out * r, duration')`。`duration'` 下限 `MIN_CLIP_DURATION`（1/60 s），與 `Clip::tidy` 相同；被夾到下限的 clip 若終點超過 `new_end`，`start'` 往前移到 `new_end - duration'`（不早於 `start`），終點恰為 `new_end`。

- 理由：越過 `new_end` 會蓋到下一段（加速時下一段已移到 `new_end`），修在重映射處，`follow_main` 不加例外。
- 不另處理「新範圍比下限還短」：被改速 clip 自己的長度也以 `MIN_CLIP_DURATION` 為下限（`properties.rs` 的 `SetClipSpeed`／`SetClipSpeedCurve`），所以 `new_end - start >= duration'` 恆成立，`max(start)` 不會生效。
- 驗收者推演的「起點落在 `new_end` 減 1e-6 內而被刪」在合法狀態下不可達：被重映射的 clip 本身至少 1/60 s，倍率最多 1/256，起點離 `new_end` 至少約 6.5e-5 s，遠大於 `JOIN_EPSILON`；可達的缺陷是越界。

### keyframe：`at` 仍是 clip 長度的比例

- 兩側常速：對應是線性的，key 的比例位置剛好對到同一個畫面，不改任何 `at`。
- 有曲線：每個 key 換成 `at' = clamp((at(start + at * duration) - start') / duration', 0, 1)`，套用在 `keys`、`filters[].keys`、`video_effects[].keys`。對應單調，key 的先後順序不變。例如馬賽克 Layer 用 key 追著畫面中的臉，曲線改速後 key 仍在同一畫面上。
- `speed_curve` 的 `at` 不換算（見上：`Video`／`Audio` 只乘倍率）。
- `at` 的語意（clip 時間軸長度的比例）與 `KEY_EPSILON` 都不變。

### 隱藏的 lane 不影響

被改速 clip 所在 lane 或字幕所在 lane 是隱藏（`visible: false`）時照樣重映射，與上游 `background_lane` 及 `follow_main` 不看可見性一致。Concat 的 clip 本身沒有隱藏欄位。

### 一步 undo

重映射在同一個 `SetClipSpeed`／`SetClipSpeedCurve` 指令內完成，`Editor` 把整個指令記成一個 undo 步驟；batch 內多個改速仍是一步（「Batch is all-or-nothing」）。

### 程式位置

- `make_room(timeline, before: &Clip, ripple)`：收被改速 clip 改動前的快照（兩個呼叫點在改動前 `clone()`），舊 end 由快照算出；新增一個 `Retime` 與兩個條件呼叫點，原本的同 lane 位移與 `Removed`／`Inserted` 計算不動。
- `commands/mod.rs` 只新增 `mod linked_retime;`。

### MCP `clip_speed` 說明

在說明字串尾端加一句：在主軌上、linkage 開啟時（`timeline_linkage`），其他 lane 跟著動；完全落在該 clip 範圍內的 clip（字幕、標題、圖層）跟著畫面重映射，不會被刪除。只改這個字串，不改名稱、位置與分派。

## Implementation Contract

**Behavior**

- 3.16 情境：主軌 4 s clip、字幕 0.5–1.5、2.5–3.5、4.5–5 s（4.5 的那條在下一段主軌 clip 上）；`setClipSpeed { speed: 2, ripple: true }` 後字幕在 0.25–0.75、1.25–1.75、2.5–3.0 s，三條都在。
- 減速 ×0.5（ripple）：範圍內 0.5–1.5 → 1.0–3.0、3.5–4.0 → 7.0–8.0；之後的照上游順移 4 s。
- 曲線改速：範圍內 clip 的起訖等於引擎對應（`source_time_at` 再 `timeline_time_of`）的值，誤差在 1 µs 量級內。
- linkage 關閉、改速的不是主軌、`ripple: false` 且沒有推開：其他 lane 的 clip 完全不變。

**Interface / data shape**

- `linked_retime::Retime::new(before: &Clip, after: &Clip) -> Retime`、`Retime::at(f64) -> f64`。
- `linked_retime::carry(timeline: &mut Timeline, main: Option<&str>, lane: &str, retime: &Retime)`：選取並重映射；linkage 關、`main != Some(lane)` 時不做事。
- 沒有新的 wire 欄位、指令或 RPC；文件格式不變。

**Failure modes**

- 對應沒有答案時落到 `new_end`；`Video`／`Audio` 倍率超出範圍時不重映射、走上游規則。都不報錯，edit 照常回 `applied`。

**Acceptance criteria**

- `cargo test -p concat-project` 新測試：3.16 情境（修前紅、修後綠）、等速加速、減速、曲線、有 fade、有 keys（常速不變、曲線換算）、非 Text 種類（Layer、SoundLayer、Shape、Image、拆出的 Audio、倍率超出範圍的 Video）、linkage 關閉、非主軌改速、`ripple: false`、隱藏 lane、最小長度、剛好在變更點結束的字幕、一步 undo。
- 既有測試不改斷言且全綠；`cargo clippy` 對 concat-project、concat-mcp 的警告數不多於改動前。
- verify-concat journey 經 MCP stdio headless 重現 3.16，斷言三條字幕位置且沒有被刪除。

**Scope boundaries**

- In：`make_room`、新檔 `linked_retime.rs`、`mod.rs` 一行、`clip_speed` 說明、`docs/MCP.md` 一句、clip-timing spec 的三條 requirement 與 Known Gaps。
- Out：`follow_main` 與其他呼叫點、GUI、`timeline_read`、marker。

## Risks / Trade-offs

- 跨越被改速 clip 起點或舊 end 的 clip 沿用上游規則（加速時起點在被移除範圍之前的不動、在範圍內的落到剪點；減速時起點在 `old_end` 之前的不動），重映射後的 clip 可能與它在同一 lane 上重疊：加速時範圍內的 clip 往起點壓縮，可能壓到一條從範圍前開始、在範圍內結束的 clip；減速時往後拉長，可能壓到一條在範圍內開始、跨過 `old_end` 的 clip。上游 `Removed` 本來也會造成同類重疊；本 change 不處理，列入回報。
- 曲線對應下 `Video`／`Audio` 只得到平均倍率，中段與畫面不完全同步。
- `ripple: false` 的加速與平均不變的曲線改形不重映射（觸發條件的代價）。
- `make_room` 的簽名改變（`old_end` 換成快照），日後上游若改動同一函式會有合併衝突；改動集中在一個函式與兩個呼叫點。
