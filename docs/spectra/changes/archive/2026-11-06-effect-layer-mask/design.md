## Context

效果層（`ClipKind::Layer`）是沒有媒體的 clip，它的效果鏈跑在下方所有 lane 合成出來的整個畫面上（spec effect-layers「GPU treatment application over the stack beneath」）。現況：

- `updateClip.patch.mask` 對 Layer 照樣寫入 `Clip.mask` 並存檔，但 `flatten_timeline_in` 為 Layer 建 `ExportClip` 時只帶 fades、effects、opacity，`mask` 取空預設。
- `build_timeline` 把 Layer 解析成 `Treatment { start, end, track, effects, strength, ramp_in, ramp_out }`，沒有遮罩欄位。
- 每格由 `live_treatments`（輸出）與 `preview_sources_of`（暫停預覽）各自手寫一份 `PlannedTreatment { track, effects, strength }`。
- `WgpuCompositor::prepare` 把下方畫面畫進 pooled texture、跑效果，strength 小於 1 時以 `push_pooled` 疊一張全畫面 quad，quad 的遮罩寫死 `MaskUniform::NONE`。
- 一般 clip 的 `shape-mask` 在 GPU quad 內由 `mask_coverage` 乘進 alpha，與 `concat_core::mask::coverage` 逐行相同。

實測（2026-11-06，本機 GPU）：一張 64×36 漸層畫面，經「畫進 pooled texture 再以 opacity 1 畫出」與直接畫出逐位元組相同；strength 1e-6 的混合路徑也逐位元組相同。所以「遮罩外與沒有效果層時逐像素相同」可以走既有的混合路徑達成。

## Goals / Non-Goals

**Goals:**

- Layer 帶 `layer-mask`：效果只作用於遮罩區域，遮罩外的像素與沒有該 Layer 時相同。
- 沒有 mask、有 mask、空遮罩三種狀態在輸出畫面上可區分。
- 遮罩的 key（`maskX` 等）在 Layer 上照常隨時間變化。
- 預覽與輸出用同一段程式算出每格的 treatment。
- 沒有 Layer 遮罩的專案輸出逐格不變（golden S1–S7）。

**Non-Goals:**

- CPU compositor（`reference`，只在 cfg(test)）套用 treatment 或遮罩。
- raster region-matte、OCR、GUI 的 Layer 遮罩編輯、新增 MCP 工具。
- Layer 的 opacity key 與 placement（scale、offset、rotation、stretch）。現況不生效，本 change 不改。
- 改 `ClipMask` 檔案格式或欄位語意；改 Video、Image、Text、Shape clip 的遮罩行為。

## Decisions

### DD-5：Layer 的 clip-picture 等於 output-frame

Layer 沒有媒體，也沒有 `Geometry.fitted`。本 change 令 Layer 的 `clip-picture` 就是 `output-frame`：中心原點，`x` 是輸出寬的比例，`y` 是輸出高的比例，`width`、`height`、`feather` 是輸出短邊的比例（`mask-units`）。Layer 的 scale、offset、rotation、stretch 不影響遮罩，因為它們也不影響 Layer 本身。遮罩的「一個像素」是一個輸出像素，與一般 clip 在 scale 1、填滿畫面時相同。

替代方案：沿用 Layer 的 placement 讓遮罩可移動。不採用，因為 Layer 的 placement 在渲染時沒有任何意義，引入只為遮罩服務的變換會讓 agent 多一個要算的空間。

### 三種狀態與空遮罩的表示

- 沒有 mask（`Clip.mask` 為 `None`）：作用於整個畫面，與現況相同。
- 有 mask：每個輸出像素的處理量 = strength × 覆蓋率。覆蓋率用 `concat_core::mask::coverage` 的同一算式。
- 空遮罩：遮罩在輸出畫面的每個像素覆蓋率都是 0，該層不作用於任何像素。

既有 `ClipMask` 沒有「空」這個欄位，而且不改檔案格式。逐一檢查可能的表示：

| 候選 | 結果 |
| --- | --- |
| `width` 或 `height` 為 0 | 存不進去：`ClipMask::tidy` 把寬高夾到 `[0.01, 4.0]`。key 的值經 `MaskTracks::mask_at` 下限 0.001，`ShapeMask::uniform` 的半寬下限 1e-4，邊緣帶至少一個輸出像素，中心像素的覆蓋率約一半，不是 0 |
| 「opacity 為 0」 | `ClipMask` 沒有 opacity；Layer 的 `opacity` 是 strength，設 0 本來就不作用，但那是 strength 而不是遮罩，也無法和「遮罩移出畫面」一起用 key 表達 |
| 形狀完全落在輸出畫面外 | 覆蓋率由 `smoothstep` 飽和為 0，逐位元組等於未處理的畫面，不需要特例 |

