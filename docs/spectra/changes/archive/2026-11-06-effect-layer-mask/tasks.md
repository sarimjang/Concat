<!--
測試一律用 scratch HOME 並釘 CARGO_HOME（在 src/ 下執行）：
CARGO_HOME="$HOME/.cargo" HOME=<scratch>/test-home nice -n 19 cargo test -p <crate> -j 4
-->

## 1. 資料形狀：Treatment 與 PlannedTreatment 帶遮罩

- [x] 1.1 依 design「合成：效果之後以覆蓋率混合」「遮罩的 key 與時間」「預覽與輸出共用 planned_at」「程式放在哪裡」與 spec「Layer resolution to Treatment」「Live treatments per frame」：`PlannedTreatment` 新增 `mask: Option<ShapeMask>` 與 `shape_uniform(width, height)`；`Treatment` 新增 `mask`、`mask_keys`、`mask_at`、`planned_at`；`live_treatments` 與 `preview_sources_of` 改用 `planned_at`，刪掉兩份手寫的 `PlannedTreatment`。沒有遮罩的 treatment 行為不變。驗證：`cargo test -p concat-export` 與 `cargo test -p concat-render` 既有測試不改斷言且全綠。
  - 既有測試只補 `mask: None`／`mask_keys` 欄位（`reference.rs`、`gpu/tests.rs`、`lib.rs` 的三個 `Treatment` 字面值），斷言未改。`cargo test -p concat-export -p concat-render`：40 passed、108 passed，0 failed。

## 2. GPU 以覆蓋率混合

- [x] 2.1 依 spec「Layer mask space and states」與「GPU treatment application over the stack beneath」：`WgpuCompositor::prepare` 對有遮罩的 treatment 走兩張 quad 路徑並帶遮罩 uniform；`push_pooled` 收遮罩 uniform。先寫會失敗的測試（新檔 src/crates/concat-export/src/layer_mask_tests.rs）。驗證：`cargo test -p concat-export layer_mask` 斷言：遮罩內改變、遮罩外逐位元組等於沒有 treatment；沒有 mask 全畫面改變；空遮罩（`x = 2, y = 2`、寬高 0.01）整格逐位元組相同；`invert` 反過來；`feather` 0.5 的邊緣帶有介於兩者之間的值；`maskX` key 在 clip 頭尾的遮罩中心不同。 [after: 1.1]
  - 紅燈（GPU 改動前）：`test result: FAILED. 1 passed; 5 failed`（五個合成測試失敗，`the_preview_and_the_export_plan_one_mask` 因 1.1 已通過）。綠燈：`cargo test -p concat-export layer_mask` 6 passed。
  - 改動前的探針：64×36 漸層經 pooled texture 再畫出、以及 strength 1e-6 的混合路徑，與直接畫出逐位元組相同（差異像素 0），因此遮罩外的斷言用 `assert_eq!`。

## 3. flatten 帶上遮罩

- [x] 3.1 依 spec「Layer flattening for export」：Layer 的 `ExportClip` 帶 `Clip.mask` 與只含 `mask*` 屬性的 key；`build_timeline` 把它們放進 `Treatment`。先寫會失敗的測試。驗證：`cargo test -p concat-export flatten` 斷言 Layer 帶 mask 與 `maskX` key、不帶 `opacity` key；`MatchClip` 複製後的 Layer 帶同一個 mask；SoundLayer 不帶 mask。 [after: 1.1]
  - 紅燈：`a_layer_carries_its_mask_and_only_the_mask_keys`、`a_duplicated_layer_keeps_its_mask` FAILED（`a_sound_layer_carries_no_mask` 本來就通過，SoundLayer 分支不動）；`test result: FAILED. 8 passed; 2 failed`。綠燈：`cargo test -p concat-export` 43 passed、0 failed。

## 4. 端到端：輸出與預覽

