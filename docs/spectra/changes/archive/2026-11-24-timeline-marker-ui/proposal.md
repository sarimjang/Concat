## Why

章節／備註標記已能由引擎與 API 編輯，但使用者在時間軸上看不到或操作不到。新增旗標與基本編輯互動，讓視窗直接使用同一份 marker 資料。

## What Changes

- 在時間軸顯示 chapter/note 旗標，與既有片段 keyframe 菱形區分；可選取、拖曳時間、改名與刪除。
- 可在播放頭位置新增章節標記；預設使用目前未占用的 Shift+M，保留 M 靜音及既有自訂快捷鍵，設定頁可重新綁定。
- 使用既有 AddMarker／UpdateMarker／RemoveMarkers 與 undo 機制，不另存 UI 專用標記。
- 輸入文字、模態視窗、切換專案／時間軸及外部刪除時，避免快捷鍵或過期選取誤操作。

## Owns

timeline-markers：新增視窗旗標與編輯互動，後端命令語意不變。

## References

無額外 capability。

## Non-goals

改 marker/linkage 後端語意、改公開 API/schema、搶占 M 靜音或既有自訂快捷鍵、改章節 overlay 渲染、自動產生章節、全介面重設計。沿用本輪上游同步豁免，不 commit／push。

## Capabilities

### New Capabilities

無。

### Modified Capabilities

- `timeline-markers`：使用者可從時間軸新增、查看與編輯現有標記，與 API／文件維持一致。

## Impact

- src/crates/concat/src/keymap.rs、src/crates/concat/src/studio/keyboard.rs：新增動作與快捷鍵防護。
- src/crates/concat/src/studio.rs、src/crates/concat/src/studio/publish.rs：marker model、暫態選取與發布。
- src/crates/concat/src/lib.rs、src/crates/concat/ui/app.slint：Slint callbacks 接線。
- src/crates/concat/ui/timeline/model.slint、src/crates/concat/ui/timeline/lanes.slint、src/crates/concat/ui/workspace/timeline-pane.slint：旗標顯示與互動，維持 ruler scrub 與既有 keyframes 可用。
- src/crates/concat/src/studio/markers.rs：新增 marker 互動控制器；src/crates/concat/src/studio/edit.rs、src/crates/concat/src/studio/menus.rs、src/crates/concat/src/studio/project_files.rs：接入 gesture 與選取生命週期清理。
- src/crates/concat/ui/editor.slint：共用 marker 模型／事件入口，與 app/TimelinePane 同步。
- 沿用既有 studio apply/gesture 與 UI rename pattern；既有 locales 加入必要文字，不新增依賴。
- 新增互動狀態與 shortcut 回歸測試，以及隔離視窗/API 一致性驗收。
