# 驗證與審查紀錄

## 已驗證

- 共用 version=1 設定、獨立轉錄/TTS 根、原子保存失敗保留舊設定：locations 測試。
- managed-first、精確 bytes/SHA、HF 環境優先序、snapshot/blob 實體邊界、只讀借用：resolver 合成 manifest 測試。
- borrowed 刪除拒絕、HF 重疊與 symlink 拒絕、下載輔助檔防護：managed、Whisper fetch 與 Chatterbox fake-downloader 測試。
- Apply 與工作接納互斥、排程空檔租用、失敗／unwind 釋放、generation、其他程序重啟生效：ModelStore 確定性同步測試。
- GUI/API/TTS 路徑接線、同 id 的 engine identity 變更、CPU fallback key、公開 RPC schema 不擴充：各 crate 與 pane 測試及實際程式審查。
- 失效 managed Whisper 不顯示 installed，來源錯誤可見；負面結果 5 秒後可由 status 觸發背景重查；未變動成功結果重用；UI 只查已知 reference 路徑，不列舉 revisions；來源失效時立即撤下舊 availability/provenance：回歸測試確認先失敗後通過。
- 失效明確 TTS 根回報位置錯誤，不誤報缺下載；不存在的預設根仍有效：回歸測試。

## 執行紀錄

Scratch：/private/tmp/concat-large-v3.fhMJFk。所有 cargo 從 src 執行，scratch HOME、原 Cargo cache、nice 19、offline/locked、j4；無對外網路，workspace 僅允許 loopback。因已知測試暫存命名衝突，test-threads=1。

- 前次完整 workspace：1,796 passed、0 failed、20 ignored，model-location-final-workspace.log。此結果早於最後的窄範圍 status/source 修正，不宣稱是最終樹的全套重跑。
- 最新 Speech（chatterbox）：71 passed、4 ignored，model-location-status-green-stale-publication.log。
- 最新受影響轉錄／設定測試：24／9 passed，model-location-recovery-transcription.log、model-location-recovery-settings.log。
- 最新 check/build：exit 0，model-location-recovery-check.log、model-location-recovery-build.log、model-location-recovery-exits.log。
- 先前 API admission 測試：118 passed；其後未改接納 seam。

## GUI 與 headless

使用者確認 model-human 隔離 GUI 正常：Large v3 顯示 Hugging Face 來源、移除停用；轉錄/TTS 資料夾獨立選取及重設。此為列項人工回報，無自動截圖。驗收窗口 PID60371 已由 helper 停止，未清除 scratch。

最新 debug binary 的 headless 驗收：model-location-headless-acceptance/report.json、commands.json、valid/evidence/transcript.jsonl。doctor、有效設定、無效根控制組皆 exit0。實際公開模型清單經 17 次有界查詢／8.079 秒後將 Large v3 顯示 installed；這是此次環境量測，不是效能承諾。

兩組 config bytes 未變，fakeHF 模型 size=3095033483、SHA256=64d182b440b98d5203c4f9bd541544d84c605196c4f7b845dfa11fb23594d1e2 及 mtime 前後相同；自訂與預設模型目錄沒有新增模型檔。無效根返回 managed root unavailable; no fallback permitted。未下載、未複製模型到 managed 根。

## 審查與限制

獨立 reviewer 發現的 managed 狀態、永久負面快取、TTS 根錯誤及暫時 stale provenance 均已修正並加測試。父代理追加檢查修正了重複大檔雜湊與 UI 列舉目錄問題；最後 headless verifier 核對共用 selection predicate 與回歸紀錄，確認 stale provenance 修復。

Advisor 最終呼叫失敗：主模型不存在，備用模型額度限制。不得宣稱 Advisor 通過。

本 change 未實際載入 TTS 引擎或執行真實語音推論；模型借用的真實驗收止於公開清單及不寫入證據。刪除防護、忙碌競態、picker 取消等以合成資料／單元測試覆蓋，不宣稱均有真人操作紀錄。未核對遠端模型、不修改已安裝應用程式、未 commit/push。暫存證據不是永久保存承諾。