- [x] 4.1 依 spec「Preview and export agree」：在 src/crates/concat-host/tests/export.rs 新增測試，一個填滿畫面的影片加一個帶 pixelate 與矩形遮罩的 Layer，同一時間點各取輸出一格與 `preview_frame` 一格，沿一列與一行找出與無遮罩輸出不同的範圍，兩邊的邊界相差 ≤ 1 px，且邊界與要求的框相差 ≤ 1 px；遮罩外的像素與刪掉 Layer 的輸出相同（容差依有損編碼）。驗證：`cargo test -p concat-host --test export layer_mask` 通過。 [after: 2.1, 3.1]
  - 測試 `a_layer_mask_limits_the_layer_in_the_export_and_the_monitor` 用 `concat.mono`（pixelate 在四色塊素材上只改色塊交界，邊界讀不出；pixelate 的遮罩行為由 2.1 的合成測試涵蓋）。160×90，遮罩 0.4×0.4 置中，要求的框 x 62..98、y 27..63；輸出與 `preview_frame` 在第 35 列與第 70 行的改變範圍與框相差 ≤ 1 px，兩者彼此相差 ≤ 1 px；框外四點與無 Layer 相同；空遮罩時預覽逐位元組等於無 Layer、輸出每個像素差 ≤ 40。
  - 突變確認：flatten 的 `mask: clip.mask` 改成 `mask: None` 時 FAILED（`file across: the layer changed (0, 160), the box is (62, 98)`）；還原後 1 passed。

## 5. 真機驗證、文件與收尾

- [x] 5.1 新增 journey `.claude/skills/verify-concat/features/journeys/layer-mask.json`：影片加 `effect_layer_add` pixelate，以 `clip_mask` 設 0.4×0.4 矩形，`preview_frame` 與無 Layer 的畫面 `diff`，框內 `insideMean > 3`、框外 `outsideMean < 0.5`；改成空遮罩後全畫面 `insideMean < 0.5`；拿掉遮罩後全畫面改變。驗證：headless 實跑印 `PASS`；把 flatten 的遮罩接線拿掉重建後同一 journey 印 `FAIL`，之後還原並重建。 [after: 3.1]
  - journey 另加輸出：存檔後 `export_start`，取 1.0 s 一格與 `preview_frame` 比對（框內 0.566、框外 1.176，門檻 3.0），與無 Layer 的畫面比對框內 4.353 > 3.0、框外 1.222 < 2.0。預覽：全畫面 Layer 24.707、加框後框內 3.901、框外 0.047、空遮罩 0.566（全畫面）。
  - `PASS /private/tmp/claude-501/-Users-slc-javi-My-Projects-app-develop-repo-study-Concat/ac3a6ced-2884-4db3-830a-c1fe55d58399/scratchpad/verify-evidence/lm-good2/evidence`（建置 /private/tmp/claude-501/-Users-slc-javi-My-Projects-app-develop-repo-study-Concat/ac3a6ced-2884-4db3-830a-c1fe55d58399/scratchpad/concat-lm-good）。
  - 對照組：flatten 的 `mask: clip.mask` 改為 `mask: None` 重建（/private/tmp/claude-501/-Users-slc-javi-My-Projects-app-develop-repo-study-Concat/ac3a6ced-2884-4db3-830a-c1fe55d58399/scratchpad/concat-lm-unwired），`FAIL /private/tmp/claude-501/-Users-slc-javi-My-Projects-app-develop-repo-study-Concat/ac3a6ced-2884-4db3-830a-c1fe55d58399/scratchpad/verify-evidence/lm-unwired/evidence`：`10-diff: outsideMean = 26.733, want < 0.5`、`17-diff: outsideMean = 26.977, want < 2.0`、`20-diff: insideMean = 24.707, want < 0.5`；之後還原原始碼並重建。
