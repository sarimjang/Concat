## Context

- `ClipMask`（`concat-project/src/model.rs`）的數值是 `mask-units`，量在 clip 自己的畫面（`clip-picture`）上：`x` 是中心離畫面中心的偏移，除以畫面**寬**；`y` 除以畫面**高**；`width`、`height`、`feather` 除以畫面**短邊**；`rotation` 是繞遮罩中心的順時針度數（y 向下）。畫面尺寸是 `Geometry.fitted`：crop 後的素材矩形以 contain 方式 fit 進輸出畫面，四捨五入到整數像素，尚未乘上 scale 與 stretch（`concat-render/src/plan.rs` 的 `Geometry::of`）。
- 渲染時的 placement（`Geometry::of`）：畫面左上角先以整數像素置中，`base = (W - fw) / 2`（整數除法），中心 `C = base + fitted/2 + (offsetX·W, offsetY·H)`，再以 `(scale·stretchX, scale·stretchY)` 縮放、繞中心順時針轉 `rotation` 度。
- 遮罩 coverage（`concat-core/src/mask.rs` 的 `coverage`）：像素離遮罩中心的偏移換成短邊單位，以遮罩 `rotation` 轉回，再與半寬、半高比。邊緣的 smoothstep 以邊界為中心，所以 `feather = 0` 時 50% coverage 落在矩形邊界上。
- `media-source` 與畫面的關係在 vision-analysis 的 `Mapping`（`concat-vision/src/apply.rs`）：畫面分數先反做 flip，再映到 crop 矩形；反方向（`frame_of`）是先減去 crop，再套 flip。
- 指令層取得素材尺寸的先例：`FrameClip` 用 `MediaItem.width/height` 與 `Clip::framing_scale`。key 的值用 `Clip::value_at(property, at)`，`at` 是 `clipFraction`。
- 熱點檔（BOUNDARIES e5）：`concat-mcp/src/tools.rs`、`concat-project/src/commands/mod.rs`、`concat-api/src/message.rs` 只能新增。本 change 只需動 `commands/mod.rs`。
- MCP 工具清單上限：`the_tool_list_fits_an_agents_context` 要求總長 < 190,000、每工具 < 72,000。改動前實測（以 `tools/list` 的精簡 JSON 位元組計，HEAD 9c668350 的 quick 建置）總長 185,568、`edit_apply` 64,806，可用約 4,400 位元組。

## Goals / Non-Goals

**Goals:**

- agent 給一個像素框（或分數框）加上明確的 `space` 與 `unit`，一個指令就把遮罩放在畫面上該處；fit、fill、crop、flip、縮放、位移、旋轉都正確，`preview_frame` 量到的邊界與要求相差 ≤ 1 px。
- 換算一律以 `Geometry.fitted` 為準，不沿用 a1.2 列出的錯誤公式。
- placement 有 key 時不猜：沒帶 `atTime` 就拒絕並說明；帶了就在該時間換算（DD-2）。
- 舊文件讀寫不變；指令只寫既有 `ClipMask` 欄位；一次 undo/redo。
- 不新增 MCP 工具，工具清單不超過上限。

**Non-Goals:**

- Layer 遮罩（effect-layer-mask）；Text、Shape、章節 overlay 的遮罩換算。
- 逐 key 換算、追蹤、raster 遮罩。
- 改檔案格式、`ClipMask` 欄位語意、`clip_mask` 的預設值（DD-3）。
- 回報 `Geometry.fitted` 給 MCP（clip-mask Known Gap 的後半，另議）。
- 改變 concat-render、concat-core 的既有行為；只新增函式與測試。

## Decisions

### 指令形狀：`setClipMaskRect`，放進 `edit_apply` 的詞彙

```text
setClipMaskRect {
  clipId:  string
  rect:    { x0, y0, x1, y1 }            // x0 < x1, y0 < y1
  space:   "output-frame" | "clip-picture" | "media-source"
  unit:    "px" | "fraction"
  atTime?: number                         // timelineTime 秒，只在 output-frame 有意義
  shape?:  "rectangle" (預設) | "circle" | "heart" | "star"
  invert?: bool                           // 預設 false
}
```

