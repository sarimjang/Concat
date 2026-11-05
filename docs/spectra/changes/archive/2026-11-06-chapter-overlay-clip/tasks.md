<!--
測試一律用 scratch HOME 並釘 CARGO_HOME（在 src/ 下執行）：
CARGO_HOME="$HOME/.cargo" HOME=<scratch>/test-home nice -n 19 cargo test -p <crate> -j 4
-->

## 1. concat-project：資料模型、讀檔相容與章節計算

- [x] 1.1 依 design「資料形狀：一個 clip kind，外觀存在 clip 上」與「檔案相容：不調高版本號」實作 spec「Chapter overlay clip in the document」：新檔 `src/crates/concat-project/src/chapter_overlay.rs` 的 `ChapterOverlayStyle`（預設、`tidy`）；`model.rs` 的 `ClipKind::ChapterOverlay` 與 `Clip.chapter_overlay`；`doc.rs settle_clip` 接受新 kind。先寫會失敗的測試。驗證：`cargo test -p concat-project chapter_overlay` 的新測試斷言沒有這種 kind 的文件存檔前後相同且不含 `chapterOverlay`；新 kind 與外觀 round-trip；kind 換成不認得的名字後只丟掉 overlay clip、其他 clip 與 marker 都在且能再存；其他 kind 的 `chapterOverlay` 欄位被丟掉；`height` 被限制在 0.02–0.2。
  - 測試與型別同一輪寫成；紅燈以突變確認（2026-11-06）：`Chapters::of` 不篩 kind、`at` 改成 `(start, end]`、徽章不補零、結束點不看其他 clip，`cargo test -p concat-project chapter_overlay` 20 個中 7 個 FAILED；還原後 20 passed。
- [x] 1.2 依 design「章節區間與目前章節」實作 spec「Chapters come from the timeline's chapter markers」與「The current chapter and its progress」的純函式：`Chapters::of`、`Chapters::at`、`Chapters::segment`、`badge_text`。先寫會失敗的測試。驗證：`cargo test -p concat-project chapter_overlay` 斷言 spec 的 chapter spans 表逐列相符；note 不算；3 s 在第二章進度 0、6 s 進度 0.5、12 s 沒有；第一章之前沒有；`法則 01 / 10`、`Chapter 3 / 8`、`3 / 8`。 [after: 1.1]
  - 同 1.1 的突變紀錄（spans 表、目前章節、徽章三個測試在突變下 FAILED）。

## 2. concat-project：指令

- [x] 2.1 依 design「指令與 MCP：不新增工具」實作 spec「Adding a chapter overlay clip」與「Changing a chapter overlay's look」：新檔 `src/crates/concat-project/src/commands/chapter_overlay.rs`；`commands/mod.rs` 只新增模組宣告、variant、`ClipPatch.chapter_overlay`、路由與 `has_non_finite` 分支；`clips.rs` 的 `first_free_track_above`、`fresh_track` 改 `pub(super)`；`properties.rs` 套用 patch。先寫會失敗的測試。驗證：`cargo test -p concat-project chapter_overlay` 斷言預設放在主軌之上、0–12 s、一次 undo 移除；不存在的 `trackId` 被拒；NaN 被拒；patch 整份替換、其他 kind 不變、undo 還原。 [after: 1.2]
  - `commands/mod.rs` 只新增：`git diff main -- src/crates/concat-project/src/commands/mod.rs | grep '^-' | grep -v '^---'` 沒有輸出。`clips.rs` 只改兩個函式的可見性。
- [x] 2.2 依 design「剪接規則：與一般 clip 相同」與 spec「Edits redraw without regeneration」、「Timing like any clip」：測試在 `updateMarker` 移動 marker、以及主軌 ripple 刪除之後，同一時間的 `state_at` 改變；overlay 不是主軌候選；分割後兩段外觀相同。驗證：`cargo test -p concat-project chapter_overlay` 通過。 [after: 2.1]
  - `a_marker_moved_changes_the_chapter_at_the_same_time`、`a_chapter_added_or_removed_changes_the_count`、`a_ripple_delete_on_the_main_lane_moves_the_chapters_under_the_overlay`、`a_split_gives_two_overlays_with_one_look` 通過。
