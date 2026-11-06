## Why

使用者用 Claude 經 MCP 剪 YouTube，畫面上很多地方要打碼。效果層（`ClipKind::Layer`）是現在桌面版唯一的畫面效果入口，但它的 Treatment 一律作用於整個畫面：`Clip.mask` 寫進 Layer 會存檔，flatten 時卻被丟掉（spec effect-layers「Layer flattening for export」），`Treatment` 與 `PlannedTreatment` 也沒有遮罩欄位。結果每個打碼時段都要複製一份靜音的影片 clip，各自加 `shape-mask` 與 pixelate，幾十段之後無法管理（concat-egy.6.2）。

## What Changes

- Layer 的 `shape-mask` 成為 `layer-mask`（BOUNDARIES a4）：flatten 帶上 `Clip.mask` 與 `mask*` key，resolve 把它放進 `Treatment`，每格算出當下的遮罩放進 `PlannedTreatment`。
- GPU compositor 在效果跑完之後，以遮罩覆蓋率乘上 strength，把處理後的畫面疊回未處理的畫面。遮罩內打碼，遮罩外與沒有效果層時逐像素相同。
- Layer 的遮罩空間：`clip-picture` 等於 `output-frame`（DD-5）。遮罩以輸出畫面的寬、高、短邊計，不隨 Layer 的 scale／offset／rotation 移動。
- 三種狀態可區分：沒有 mask 是現況的全畫面；有 mask 只作用於遮罩區域；空遮罩（形狀完全落在輸出畫面外）不作用於任何像素。表示方式見 design，不改檔案格式。
- `invert` 在 Layer 上表示作用於形狀外、形狀內不處理；`feather` 讓邊緣在處理與未處理之間漸變。
- 預覽與輸出共用同一個 `Treatment::planned_at`，兩邊的遮罩一致。
- `setClipMaskRect` 這次不接受 Layer（理由見 design），另開 bd follow-up。`docs/MCP.md` 寫明如何把 `output-frame` 像素框換成 Layer 的 `clip_mask` 數值。
- （concat-egy.6.10 追加）`setClipMaskRect` 接受 Layer：`output-frame` 與 `clip-picture` 都是輸出畫面，`media-source` 拒絕，Layer 的 placement 不讀。`docs/MCP.md` 改成以 `setClipMaskRect` 寫像素框，公式留作補充。
- 新 verify-concat journey `layer-mask.json`。

## Owns

- `effect-layers`（含 Layer 遮罩空間 DD-5 與 `layer-mask` 行為，以 effect-layers 的 ADDED/MODIFIED requirement 寫入）
- `clip-mask`（只限 `setClipMaskRect` 接受 Layer，DD-5；ADDED「Pixel rectangle on an effect layer」，MODIFIED「Pixel rectangle refusals」「Pixel rectangle conversion over keyed placement」；bd concat-egy.6.10）

## References

- `clip-mask`：`ClipMask` 型別、`mask-units`、#4（mask-pixel-rect）的像素矩形 API
- `keyframes`：mask key 在 Layer 上的評估
- `vision-analysis`：cutout 不上 Layer

## Non-goals

- raster region-matte
- OCR
- CPU compositor（只在 cfg(test) 中使用，spec effect-layers「GPU-only shipped compositor」）
- 驗證未知 effect id
- 改 `ClipMask` 檔案格式或既有欄位語意；改 Video／Image／Text／Shape clip 的遮罩行為
- GUI 的 Layer 遮罩編輯
- 新增 MCP 工具
- Layer 的 opacity 或 placement key（現況不生效，本 change 不改）

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `effect-layers`: Layer 帶 `layer-mask`；flatten、resolve、每格 treatment 與 GPU 套用都帶遮罩；Known Gap「A layer/treatment has no mask or region channel」移除
- `clip-mask`: `setClipMaskRect` 接受 Layer（ADDED 一條、MODIFIED 兩條）

## Impact

- src/crates/concat-export/src/flatten.rs：Layer 的 `ExportClip` 帶 `mask` 與 `mask*` key
- src/crates/concat-export/src/resolve.rs：`Treatment` 新增遮罩欄位、`mask_at`、`planned_at`
- src/crates/concat-export/src/lib.rs：`live_treatments` 與預覽改用 `planned_at`；測試模組宣告
- src/crates/concat-export/src/layer_mask_tests.rs（新）：合成層級的測試
- src/crates/concat-render/src/plan.rs：`PlannedTreatment.mask`
- src/crates/concat-render/src/gpu.rs：有遮罩的 treatment 以覆蓋率混合
- src/crates/concat-render/src/reference.rs：測試中的 `PlannedTreatment` 補欄位
- src/crates/concat-host/tests/export.rs：輸出與預覽的端到端測試
- src/crates/concat-project/src/commands/mask_rect.rs、src/crates/concat-project/src/mask_rect.rs：`setClipMaskRect` 接受 Layer（concat-egy.6.10）
- src/crates/concat-project/src/commands/mod.rs：只新增 `SetClipMaskRect` 的說明行
- docs/MCP.md
- .claude/skills/verify-concat/features/journeys/layer-mask.json（新）
- 預估 diff 600–900 行（含文件與測試；估計值，收尾以 git diff --shortstat main 實測）