- 線上名稱就是 BOUNDARIES a1 的標準名稱（kebab-case），`unit` 只有 `px` 與 `fraction`：`mask-units` 的「矩形」就是遮罩本身，請用 `clip_mask`。這是 a1.1「schema 寫死一組並在說明寫明」的做法：`unit` 的 enum 不收 `mask-units`。
- 寫入的是一份新的遮罩：`ClipMask::of(shape)` 換上算出的 `x`、`y`、`width`、`height`、`rotation` 與 `invert`；`roundness`、`feather` 是 0。不沿用原遮罩的其他欄位，結果只看指令本身，可重播。
- `shape` 只收有框的形狀；`linear`、`mirror` 不看 `width`，矩形對它們沒有意義，拒絕。
- 為什麼不新增 MCP 工具：清單只剩約 4,400 位元組，一個新工具的外框與說明就要用掉一大半；`edit_apply` 已經是「任何編輯指令」的入口（`addChapterOverlayClip` 同樣做法）。
- 替代方案：在 `clip_mask` 加 `rect`。被否決：`clip_mask` 的參數表是 spec 寫死的（多餘參數一律拒絕），而且 DD-3 要求它的行為不變。

### 三個空間的原點與單位

| `space` | `px` | `fraction` | 原點 |
| --- | --- | --- | --- |
| `output-frame` | 時間軸輸出像素（`video.width × video.height`） | 各軸除以輸出寬、高 | 左上，y 向下 |
| `clip-picture` | `Geometry.fitted` 的像素 | 各軸除以 `fitted` 的寬、高（範圍 −0.5..0.5） | **畫面中心**，y 向下 |
| `media-source` | 素材像素（`MediaItem.width × height`，crop、flip 之前） | 各軸除以素材寬、高 | 左上，y 向下 |

- `clip-picture` 依 a1 表格用中心原點，所以 `fraction` 的 `(x0+x1)/2` 直接就是遮罩的 `x`。
- `px` 允許小數；換算全程用浮點數。

### 換算：先換成畫面上的中心原點像素，再換成 `mask-units`

1. 由素材尺寸、crop 與輸出尺寸算出 `fitted = (fw, fh)` 與置中位置 `base`。這段算式放在 concat-core 的新函式 `fitted_picture`，與 `Geometry::of` 的算式（`Crop::rect` 的十分之一下限、`round`、`max(1)`、整數除法置中）逐項相同；concat-render 加一個測試斷言兩者一致，算式日後若有一邊改了，測試會失敗。
2. 把矩形換成畫面上、中心原點的像素矩形（中心 `q`、框 `(bw, bh)`、遮罩轉角 `r`）：
   - `clip-picture`：`px` 原樣；`fraction` 乘 `(fw, fh)`。`r = 0`。
   - `media-source`：素材分數 `s` → 畫面分數 `u = (s·素材寬 − crop 左緣像素) / crop 寬像素`（y 同理），有 flip 就 `u = 1 − u`（兩個邊交換），再 `(u − 0.5)·fw`。`r = 0`。
   - `output-frame`：取 placement（見下節的時間），`C = base + fitted/2 + (offsetX·W, offsetY·H)`，`S = (scale·stretchX, scale·stretchY)`。矩形中心 `p` 轉成 `q = R(−rotation)(p − C) / S`。若 `Sx = Sy`：框 `(w/S, h/S)`，`r = −rotation`。若 stretch 讓兩軸不同但 `rotation` 是 90° 的倍數：偶數倍 `(w/Sx, h/Sy)`、奇數倍 `(w/Sy, h/Sx)`，`r = −rotation`。其他情形（兩軸不同又轉了非直角）在畫面上不是矩形，拒絕。
3. `mask.x = q.x / fw`、`mask.y = q.y / fh`、`mask.width = bw / short`、`mask.height = bh / short`、`mask.rotation = r`，`short = min(fw, fh)`。`-0.0` 寫成 `0`。
4. 結果超出 `ClipMask` 的範圍（`x`、`y` 在 ±2 之外，`width`、`height` 在 0.01..4 之外）就拒絕，不默默夾住：夾住後的遮罩不在使用者要的位置。
   - 下限 0.01 是畫面（`fitted`）短邊的 1%：填滿 1080p 輸出的畫面約 10.8 px，clip 放大時換成輸出像素會更大。比這小的框（例如偵測到的小臉、小車牌）會被拒絕；agent 要先把框放大到這個尺寸再送。`MIN_SIZE` 本 change 不改，`docs/MCP.md`「Smallest box」寫明這個限制。

