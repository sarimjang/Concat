<!--
測試一律用 scratch HOME 並釘 CARGO_HOME（在 src/ 下執行）：
CARGO_HOME="$HOME/.cargo" HOME=<scratch>/test-home nice -n 19 cargo test -p <crate> -j 4
-->

## 1. 畫面尺寸：與渲染同一算式

- [x] 1.1 依 design「換算：先換成畫面上的中心原點像素，再換成 `mask-units`」第 1 步，在 concat-core 新增 `mask::fitted_picture`（素材尺寸、crop、輸出尺寸 → crop 矩形、`fitted`、置中角落），只新增、不改既有函式；在 concat-render 新增測試，對 16:9 填滿、4:3 留黑邊、9:16 直式、crop、極窄 crop（十分之一下限）、奇數像素差的置中，斷言 `Geometry::of` 的 `fitted` 與 `centre` 和 `fitted_picture` 相同。先寫會失敗的測試。驗證：`cargo test -p concat-render fitted_picture` 通過。
  - 紅燈：先寫測試時 `fitted_picture` 不存在，編譯失敗（E0425）；實作後 1 passed。突變確認：把 `round()` 改成 `floor()` 時 `fitted_picture_is_the_geometry_the_compositor_draws` FAILED，還原後通過。

## 2. 換算純函式

- [x] 2.1 依 design「指令形狀」「三個空間的原點與單位」「換算」實作 spec「Setting a mask from a pixel rectangle」的純函式：新檔 `src/crates/concat-project/src/mask_rect.rs` 的 `MaskRect`、`MaskSpace`、`MaskUnit`、`Placement`、`RectInput`、`to_mask`。先寫會失敗的測試。驗證：`cargo test -p concat-project mask_rect` 斷言 spec 換算表逐列相符，且至少涵蓋三種空間 × `px`／`fraction`，素材為填滿、fit 留黑邊、crop、flip（左右與上下）、scale＋offset、rotation（90° 與非直角）、不等比 stretch 配 0°／90°；非直角配不等比 stretch、空框、超出範圍各自回錯。 [after: 1.1]
  - 測試與型別同一輪寫成；紅燈以突變確認（2026-11-06）：y 除以畫面寬（a1.2 的錯誤公式）時 10 個中 6 個 FAILED；遮罩轉角不取負號 2 個 FAILED；忽略 flip、短邊改用畫面高、反轉方向寫反各 1 個 FAILED；還原後 10 passed。

## 3. 指令

- [x] 3.1 依 design「placement 有 key」「其他拒絕條件」「程式放在哪裡」實作 spec「Pixel rectangle conversion over keyed placement」「Pixel rectangle refusals」「Pixel rectangle edits are one undo step」：新檔 `src/crates/concat-project/src/commands/mask_rect.rs`；`commands/mod.rs` 只新增 `mod mask_rect;`、`Command::SetClipMaskRect`、`CommandError::MaskRect`、路由與 `has_non_finite` 分支。先寫會失敗的測試。驗證：`cargo test -p concat-project mask_rect` 斷言 placement 有 key 且沒 `atTime` 時回錯且訊息含 `atTime`、帶 `atTime` 時以該時間的 scale 換算、`atTime` 在 clip 外回錯；Layer、Text、Audio clip、不存在的 clip、素材無尺寸、遮罩數值有 key、stabilize 配 `media-source`、`linear` 形狀各自回錯且專案不變；NaN 回 `NotANumber`；一次 undo 還原、一次 redo 重做；套用後 clip 只有 `mask` 欄位改變。 [after: 2.1]
  - 突變確認：拿掉 DD-2 的拒絕、把 kind 檢查改成只擋 Audio、`atTime` 改讀常數，各使 `cargo test -p concat-project mask_rect` 1 個 FAILED；還原後全部通過。`commands/mod.rs` 只新增 37 行。
- [x] 3.2 依 spec「Setting a mask from a pixel rectangle」的「Old masks read and write as before」：測試讀入帶 `updateClip` 遮罩（含 `invert`、key）的文件再存檔逐位元組相同；用新指令寫入後存檔、重開，遮罩數值相同且 JSON 的 mask 只有既有欄位名。驗證：`cargo test -p concat-project mask_rect` 通過；既有 `cargo test -p concat-project mask` 的測試不改斷言且全綠。 [after: 3.1]
  - `a_document_with_old_masks_saves_as_it_read`（heart、invert、feather、`maskY` key）與 `the_command_writes_only_the_existing_mask_fields` 通過；`cargo test -p concat-project mask` 27 passed，既有測試的斷言未改。