- [x] 2.3 依 spec「Agents reach it without a new tool」量測 MCP 工具清單（stop gate）：以 `tools/list` 的精簡 JSON 位元組量 `edit_apply`、`clip_update` 與總長，記錄改動前後；`cargo test -p concat-mcp the_tool_list_fits_an_agents_context` 通過，上限不動。超過就停下回報。 [after: 2.1]
  - 以 `tools/list` 的精簡 JSON 位元組量（腳本 /private/tmp/claude-501/-Users-slc-javi-My-Projects-app-develop-repo-study-Concat/ac3a6ced-2884-4db3-830a-c1fe55d58399/scratchpad/co/toolsizes.py，量法與測試相同，改動前的數字與既有紀錄 182,311 相符）：改動前（`concat-base`，HEAD 771a0767）總長 182,311、`edit_apply` 62,694、`clip_update` 26,611；改動後（b8695d3f）總長 185,568、`edit_apply` 64,806、`clip_update` 27,756。上限 190,000／72,000 不動，`cargo test -p concat-mcp the_tool_list_fits_an_agents_context` 通過。

## 3. 繪製

- [x] 3.1 依 design「外觀：版面與徽章格式」與「文字與缺字 fallback」實作 spec「Drawing the bar and the badge」與「Labels in any script」：新檔 `src/crates/concat-text/src/chapters.rs` 的 `ChapterBar`、`render_chapter_bar`、`render_chapter_bar_frame`。先寫會失敗的測試。驗證：`cargo test -p concat-text chapter` 斷言已過段為填色、目前段為高亮（A）或填色（B）、之後的段為底色、段間有透明間隙、標籤與徽章有字、`badge: None` 時右上全透明、條以外全透明。 [after: 1.2]
  - 紅燈以突變確認：已過段不填色、不畫徽章時 8 個中 3 個 FAILED；還原後 8 passed。第一次實跑另有 2 個失敗是測試本身的門檻寫錯（非目前章節的標籤是 70% 白），修正測試後通過。
- [x] 3.2 依 design「渲染：在 titles 展開成每章兩張 still，填色用 `maskX` key 揭露」實作 spec「Preview and export draw the same frames」：新檔 `src/crates/concat-host/src/chapter_overlay.rs` 與 `titles.rs` 的接線；`concat-export/src/flatten.rs` 跳過新 kind；`ExportClip.sublane` 與 `resolve.rs build_timeline` 讓同一條 lane 疊兩張圖（design「同一條 lane 上疊兩張圖」）。先寫會失敗的測試。驗證：`cargo test -p concat-host chapter` 斷言每章兩個 Image clip、時間範圍等於章節與 clip 的交集、B 的 `maskX` key 值等於進度邊緣、沒有章節時沒有 clip、改 marker 後展開改變。 [after: 3.1, 2.1]
  - 實作中發現引擎每條 track 同時只畫一個 clip，A／B 不能同在一條 lane；新增 `ExportClip.sublane`（design「同一條 lane 上疊兩張圖」）。紅燈：拿掉 titles 的 `chapter_clips` 呼叫時 concat-host 6 個中 2 個 FAILED；`build_timeline` 不看 sublane 時 concat-export 的 `a_lanes_upper_picture_is_drawn_over_its_lower_and_under_the_next_lane` FAILED。

## 4. GUI 與其他窮舉

- [x] 4.1 依 design「GUI：用 layer 的外觀」：`concat` crate 的 `kind_of`、`inspector_family`、lane 高度、複製貼上；`capcut.rs` 的窮舉分支。驗證：`cargo build --profile quick -p concat` 通過；`cargo test --workspace` 不退步。 [after: 2.1]
  - `cargo build --profile quick -j 4 -p concat` 通過；`kind_of` 畫成 layer，`inspector_family` 為 6，lane 高度 `LANE_SMALL`，複製貼上以 `addChapterOverlayClip` 帶原外觀。

