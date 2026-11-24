## 1. 章節尾端與同一步復原

- [x] 1.1 落實 Timing like any clip 的「僅在刪片指令收尾」「裁短但不延長」「沿用既有裁尾語意」：先更新 src/crates/concat-project/src/chapter_overlay.rs 的既有 12→8 秒案例並新增規格數值、全刪／上層圖片、短 span、非觸發條件、key/fade、同一步 undo/redo 測試，取得行為失敗；再於 src/crates/concat-project/src/commands/clips.rs 的 RemoveClips 捕捉 pre-edit main 與被刪畫面條件，在既有 ripple 後呼叫 src/crates/concat-project/src/commands/chapter_overlay.rs 的收尾 helper。保持較短 overlay、不影響其他 clip/marker 規則，concat-project 測試須通過。

## 2. 真實引擎驗收

- [x] 2.1 [after: 1.1] 在 .claude/skills/verify-concat/features/journeys/ 新增章節刪除 journey，用合成畫面與現有 edit_apply/summary/save/open/undo 操作確認 12→8 秒、全刪無 overlay、undo/redo 與保存重開一致；保留實際命令與結果到 scratch，從 src 隔離建置，不下載模型、不操作真實專案。
- [x] 2.2 [after: 2.1] 執行隔離 workspace tests 與 cargo check -p concat，對照 spec examples、完整非觸發條件及 key/fade 處理，進行 Spectra verify/review；記錄範圍、退出碼與限制，確認 git diff 只歸屬本變更，不 commit／push。
