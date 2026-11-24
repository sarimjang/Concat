## Why

轉錄的信心值在建立字幕片段時被丟棄，使用者無法在剪輯時找到值得複聽的句子。以低調提示協助人工檢查，而非宣稱辨識錯誤。

## What Changes

- GUI 轉錄建立的文字片段保存可選信心資料及原始文字，隨專案儲存、復原與重開保留。
- 時間軸字幕片段與 inspector 使用同一判斷：有效且仍對應目前文字的 min_token_p < 0.4 時提示建議人工檢查。
- 0.4 是使用者接受的暫定啟發式門檻，不是量測或校準結果；不新增設定頁。
- 沿用既有 warning glyph、theme tokens 與 tooltip，不干擾剪輯、不進入輸出畫面。

## Owns

transcription：僅 GUI 字幕信心資料保存與人工檢查提示。

## References

time-mapping：沿用 caption_span 的 sourceTime 到 timelineTime 映射，不改換算。

## Non-goals

公開 TranscriptSegment 信心欄位；門檻校準；重新下載樣本；自動改字或刪字幕；舊字幕回填；全介面設計調整；任何對外操作、commit 或 push。上游同步僅本 change 獲豁免。

## Capabilities

### New Capabilities

無。

### Modified Capabilities

- `transcription`：新增 GUI 轉錄字幕的信心資料及人工檢查提示契約。

## Impact

- src/crates/concat-project/src/model.rs、src/crates/concat-project/src/doc.rs：可選字幕來源資料、判斷與相容性測試。
- src/crates/concat-project/src/commands/mod.rs、src/crates/concat-project/src/commands/clips.rs：僅新增視窗內部建立字幕命令，沿用文字片段放置；保留 MatchClip 完整複製來源信心的既有整體複製語意，不修改 src/crates/concat-project/src/commands/properties.rs 的 MatchClip 分支。
- src/crates/concat/src/panes/captions.rs：轉錄字幕保留來源資料，SRT／腳本保持無信心資料。
- src/crates/concat/src/studio/publish.rs、src/crates/concat/src/studio/keyframes.rs：傳遞同一個提示判斷。
- src/crates/concat/ui/timeline/model.slint、src/crates/concat/ui/timeline/lanes.slint、src/crates/concat/ui/inspector/text-panel.slint：兩處提示。
- 沿用既有翻譯資源及測試慣例；無新依賴、不更改公開轉錄回覆格式。
