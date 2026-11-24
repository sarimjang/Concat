# 驗證與範圍結案

## 接受範圍

使用者在獲知限制後同意按已驗證範圍結束 Auto，繼續下一任務。真正2× HiDPI／介面縮放與多Preview窗格實機操作留待 concat-egy.4.2.1、concat-egy.4.2.2；不宣稱這兩項實機驗收已通過。相應純策略測試與程式審查已通過。

## 實作與測試

Auto追加index3並成為未選時預設，手動0/1/2保持。播放/互動尺寸上限Half，依有效well實體像素縮小；300ms穩定後觸發Full exact，不承諾300ms內渲染完。GUI請求token、lane、context與sequence避免過期結果覆蓋；普通播放tick不使所有frame失效。既有120ms temporal refine保留。品質提示使用實際接受影像尺寸，snapshot/export/headless尺寸不改。

最新workspace：1852 passed、0 failed、20 ignored；check exit0。證據 auto-repaired-{workspace,check,exits,command}.log。第一輪67個loopback沙箱失敗不計為通過，修正為明確允許network-bind及localhost後重跑。測試從src、scratch HOME、原Cargo cache、nice19、offline/locked、j4、test-threads1執行。

獨立審查找到多窗格last-writer geometry問題；已改成active pane id個別追蹤、共同最小有效well、移除stale id、忽略隱藏/零尺寸窗格，effective scale僅乘一次。31Monitor、102pane、7locale測試通過，複查確認接線正確。其餘scheduler/lifecycle/title/echo/marker回歸保留。

## 固定條件錄影比較

Evidence根：/private/tmp/concat-large-v3.fhMJFk/preview-auto-automation/paired。

保存的Half基準binary SHA256=7027a2da945c231fbd7f75bf11b3c424a1f218a1a27b7fc54ae6a1f40cd4a625；Auto candidate=f6273273476ea08d5135096b5330900b9a6258b1d5d3e85aa24b52a2b287bf1f。

24份有效錄影：兩種解析度各自Half/Auto暖機一次（共4份，不計分），再各5對（共20份計分），順序AB/BA交替。固定1400×900視窗、710×390預覽區錄影、scale1、相同中性transform合成素材、proxy關閉、沒有clip選取。每次核對專案/執行檔摘要與使用者discovery mtime未變。三次無效嘗試保留排除理由，不挑選最快樣本。

使用真正來源畫格與capture PTS比對所有20份，未見重播或倒退。觀察到的畫面變化率中位數：1080p Half29.89、Auto29.95次/秒；4K Half29.93、Auto29.90。沒有建立可重複的退步；4K第一對Auto較差（29.14對29.86，最長觀察間隔107對70ms）明確保留。這不是應用程式FPS、physical scanout或所有硬體保證；capture取樣也不能直接證明app掉幀。引擎log跨run flush，無法可靠分配逐run/per-frame等待時間，不製造wait分佈。

原人工1080p/4K錄影只算pilot；其中Auto4K有stretchY0.9386，排除公平效能比較。正式自動錄影均使用乾淨byte-identical副本。資料見 analysis/{per-run,summary}.json、report.md及原始recordings。

## 功能實機證據

functional/{summary,pixel-comparison,integrity,functional-closeout}.json：1080p及4K皆於6秒比較Auto暫停Full與手動Full，badge之外的相同screen ROI共247160pixels差異0、沒有縮放/重取樣。這是螢幕可見區域一致，不是整張原生framebuffer證明。

4K視窗1400×900→1200×800→還原，播放Auto562×316、暫停恢復3840×2160。來源播放器Source·4k.mp4短播放Auto668×376、暫停恢復3840×2160。一般播放/自然結束/中途暫停的AX與影像證據保存。

所有capture使用ScreenCaptureKit desktopIndependentWindow及preview/status ROI，不錄音、不擷取其他app、不上傳。自動操作核對binary/PID/native前景與AX hit-test，沒有盲目按鍵或拖動圖片控制點。所有已登記測試window依ownership檢查後停止，原始檔與scratch證據保留。

## 限制與後續

真實HiDPI硬體目前無2×screen；UI200%與多窗格操作因不可辨識安全target停止，使用者同意另案補驗。見兩筆follow-up issues。未做所有顯示器/renderer/素材的保證。Advisor最後呼叫失敗（主模型不存在、備用額度限制），不宣稱其審查通過。未更新Applications安裝版，未commit/push；變更待歸檔。Scratch不保證永久保存。