## 5. 驗證與收尾

- [x] 5.1 真機驗證（verify-concat）：新增 journey `.claude/skills/verify-concat/features/journeys/chapter-overlay.json`：中文與英文標籤的章節 marker、一個 overlay clip，預覽與輸出在章中、剛好在 marker 上、最後一章三個時間點逐格比對；移動 marker 後同一時間的預覽改變。驗證：helper 印 `PASS`；對照組（只拿掉 titles 的接線重建）同一 journey 印 `FAIL`；輸出一格 PNG 以肉眼確認中英文可讀。 [after: 3.2, 4.1]
  - `PASS /private/tmp/claude-501/-Users-slc-javi-My-Projects-app-develop-repo-study-Concat/ac3a6ced-2884-4db3-830a-c1fe55d58399/scratchpad/verify-evidence/chapters-4/evidence`（1280×720；預覽與輸出在 2.0／4.0／10.0 s 的條區平均差 1.48／1.30／0.93，徽章底板 4.46；換成另一章的對照 22.7；移動 marker 後同一時間條區差 16.5）。首跑 `chapters-1` 的 FAIL 是徽章比對框含太多影片（H.264 有損），縮到底板後仍受字邊色度影響，門檻改為 < 6；條區門檻為 < 2。改用 ProRes 4444 的 `chapters-3` 整格偏移 7.4（色彩轉換），放棄。
  - 對照組（只把 titles.rs 的 `self.chapter_clips(...)` 換成空敘述重建，`/private/tmp/claude-501/-Users-slc-javi-My-Projects-app-develop-repo-study-Concat/ac3a6ced-2884-4db3-830a-c1fe55d58399/scratchpad/bin/concat-nowiring`）：`FAIL …/verify-evidence/chapters-nowiring/evidence`，`13-diff: insideMean = 0.0, want > 10.0`。之後 `git checkout` 還原並重建。
  - 中英文標籤的畫面：/private/tmp/claude-501/-Users-slc-javi-My-Projects-app-develop-repo-study-Concat/ac3a6ced-2884-4db3-830a-c1fe55d58399/scratchpad/verify-evidence/chapters-4/look/export-2.0-bar.png、export-2.0-badge.png（由 chapters-4 的 evidence/export-2.0.png 裁切），`開場`、`Prompt tips`、`結尾` 與 `法則 1 / 3` 可讀。
- [x] 5.2 既有 golden：`golden.py compare` 對 sync-20261105 的 7 個場景全部 PASS（先移開 scratch 的 speech-*.mp4，跑完放回）。 [after: 3.2]
  - 先把 `verify-evidence/fixtures/speech-*.mp4` 移到 /private/tmp/claude-501/-Users-slc-javi-My-Projects-app-develop-repo-study-Concat/ac3a6ced-2884-4db3-830a-c1fe55d58399/scratchpad/co/held-speech，跑完放回。`golden.py compare --bin …/bin/concat-b8695d3f --golden …/golden/sync-20261105`：S1–S7 全部 PASS，每格 identical（max diff 0），exit 0；報告 /private/tmp/claude-501/-Users-slc-javi-My-Projects-app-develop-repo-study-Concat/ac3a6ced-2884-4db3-830a-c1fe55d58399/scratchpad/golden/compare-sync-20261105-20261106-021253/report.json。
