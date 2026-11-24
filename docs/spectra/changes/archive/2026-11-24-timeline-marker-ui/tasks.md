## 1. 互動狀態與快捷鍵

- [x] 1.1 落實 Marker gestures are single undoable edits 與「共用文件與單一互動控制器」「拖曳只提交一次」「選取與刪除互斥」：在 src/crates/concat/src/studio/markers.rs 增加可測試的暫態選取／拖曳控制器並註冊至 studio.rs。測試 3+2.25→5.25／負值歸零／click無歷史／Escape取消，以及 stale id、不同timeline/project/revision不提交；接線前不影響現有 clip gestures，測試先失敗再通過。
- [x] 1.2 [after: 1.1] 落實 Marker creation preserves existing shortcuts 與「保留快捷鍵與自訂綁定」：在 src/crates/concat/src/keymap.rs 加 add-marker預設Shift+M、保留M與既有custom優先，label與resolve一致；studio/keyboard.rs 使用既有AddMarker與playhead，無project及typing/sheet防護不漏。用prefs不變、split自訂Shift+M仍split、M仍mute、新增12.5與oneUndo的回歸測試驗證。

## 2. 時間軸接線與顯示

- [x] 2.1 [after: 1.2] 落實 Timeline marker flags share document state 與「旗標與同時標記可達」：在 Models、studio/publish.rs 與 ui/timeline/model.slint 發布active marker資料，將flags/add/select/drag事件接入lib.rs、ui/editor.slint、ui/app.slint、ui/workspace/timeline-pane.slint、ui/timeline/lanes.slint。兩個同時marker依時間/插入序逐一可選，kind可辨識，scroll可達marker而document duration不變；以資料模型測試、Slint編譯與隔離視窗檢查scrub/keyframe不被遮擋。
- [x] 2.2 [after: 2.1] 落實 Marker rename and deletion do not affect clips 與「改名沿用現有輸入慣例」：完成inline rename Enter/blur一次提交、Escape/空白不修改與可見錯誤，marker Delete/Backspace不落到clip刪除；在studio/edit.rs、menus.rs、project_files.rs及相關事件接線清理選取/echo，timeline/project/undo/redo與marker消失不留過期draft。對比authoritative session revision，不用echo作判斷。測試純控制器與實際命令history，並驗證locale inventory一致。

## 3. 整合與驗收

- [x] 3.1 [after: 2.2] 以最新隔離視窗實際操作新增、同時旗標chooser、拖曳放開／取消、改名、刪除、文字焦點與既有快捷鍵，再save/close後經API reopen核對marker id/time/label/kind；保存操作與結果證據。跑workspace tests及cargo check -p concat，完成Spectra verify/review，逐項報告測試／人工／未驗證範圍，不操作真實專案、不commit／push。
