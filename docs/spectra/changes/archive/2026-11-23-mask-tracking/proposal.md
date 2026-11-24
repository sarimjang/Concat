## Why

固定矩形遮罩在目標視窗移動時，必須切出大量短片段或以聯集大框過度遮蔽畫面。`concat-vision` 已有 Shi-Tomasi 角點與金字塔 Lucas-Kanade 光流基元，`keyframe-time-precision`、`mask-pixel-rect` 與 `effect-layer-mask` 也已完成並 archive，現在可補齊「給定初始矩形框 → ROI 光流追蹤 → 簡化並寫入遮罩關鍵影格」的端到端能力，解決 `concat-egy.6.6`。

## What Changes

- 在 `concat-vision` 新增區域平移追蹤模組，重用既有 `Pyramid::of`、`Pyramid::flow` 與 `Pyramid::corners` 在 ROI 內追蹤目標矩形的逐幀位移，並提供明確的追蹤遺失／遮擋拒絕條件與 Douglas-Peucker 軌跡簡化。
- 在 `concat-api` 新增背景追蹤工作 RPC（`maskTrack.start`、`maskTrack.status`、`maskTrack.cancel`），依既有 `ocr.*` 背景工作生命週期模式透過 `concat-host` 的解碼管線取樣，產出不改動專案文件的追蹤結果與覆蓋／遺失報告。
- 在 `concat-project` 新增單一可復原編輯指令 `applyMaskTrack`，先完整驗證目標 clip（v1 限定常速 1× 且對齊輸出幀格之 `Video` 或 `Layer`、無 placement keyframe、未開啟穩定化、追蹤全程覆蓋目標區間且無遺失），再原子寫入 `Clip.mask` 與 `maskX`／`maskY` 關鍵影格。
- 在 `concat-mcp` 新增 `mask_track` 工具並於 `version` 宣告 `mask-tracking` 能力，同時維持 MCP `tools/list` 總大小低於 150,000 bytes 上限。

## Owns

- `mask-tracking`（新 capability）

## References

- `vision-analysis`（沿用既有 `Pyramid`、`flow`、`corners` 與 `stabilize-space` 內部限制）
- `keyframes`（沿用 `clipFraction` 與 `KeyTolerance` 半幀容差）
- `clip-mask`（沿用 `ClipMask`、`mask-units`、`setClipMaskRect` 座標空間與轉換規則）
- `effect-layers`（支援對 `Layer` 寫入 `layer-mask` 與關鍵影格）
- `media-frames`（沿用 `concat-host::frames::each` 解碼與來源時間取樣）
- `time-mapping`（沿用唯一引擎映射 `Clip::source_time_at`／`Clip::timeline_time_of`，不解決 `concat-egy.3.15`）

## Non-goals

- OCR 或自動偵測初始框（任何呼叫者皆可提供 `media-source` 或 `output-frame` 的初始矩形 seed）
- 更改全域時間對齊政策（`concat-egy.3.15` 維持待決，不改 `source_map` 或 export 幀格量化行為）
- 縮放、旋轉、仿射或透視形變追蹤（v1 僅支援剛性平移 `translation-only`，寬高保持初始框大小）
- 變速（非 1×、曲線變速、freeze）或非輸出幀格對齊 clip 的追蹤套用（v1 明確拒絕並說明條件）
- 追蹤中途遺失仍部分套用（v1 採全區間原子拒絕，避免無聲漏遮）
- 引入新的機器學習／ONNX 追蹤模型或外部網路呼叫
- 新增桌面 GUI 追蹤操作面板

## Capabilities

### New Capabilities

- `mask-tracking`: 給定初始矩形框與時間範圍，以純 CPU ROI Lucas-Kanade 光流執行平移追蹤、回報遺失與關鍵影格簡化結果，並以單一可復原編輯指令將軌跡寫入 `Video` 或 `Layer` 片段的 `clip-picture` 遮罩與 `maskX`／`maskY` 關鍵影格。

### Modified Capabilities

<!-- 無既有 capability 的 requirement 變更 -->

## Impact

- `src/crates/concat-vision/src/track_region.rs`（新增 ROI 追蹤器、遺失判定與軌跡簡化）
- `src/crates/concat-vision/src/stabilize/track.rs`（必要時開放供 crate 內重用的低階型別或 ROI 角點輔助，不改變既有穩定化行為）
- `src/crates/concat-vision/src/lib.rs`（匯出 `track_region` 模組）
- `src/crates/concat-host/src/frames.rs`（消費既有 `each` 解碼介面，不改其既有契約）
- `src/crates/concat-project/src/commands/mask_track.rs`、`src/crates/concat-project/src/commands/mod.rs`（新增 `ApplyMaskTrack` 指令與原子驗證寫入）
- `src/crates/concat-api/src/mask_track.rs`、`src/crates/concat-api/src/message.rs`、`src/crates/concat-api/src/contract.rs`、`src/crates/concat-api/src/lib.rs`（新增 `maskTrack.*` RPC 與 capability 宣告）
- `src/crates/concat-mcp/src/tools.rs`、`src/crates/concat-mcp/src/backend.rs`（新增 `mask_track` MCP 工具與版本能力檢查）
