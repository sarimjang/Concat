## 1. 存檔完整性

- [x] 1.1 對應「A save is verified before it replaces the project file」：寫入並 flush 後讀回，逐位元比較；不同即錯誤，原檔不變、暫存檔清除。以注入「讀回改一個 byte」的紅測驗證，現況會失敗。
- [x] 1.2 [after: 1.1] 對應「The save before is kept and a failed save loses nothing」：rename 前保留上一版；備份失敗即整個存檔失敗。以半寫與備份失敗兩個測例驗證舊檔完整。

## 2. 待處理新檔與目錄

- [x] 2.1 [after: 1.2] 對應「A save that cannot replace is kept for the next open」：rename 永久被拒時留 `.new` 並回報；下次開啟在 manifest 未變時接手，已變時保留並具名說明。以兩個測例驗證。
- [x] 2.2 [after: 2.1] 對應「The project file's name survives a power loss where the platform supports it」：rename 後 flush 父目錄；注入失敗時回報限制且仍可從備份或 `.new` 還原。

## 3. 開啟不丟資料

- [x] 3.1 對應「Opening keeps what this build cannot read」：未知欄位與不可讀紀錄跨存檔保留，settle 的每項丟棄有具名 note，version 3 整份拒絕。以未知欄位值 7、未知 clip kind、重複 track id、孤兒 clip、version 3 五個測例驗證。
- [x] 3.2 [after: 3.1] 對應「The file as opened is kept before the first save」：首次存檔前寫開啟副本，已存在則加序號不覆寫。以「開啟→自動存檔→檢查副本」與第二次開啟驗證。
- [x] 3.3 [after: 3.2] 對應「An older snapshot never replaces a newer one in one process」：沿用 Ticket；亂序完成時舊快照被拒。跨程序只驗靠鎖，不宣稱 exactly-once。

## 4. 整合

- [x] 4.1 [after: 1.2, 3.2] 端到端：開啟含未知欄位與孤兒 clip 的專案 → 自動存檔 → 重開，內容、note 與副本一致；再注入讀回錯誤，確認原檔不變。
