## Why

C1 已能給出介面目標的身份與可見區間，S3 已選策略，VC1 能比較跨鏡連續；但還沒有一個能力把這些變成「鏡頭怎麼動、主體是否留得住、什麼不能推近」的構圖候選，且不把平面放大冒充真推軌。

## What Changes

- 新增唯讀 `camera-candidates`：固定、跟隨、推進、拉遠、平移、停留、返回；每個候選帶來源運動與新增鏡頭運動（分開）、解析度上限、主體與必要上下文、安全區、靜態替代與成本。
- 鎖鏡只描述物件在畫面內的位移；數位推近、光學變焦與推軌分明，二維放大不得標真推軌。
- 只有平面素材時不得假裝真環拍；圖層不足即拒絕或改靜態構圖。
- 目標不明、被遮擋、完整選項或必要上下文保不住、未授權 → 拒絕或退回已核准安全構圖。
- 只規劃，不提交，不另造座標或時間引擎。

## Non-goals

不改 C1 的定位或身份、不改 S3 策略、不改 VC1 匹配、不改 E8 分析；不寫時間軸、不渲染、不改 MCP／API 熱點、時間映射或幀格；不新增依賴；不判斷觀眾喜好或成效。

## Owns

- `camera-candidates`

## References

- `ui-targets`、`editing-strategies`、`continuity-candidates`、`reference-style-profiles`、`clip-mask`。

## Capabilities

### New Capabilities

- `camera-candidates`: 依目標身份、可見區間與策略，規劃可審閱、可拒絕的鏡頭與構圖候選。

### Modified Capabilities

無。

## Impact

新增 `src/crates/concat-project/src/camera_candidates.rs` 與 `camera_candidates/tests.rs`；`src/crates/concat-project/src/lib.rs` 僅追加模組匯出。純 Rust、本機唯讀，無新依賴、無對外 API／MCP／專案格式異動。
