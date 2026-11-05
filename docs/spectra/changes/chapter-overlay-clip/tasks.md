<!--
測試一律用 scratch HOME 並釘 CARGO_HOME（在 src/ 下執行）：
CARGO_HOME="$HOME/.cargo" HOME=<scratch>/test-home nice -n 19 cargo test -p <crate> -j 4
-->

## 1. concat-project：資料模型、讀檔相容與章節計算

- [ ] 1.1 依 design「資料形狀：一個 clip kind，外觀存在 clip 上」與「檔案相容：不調高版本號」實作 spec「Chapter overlay clip in the document」：新檔 `src/crates/concat-project/src/chapter_overlay.rs` 的 `ChapterOverlayStyle`（預設、`tidy`）；`model.rs` 的 `ClipKind::ChapterOverlay` 與 `Clip.chapter_overlay`；`doc.rs settle_clip` 接受新 kind。先寫會失敗的測試。驗證：`cargo test -p concat-project chapter_overlay` 的新測試斷言沒有這種 kind 的文件存檔前後相同且不含 `chapterOverlay`；新 kind 與外觀 round-trip；kind 換成不認得的名字後只丟掉 overlay clip、其他 clip 與 marker 都在且能再存；其他 kind 的 `chapterOverlay` 欄位被丟掉；`height` 被限制在 0.02–0.2。
- [ ] 1.2 依 design「章節區間與目前章節」實作 spec「Chapters come from the timeline's chapter markers」與「The current chapter and its progress」的純函式：`Chapters::of`、`Chapters::at`、`Chapters::segment`、`badge_text`。先寫會失敗的測試。驗證：`cargo test -p concat-project chapter_overlay` 斷言 spec 的 chapter spans 表逐列相符；note 不算；3 s 在第二章進度 0、6 s 進度 0.5、12 s 沒有；第一章之前沒有；`法則 01 / 10`、`Chapter 3 / 8`、`3 / 8`。 [after: 1.1]

## 2. concat-project：指令

- [ ] 2.1 依 design「指令與 MCP：不新增工具」實作 spec「Adding a chapter overlay clip」與「Changing a chapter overlay's look」：新檔 `src/crates/concat-project/src/commands/chapter_overlay.rs`；`commands/mod.rs` 只新增模組宣告、variant、`ClipPatch.chapter_overlay`、路由與 `has_non_finite` 分支；`clips.rs` 的 `first_free_track_above`、`fresh_track` 改 `pub(super)`；`properties.rs` 套用 patch。先寫會失敗的測試。驗證：`cargo test -p concat-project chapter_overlay` 斷言預設放在主軌之上、0–12 s、一次 undo 移除；不存在的 `trackId` 被拒；NaN 被拒；patch 整份替換、其他 kind 不變、undo 還原。 [after: 1.2]
- [ ] 2.2 依 design「剪接規則：與一般 clip 相同」與 spec「Edits redraw without regeneration」、「Timing like any clip」：測試在 `updateMarker` 移動 marker、以及主軌 ripple 刪除之後，同一時間的 `state_at` 改變；overlay 不是主軌候選；分割後兩段外觀相同。驗證：`cargo test -p concat-project chapter_overlay` 通過。 [after: 2.1]
- [ ] 2.3 依 spec「Agents reach it without a new tool」量測 MCP 工具清單（stop gate）：以 `tools/list` 的精簡 JSON 位元組量 `edit_apply`、`clip_update` 與總長，記錄改動前後；`cargo test -p concat-mcp the_tool_list_fits_an_agents_context` 通過，上限不動。超過就停下回報。 [after: 2.1]

## 3. 繪製

- [ ] 3.1 依 design「外觀：版面與徽章格式」與「文字與缺字 fallback」實作 spec「Drawing the bar and the badge」與「Labels in any script」：新檔 `src/crates/concat-text/src/chapters.rs` 的 `ChapterBar`、`render_chapter_bar`、`render_chapter_bar_frame`。先寫會失敗的測試。驗證：`cargo test -p concat-text chapter` 斷言已過段為填色、目前段為高亮（A）或填色（B）、之後的段為底色、段間有透明間隙、標籤與徽章有字、`badge: None` 時右上全透明、條以外全透明。 [after: 1.2]
- [ ] 3.2 依 design「渲染：在 titles 展開成每章兩張 still，填色用 `maskX` key 揭露」實作 spec「Preview and export draw the same frames」：新檔 `src/crates/concat-host/src/chapter_overlay.rs` 與 `titles.rs` 的接線；`concat-export/src/flatten.rs` 跳過新 kind；`ExportClip.sublane` 與 `resolve.rs build_timeline` 讓同一條 lane 疊兩張圖（design「同一條 lane 上疊兩張圖」）。先寫會失敗的測試。驗證：`cargo test -p concat-host chapter` 斷言每章兩個 Image clip、時間範圍等於章節與 clip 的交集、B 的 `maskX` key 值等於進度邊緣、沒有章節時沒有 clip、改 marker 後展開改變。 [after: 3.1, 2.1]

## 4. GUI 與其他窮舉

- [ ] 4.1 依 design「GUI：用 layer 的外觀」：`concat` crate 的 `kind_of`、`inspector_family`、lane 高度、複製貼上；`capcut.rs` 的窮舉分支。驗證：`cargo build --profile quick -p concat` 通過；`cargo test --workspace` 不退步。 [after: 2.1]

## 5. 驗證與收尾

- [ ] 5.1 真機驗證（verify-concat）：新增 journey `.claude/skills/verify-concat/features/journeys/chapter-overlay.json`：中文與英文標籤的章節 marker、一個 overlay clip，預覽與輸出在章中、剛好在 marker 上、最後一章三個時間點逐格比對；移動 marker 後同一時間的預覽改變。驗證：helper 印 `PASS`；對照組（只拿掉 titles 的接線重建）同一 journey 印 `FAIL`；輸出一格 PNG 以肉眼確認中英文可讀。 [after: 3.2, 4.1]
- [ ] 5.2 既有 golden：`golden.py compare` 對 sync-20261105 的 7 個場景全部 PASS（先移開 scratch 的 speech-*.mp4，跑完放回）。 [after: 3.2]
- [ ] 5.3 效能：依 BASELINE.md 的方法量測同一專案有無 overlay 的輸出 fps，記錄並解釋差異。 [after: 3.2]
- [ ] 5.4 文件：`docs/MCP.md` 補章節 overlay 一段；delta spec 補實作後的 Evidence。驗證：內容複查。 [after: 5.1]
- [ ] 5.5 熱點檔與收尾：`git diff main -- src/crates/concat-mcp/src/tools.rs src/crates/concat-project/src/commands/mod.rs src/crates/concat-api/src/message.rs` 沒有 `-` 行；`cargo test --workspace` 全部通過，passed／failed 數字記在本任務下；`spectra validate chapter-overlay-clip` 通過；`git diff --shortstat main` 記在本任務下。 [after: 5.1, 5.2, 5.3, 5.4]
