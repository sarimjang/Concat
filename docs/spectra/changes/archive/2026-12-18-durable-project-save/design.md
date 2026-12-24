## Context

本機存檔在 `concat-host/src/projects.rs`：同進程 per-project mutex 加 Ticket 排序（舊快照回 `Superseded`）、唯一 temp、`write_all` 加 `sync_all`、rename 覆蓋，Windows 暫時性拒絕會重試，失敗刪 temp；`read_document` 區分 NotFound 與壞檔。沒有讀回比對、上一版備份、`.new` 接手或父目錄 flush；Ticket 只在進程內。

開啟在 `concat-project/src/doc.rs`：`migrate` 只拒絕 version > 2；任何型別不符即整份回 None；`settle` 會丟棄空 id 媒體、重複 timeline／track、無 id／無軌／無媒體 clip。下一次自動存檔即覆寫。

上游 `concat-doc/src/save.rs` 的順序是：寫旁邊、刷裝置、讀回比對、保留上一版、單次 rename（被佔用重試約兩秒）、失敗留 `.new`、flush 資料夾；`942194dc` 另保留開啟時副本。這些只作行為參考。

## Goals / Non-Goals

**Goals:** 任何單次失敗都留下完整舊檔或完整新檔；開啟與存檔都不會無聲縮短專案；使用者能找回開啟前與上一版。

**Non-Goals:** 不改專案格式版本、不改 MCP／API、不改時間映射或幀格、不重寫文件模型、不引入新依賴、不承諾跨程序 exactly-once（仍靠 ProjectLock）、不直接複製上游程式。

## Decisions

1. **讀回比對**：寫入並 `sync_all` 後，以同一路徑重新讀取並與編碼位元組逐位元比較；不同即錯誤，原 manifest 不動，temp 清除。
2. **上一版備份**：rename 前把舊檔保存為可回復副本（同一檔案系統可用硬連結，否則複製）；備份失敗則整個存檔失敗，不覆蓋舊檔。
3. **待處理新檔**：rename 被佔用且重試逾時，保留已驗證的新檔為 `.new` 並回報；下次開啟若 `.new` 可解析、且 manifest 不存在或仍是存檔前內容，則接手為正式檔，否則原樣保留並具名回報。是否「較新」不靠猜檔名或時間。
4. **父目錄持久化**：rename 後對父目錄做 flush；不支援的平台記為限制，不宣稱已 durable。
5. **開啟前副本**：首次存檔（含自動存檔）前，把開啟時的原始 bytes 寫成獨立副本；已存在則加序號，絕不覆寫。
6. **未知內容保留**：逐紀錄保存原始 Value；存檔時把 residual 合併回去。無法讀取的紀錄保留原文與具名 note。settle 的每一項丟棄都要記 note，且不得在沒有備份的情況下自動覆寫。
7. **順序**：沿用現有 Ticket；跨程序仍由 ProjectLock 序列化。讀回、備份、rename 都在同一鎖內完成。

## Implementation Contract

改動限 `concat-host/src/projects.rs`、`concat-project/src/doc.rs` 及其測試（必要時 editor／session 呼叫端）。不新增 MCP 工具、指令變體或公開 API 欄位。錯誤以既有 `Result<_, String>` 或既有錯誤型別回報，訊息要含失敗步驟。

## Risks / Trade-offs

- 讀回比對增加一次完整讀取；以存檔頻率換取可發現的磁碟錯誤。
- 備份佔磁碟；保留一版並可設定上限，逾期只提示不自動刪。
- `.new` 接手若判斷錯誤可能採用較舊內容；以「manifest 未變」為條件並保留原 `.new`，讓錯誤可復原。
- residual 合併可能與新欄位衝突；衝突時保留原值並記 note，不靜默取新。
- 平台對目錄 flush 支援不一；測試只在能控制的位置模擬。
- 若 settle 的丟棄其實是正確的，也不改變行為，只是加上紀錄與備份。

## Migration Plan

沒有格式版本變更。舊專案照常開啟；第一次存檔會先產生開啟前副本。移除本 change 的程式即可回到舊行為，備份檔可由人自行使用。

## Open Questions

- `.new` 接手的判定條件是否足夠（以 manifest 未變為準）？
- 備份保留數量與清理政策由誰決定？