- 為什麼遮罩轉角取 `−rotation`：clip 順時針轉 θ，遮罩在畫面內逆轉 θ，在輸出上就回到軸對齊；`coverage` 的轉角與 placement 都是 y 向下的順時針（`concat-core/src/mask.rs` 的 `coverage`）。
- 為什麼 placement 只在 `output-frame` 需要：`clip-picture` 與 `media-source` 都在 placement 之前，遮罩本來就跟著 clip 移動。

### placement 有 key：預設拒絕，可選 `atTime`（DD-2）

- 只對 `output-frame`：`scale`、`offsetX`、`offsetY`、`rotation` 任一有 key 且沒帶 `atTime` → 拒絕，訊息說要帶 `atTime`。
- 帶 `atTime`：必須落在 `[clip.start, clip.start + clip.duration]`，否則拒絕；`at = (atTime − start) / duration`，每個 placement 屬性取 `Clip::value_at(property, at)`（沒 key 的屬性取常數，與渲染同一套 key 內插）。stretch 不能設 key，取常數。
- 沒有 key 時帶 `atTime`：照常換算，時間只檢查範圍。
- 結果只在該時間對準；其他時間遮罩跟著 clip 的 placement 動（這就是遮罩在 `clip-picture` 的本意）。逐 key 換算是 Non-Goal。

### 其他拒絕條件

| 情形 | 為什麼 |
| --- | --- |
| clip 不存在 | agent 要知道寫入沒發生；與其他指令「不存在就 no-op」不同，因為這個指令的唯一目的就是寫入 |
| clip 不是 Video 或 Image（Layer、SoundLayer、Transition、Audio、Text、Shape、章節 overlay） | a1.4：Layer 沒有 `clip-picture`；Text 的 still 會因字形外擴而變大（`overscan`），指令層算不出它的 `fitted` |
| 素材沒有已知的寬高 | 算不出 `fitted` |
| `x0 >= x1` 或 `y0 >= y1` | 空框 |
| 框與該空間的畫面完全沒有重疊（DD-4） | 這樣的遮罩會把整個 clip 遮掉；多半是偵測錯位或空間用錯，agent 應拿到錯誤而不是看到畫面消失 |
| 遮罩的 `maskX`、`maskY`、`maskWidth`、`maskHeight`、`maskRotation` 有 key | keyed property 的 key 取代常數（keyframes），寫進常數畫面不會變 |
| `media-source` 用在 stabilize 的 clip | 穩定化在 crop 之前逐格重新取樣素材，素材上的點每格落在畫面不同位置 |
| 非有限數值 | 與其他指令一樣回 `NotANumber` |

錯誤以新的 `CommandError::MaskRect { reason }` 回傳，`Display` 就是 reason 句子（與 `CannotMerge` 同一形式），MCP 會原文轉給 agent，專案不變。

### 程式放在哪裡

- `concat-project/src/mask_rect.rs`（新）：`MaskRect`、`MaskSpace`、`MaskUnit`、`Placement` 與純函式 `to_mask`，不碰 `Project`，方便逐案測試。
- `concat-project/src/commands/mask_rect.rs`（新）：從專案取 clip、素材、輸出尺寸與時間，呼叫 `to_mask`，寫入 `Clip.mask`。
- `concat-project/src/commands/mod.rs` 只新增：`mod mask_rect;`、`Command::SetClipMaskRect`、`CommandError::MaskRect`、路由與 `has_non_finite` 分支。
- `concat-core/src/mask.rs` 只新增 `fitted_picture`；`concat-render/src/plan.rs` 只新增測試。

### DD-3：`clip_mask` 的 circle 預設照舊

`clip_mask` 只帶 `shape` 時，缺的欄位一律取 `ClipMask::default()`（circle 的值），例如 rectangle 會是 0.66×0.66 而不是 0.8×0.5（clip-mask spec「Per-shape starting box and field defaults」）。本 change 不改它；`setClipMaskRect` 不經過這條路（它從 `ClipMask::of(shape)` 開始），所以不受影響。`docs/MCP.md` 的新段落寫明這一點，讓 agent 知道兩者的差別。

### DD-4：框完全落在畫面外就拒絕，部分在外照收

