## 1. 解碼後診斷

- [x] 1.1 以原生解碼結果驗證逐幀控制點（Distinguish preview and output evidence、Verify planned regions and protect private intervals），在目標播放尺寸量框，不從動畫參數推測（Measure reading and guidance on the final picture），同一計畫分開驗兩個輸出與聲音（Verify audio and matching controls）。在 concat-project 依序做影格與隱私、字卡與框、聲音的行為紅綠測試；cargo test --offline --locked -p concat-project render_checks 全過，逐項核對範例、失敗時間、隱私阻擋及 spectra coverage render-quality-checks --json 零缺漏。

## 2. 跨層驗證

- [x] 2.1 [after: 1.1] 用實際解碼的合成雙版本與 S1 核對片長、剪點、字幕、音訊樣本與外部音量量測，不手補中間輸出。驗主樹與審查副本相同，執行獨立唯讀審查、離線 core/project 全測、project fmt 與全目標 Clippy -D warnings、Spectra validate、coverage 和檔案比對；未驗範圍另列。
