## 1. 可保存的字幕信心

- [x] 1.1 實作 GUI captions retain recognition confidence for review 的「保存來源資料而非暫存警示布林」及「單一暫定判斷與原文比對」：在 src/crates/concat-project/src/model.rs 新增可選 CaptionConfidence、整理規則與共用 needs_caption_review；在 src/crates/concat-project/src/doc.rs 的測試驗證舊文件缺欄位、有效 round-trip、無效數值清除但片段保留，及 0／0.3999／0.4／1、非 Text、缺資料、文字不一致案例。先保留預期失敗，再以隔離 concat-project 測試通過確認。
- [x] 1.2 [after: 1.1] 落實「只新增視窗內部字幕建立命令」：在 src/crates/concat-project/src/commands/mod.rs 只新增 serde(skip) AddTranscribedCaption，由 src/crates/concat-project/src/commands/clips.rs 沿用 AddTextClip 建立並附上 metadata；保持 MatchClip 的整體複製語意，不變更 src/crates/concat-project/src/commands/properties.rs 的該分支。驗證同落點／樣式、分割與 MatchClip 複製保留來源信心、文字編輯／undo、單純外觀調整不混用來源，並用含 schema feature 的測試確認命令無法從 JSON 呼叫且未暴露在 schema，既有 AddTextClip JSON 相容。

## 2. GUI 轉錄與提示

- [x] 2.1 [after: 1.2] 在 src/crates/concat/src/panes/captions.rs 的 Finished 轉換中保留 Segment 兩個機率與修剪後文字，沿用 caption_span 與 caption_clip 的樣式；腳本、SRT、普通標題仍無 metadata。以合成 Segment 的 regression tests 驗證空白與不相交段落不建立、有效段落保存來源；不下載音訊或模型。
- [x] 2.2 [after: 2.1] 落實 Caption review hints are consistent and nonblocking 與「兩個表面共用提示」：src/crates/concat/src/studio/publish.rs 及 src/crates/concat/src/studio/keyframes.rs 的 UI 資料均使用同一 predicate；src/crates/concat/ui/timeline/model.slint、src/crates/concat/ui/timeline/lanes.slint、src/crates/concat/ui/inspector/text-panel.slint 加入低調 warning glyph／既有 theme 與翻譯文字。驗證兩處布林一致、未選取不提示、短片段不遮 handles、文字與 tooltip 不宣稱錯誤；以 Slint 編譯及隔離視窗檢查兩處狀態、拖曳／選取／trim，不修改 export/render。

## 3. 整合驗證

- [x] 3.1 [after: 2.2] 在 scratch HOME 下完成 workspace tests、cargo check -p concat、concat-project schema tests 與隔離 GUI 驗收，保留命令、退出碼及證據；對照 spec 全部 scenarios 確認文件保存、undo、門檻邊界與 API 未擴充。檢查 git diff 只歸屬本 change 的檔案；無法 GUI 驗證時明記未驗證，不把編譯成功視為視覺通過。維持 no download、no commit/push，並執行 Spectra verify/review 後再決定歸檔。
