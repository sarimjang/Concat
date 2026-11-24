## Why

主軌 ripple 刪除後，章節進度條仍保留原長度，使時間軸顯示到已無影片的尾端。使用者同意進度條跟著剩餘影片縮短；影片全刪光時移除，Undo 一起恢復。

## What Changes

- linkage 開啟、RemoveClips 使用 ripple 並刪除原主軌畫面片段時，在既有位移之後裁短 chapterOverlay 尾端至原主軌剩餘畫面結尾。
- 不延長本來較短的 overlay；裁短後無有效長度或原主軌沒有畫面時移除。
- 裁短／移除屬原刪片同一筆 undo，不改一般時間軸長度算法。

## Owns

chapter-overlays：Timing like any clip 的主軌連動刪除例外。

## References

clip-timing：既有 background_lane、linkage、RemoveClips 與位移規則。

## Non-goals

改速、trim、非 ripple 刪除、linkage 關閉、非主軌刪除；修改 marker 映射或輸出渲染；延長手動縮短的 overlay；改公開 API/schema；新 UI；自動 commit／push。

## Capabilities

### New Capabilities

無。

### Modified Capabilities

- `chapter-overlays`：章節進度條儲存長度隨主軌連動刪除縮短，全部刪除時一併移除。

## Impact

- src/crates/concat-project/src/commands/clips.rs：RemoveClips 在原主軌判定後接入 overlay 收尾，不改共用 follow_main 以免影響 trim／改速。
- src/crates/concat-project/src/commands/chapter_overlay.rs：封裝尾端限制與無有效 span 的移除。
- src/crates/concat-project/src/chapter_overlay.rs：更新既有 ripple 案例並增加邊界、Undo 與文件往返測試。
- .claude/skills/verify-concat/features/journeys/ 下新增專用 journey，驗證實際 engine 回覆／保存／重開及 undo。不需外部素材。
