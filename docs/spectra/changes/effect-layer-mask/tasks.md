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

- [ ] 5.1 新增 journey `.claude/skills/verify-concat/features/journeys/layer-mask.json`：影片加 `effect_layer_add` pixelate，以 `clip_mask` 設 0.4×0.4 矩形，`preview_frame` 與無 Layer 的畫面 `diff`，框內 `insideMean > 3`、框外 `outsideMean < 0.5`；改成空遮罩後全畫面 `insideMean < 0.5`；拿掉遮罩後全畫面改變。驗證：headless 實跑印 `PASS`；把 flatten 的遮罩接線拿掉重建後同一 journey 印 `FAIL`，之後還原並重建。 [after: 3.1]
- [ ] 5.2 依 design「setClipMaskRect 不在本 change」：`docs/MCP.md` 補「Layer mask」一段：DD-5 的空間、三種狀態與空遮罩的標準形式、`invert`／`feather` 的意思、`output-frame` 像素框換成 `clip_mask` 數值的公式、`setClipMaskRect` 目前不收 Layer。建 bd follow-up（`setClipMaskRect` 接受 Layer，被既有斷言擋住）。delta spec 的 Evidence 以 HEAD 的符號位置核對。驗證：內容複查；Evidence 行號不超過檔案行數。 [after: 4.1]
- [ ] 5.3 收尾：golden S1–S7 對 `~/concat-golden/sync-20261105` 全部 PASS；`git diff main -- src/crates/concat-mcp/src/tools.rs src/crates/concat-project/src/commands/mod.rs src/crates/concat-api/src/message.rs` 沒有 `-` 行；`cargo test --workspace` 全綠並記下 passed／failed；MCP `tools/list` 總長 ≤ 150,000；`spectra validate effect-layer-mask` 通過、`spectra analyze effect-layer-mask` 沒有未解問題；archive 時主 spec 刪除 Known Gap「A layer/treatment has no mask or region channel」（delta 無法表達，沿用 timeline-markers-chapters 前例）。驗證：數字記在本任務下。 [after: 5.1, 5.2]
