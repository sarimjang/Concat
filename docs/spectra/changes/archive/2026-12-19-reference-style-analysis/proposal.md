## Why

我們已能描述、規劃與比較自己的剪輯，但還沒有能力從一支**已授權**的參考影片整理風格特徵。沒有它，學習只能靠人工筆記；若直接把參考片的時間軸當模板，又會失去原創性並誤把一支片當成受眾偏好。

## What Changes

- 新增唯讀 `reference-style-profiles`：從已授權的參考素材整理可量測的風格特徵（鏡頭長度分布、節奏、轉場、運動、構圖、色彩、聲音），並與推測分開。
- 每項特徵附來源、樣本數、信心、反例與限制；單一參考不得宣稱普遍風格或受眾偏好。
- 只輸出特徵與版本化 profile，不輸出可套用的剪點序列或時間軸模板。
- 未授權素材拒絕；不保留、不再散布畫面。

## Non-goals

不改 S1 的觀測規則、不改 S3 的策略或排序、不改 B1 的節拍、不改 Q1 的量測；不生成影片、不渲染、不寫時間軸；不改 MCP／API 熱點、時間映射或幀格；不新增依賴；不訓練模型、不判斷觀眾喜好。

## Owns

- `reference-style-profiles`

## References

- `video-evidence`、`editing-strategies`、`beat-maps`、`render-diagnostics`。

## Capabilities

### New Capabilities

- `reference-style-profiles`: 把已授權參考素材整理成可反證、分開量測與推測的版本化風格特徵。

### Modified Capabilities

無。

## Impact

新增 `src/crates/concat-project/src/reference_style.rs` 與 `reference_style/tests.rs`；`src/crates/concat-project/src/lib.rs` 僅追加模組匯出。純 Rust、本機唯讀，無新依賴、無對外 API／MCP／專案格式異動。
