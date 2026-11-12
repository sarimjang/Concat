## 1. 放大並說明

- [x] 1.1 先寫測試（應失敗）：concat-project `a_box_below_the_smallest_is_widened_around_its_centre`（spec 的 Scenario 數值：x 0、y 10/1080、width 0.01、height 100/1080，`notes::take()` 一句含 "widened"）；concat-mcp summary 的 `the_summary_carries_the_notes`（view 有 notes 時摘要照抄，沒有時省略）。驗證：實作前前者失敗（被拒），後者失敗。
- [x] 1.2 實作 requirement「Pixel rectangle refusals」的放大：`notes` 模組、`to_mask` 放大並記一句（同一句只記一次）、`Editor::apply_within` 開始時清掉舊說明、`Session` 取出放進 `EditorView.notes`（空則省略）、MCP 摘要照抄。驗證：1.1 通過，`cargo test -p concat-project -p concat-host -p concat-mcp` 全過。 [after: 1.1]

## 2. 收尾

- [x] 2.1 主 spec clip-mask 的 Known Gaps 中 concat-egy.6.9 那一條移除（apply 時直接改主 spec，同 linkage-gap-sync 前例）。驗證：`spectra validate --specs`。
- [x] 2.2 workspace 測試全過、Evidence 指向新程式。驗證：`cargo test --workspace` 0 failed，`spectra validate mask-min-widen`。 [after: 1.2]
