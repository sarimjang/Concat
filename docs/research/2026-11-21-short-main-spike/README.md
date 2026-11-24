# 短主模組邊界 spike：執行證據

目的：先實際跑既有程式，判斷短主模組規劃是否真的撞到carry、保存與排影格限制；不靠重寫公式的推論值定案。

## 已執行與主審核對

隔離目錄：`/private/tmp/concat-time-spike.zPaWUS`。

重跑：`bash /private/tmp/concat-time-spike.zPaWUS/run.sh`。

Parent已讀測試碼、核對抽取函式與目前source完全一致，再親自重跑：project 2 passed、core 1 passed，exit均0。599個repository Rust/TOML/lock來源hash與spike前完全一致。使用隔離HOME/TMPDIR/target、offline/locked、低優先度及單執行緒tests，沒有改產品程式、下載、provider或真專案。

| 實測範圍 | 結果 | 能支持的結論 |
|---|---|---|
| 注入main 1/60→1/120，直接跑原Retime/carried/carry | Text/Layer/Video仍長1/60，超出注入的新main end | 未來若放行短module main，不能原封不動套此carry；不是既有Editor已可到達的module bug |
| 注入短ordinary clip，raw serde vs tidy/document disk roundtrip | serde保留1/120；tidy及Editor::from_document回1/60 | 只改carry不能保證保存/重開保留新短時長 |
| 真正AddTextClip及Undo/Redo、普通Video改速命令 | 保持1/60最小值 | 現有ordinary正常路徑仍維持既有前提；Text history已測，其他kind history未測 |
| 原文抽取timeline_extent/quantise/helpers＋真concat-core | sole 1/120：30fps排0格、120fps排1格 | 舊extent函式對該短輸入存在排格缺口；尚非影片匯出實測 |

## 必須保留的限制

- 未實作Module kind；short-main case直接注入after.duration，明確繞過現有tidy，是future precondition experiment。
- Video為metadata-only fixture，沒有讀檔/解碼；未測音訊、像素、mux或完整GUI save流程。
- ExportClip只有extent所讀start/duration欄位的stub；函式/helpers原文未改，core型別是真實source。不能稱全export crate或端到端測試。
- Nonzero-origin數字是原helper對所列輸入的實際回傳。start/origin仍須按真export caller的座標慣例整合，這裡不把結果另判為新的product bug。
- 原始test fixtures含一次失敗：Video未給media身份而被reader清掉；修正metadata-only fixture後通過。attempt1輸出保留，未藉改產品碼使測試過關。
- Assertions中預期值是此次回歸判斷；測得值來自實際函式stdout，不是把候選新規則執行結果偽裝成現況。
- 本次沒有驗證任何候選修正政策。只證明原假設下的不相容，以及後續不能漏掉的接縫。

## 保存與再現

此目錄保存測試/runner、來源hash、精確函式抽取、原始stdout/exit、首次失敗及parent核對。完整dirty workspace副本仍在上述scratch（不包含在此證據包）；run.sh需要其src副本。prepare.py會從目前repo建立副本，將來若來源hash不同，不得聲稱重現同一版本結果。沒有建立commit或丟棄分支。

詳細數字見results.json與logs；report.md為執行agent的原報告，parent-verification.json為獨立重跑核對。
