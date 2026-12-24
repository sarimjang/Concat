## Context

C1 提供 `ui-targets` 的身份與半開可見區間，S3 提供策略與視角角色，VC1 提供跨鏡連續候選。`source_map`、`Clip::source_time_at`、`timeline_time_of` 與 `mask_rect` 是既有的時間與座標權威。D1 只規劃候選，不提交。

## Goals / Non-Goals

**Goals:** 可審閱的鏡頭與構圖候選；來源運動與新增鏡頭運動分開；鎖鏡與推近分明；平面素材誠實；必要上下文保住；拒絕有理由。

**Non-Goals:** 不改 C1／S3／VC1／E8；不寫時間軸、不渲染、不改 MCP／API／時間映射／幀格；不新增依賴；不假造 3D、折射或缺失視角。

## Decisions

1. **兩種運動分開**：每個候選回報來源位移與新增鏡頭位移；鎖鏡時相機位移恰為零。
2. **鏡頭種類分明**：`Locked`、`Follow`、`PushIn`、`PullOut`、`Pan`、`Hold`、`Return`；`PushIn` 另標 `Digital`、`Optical` 或 `Dolly`，二維放大只能是 `Digital`。
3. **平面素材**：只有 2D 圖層時，環繞只能表示為平面位移或透視近似；不足即 `NeedsLayers` 或 `StaticComposition`，不得回 `Orbit`。
4. **只消費 C1**：以目標鍵與可見區間為輸入；不重做定位或遮罩；同名歧義回安全構圖或停止。
5. **上下文優先**：完整選項、被遮罩內容、4:3 置入 16:9、直式、裁切翻轉、變速與字幕干擾下，若必要上下文保不住即拒絕。
6. **隱私**：未授權目標不得回傳，錯誤與不存在一致。
7. **有界**：解析度上限與成本由呼叫端宣告；每案候選數有上限。
8. **決定性**：固定排序，同輸入相等。

## Implementation Contract

只新增 `concat-project` 模組與匯出；不改熱點語意、不新增 MCP／API。不得 `unsafe`、`allow` 或新依賴。

## Risks / Trade-offs

- 單一 2D 畫面無法完全分離來源與相機運動；以分開回報與不確定表示。
- C1 身份誤配會傳下來；以歧義拒絕處理。
- 遮擋或裁切下安全區不準；寧可拒絕。
- 未驗真實素材或觀眾效果。

## Migration Plan

純加法，無格式遷移；移除模組即回舊行為。

## Open Questions

- 解析度上限與候選數由誰給？本版由呼叫端宣告，不設隱藏常數。