因此空遮罩的標準表示是**形狀完全落在輸出畫面外、`invert` 為 false**。本 change 文件化的標準形式：`{"shape": "rectangle", "x": 2, "y": 2, "width": 0.01, "height": 0.01}`（中心在畫面中心右下兩個畫面寬／高之外，盒子只有短邊的 1%）。用 key 時，把 `maskX` 設到 2 就能讓遮罩在某段時間「關掉」。程式不為空遮罩寫特例，它是同一條算式的自然結果，所以「沒有 mask」（`None`）與「空遮罩」（`Some`，覆蓋率 0）由 `Option` 區分。

### invert 與 feather 在 Layer 上的意思

- `invert: true`：保留形狀外。在 Layer 上即「形狀外打碼、形狀內不處理」。空遮罩的形狀加上 `invert: true` 等於全畫面處理。
- `feather`：覆蓋率在邊緣帶內由 1 降到 0（帶寬 `feather × 0.5` 個短邊，至少一個輸出像素）。在 Layer 上即處理後與未處理的畫面在邊緣帶內依覆蓋率混合。

### 合成：效果之後以覆蓋率混合

`PlannedTreatment` 新增 `mask: Option<ShapeMask>`。`WgpuCompositor::prepare` 在 treatment 有遮罩時一律走「先畫下方畫面、再以 strength 畫處理後的畫面」的兩張 quad 路徑，並把遮罩 uniform 放進第二張 quad；`mask_coverage` 已經在 fragment shader 內乘進 alpha。沒有遮罩時維持原本的路徑（strength 為 1 時直接以處理後的 texture 當地面），所以沒有 Layer 遮罩的專案逐位元組不變。uniform 由 `PlannedTreatment::shape_uniform(width, height)` 算，`pixel` 為一個輸出像素的短邊比例，與 `PlannedLayer::shape_uniform` 對填滿畫面的 clip 算出的值相同。

替代方案：在效果 shader 內讀遮罩。不採用：每個效果包都要改，而且混合只需要在最後做一次。

### 遮罩的 key 與時間

`Treatment` 帶 `mask: Option<ShapeMask>` 與 `mask_keys: MaskTracks`。`Treatment::mask_at(time)` 以 `passes_at` 的同一個比例 `(t − start)/(end − start)`（夾在 0..1）呼叫 `MaskTracks::mask_at`，即 keyframes 的 `clipFraction`。flatten 只帶 `mask*` 的 key，Layer 的其他 key 不進 `Treatment`，維持現況不生效。`Clip.mask` 為 `None` 而有 mask key 時，與一般 clip 相同，畫面不加遮罩。

### 預覽與輸出共用 planned_at

新增 `Treatment::planned_at(time) -> PlannedTreatment`，`live_treatments` 與 `preview_sources_of` 都改用它，刪掉兩份手寫的 `PlannedTreatment`。預覽與輸出的遮罩因此由同一個函式算出。

### setClipMaskRect 接受 Layer（concat-egy.6.10）

本 change 原本不做這件事，因為既有測試 `commands::mask_rect::tests::a_clip_without_a_picture_has_no_box` 斷言 Layer 的 `output-frame` 框會被拒絕。那條斷言是 mask-pixel-rect 依 BOUNDARIES a1.4「Layer 的空間未定義」加的；DD-5 定義了這個空間，指揮官授權把 Layer 移出該測試的拒絕清單（concat-egy.6.10），其他 kind 的拒絕斷言保留。

規則：

- Layer 的畫面就是輸出畫面。`commands::mask_rect::apply` 對 Layer 把「媒體尺寸」設成輸出尺寸，crop 為 0、不翻轉、placement 為 `Placement::IDENTITY`，再走同一個 `mask_rect::to_mask`。`fitted_picture(output, 無 crop, output)` 的 fitted 等於輸出、corner 為 (0, 0)，所以 `output-frame` 的換算就是 `x = ((x0+x1)/2 − W/2)/W`、`y = ((y0+y1)/2 − H/2)/H`、寬高除以 `min(W, H)`，與 `concat-core/src/mask.rs` 和下面的公式一致；`clip-picture` 是同一個畫面、原點在中心。換算程式不為 Layer 加分支。
- **Layer 的 placement 不讀。** scale、offset、rotation、stretch 與它們的 key 不影響 Layer 的遮罩（DD-5），所以 mask-pixel-rect DD-2「placement 有 key 時 `output-frame` 要帶 `atTime`」對 Layer 不適用：Layer 不需要 `atTime`；給了 `atTime` 仍檢查是否在 Layer 的時段內，但不影響結果。
- `media-source` 拒絕，訊息說明 Layer 沒有素材，建議改用 `output-frame`。
- 其他拒絕照舊：框完全在畫面外（畫面為輸出畫面）、遮罩數值有 key、`linear`／`mirror`、空框、超出 `ClipMask` 能存的範圍。undo／redo 照舊是一步。
- 拒絕非畫面 clip 的訊息仍以「Only a video or a still」開頭（Text、Shape、Transition、ChapterOverlay 的既有斷言靠它），改寫為不再把 layer 列進「沒有畫面」的清單，並補上 sound layer。
- Video、Image 的換算與拒絕順序不變。

