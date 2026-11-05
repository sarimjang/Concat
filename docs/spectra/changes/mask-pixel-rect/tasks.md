<!--
測試一律用 scratch HOME 並釘 CARGO_HOME（在 src/ 下執行）：
CARGO_HOME="$HOME/.cargo" HOME=<scratch>/test-home nice -n 19 cargo test -p <crate> -j 4
-->

## 1. 畫面尺寸：與渲染同一算式

- [ ] 1.1 依 design「換算：先換成畫面上的中心原點像素，再換成 `mask-units`」第 1 步，在 concat-core 新增 `mask::fitted_picture`（素材尺寸、crop、輸出尺寸 → crop 矩形、`fitted`、置中角落），只新增、不改既有函式；在 concat-render 新增測試，對 16:9 填滿、4:3 留黑邊、9:16 直式、crop、極窄 crop（十分之一下限）、奇數像素差的置中，斷言 `Geometry::of` 的 `fitted` 與 `centre` 和 `fitted_picture` 相同。先寫會失敗的測試。驗證：`cargo test -p concat-render fitted_picture` 通過。

## 2. 換算純函式

- [ ] 2.1 依 design「指令形狀」「三個空間的原點與單位」「換算」實作 spec「Setting a mask from a pixel rectangle」的純函式：新檔 `src/crates/concat-project/src/mask_rect.rs` 的 `MaskRect`、`MaskSpace`、`MaskUnit`、`Placement`、`RectInput`、`to_mask`。先寫會失敗的測試。驗證：`cargo test -p concat-project mask_rect` 斷言 spec 換算表逐列相符，且至少涵蓋三種空間 × `px`／`fraction`，素材為填滿、fit 留黑邊、crop、flip（左右與上下）、scale＋offset、rotation（90° 與非直角）、不等比 stretch 配 0°／90°；非直角配不等比 stretch、空框、超出範圍各自回錯。 [after: 1.1]

## 3. 指令

- [ ] 3.1 依 design「placement 有 key」「其他拒絕條件」「程式放在哪裡」實作 spec「Pixel rectangle conversion over keyed placement」「Pixel rectangle refusals」「Pixel rectangle edits are one undo step」：新檔 `src/crates/concat-project/src/commands/mask_rect.rs`；`commands/mod.rs` 只新增 `mod mask_rect;`、`Command::SetClipMaskRect`、`CommandError::MaskRect`、路由與 `has_non_finite` 分支。先寫會失敗的測試。驗證：`cargo test -p concat-project mask_rect` 斷言 placement 有 key 且沒 `atTime` 時回錯且訊息含 `atTime`、帶 `atTime` 時以該時間的 scale 換算、`atTime` 在 clip 外回錯；Layer、Text、Audio clip、不存在的 clip、素材無尺寸、遮罩數值有 key、stabilize 配 `media-source`、`linear` 形狀各自回錯且專案不變；NaN 回 `NotANumber`；一次 undo 還原、一次 redo 重做；套用後 clip 只有 `mask` 欄位改變。 [after: 2.1]
- [ ] 3.2 依 spec「Setting a mask from a pixel rectangle」的「Old masks read and write as before」：測試讀入帶 `updateClip` 遮罩（含 `invert`、key）的文件再存檔逐位元組相同；用新指令寫入後存檔、重開，遮罩數值相同且 JSON 的 mask 只有既有欄位名。驗證：`cargo test -p concat-project mask_rect` 通過；既有 `cargo test -p concat-project mask` 的測試不改斷言且全綠。 [after: 3.1]
- [ ] 3.3 MCP 工具清單量測（stop gate）：以 `tools/list` 的精簡 JSON 位元組量總長與 `edit_apply`，記錄改動前後；`cargo test -p concat-mcp the_tool_list_fits_an_agents_context` 通過，上限不動。超過就停下回報。驗證：量測數字記在本任務下。 [after: 3.1]

## 4. 真機驗證與文件

- [ ] 4.1 新增 journey `.claude/skills/verify-concat/features/journeys/mask-pixel-rect.json`：以 `preview_frame` 畫一張白色 4:3 圖，匯入另一個 16:9 專案，分別在 fit（留黑邊）、fill＋位移、縮放＋旋轉、`media-source`＋flip 四種擺法用 `setClipMaskRect` 設遮罩，與全黑畫面 `diff`，`bbox` 每邊與要求的矩形相差 ≤ 1 px；再檢查 undo 後沒有遮罩。驗證：headless 實跑印 `PASS`；對照組（把換算改壞的建置，例如寬高改除以輸出高）同一 journey 印 `FAIL`，之後還原並重建。 [after: 3.1]
- [ ] 4.2 `docs/MCP.md` 補「Mask from a pixel box」一段與表格一列，寫明三種空間的原點與單位、DD-2 的 `atTime`、拒絕條件，以及 `clip_mask` 只帶 shape 時套用 circle 預設值的現況（DD-3）；delta spec 補實作後的 Evidence。驗證：內容複查；Evidence 的行號以本分支的符號位置核對，不超過檔案行數。 [after: 4.1]
- [ ] 4.3 收尾：`git diff main -- src/crates/concat-mcp/src/tools.rs src/crates/concat-project/src/commands/mod.rs src/crates/concat-api/src/message.rs` 沒有 `-` 行；`cargo test --workspace` 全部通過，passed／failed 數字記在本任務下；`spectra validate mask-pixel-rect` 通過、`spectra analyze mask-pixel-rect` 沒有未解問題；`git diff --shortstat main` 記在本任務下。 [after: 3.2, 3.3, 4.1, 4.2]
