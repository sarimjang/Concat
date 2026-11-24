## 1. 尺寸策略與基準

- [x] 1.1 依「量測而非保證所有硬體速度」在scratch保留修改前的可執行檔與版本／摘要，準備合成1080p/4K播放fixture及同條件cadence量測步驟，記錄Half baseline可重現條件；不得以靜態推估代替fps結果，不操作真實專案。
- [x] 1.2 [after: 1.1] 落實 Monitor quality tier per timeline、Monitor frame size derives from output size and tier only（歸檔時更名 Monitor frame size follows manual tier or Auto policy）與「保留手動索引並新增 Auto」「流暢優先與有效實體像素」：建立monitor純策略helper，手動0/1/2不變，Auto3及無entry預設，viewportHalfcap與zero/nonfinite defer。先用spec四列尺寸及manualQuarter480x270、per-timeline明選保留測試取得行為失敗，再整合monitor.rs的策略呼叫；此階段保留可編譯。

## 2. 請求生命週期與畫面一致性

- [x] 2.1 [after: 1.2] 落實 Monitor FrameSpec request 的「分離結構失效與播放時鐘」「合併精確畫格與清晰化排程」：在monitor純狀態/helper與monitor.rs接入token/epoch/sequence、兩lane有限pending、deferredPump與120ms/300ms deadlines。假時鐘確認299/300/400ms、busy補送、newseek重設、frame不重設、slowworker仍顯示、stalecontext/outoforder/lowrefine拒絕、close/open釋放；保持普通播放不因tick逐幀過期。
- [x] 2.2 [after: 2.1] 在studio/monitor.rs、source.rs與必要lifecycle入口通知play/pause/naturalend/seek/context改變，live-title echo採resolved dimensions；整合 Proxy use is limited to playback below Full。測試來源與時間軸兩種播放、pausedfull proxyfalse、manualFull原檔、project/timeline/source切換不接收舊frame；核對save_frame_as與headless呼叫未變。

## 3. 畫面尺寸與驗收

- [x] 3.1 [after: 2.2] 落實 Quality picker in the preview pane、Displayed preview quality describes the accepted image 與「顯示實際完成畫面而非請求標籤」：在lib.rs/app.slint/preview-pane.slint接入預覽well幾何與Window有效scale一次換算，qualitySelect追加Auto、stage與實際影像WxH/等待狀態同步發布。必要的platform.rs與studio/keyframes.rs事件沿用既有機制；測試重複resize合併、DPR2不重乘、無image不顯假解析度、pendingfull仍顯舊image尺寸，locale與Slint編譯通過。
- [x] 3.2 [after: 3.1] 使用隔離視窗/合成fixture比較baselineHalf與Auto播放cadence，核對pausefull像素等於手動Full、實際完成延遲、resize/Retina/sourceviewer/scrub與title echo；對可重現效能退步先定位修正，不宣告通過。跑workspace tests與cargo check，完成Spectra verify/review，保存測試／量測／人工證據與限制，不commit／push。

驗收範圍註記：使用者同意以本次已驗證範圍結案；真正 2× HiDPI／介面縮放與多 Preview 窗格實機操作分別留待 concat-egy.4.2.1、concat-egy.4.2.2，不記為實機通過。完整證據、錄影觀察指標與限制見 verification.md。
