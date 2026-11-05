## Why

使用者用 Claude 經 MCP 剪 YouTube，自己不手動剪，很多畫面要打碼。現在 agent 偵測到一個像素框之後，要自己把它換成 `ClipMask` 的 `mask-units`：手寫 `x=((x0+x1)/2-960)/1920`、`w=(x1-x0)/1080` 這類公式（concat-egy.3.4）。這些公式只在素材剛好填滿 1920×1080 輸出時才對；素材比例不同（留黑邊）、有 crop、flip、縮放、位移或旋轉時都會錯，因為遮罩是畫在 clip 自己的畫面（`clip-picture`，尺寸為 `Geometry.fitted`）上，不是畫在輸出畫面上（BOUNDARIES a1、a1.2）。自動打碼的後續工作（concat-egy.6.2、6.5、6.6）都要把偵測框直接寫回遮罩，需要先有一個帶明確座標空間與單位的入口。

## What Changes

- 新編輯指令 `setClipMaskRect { clipId, rect: {x0, y0, x1, y1}, space, unit, atTime?, shape?, invert? }`：`space` 是 `output-frame`、`clip-picture`、`media-source` 之一，`unit` 是 `px` 或 `fraction`（BOUNDARIES a1.1）。指令在命令層把矩形換算成既有 `ClipMask` 的 `x`、`y`、`width`、`height`、`rotation`，一律以 `Geometry.fitted` 為準（a1.2），寫入 `Clip.mask`。檔案格式不變。
- `output-frame` 的換算取決於 clip 的 placement（scale、offset、rotation、stretch）。placement 有 key 時，沒帶 `atTime` 就拒絕並說明原因；帶了 `atTime`（`timelineTime` 秒）就用該時間的 placement 換算（DD-2）。
- `media-source` 先反做 crop、再套 flip（與 vision-analysis 的 `Mapping::frame_of` 同一順序）。
- 只接受有媒體的畫面 clip（Video、Image）；Layer 等沒有 `clip-picture` 的 clip 一律拒絕（a1.4）。其他拒絕情形見 design。
- 一次 undo 還原、一次 redo 重做。
- MCP：不新增工具，agent 經 `edit_apply` 的 `setClipMaskRect` 使用；`clip_mask` 不變，它只帶 shape 時套用 circle 預設值的現況照舊記錄（DD-3）。`docs/MCP.md` 補一段說明。
- 新 verify-concat journey 以 `preview_frame` 量測遮罩邊界，與要求的矩形相差不超過 1 px。

## Owns

- `clip-mask`（以 ADDED requirement 寫入像素矩形入口；既有 requirement 不改）

## References

- `preview-rendering`：`output-frame` 的定義（時間軸 `video.width × video.height` 像素格）
- `vision-analysis`：`media-source` 的換算沿用 `Mapping` 的順序（反做 flip、反做 crop 的逆向）
- `keyframes`：placement 的 key 在 `atTime` 的值（`Clip::value_at` 的 key 內插）；遮罩數值有 key 時的處理（keyed property 的 key 取代常數）

## Non-goals

- Layer 遮罩（屬 effect-layer-mask，BOUNDARIES #6；a1.4）
- 改檔案格式或 `ClipMask` 的欄位語意
- raster 遮罩（region-matte）
- 追蹤（mask-tracking）
- 改 MCP `clip_mask` 現有的預設值（DD-3，只記錄）
- 新增 MCP 工具（工具清單有大小上限，見 design）
- 逐 key 換算（placement 有 key 時，每個 key 各換一個遮罩 key）；Text、Shape、章節 overlay 的遮罩換算
- 其餘見 design.md 的 Goals / Non-Goals

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `clip-mask`: 新增以像素矩形與明確座標空間設定遮罩的指令、換算規則與拒絕條件

## Impact

- `src/crates/concat-project/src/mask_rect.rs`（新）：矩形、空間、單位的型別與純函式換算
- `src/crates/concat-project/src/commands/mask_rect.rs`（新）：`setClipMaskRect` 的套用與拒絕
- `src/crates/concat-project/src/commands/mod.rs`：只新增（模組宣告、variant、`CommandError` variant、路由、`has_non_finite` 分支）
- `src/crates/concat-project/src/lib.rs`：只新增模組宣告與匯出
- `src/crates/concat-core/src/mask.rs`：只新增函式 `fitted_picture`（`Geometry.fitted` 與置中位置的同一算式，供 concat-project 使用）
- `src/crates/concat-render/src/plan.rs`：只新增測試，斷言 `Geometry::of` 與 `fitted_picture` 一致
- `docs/MCP.md`
- 新 journey `.claude/skills/verify-concat/features/journeys/mask-pixel-rect.json`
- 預估 diff 900–1,300 行（含 spec 文件與測試；估計值，收尾時以 git diff --shortstat main 實測記入 tasks）