agent 要寫 Layer 遮罩時以 `setClipMaskRect` 的 `output-frame` 像素框為主；直接用 `clip_mask`（或 `updateClip.patch.mask`）時，`output-frame` 像素框 `(x0, y0)-(x1, y1)` 在 W×H 時間軸上的換算是：`x = ((x0+x1)/2 − W/2)/W`、`y = ((y0+y1)/2 − H/2)/H`、`width = (x1−x0)/min(W,H)`、`height = (y1−y0)/min(W,H)`、`rotation = 0`。兩者都寫在 `docs/MCP.md`。

### 程式放在哪裡

- concat-export：`flatten.rs` 的 Layer 分支加兩個欄位；`resolve.rs` 的 `Treatment` 加欄位與兩個方法；`lib.rs` 改兩處呼叫並宣告新測試模組 `layer_mask_tests.rs`。
- concat-render：`plan.rs` 的 `PlannedTreatment` 加欄位與 `shape_uniform`；`gpu.rs` 的 `prepare` 與 `push_pooled` 帶遮罩。
- concat-project（concat-egy.6.10）：`commands/mask_rect.rs` 的 `apply` 對 Layer 換掉媒體、crop、翻轉與 placement；`mask_rect.rs` 只補模組說明。
- 熱點檔 `concat-mcp/src/tools.rs`、`concat-api/src/message.rs` 不動；`concat-project/src/commands/mod.rs` 只新增 `SetClipMaskRect` 的說明行（`edit_schema` 會回傳），不改既有行。concat-host 只新增測試：預覽走 concat-export 的 `preview_sources_of`，不需改程式。

## Implementation Contract

**Behavior**：一個 Layer clip 帶 `pixelate` 與矩形 `mask` 時，輸出與 `preview_frame` 都只在矩形內打碼，矩形外與刪掉該 Layer 的畫面逐像素相同；沒有 mask 時全畫面打碼；空遮罩時整個畫面與沒有該 Layer 時相同；`invert` 改為打碼矩形外；`feather` 讓邊緣漸變；`maskX` key 讓遮罩隨時間移動。

**Interface / data shape**：
- `ExportClip`（Layer）：`mask: Option<ClipMask>` 為文件中的 `Clip.mask`；`animation` 只含 `mask*` 屬性的 key。
- `Treatment { …, mask: Option<ShapeMask>, mask_keys: MaskTracks }`；`Treatment::mask_at(Rational) -> Option<ShapeMask>`；`Treatment::planned_at(Rational) -> PlannedTreatment`。
- `PlannedTreatment { track, effects, strength, mask: Option<ShapeMask> }`；`PlannedTreatment::shape_uniform(u32, u32) -> MaskUniform`。
- 檔案格式、RPC 不變。MCP schema 只有 `setClipMaskRect` 的說明文字多了 Layer 的用法（concat-egy.6.10），欄位與型別不變。

**Failure modes**：沒有新的錯誤。遮罩數值異常沿用 `ClipMask::tidy` 與 `ShapeMask::uniform` 的既有處理。沒有 GPU 時沿用 `NO_RENDERER`。

**Acceptance criteria**：
- `cargo test -p concat-export layer_mask` 的合成測試：遮罩內改變、遮罩外逐位元組等於沒有 treatment；沒有 mask 全畫面改變；空遮罩整格逐位元組相同；`invert` 反過來；`feather` 邊緣帶有中間值；`maskX` key 在兩個時間點的遮罩位置不同。
- `cargo test -p concat-export` 的 flatten 測試：Layer 帶 mask 與 mask key；複製（`DuplicateClips`）後的 Layer 也帶。
- `cargo test -p concat-host --test export` 的端到端測試：同一時間點的輸出與 `preview_frame` 的遮罩邊界相差 ≤ 1 px。
- journey `layer-mask.json` headless 實跑 PASS；拿掉 flatten 的遮罩接線後 FAIL。
- golden S1–S7 對 `~/concat-golden/sync-20261105` 全部 PASS。

**Scope boundaries**：只改 effect-layers 的 Layer 管線與其文件；clip-mask 只限 `setClipMaskRect` 接受 Layer（concat-egy.6.10）。keyframes、vision-analysis 只引用。

## Risks / Trade-offs

- [空遮罩是約定而不是欄位] → 文件化標準形式並以測試鎖住「覆蓋率 0 時逐位元組相同」；若日後需要明確欄位，要改檔案格式，另開 change。
- [有遮罩的 treatment 在 strength 1 時多一次全畫面繪製] → 只發生在帶遮罩的 Layer 上；沒有遮罩的路徑不變。
- [agent 仍需自己換算像素框] → 已由 `setClipMaskRect` 接受 Layer 解決（concat-egy.6.10）；`docs/MCP.md` 保留公式當補充。
- [Layer 的 placement 不影響遮罩] → 與 Layer 本身不受 placement 影響一致，寫進 spec。
