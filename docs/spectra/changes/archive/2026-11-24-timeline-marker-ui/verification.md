# 驗證與審查紀錄

## 結論

五項實作任務完成。Marker UI 與既有命令／文件共用資料，Shift+M 新增、M 靜音與舊自訂優先；拖曳預覽只在 release 提交一筆；改名與刪除隔離於片段操作。

## 程式與測試

- 初始互動控制器5個行為失敗後通過；後續包含rename/delete/lifecycle/grouping/preview共15個marker測試通過。
- keymap17、timeline pane5、i18n7測試通過；26語言inventory一致。
- 最新完整workspace：1821 passed、0 failed、20 ignored；marker-repaired-workspace.log。
- 最新check：exit0，marker-repaired-check.log及marker-repaired-exits.log；debug binary由marker-review-preview-build.log所記命令建置。
- 所有cargo從src執行，scratch HOME、原Cargo cache、nice19、offline/locked、j4；單測執行緒1以避開既知暫存命名衝突。Workspace只允許本機測試連線，其餘阻網。

## 人工視窗驗收

使用者逐項確認：新增旗標、拖曳、Escape取消、oneUndo；4秒chapter/note重疊chooser、18秒超出影片標記可達；雙擊改名Enter及Undo/Redo；Escape與空白輸入保留名稱；空白提示在右下角可見；近重疊標記提示3.1秒正確且live drag旗標移動；選marker刪除只刪marker、選clip後可正常刪片、各自Undo。

CleanShot截圖支援flags/chooser/beyond-content視覺證據，保留在使用者原路徑，未複製進repo。最後rename/delete驗收為使用者回報，未宣稱全程自動GUI測試。原測試fixture錯把markers放在top-level，已承認並改建獨立version2 fixture，舊檔未覆寫；修正fixture先經實際API確認四個marker載入。

## GUI 保存後 API 重開

使用者儲存並關閉marker-final-fixture。父代理讀取保存文件並製作byte-identical隔離副本（marker-gui-saved-sha256.log），透過正常headless API project_open檢查：2個clip於0/4秒、duration8；mk1=已驗收/chapter/0，mk2=At three/chapter/3，mk3=At three point one/note/3.1，mk4=Beyond footage/chapter/18。

marker-fixture-check/gui-saved/evidence/summary.json：exit0、failures空；使用者automation mtime不變。來源文件沒有由API修改。驗收視窗marker-final PID92764已確認結束，舊marker-edit PID80004先前也已離開；未刪scratch。

## Review 與修正

獨立審查指出空白改名未發布toast、近重疊selected標記時間混用group anchor。已分別改用完整window publication、分開semantic time/anchor；父代理另發現preview需同步位移anchor並修正。兩個新增回歸均有行為RED再GREEN，且使用者確認提示、時間與拖曳。

scope=resolved/touched_tracking，最後snapshot9af508d57f43d2810d60946d0bf0c11f464c9366確認current。僅本change範圍；舊model/chapter/caption工作不列為新完成內容。

Advisor最後呼叫失敗（主模型不存在／備用額度限制），不宣稱其通過。文字焦點與模態守門有程式審查及keymap/狀態測試，未獨立做人機全鍵盤／screenreader驗收。暫存證據根目錄/private/tmp/concat-large-v3.fhMJFk，不保證永久保存。未commit/push、未更新已安裝應用程式。