- 判斷在換算之前、在框自己的空間與單位裡做。「畫面」依空間而定：`output-frame` 是輸出畫面 `0..W × 0..H`；`clip-picture` 是 `Geometry.fitted`，中心原點，`−fw/2..fw/2 × −fh/2..fh/2`；`media-source` 是素材原始尺寸 `0..素材寬 × 0..素材高`（crop 之前）。`fraction` 時同一範圍除以該空間的寬高。
- 兩軸都要有正寬度的交集才算重疊：`x0 < 右緣 且 x1 > 左緣`，y 同理。只貼著邊緣（交集寬度為 0）算**沒有**重疊，因為這樣的框保留不到任何像素，遮罩一樣把整段遮掉。
- 部分在外的框照收，行為不變：打碼框常貼著畫面邊緣，換算後的遮罩只在畫面內有作用。
- 錯誤訊息寫出畫面名稱、像素尺寸與框所用單位下的 x、y 範圍，agent 不必另外查尺寸就能改正。
- 為什麼不改成只檢查換算後的遮罩範圍（±2）：那個範圍是為了讓遮罩數值可存，兩個畫面邊長內的框（例如 output-frame px `[3000,100,3200,300]`，`x = 1.1146`）都在範圍內，抓不到這種錯。
- 已知限制：`media-source` 以整個素材為畫面，框落在素材內、但完全在 crop 掉的區域時不會被這條擋下。這是指令要求的定義；要擋需改用 crop 後的矩形，留待之後。

## Implementation Contract

- **行為**：`edit_apply` 帶 `{"op":"setClipMaskRect", ...}` 成功時，回傳的 summary 裡該 clip 有 `rectangle` 遮罩；之後 `preview_frame` 在要求的矩形內顯示畫面、矩形外不顯示（`invert` 時相反），邊界與要求相差 ≤ 1 px。一次 `edit_undo` 回到之前的遮罩（或沒有遮罩），`edit_redo` 再套回。
- **介面**：`Command::SetClipMaskRect { clip_id: String, rect: MaskRect, space: MaskSpace, unit: MaskUnit, at_time: Option<f64>, shape: Option<MaskShape>, invert: Option<bool> }`，serde 線上名稱 `setClipMaskRect`、`clipId`、`rect`、`space`、`unit`、`atTime`、`shape`、`invert`；`MaskSpace` 線上 `output-frame`／`clip-picture`／`media-source`，`MaskUnit` 線上 `px`／`fraction`。純函式 `mask_rect::to_mask(&RectInput) -> Result<ClipMask, String>`（`RectInput` 帶齊素材尺寸、crop、flip、輸出尺寸、placement）。
- **失敗**：上節的每種情形回 `CommandError::MaskRect { reason }`，句子各不相同、說出原因與下一步；專案與 undo 歷史不變。非有限數值回 `NotANumber`。
- **檔案**：只寫 `Clip.mask`（既有欄位）；沒有用到這個指令的文件讀寫逐位元組不變。
- **驗收**：
  - `cargo test -p concat-project mask_rect` 斷言 spec 的換算表逐列相符（三種空間 × px／fraction；填滿、fit、crop、flip、scale＋offset、rotation、stretch），以及每種拒絕、DD-2 的兩條路、undo／redo、round-trip。
  - `cargo test -p concat-render fitted_picture` 斷言 `Geometry::of` 與 `fitted_picture` 一致。
  - `cargo test -p concat-mcp the_tool_list_fits_an_agents_context` 通過，上限不動；記錄改動前後總長與 `edit_apply` 長度。
  - journey `mask-pixel-rect.json` 以 headless 實跑 PASS（fit、fill＋位移、旋轉、`media-source`＋flip 各一例，`diff` 的 `bbox` 與要求的矩形每邊相差 ≤ 1 px）；對照組（換算改壞的建置）同一 journey FAIL。
  - `git diff main -- src/crates/concat-mcp/src/tools.rs src/crates/concat-project/src/commands/mod.rs src/crates/concat-api/src/message.rs` 沒有刪除行。

## Risks / Trade-offs

- [`MediaItem.width/height` 與解碼後的尺寸不同，例如手機直拍帶旋轉 metadata] → 未驗證（[UNVERIFIED]）probe 回報的是顯示方向；`FrameClip` 用同一份資料，兩者一致。若不同，fit 的比例錯，journey 量得出來。
- [`Geometry::of` 用 f32、指令層用 f64] → 誤差遠小於 1 px；journey 量實際畫面。
- [預覽以較小解析度解碼素材] → `fitted` 只看比例與輸出尺寸，四捨五入最多差 1 px。
- [placement 有 key 時遮罩只在 `atTime` 對準] → 這是 DD-2 的選擇；回覆與 MCP.md 寫明，逐 key 換算留給 mask-tracking。

## Migration Plan

無資料遷移。新指令只新增；舊建置讀到用新指令寫出的文件時，看到的是一般 `ClipMask`，照常顯示。