- [x] 5.3 效能：依 BASELINE.md 的方法量測同一專案有無 overlay 的輸出 fps，記錄並解釋差異。 [after: 3.2]
  - 方法：BASELINE.md 的 export-bench.py synthetic case（60 s 1080p30 testsrc2，1920×1080 H.264 預設 preset），四個章節 marker，有／無 overlay 交替各 3 次（/private/tmp/claude-501/-Users-slc-javi-My-Projects-app-develop-repo-study-Concat/ac3a6ced-2884-4db3-830a-c1fe55d58399/scratchpad/co/bench-overlay.py，結果 /private/tmp/claude-501/-Users-slc-javi-My-Projects-app-develop-repo-study-Concat/ac3a6ced-2884-4db3-830a-c1fe55d58399/scratchpad/co/bench-overlay.json），load 約 5。
  - 牆鐘 fps（export_start → done）：無 overlay 233.3／250.9／250.7，有 overlay 235.3／235.1／235.5。引擎自己回報的繪製迴圈：無 271.0／286.3／286.4，有 285.5／284.8／285.7 fps；GPU 上傳 1801 → 1811 次。
  - 解讀：每格的成本看不出差別，瓶頸是 VideoToolbox 編碼（引擎記錄「encoding 6.2 s alongside, ~3 s waited for」）；多出的 2 張 still 每張只上傳一次（修正 B），之後每格重用貼圖。牆鐘差約 0.3–0.5 s 來自 job 開始時畫 8 張 1080p 圖（4 章 × 2）並寫成 PNG：牆鐘扣掉繪製迴圈後，無 overlay 0.88–1.07 s、有 overlay 1.34–1.35 s。這是每次輸出一次的固定成本，與片長無關。BASELINE 的 52 fps 是另一個案例（23 個 still 加馬賽克、x264），不能直接相比。
- [x] 5.4 文件：`docs/MCP.md` 補章節 overlay 一段；delta spec 補實作後的 Evidence。驗證：內容複查。 [after: 5.1]
  - `docs/MCP.md` 新增「Chapter overlay」一段與表格一列；delta spec 每條 requirement 補 Evidence，行號以本分支的程式核對，沒有超過檔案行數。
- [x] 5.5 熱點檔與收尾：`git diff main -- src/crates/concat-mcp/src/tools.rs src/crates/concat-project/src/commands/mod.rs src/crates/concat-api/src/message.rs` 沒有 `-` 行；`cargo test --workspace` 全部通過，passed／failed 數字記在本任務下；`spectra validate chapter-overlay-clip` 通過；`git diff --shortstat main` 記在本任務下。 [after: 5.1, 5.2, 5.3, 5.4]
  - `git diff main -- src/crates/concat-mcp/src/tools.rs src/crates/concat-project/src/commands/mod.rs src/crates/concat-api/src/message.rs | grep '^-' | grep -v '^---' | wc -l` → 0（只有 `commands/mod.rs` 有改動，34 行新增；另兩個檔沒動）。
  - `cargo test --workspace`（scratch HOME、`CARGO_HOME="$HOME/.cargo"`、`nice -n 19`、`-j 4`，於 b8695d3f，2026-11-06；之後只改文件與 journey）：37 行 `test result`，加總 1532 passed、0 failed、14 ignored，exit 0。
  - 行號（P-111：只換算主 spec 與 BOUNDARIES）：`reanchor.py main HEAD docs/spectra/specs/*/spec.md docs/spectra/BOUNDARIES.md`（未加 `--write`）→ citations moved 247；2 個指向的程式改過：sound-layers 與 time-mapping 主 spec 對 `concat-project/src/commands/clips.rs:1062(-1083)` 的 `first_free_track_above`，只改了 `pub(super)` 可見性與換行。`refcheck.py . main docs/spectra/BOUNDARIES.md docs/spectra/specs/*/spec.md` → `same 22, differ 0`。依 rule 7 留給 archive。
  - `spectra validate chapter-overlay-clip`：valid。`spectra analyze chapter-overlay-clip`：No issues found。
  - `git diff --shortstat main`（本紀錄前）：26 files changed, 2552 insertions(+), 13 deletions(-)；其中 `src/` 19 files, 2037 insertions(+), 13 deletions(-)。
