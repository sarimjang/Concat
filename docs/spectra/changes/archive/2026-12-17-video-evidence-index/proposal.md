## Why

S1 要回答「觀眾在哪個時間看到了什麼」。僅憑時間軸上片段與關鍵影格，無法同時保留同一版本的畫面更新、聲音活動、操作、閱讀、授權與首次結果等訊號，也無法把缺測、遮擋、裁切或變速後的未知區段誠實標出。缺這層索引，S2 的診斷只能從逐字稿推測，沒有可回到時間軸的證據。

## What Changes

- 新增 `video-evidence` capability：同版多訊號證據索引，把每個觀測（畫面更新、語音活動、弱瞬態、取樣缺口、UI 位置／可見區間、操作、閱讀、授權、首次結果）綁到 `version`、`tick` 與時間域，同一觀測區間允許多訊號共存，並標示敏感區。
- 精確缺測與可見性：未取樣維持未知，分別記錄遮擋、裁切與變速，變速本身不代表不可見，不推定為靜止、等待或無效內容。
- 同源多位置：同一素材在時間軸多處重用時，每個位置各自保留時間域與可見性，不互相覆蓋。
- 操作、閱讀、授權與首次結果各自獨立保留；任一命中即保留，不因缺測、回復原狀或版本不符而抹去。
- 以純合成案例查驗遮擋與裁切／變速，涵蓋無聲操作、回到原畫面的授權、重複辨識、晚到結果與缺音。
- 只接觀測輸入；時間與幾何換算一律委派既有 `concat_project::source_map` 與 `concat_project::mask_rect`。

## Owns

- video-evidence

## References

- transcription
- media-frames
- preview-rendering
- time-mapping
- clip-timing

## Non-goals

- 不做 OCR、VAD 或其他新偵測器；只索引既有觀測輸出。
- 不做速度判斷或剪輯決策；不建議加速、刪片、剪點或改變原速。
- 不改檔案格式，不新增依賴，不改 lockfile，不改 API／MCP 介面。
- 不自行換算時間或幾何；禁止 `start + (src - sourceStart)/speed` 這類手寫映射。
- 不把平台貼文統計與片內取樣混存；移除帳號統計不得改變同一版影片的證據。
- 不讀私人影音、逐字稿、截圖或研究資料；僅以合成觀測實作與測試本機 Rust 證據索引。
- 不實作 B1 節拍偵測、字幕、轉錄或預覽渲染；不修改這些既有 capability。

## Capabilities

### New Capabilities

- `video-evidence`: 同版多訊號的證據索引與查詢：時間域、覆蓋與缺測、可見性、同源多位置，以及各自保留的操作／閱讀／授權／首次結果／敏感區旗標。

### Modified Capabilities

（無。本 change 只 reference 既有能力，不寫它們的 spec delta。）

## Impact

- 新增 `src/crates/concat-project/src/video_evidence.rs`（純 Rust 函式，內含測試）與 `src/crates/concat-project/src/lib.rs` 的模組註冊；不新增依賴。
- 由本 change 建立 `docs/spectra/specs/video-evidence/spec.md`。
- 驗證命令：`cargo test --locked --offline -p concat-project video_evidence`。
- 無 API、MCP、檔案格式或 lockfile 變更。
