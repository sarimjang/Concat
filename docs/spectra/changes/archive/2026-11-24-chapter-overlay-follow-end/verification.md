# 驗證與審查

## 結論

Timing like any clip 的本次例外已實作：只在原主軌 Video/Image 被 RemoveClips 以 ripple 且 linkage 開啟移除時，於既有位移後裁短章節進度條；較短 span 不延長，無主軌畫面或不足最小長度時移除，同一步 Undo/Redo 還原。

## 證據

Scratch：/private/tmp/concat-large-v3.fhMJFk。

- 預期行為失敗：351 passed、6 failed，chapter-overlay-red.log。
- concat-project：358 passed、0 failed，chapter-overlay-green.log。
- 最新完整 workspace：1,804 passed、0 failed、20 ignored，chapter-overlay-workspace-recovery.log。
- cargo check -p concat：exit0，chapter-overlay-check-recovery.log、chapter-overlay-recovery-exits.log。
- 最新實作已建置；chapter-overlay-build.log。後續沒有修改產品程式。
- 真實引擎 journey：31步、41斷言通過，exit0、failures空，chapter-overlay-verify/follow-end/evidence/summary.json；使用者 automation 檔案 mtime 前後相同。

所有 cargo 在 src、scratch HOME、保留 Cargo cache、nice19、offline/locked、j4 執行。Workspace 僅開本機連線，其他步驟禁止網路；test-threads=1 避免已知測試暫存命名碰撞。逾時中斷的第一份 workspace log 未算通過，使用 recovery 紀錄。

## 規格覆蓋

- 數值例子 0–12→0–8、0–6 不變、位移後 9–12 移除：單元測試。
- 全刪原主軌、上層圖片不被誤當新主軌、非主軌／非畫面／未知 id／空選取／linkage off／ripple off：單元測試。
- 分割 overlay、多軌刪除、MIN_CLIP_DURATION 邊界、key 重映射與保留既有 fade 語意：單元測試。
- 完整專案 Undo/Redo 等值與文件 round-trip：單元測試。
- 實際公開引擎回覆的 12→8、marker 移動、Undo/Redo、保存／關閉／重開、全刪零 clip、短 overlay 與 linkage off：新增 chapter-overlay-follow-end.json journey。

## Review

獨立 reviewer 檢查三個本次程式檔與測試，未發現實質實作缺陷或規格偏離。既有 caption／model-location 變更不列入這次 review。父代理核對實際 diff 與 runtime summary。

Advisor 最終審查無法執行：主模型不存在、備用模型額度限制，不宣稱其已通過。這次沒有新 UI，不需新視窗驗收；未額外比較分割邊界前後渲染畫格，該既有畫面邏輯未改。未 commit／push，未操作真實專案或下載模型。Scratch 證據不保證永久保存。
