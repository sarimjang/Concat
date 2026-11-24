## Context

RemoveClips 已在刪除前取得 background_lane，close_gaps 處理同軌位移，follow_main 處理其他軌及 markers。現有 a_ripple_delete_on_the_main_lane_moves_the_chapters_under_the_overlay 測試明確保留 12 秒 overlay，即使影片剩 8 秒。這次改的是文件中的 overlay.duration，不是已經依內容裁切的畫面計算。

## Goals / Non-Goals

In scope：原主軌畫面被連動 ripple 刪除後，overlay 尾端上限、全部刪光、同一步 undo/redo 與保存。
Out of scope：proposal 所列項目；不更動其他 clip 類型或 Timeline::duration，不在共用 follow_main 對所有 Removed 套用新規則。

## Decisions

### 僅在刪片指令收尾

RemoveClips 刪除前捕捉主軌 id 及是否真的刪掉該軌 Video/Image。只有 applied、ripple、linkage 與此條件同時成立才呼叫章節 helper；在 close_gaps/follow_main 之後執行。不能刪除後重新計算主軌，否則主軌消失時會誤將上層圖片當作原主軌。

### 裁短但不延長

收尾 helper 以原主軌剩餘 Video/Image 的最大 end 作 E，不取整個 timeline.duration（含 overlay 會自我延長），也不以其他軌音樂、標題或 PIP 的尾端取代 E。對所有剩餘 ChapterOverlay，以既有位移後 start/duration 計算 new_end=min(old_end,E)。當 new_end-start >= MIN_CLIP_DURATION，保留 start、id、track、style，將 duration 改為 new_end-start；較短 overlay 不延長。短於最小長度或原主軌已無 Video/Image 則移除，不為滿足下限把尾端撐回 E 之後。

### 沿用既有裁尾語意

縮短 clip 時沿用既有尾端 trim 的 key/fade 處理 helper／慣例，避免 key 的時間點因 duration 改變而被無意拉伸；不重新執行 ripple。原 RemoveClips 由 Editor 整體 snapshot 記 undo，所以不額外發送指令。Overlay 為畫面生成物，沒有 source_start 遷移。

## Implementation Contract

1. 12 秒原主軌由三段 4 秒畫面構成，刪中段 ripple/linkage 後 full overlay 0–12 變 0–8，timeline 長度由剩餘全部 clip 自然算得；沒有其他尾端內容時為 8。原主軌全刪，所有章節 overlay 移除，其他軌音訊／圖片仍依原 linkage 規則，不因本 helper 移除。
2. 原 overlay 0–6、E=8 時保持 6；分割 overlay 各依位移後 span 裁尾，保留原 style；無有效 span 的部分移除。所有 clip 時間均為 timelineTime。浮點界線沿用 MIN_CLIP_DURATION 與既有 epsilon，測試不接受超出 E。
3. linkage=false、ripple=false、只刪非主軌、未知 id／空選取、不刪畫面只刪同軌其他種類，overlay 內容與起訖保持原有行為。改速／trim／插入仍走原規則，不擴散此修正。
4. 同一次 undo 恢復影片、overlay、marker 的完整狀態；redo 重套。保存重開後 span／移除結果一致。測試涵蓋同時刪多軌、主軌刪光但上層仍有圖片，防止重新挑主軌。
5. 修改既有預期值並先取得行為失敗，再做窄範圍實作。從 src、scratch HOME、既有 CARGO_HOME、nice19、offline/locked、j4 跑 concat-project 與 workspace；最後 verify-concat 用合成畫面實測 summary duration、overlay span、undo/redo、save/reopen，無模型／網路下載。

## Risks / Trade-offs

- 其他軌有更長音樂／標題時 timeline 長度仍會更長 → 這是那些內容的長度，不改全域算法。
- 手動較短 overlay 的時間意圖 → 永不延長，僅裁掉超過原主軌新結尾的部分。
- key 與 fade 隨長度變化 → 重用既有裁尾處理，不重寫時間換算。

## Open Questions

使用者已同意縮短、刪光移除與 Undo；無待決產品問題。