- [x] 5.2 依 design「setClipMaskRect 不在本 change」：`docs/MCP.md` 補「Layer mask」一段：DD-5 的空間、三種狀態與空遮罩的標準形式、`invert`／`feather` 的意思、`output-frame` 像素框換成 `clip_mask` 數值的公式、`setClipMaskRect` 目前不收 Layer。建 bd follow-up（`setClipMaskRect` 接受 Layer，被既有斷言擋住）。delta spec 的 Evidence 以 HEAD 的符號位置核對。驗證：內容複查；Evidence 行號不超過檔案行數。 [after: 4.1]
  - `docs/MCP.md` 新增「Layer mask」一段與表格一列「Redacting a region」；follow-up 為 concat-egy.6.10。Evidence 以 HEAD 的符號核對：`flatten.rs` 609 行、`resolve.rs` 656 行、`lib.rs` 4954 行、`plan.rs` 1178 行、`gpu.rs` 4412 行，引用都在範圍內。
- [x] 5.3 收尾：golden S1–S7 對 `~/concat-golden/sync-20261105` 全部 PASS；`git diff main -- src/crates/concat-mcp/src/tools.rs src/crates/concat-project/src/commands/mod.rs src/crates/concat-api/src/message.rs` 沒有 `-` 行；`cargo test --workspace` 全綠並記下 passed／failed；MCP `tools/list` 總長 ≤ 150,000；`spectra validate effect-layer-mask` 通過、`spectra analyze effect-layer-mask` 沒有未解問題；archive 時主 spec 刪除 Known Gap「A layer/treatment has no mask or region channel」（delta 無法表達，沿用 timeline-markers-chapters 前例）。驗證：數字記在本任務下。 [after: 5.1, 5.2]
  - golden：`golden.py --root ~/concat-golden/verify-root compare --bin src/target/quick/concat --golden ~/concat-golden/sync-20261105 --out /private/tmp/claude-501/-Users-slc-javi-My-Projects-app-develop-repo-study-Concat/ac3a6ced-2884-4db3-830a-c1fe55d58399/scratchpad/golden-cmp` exit 0，S1–S7 全部 PASS，每個場景的畫面逐格相同（max diff 0），S5 的 privacy PASS。每個場景都有 WARN「saved project doc differs」：比對 S5 的 project.json，只有 `media[].path` 不同（基準當時的 fixtures 路徑在另一個 scratchpad），與渲染無關。
  - 熱點檔：`git diff main -- <三個熱點檔> | grep '^-' | grep -v '^---' | wc -l` → 0（三個檔都沒有改動）；BOUNDARIES 未改。
  - `cargo test --workspace`（scratch HOME、`CARGO_HOME="$HOME/.cargo"`、`nice -n 19`、`-j 4`，2026-11-06）：37 行 `test result`，加總 1578 passed、0 failed、14 ignored，exit 0。
  - MCP `tools/list`（/private/tmp/claude-501/-Users-slc-javi-My-Projects-app-develop-repo-study-Concat/ac3a6ced-2884-4db3-830a-c1fe55d58399/scratchpad/elm/toolsize.py 對 quick 建置）：56 個工具、總長 131,383 bytes、`edit_apply` 8,952，與改動前相同。
  - `spectra validate effect-layer-mask` valid；`spectra analyze effect-layer-mask` 0 findings。
  - `git diff --shortstat main`（本任務提交前）：16 files changed, 992 insertions(+), 19 deletions(-)。

## 6. setClipMaskRect 接受 Layer（concat-egy.6.10）

