## Why

`setClipMaskRect` 拒絕換算後小於 `ClipMask::MIN_SIZE`（畫面短邊的 1%，1080p 約 10.8 px）的框；自動打碼（OCR）常遇到很小的文字框，整個請求因此被拒（concat-egy.6.9）。user 2026-11-12 決定：太小的打碼框以原中心自動放大到 MIN_SIZE，回覆中說明有放大；不改 ClipMask 格式的下限。

## What Changes

- 換算後寬或高小於 `MIN_SIZE` 時，不再拒絕：那一邊以同一個中心放大到 `MIN_SIZE`，另一邊不變。
- edit 的回覆（API 的 edit view 與 MCP 的摘要）多一個 `notes`：一句句說明，這裡是「框已放大到遮罩能保存的最小尺寸」。沒有要說的就省略。
- `addRedactionLayers` 走同一個換算，同樣放大並說明。
- 實作：concat-project 新增 `notes` 模組（同一執行緒上收集這次 edit 的說明；`Editor` 每次 edit 開始時清掉舊的），concat-host 的 `Session` 在 edit 後取出放進 `EditorView.notes`，concat-mcp 的摘要照抄。

## Non-Goals

- 改 `ClipMask::MIN_SIZE`。
- 放大到上限以外的情況（大於 4 仍拒絕）。
- 視窗顯示 notes。

## Owns

- `clip-mask`：只限「Pixel rectangle refusals」的尺寸下限，與 Known Gaps 中 concat-egy.6.9 那一條（BOUNDARIES b 表 ④）。

## References

- `ocr-redaction`：`addRedactionLayers` 經同一個換算，也會放大並說明；其 requirement 不變。

## Capabilities

### New Capabilities

（無）

### Modified Capabilities

- `clip-mask`：太小的框放大而非拒絕，回覆帶 `notes`。

## Impact

- 程式：src/crates/concat-project/src/notes.rs（新）、src/crates/concat-project/src/mask_rect.rs、src/crates/concat-project/src/editor.rs、src/crates/concat-project/src/lib.rs、src/crates/concat-host/src/session.rs、src/crates/concat-mcp/src/summary.rs。
- 規格：docs/spectra/specs/clip-mask/spec.md。
