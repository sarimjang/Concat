# 驗證與審查紀錄

## 結論

功能實作及人工 GUI 驗收完成。獨立程式審查未發現尚未修復的實作缺陷；最後兩個測試覆蓋警告已補齊。門檻 0.4 仍是暫定值，不是校準結果。

## 執行證據

本次 scratch 根目錄：/private/tmp/concat-large-v3.fhMJFk。所有 cargo 從 src 執行，scratch HOME、真實 CARGO_HOME、nice -n 19、--offline --locked、-j 4。Workspace 僅允許本機測試連線；check/build 禁止網路。

- workspace：1,758 passed、0 failed、20 ignored；caption-workspace.log。
- concat-project --features schema：351 passed；caption-probability-green.log。
- cargo check -p concat、cargo build -p concat：exit 0；caption-check.log、caption-build.log、caption-validation-exits.log。
- 後續唯一 Rust 修改為測試矩陣加入 noSpeechP=0.1；精確門檻案例測試重新執行，1 passed，caption-exact-example.log。產品程式及建置檔未因此改變。
- 所有 26 個 locale 的 JSON、鍵集合及新提示文字已檢查；workspace 的 locale inventory 測試通過。

## 規格對照

- GUI captions retain recognition confidence for review：model 的 CaptionConfidence／Clip、doc、AddTranscribedCaption、captions::transcribed_caption；資料 round-trip、無效數值移除但片段保留、JSON 拒絕與 schema 排除、普通字幕無資料均有測試。
- Caption review hints are consistent and nonblocking：needs_caption_review、publish／selected、timeline／TextPanel；門檻 0、0.3999、0.4、1 搭配 noSpeechP=0.1 的精確案例已執行。編輯文字、undo／redo、樣式、複製、分割由 model/editor 測試覆蓋。
- 人工驗收：使用者在 caption-human 隔離視窗確認低信心兩處提示、門檻／手動／已修改字幕不提示、短片段 inspector 提示與拖曳裁切正常。這是使用者回報，不是自動截圖驗證。視窗 PID 19060 已由 verify-concat helper 關閉；未刪 scratch。
- 輸出：caption-export-verify/comparison.json，兩份專案僅 captionConfidence 不同。預覽逐像素相同；ProRes 4444 輸出皆 1280×720、2 秒、60 格，解碼後 442,368,000 bytes 完全相同，容差 0。helper doctor 與引擎退出碼通過，使用者 automation 檔案 mtime 未變。命令與 transcript 保存在同目錄 commands.sh、comparison/evidence/。

## 審查

獨立審查指出 f32 反序列化會先將極微小越界值四捨五入成合法端點。已增加 f64 先驗證再轉 f32，及兩個欄位各自 1.00000001、-1e-50 的回歸案例；確認先失敗再通過。

最後 review 的 scope 為 touched_tracking，排除無關的 whisper-large-v3 修改；snapshot f32805caf1ce4eef181b329211c7b4398ea0279d 當時確認 current。該審查的精確案例與輸出覆蓋警告，已由上列新增證據解除。

Advisor 最終呼叫無法執行：主模型不存在、備用模型額度受限；不宣稱 Advisor 已通過。獨立子代理審查與本次實際測試分別作為審查及執行證據。

## 限制

未做門檻校準、字幕正確率量測或逐語言人工翻譯審稿。GUI 依使用者列項確認，沒有自動截圖回歸；未將測試版安裝至 Applications。未 commit 或 push。暫存執行證據不保證永久保存。