- [x] 3.3 MCP 工具清單量測（stop gate）：以 `tools/list` 的精簡 JSON 位元組量總長與 `edit_apply`，記錄改動前後；`cargo test -p concat-mcp the_tool_list_fits_an_agents_context` 通過，上限不動。超過就停下回報。驗證：量測數字記在本任務下。 [after: 3.1]
  - 量法：`tools/list` 的精簡 JSON 位元組（腳本 /private/tmp/claude-501/-Users-slc-javi-My-Projects-app-develop-repo-study-Concat/ac3a6ced-2884-4db3-830a-c1fe55d58399/scratchpad/mpr/toolsizes.py，與 chapter-overlay-clip 同一支）。改動前（HEAD 9c668350 的 quick 建置）總長 185,568、`edit_apply` 64,806；改動後總長 187,808、`edit_apply` 67,046（+2,240）。上限 190,000／72,000 不動，`the_tool_list_fits_an_agents_context` 在 workspace 測試中通過。

## 4. 真機驗證與文件

- [x] 4.1 新增 journey `.claude/skills/verify-concat/features/journeys/mask-pixel-rect.json`：以 `preview_frame` 畫一張白色 4:3 圖，匯入另一個 16:9 專案，分別在 fit（留黑邊）、fill＋位移、縮放＋旋轉、`media-source`＋flip 四種擺法用 `setClipMaskRect` 設遮罩，與全黑畫面 `diff`，`bbox` 每邊與要求的矩形相差 ≤ 1 px；再檢查 undo 後沒有遮罩。驗證：headless 實跑印 `PASS`；對照組（把換算改壞的建置，例如寬高改除以輸出高）同一 journey 印 `FAIL`，之後還原並重建。 [after: 3.1]
  - 量法改用兩個框：外擴 1 px 的框之外 `outsideMean` < 0.01（框外沒有畫面），內縮 1 px 的框之內 `insideMean` > 254.5（框內全是畫面），即每邊誤差 ≤ 1 px。helper 的 `bbox` 是 tuple，`bbox.0` 這類路徑讀不到，所以不拿來斷言，但每個 diff 的 JSON 都記了 bbox：fit (150,60,330,200)、fill＋位移 (100,36,420,288)、縮放 1.6＋旋轉 30° (200,100,440,260)、media-source＋flipH (440,0,560,120)，四例都與要求的矩形逐像素相同。
  - `PASS /private/tmp/claude-501/-Users-slc-javi-My-Projects-app-develop-repo-study-Concat/ac3a6ced-2884-4db3-830a-c1fe55d58399/scratchpad/verify-evidence/mpr-good/evidence`（建置 /private/tmp/claude-501/-Users-slc-javi-My-Projects-app-develop-repo-study-Concat/ac3a6ced-2884-4db3-830a-c1fe55d58399/scratchpad/bin/concat-mpr-good）。
  - 對照組：把 `mask.y = centre.1 / fh` 改成 `/ fw`（a1.2 的錯誤公式）並重建（/private/tmp/claude-501/-Users-slc-javi-My-Projects-app-develop-repo-study-Concat/ac3a6ced-2884-4db3-830a-c1fe55d58399/scratchpad/bin/concat-mpr-broken），同一 journey `FAIL /private/tmp/claude-501/-Users-slc-javi-My-Projects-app-develop-repo-study-Concat/ac3a6ced-2884-4db3-830a-c1fe55d58399/scratchpad/verify-evidence/mpr-broken2/evidence`：fit 與 media-source 兩例的外擴框 `outsideMean` 為 2.858／4.255、內縮框 `insideMean` 為 234.21／192.331；之後還原原始碼並重建。
- [x] 4.2 `docs/MCP.md` 補「Mask from a pixel box」一段與表格一列，寫明三種空間的原點與單位、DD-2 的 `atTime`、拒絕條件，以及 `clip_mask` 只帶 shape 時套用 circle 預設值的現況（DD-3）；delta spec 補實作後的 Evidence。驗證：內容複查；Evidence 的行號以本分支的符號位置核對，不超過檔案行數。 [after: 4.1]
  - `docs/MCP.md` 新增「Mask from a pixel box」一段與表格一列；delta spec 四條 requirement 補 Evidence，行號以本分支 fmt 之後的符號位置核對（`mask_rect.rs` 456 行、`commands/mask_rect.rs` 620 行，引用都在範圍內）。
- [x] 4.3 收尾：`git diff main -- src/crates/concat-mcp/src/tools.rs src/crates/concat-project/src/commands/mod.rs src/crates/concat-api/src/message.rs` 沒有 `-` 行；`cargo test --workspace` 全部通過，passed／failed 數字記在本任務下；`spectra validate mask-pixel-rect` 通過、`spectra analyze mask-pixel-rect` 沒有未解問題；`git diff --shortstat main` 記在本任務下。 [after: 3.2, 3.3, 4.1, 4.2]
  - `git diff main -- src/crates/concat-mcp/src/tools.rs src/crates/concat-project/src/commands/mod.rs src/crates/concat-api/src/message.rs | grep '^-' | grep -v '^---' | wc -l` → 0（只有 `commands/mod.rs` 有改動，37 行新增）。
  - `cargo test --workspace`（scratch HOME、`CARGO_HOME="$HOME/.cargo"`、`nice -n 19`、`-j 4`，2026-11-06，fmt 之後）：37 行 `test result`，加總 1555 passed、0 failed、14 ignored，exit 0。
  - `spectra validate mask-pixel-rect` valid；`spectra analyze mask-pixel-rect` 0 findings。
  - `git diff --shortstat main`：13 files changed, 2083 insertions(+)。比 proposal 的估計 900–1,300 行多，主要是 journey JSON（每個值一行）與兩個測試模組。
  - 最終建置重跑 journey：`PASS …/verify-evidence/mpr-final/evidence`；工具清單仍為總長 187,808、`edit_apply` 67,046。