- [x] 6.1 依 design「setClipMaskRect 接受 Layer（concat-egy.6.10）」與 spec clip-mask「Pixel rectangle on an effect layer」「Pixel rectangle refusals」「Pixel rectangle conversion over keyed placement」：`commands::mask_rect::apply` 對 Layer 以輸出尺寸當媒體、crop 0、不翻轉、`Placement::IDENTITY`，`media-source` 拒絕，不讀 placement 也不要求 `atTime`；拒絕訊息不再列 layer。先寫會失敗的測試。指揮官授權：`a_clip_without_a_picture_has_no_box` 的 Layer 拒絕斷言改為接受，其他 kind 的拒絕斷言保留。驗證：`cargo test -p concat-project --lib mask_rect` 紅燈後綠燈；`cargo test --workspace` 全綠。
  - 紅燈（修正前）：`test result: FAILED. 25 passed; 5 failed`（`a_clip_without_a_picture_has_no_box`、`a_layer_takes_a_frame_box_on_the_output_frame`、`a_layers_placement_does_not_move_its_box`、`a_layer_refuses_a_media_box_one_off_the_frame_and_keyed_mask_numbers`、`undo_and_redo_a_layers_box`）。綠燈：`test result: ok. 30 passed; 0 failed`。
  - 改動的舊斷言只有一條：`a_clip_without_a_picture_has_no_box` 對 Layer 的 `refused(…, "Only a video or a still")` 改成 `.expect("a layer's picture is the output frame")`。Text、Audio、Shape、Transition、ChapterOverlay 的拒絕斷言不動；新增 `a_sound_layer_has_no_box` 鎖 SoundLayer。
  - `cargo test --workspace`（scratch HOME、`nice -n 19`、`-j 4`）：37 行 `test result`，加總 1583 passed、0 failed、14 ignored，exit 0。
- [x] 6.2 依 spec clip-mask「Pixel rectangle on an effect layer」的「The rendered layer mask lands on the requested pixels」：journey `layer-mask.json` 追加 400×300 紅色畫面上 `concat.mono` Layer 以 `setClipMaskRect` 設 `output-frame` px 框 (100, 60)-(260, 200)，`preview_frame` 的改變範圍（`bbox`）每邊與框相差 ≤ 1 px、框外擴 1 px 以外 `outsideMean < 0.01`、框內縮 1 px `insideMean > 60`；`fraction` 與 `clip-picture` 的同一框畫面相同；`media-source` 被拒絕。驗證：headless 實跑 `layer-mask.json` 與 `mask-pixel-rect.json` 都 PASS。 [after: 6.1]
  - Layer 用 `concat.mono`：pixelate 在單色畫面上不改任何像素，在 `a.mp4` 上邊界讀不出（同 4.1）。
  - `PASS /private/tmp/claude-501/-Users-slc-javi-My-Projects-app-develop-repo-study-Concat/ac3a6ced-2884-4db3-830a-c1fe55d58399/scratchpad/verify-evidence/lmrect-layer-mask2/evidence`：改變範圍 `bbox` [100, 60, 260, 200]，與要求的框每邊相差 0 px；框外擴 1 px `outsideMean` 0.0；四條框內 1 px 邊帶 `insideMean` 120.0；內縮框 120.0；`fraction` 與 `clip-picture` 畫面相同（0.0）；`media-source` 回 `A layer has no media, so there is no media-source box; …`。
  - `PASS /private/tmp/claude-501/-Users-slc-javi-My-Projects-app-develop-repo-study-Concat/ac3a6ced-2884-4db3-830a-c1fe55d58399/scratchpad/verify-evidence/lmrect-mask-pixel-rect/evidence`。
- [x] 6.3 文件：`SetClipMaskRect` 的 doc 註解（`commands/mod.rs` 只新增行，`edit_schema` 回傳）、`docs/MCP.md` 的 Layer mask 段落改成以 `setClipMaskRect` 寫 px 框並保留公式、BOUNDARIES b 表 clip-mask 列與 c 表 #6 只追加文字、proposal `## Owns` 補 clip-mask 範圍。驗證：`git diff main -- src/crates/concat-project/src/commands/mod.rs` 沒有 `-` 行；`spectra validate effect-layer-mask` 通過；`spectra analyze effect-layer-mask` 沒有問題。 [after: 6.1]
  - `git diff main -- src/crates/concat-project/src/commands/mod.rs` 的 `-` 行 0；`spectra validate effect-layer-mask` valid；`spectra analyze effect-layer-mask` No issues found。BOUNDARIES 兩列只在行尾的儲存格追加文字（`git diff --word-diff` 只有 `{+…+}`），表格一列是一行，所以行層級 diff 各一行 `-`/`+`。
