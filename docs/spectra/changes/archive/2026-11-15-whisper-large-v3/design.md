## Context

目前 KNOWN_MODELS 有七項，model_file 以 known(id) 拒絕表外模型。settings 的 transcriber_accuracy 已對 large 前綴回傳五顆星；API DEFAULT_MODEL 固定為 Turbo。transcription spec 的 Turbo 條目要求它位於表尾，因此 Large v3 插入 small 與 Turbo 之間，不改該契約。

既有模型暫存副本實測為 3,095,033,483 bytes，SHA-256 為 64d182b440b98d5203c4f9bd541544d84c605196c4f7b845dfa11fb23594d1e2。專案建置的 whisper.cpp 1.8.3 原生診斷成功解碼 120 秒、53 段；這不是 Rust Transcriber 或人工逐字稿驗證。證據在本次工作記錄 concat-ps4 所列 scratch，消失時須重跑，不能以摘要代替。

## Goals / Non-Goals

Goals：註冊真實模型身分；隔離驗證正常的 Rust 載入、VAD、時間映射與段落後處理；不增加下載需求。

Non-Goals：proposal 的所有範圍排除適用；尤其不將 Memo 路徑硬編碼、不掃描使用者資料、不更改 GUI 版型、不重構跨檔案邏輯、不做字幕警示。

## Decisions

### 沿用模型清單與檔案供應流程

擴充 KNOWN_MODELS，而非把 Large v3 改名成 Turbo，或開放任意 id。沿用既有下載來源組合與摘要檢查；本次驗證只供應已知暫存副本，不呼叫網路。新增項目的大小、摘要取自實測副本，不宣稱已核對遠端來源；遠端下載驗證不列為已完成能力證據。若日後核對到固定 upstream URL 內容不同，停止該下載驗證並回報，不放寬摘要檢查。

### 隔離的真實 Rust 轉錄測試

用 AppDirs::under 指向明確指定的 scratch data root；不用 AppDirs::locate，避開 portable 搜尋。新增 ignored test，以 CONCAT_LARGE_V3_TEST_ROOT、CONCAT_LARGE_V3_TEST_AUDIO、CONCAT_LARGE_V3_TEST_MODEL 接收暫存目錄、音訊、模型；缺少任一變數就清楚失敗。寫入前 canonicalize root、模型及音訊；root 須位於系統暫存目錄之下且不是系統暫存目錄本身，模型與音訊的實體路徑須位於同一暫存根，拒絕 symlink 逃逸。在 root 下建立全新資料子目錄，不沿用已有 app data。驗證全部素材存在後，以既有 supply/download_model 完成摘要檢查，再走 Transcriber::transcribe。以獨立測試程序執行，並在 runtime 阻擋網路；若環境不能提供阻擋，停止並回報，不能僅憑先呼叫 supply 宣稱離線。確認 VAD 使用專案內嵌資產，若實際需要其他下載則停止。輸出 serde JSON Segment，保留 noSpeechP 與 minTokenP，不改 API TranscriptSegment。

## Implementation Contract

1. 清單測試斷言八個 id 的確切順序、Large v3 多語、大小與摘要、Turbo 仍在表尾；未知 id 仍失敗。API 測試替身模型表同步，既有預設及 Invalid 錯誤列舉測試保持覆蓋。
2. 檔案供應成功後原檔仍在；錯誤摘要供應失敗且安裝狀態仍缺少。錯誤摘要測試採小型假檔，不依賴真實大模型或網路。
3. ignored test 輸入已準備的 120 秒 WAV 與模型副本，要求至少一段、非空文字、有限且 0 <= start < end <= 實際解碼音訊時長加 0.1 秒的 sourceTime，以及逐段 start 不遞減；內部 no_speech_p/min_token_p 有限且落於 0..1。0.1 秒是明確接受的時間邊界容差，不是量測準確率。測試結束釋放 Transcriber，程序 exit 0。
4. 模型說明承認約 3.1 GB 權重與較大資源需求；不宣稱信心等於正確率。settings 只增加五顆星與既有選擇保持的回歸案例，保留原 helper；以既有模型已被選取為前提，確認新增或安裝 Large v3 後仍維持該 ID。
5. build/test 全部從 src 執行，scratch HOME、既有 CARGO_HOME、--offline --locked、nice -n 19、-j 4；SKIA_BINARIES_URL 指既有暫存 tarball。先讓新清單測試失敗，再加入模型。沒有背景 cargo 時才修改 Rust。apply 前仍執行 spectra drift whisper-large-v3；上游同步豁免不豁免本機 drift 與 owner 檢查。

## Risks / Trade-offs

- 大模型記憶體成本 → 先用 15 秒 smoke，再完整 120 秒；失敗保留 log，不以小模型替代通過證據。
- 非人工字幕 → 僅驗證模型支援與輸出合法，不計算正確率或設定警示門檻。
- 遠端來源尚未核對 → 本次只驗證本機供應，報告明列遠端下載未測，不新增對外操作。
- 現行 spec 有其他歷史矛盾 → 本次只修改模型條目，其他問題另案追蹤。

## Migration Plan

無檔案格式或設定遷移。只有新增模型項目；既有模型選擇與 Turbo 預設不變。取消此變更時移除新增項目，不刪除使用者模型。

## Open Questions

無待決產品問題。上游同步已獲本次豁免；遠端來源驗證需另行對外操作授權，並非本機相容性測試的前置。
