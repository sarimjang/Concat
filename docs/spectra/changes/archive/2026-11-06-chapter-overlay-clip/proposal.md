## Why

使用者用 Claude 經 MCP 剪 YouTube，底部章節進度條與右上「法則 01 / 10」徽章目前由外部腳本 overlay.py 生成一大堆 title／shape 片段，每剪一次就要整批重算（concat-egy.5.4）。D-10 已決 (c)：新增一種原生 clip，渲染時依 timeline markers（timeline-markers capability，已 archive 2026-11-05）與當下的 `timelineTime` 畫出，時間軸上只有 1 個 clip，剪接或改 marker 後畫面自動正確。

## What Changes

- 新 clip kind `chapterOverlay`（`ClipKind::ChapterOverlay`）：沒有媒體，外觀存在 clip 的 `chapterOverlay` 欄位（`ChapterOverlayStyle`：顏色、條高、徽章開關與前綴）。
- 新編輯指令 `addChapterOverlayClip { trackId?, start?, duration?, style?, name? }`：預設放在畫面之上的第一條空 lane，從 0 s 蓋到目前時間軸的尾端；`updateClip` 的 patch 新增 `chapterOverlay`（整份替換，只有章節 overlay clip 接受）。
- 渲染：章節取自該時間軸 `kind == chapter` 的 marker，依時間排序；每章是 `[marker, 下一個 marker)` 的半開區間，最後一章結束在「overlay clip 的尾端」與「其他 clip 的最晚尾端」中較早者。在 clip 的時間範圍內，底部畫出依章節長度分段的進度條（標籤、目前章節高亮、已過章節填滿、目前章節依章內進度從左填色），右上畫「前綴 N / 總數」徽章。沒有章節 marker 時什麼都不畫。
- 預覽與輸出共用同一條路徑：concat-host 的 titles 把一個 overlay clip 在 flatten 時展開成每章兩張整格 still（靜態的一張，加一張以 `shape-mask` 的 `maskX` key 從左揭露的填滿版），所以兩邊逐格一致。文件裡永遠只有那一個 clip；這不是 D-10 排除的「生成一般片段」，見 design。
- MCP：不新增工具。agent 經 `edit_apply` 的 `addChapterOverlayClip` 新增，經 `clip_update` 的 `patch.chapterOverlay` 改外觀；`docs/MCP.md` 補一段說明。
- GUI 時間軸用 layer 的外觀畫這種 clip，可以移動與修剪；inspector 不提供專屬編輯面板。

## Owns

- `chapter-overlays`（新 capability）

## References

- `timeline-markers`：章節來源（`Timeline.markers`、`MarkerKind::Chapter`）；marker 隨主軌 `linkage` 移動的規則不改
- `clip-timing`：新 clip kind 照一般 clip 被移動、修剪、分割與 ripple；clip-timing 的 requirement 不改
- `export-pipeline`：新 kind 在輸出時畫出（經 titles 的 still 重新加入 export request）
- `preview-rendering`：新 kind 在預覽時畫出，與輸出一致

## Non-goals

- 擴充範本引擎做參數化
- 新增 `KeyProperty`
- 在文件中生成一般 text／shape 片段（D-10 排除的 (a)、(b)）
- 左側章節面板等其他版型（v1 只做底部進度條與右上徽章）
- 新增 MCP 工具（工具清單有大小上限，見 design）
- 調高文件版本號（見 design「檔案相容」）
- GUI inspector 的章節 overlay 編輯面板、時間軸尺規上的 marker 顯示（concat-egy.5.3）
- 其餘見 design.md 的 Goals / Non-Goals

## Capabilities

### New Capabilities

- `chapter-overlays`: 章節 overlay clip 的資料模型與讀檔相容、新增與修改指令、章節區間與目前章節的判定、底部進度條與右上徽章的繪製、預覽與輸出一致

### Modified Capabilities

(none)

## Impact

- `src/crates/concat-project/src/chapter_overlay.rs`（新）：`ChapterOverlayStyle`、章節區間、目前章節與章內進度、徽章文字
- `src/crates/concat-project/src/model.rs`：`ClipKind::ChapterOverlay`、`Clip.chapter_overlay`
- `src/crates/concat-project/src/doc.rs`：`settle_clip` 接受新 kind
- `src/crates/concat-project/src/commands/chapter_overlay.rs`（新）：`addChapterOverlayClip`
- `src/crates/concat-project/src/commands/mod.rs`：只新增（模組宣告、variant、`ClipPatch` 欄位、路由、`has_non_finite` 分支）
- `src/crates/concat-project/src/commands/clips.rs`：`first_free_track_above`、`fresh_track` 改為 `pub(super)`
- `src/crates/concat-project/src/commands/properties.rs`：`updateClip` 套用 `chapterOverlay`
- `src/crates/concat-text/src/chapters.rs`（新）：進度條與徽章的繪製
- `src/crates/concat-host/src/chapter_overlay.rs`（新）與 `src/crates/concat-host/src/titles.rs`：展開與快取
- `src/crates/concat-export/src/flatten.rs`：新 kind 跳過，與 text／shape 相同
- `src/crates/concat-export/src/lib.rs`、`src/crates/concat-export/src/resolve.rs`：`ExportClip.sublane`，同一條 lane 上疊兩張圖（見 design）
- `src/crates/concat/src/`：時間軸外觀與窮舉的 match 分支
- `src/crates/concat-project/src/capcut.rs`：窮舉的 match 分支
- `docs/MCP.md`
- 新 journey `.claude/skills/verify-concat/features/journeys/chapter-overlay.json`
- 預估 diff 1,200–1,800 行（含 spec 文件與測試；估計值，收尾時以 `git diff --shortstat main` 實測記入 tasks）