## 5. 驗收後修正（archive 前）

- [x] 5.1 依 design「DD-4：框完全落在畫面外就拒絕，部分在外照收」實作 spec「Pixel rectangle refusals」的「A box wholly off the frame is refused, one over its edge is kept」：`to_mask` 在換算前，以框自己的空間與單位檢查與畫面（`output-frame` 輸出畫面、`clip-picture` 的 `fitted`、`media-source` 的素材尺寸）有沒有正寬度的交集，沒有就回錯並寫出畫面尺寸與範圍；只貼邊算沒有重疊，部分在外照收。先寫會失敗的測試。驗證：`cargo test -p concat-project mask_rect` 通過。
  - 新測試 `mask_rect::tests::a_box_wholly_off_its_picture_is_refused_and_one_partly_off_is_kept`（三種空間 × px／fraction、貼邊、crop 後的 `fitted`、部分在外照收）與 `commands::mask_rect::tests::a_box_off_the_frame_is_refused_and_one_over_its_edge_is_kept`（`[3000,100,3200,300]` 被拒且專案不變；`[1900,100,2000,300]` 照收，`mask.x = 990/1920`）。
  - 紅燈（修正前）：`a_box_wholly_off_its_picture_is_refused_and_one_partly_off_is_kept ... FAILED`（panicked at mask_rect.rs:468，`expect_err` 拿到 Ok）、`a_box_off_the_frame_is_refused_and_one_over_its_edge_is_kept ... FAILED`（panicked at commands/mask_rect.rs:471，`not refused`）；`test result: FAILED. 22 passed; 3 failed`。
  - 綠燈（修正後）：`test result: ok. 25 passed; 0 failed; 0 ignored; 0 measured; 283 filtered out`。
  - 既有測試的斷言未改；`an_empty_or_unholdable_box_is_refused` 的 `[9000,0,9100,100]` 現在由新的檢查先擋下，訊息仍含 `outside`，斷言照舊通過。
- [x] 5.2 Shape、Transition、chapterOverlay 的拒絕補測試；本 change 自己的拒絕訊息改為列出 transition 與 chapter overlay。驗證：`cargo test -p concat-project mask_rect` 通過。
  - 新測試 `commands::mask_rect::tests::a_shape_a_transition_and_a_chapter_overlay_have_no_box`：三種 clip 各斷言 `kind`，`output-frame` 與 `clip-picture` 各被拒且專案不變，訊息含各自的名稱。
  - 紅燈（修正前）：`a_shape_a_transition_and_a_chapter_overlay_have_no_box ... FAILED`，`"Only a video or a still has a picture a box can mask; a layer, a title, a shape or a sound has none." lacks "transition"`。Shape 與 Transition、overlay 本來就被 `is_visual()` 拒絕，缺的是訊息與測試。綠燈見 5.1 同一輪。
- [x] 5.3 `docs/MCP.md`「Mask from a pixel box」補「Off the picture」與「Smallest box」（`MIN_SIZE` 0.01 是 `fitted` 短邊的 1%，1080p 填滿約 10.8 px，小框要先放大；`MIN_SIZE` 不改），拒絕清單補 transitions、chapter overlays；design 補 DD-4 與下限說明；delta spec 補 scenario 與 Evidence。驗證：Evidence 行號以 HEAD 的符號位置核對。
- [x] 5.4 收尾：`cargo test --workspace` 全綠；重建 quick 後重跑 journey。驗證：passed／failed 數字與 journey 結果記在本任務下。 [after: 5.1, 5.2, 5.3]
  - `cargo test --workspace`（scratch HOME、`CARGO_HOME="$HOME/.cargo"`、`nice -n 19`、`-j 4`，2026-11-06）：37 行 `test result`，加總 1558 passed、0 failed、14 ignored，exit 0（比 4.3 多 3 個，即本節新增的三個測試）。
  - `cargo build --profile quick -j 4 -p concat` 後 journey `mask-pixel-rect.json`：`PASS /private/tmp/claude-501/-Users-slc-javi-My-Projects-app-develop-repo-study-Concat/ac3a6ced-2884-4db3-830a-c1fe55d58399/scratchpad/verify-evidence/mpr-offframe/evidence`。journey 只走被接受的框，確認的是既有路徑沒壞；拒絕由 5.1、5.2 的單元測試涵蓋。
