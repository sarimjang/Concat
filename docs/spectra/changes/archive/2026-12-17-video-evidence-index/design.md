## Context

S1 `video-evidence-index` 擁有新的 `video-evidence` 能力，只 reference `transcription`、`media-frames`、`preview-rendering`、`time-mapping`、`clip-timing`。現況：`concat-project` 已有 `source_map`（`engine_clip`、`quantise_video_time`、`video_engine_clip`、`video_source_at`、`map_source_times`）與 `mask_rect`（`MaskSpace`、`MaskUnit`、`Placement`、`media_to_frame`、`to_mask`），但沒有把多種觀測綁在同一版本與時間域的索引。時間依 D-12 分雙域：專案／音訊微秒，以及影片輸出幀格。本 change 只在本機做純函式與測試，不改檔案格式、API 或 MCP。

## Goals / Non-Goals

**Goals:**

- 同版多訊號索引：每個 span 綁 tick 區間、來源、時間軸位置、可見性與獨立旗標。
- 精確缺測與可見性：列出已取樣與缺口；遮擋、裁切、變速、hold（無對應）各自標示或記為 unknown。
- 同源多位置：同一 media 的多個位置各自保留，不合併。
- 操作、閱讀、授權、首次結果各自獨立保留。
- 以既有 `source_map`、`mask_rect` 查驗遮擋與裁切／變速，不自行換算。

**Non-Goals:**

- 不做 OCR、VAD、其他新偵測器或速度判斷。
- 不改檔案格式、不新增依賴、不改 lockfile、不改 API／MCP。
- 不寫回影片、不做剪輯決策、不混存平台貼文統計。
- 不讀私人素材；僅以合成觀測實作與測試本機 Rust 證據索引。

## Decisions

### 以有序半開 span 清單取代逐幀布林陣列

方案 A：`Vec<EvidenceSpan>`，每段是半開 `TickRange` 加旗標，索引只要求不重疊、允許缺口。方案 B：每個訊號一個逐幀 bitset。

選 A。B 的 bit 只有真／假，無法區分「未取樣」與「取樣為假」，也無法承載可見性與來源；A 的記憶體與序列化大小隨 span 數而非幀數成長，查詢以二分搜尋即可。B 只保留為測試中的小樣本對照。

### 版本與覆蓋分開判定，風險旗標不因缺測抹去

`is_complete` 只回答覆蓋與版本可核：`expected > 0`、span 從 0 連續覆蓋到 `expected` 且無重疊、每段的 `speech` 都已知。版本不符不是丟棄理由：`merge` 遇到不同版本回 `VersionMismatch`，自身不變（all-or-nothing），呼叫端保留另一份。

無論是否 complete，summary 的 `action`、`reading`、`consent`、`first_result`、`sensitive` 任一命中即保留；`running` 是例外，必須 complete 且全段 running。錯誤型別為 `EmptyRange`、`OutOfRange`、`Overlap`、`VersionMismatch`，全部是結構性拒絕，不靜默丟資料。

### 可見性與時間換算只委派 source_map 與 mask_rect

`Visibility` 為 `Visible`、`Occluded`、`Cropped`、`Unknown`。時間一律經 `source_map::engine_clip`／`video_source_at`（影片輸出幀格）或 `Clip::source_time_at`／`timeline_time_of`；幾何一律經 `mask_rect::media_to_frame`／`concat_core::mask::fitted_picture`。禁止自寫 `start + (src - source_start)/speed`。

分類優先序（越不確定越前）：`Unknown`（hold 沒有 source→timeline 答案、缺來源）→ `Cropped`（`media_to_frame` 回 None：裁掉或完全離框）→ `Occluded`（上層遮住）→ `Visible`。`retimed` 獨立記錄變速，不代表遮擋或可見。遮擋或裁切不抹去其他旗標。

### 同源多位置不合併為單一區間

同一 media 被重用、裁切或變速時，以 `(media, sourceTime 半開區間)` 搭配各自的 timeline 位置儲存。`positions_of` 回傳全部位置，排序但不去重、不聯集，避免把兩個剪點之間的空隙誤當連續播放。

### 只接觀測，不新增偵測

輸入是既有觀測：transcription 的語音區段、media-frames 的抽樣、preview-rendering 的畫面、操作事件。本 change 不呼叫模型、不新增 VAD／OCR、不判斷該不該加速。

## Implementation Contract

**Behavior**

- `VideoEvidenceIndex` 是同版索引：`push` 逐段加入，`coverage_gaps` 列出未取樣區間，`is_complete` 與 `summary` 回答覆蓋與風險，`spans_at`／`positions_of` 供查詢。
- tick 只當序列位置；tick 與秒的對應由呼叫端提供，索引不假設 fps、不自行換算。

**Data shape（concat-project）**

```rust
pub struct TickRange { pub start: u32, pub end: u32 } // 半開，start < end
pub struct TimeSpan { pub start: f64, pub end: f64 }  // timelineTime 秒，半開
pub struct SourceSpan { pub media: String, pub start: f64, pub end: f64 } // sourceTime 秒
pub enum Visibility { Visible, Occluded, Cropped, Unknown }
pub struct SignalFlags {
    pub channel_speech: Vec<Option<bool>>, // 各預期聲道各一格；缺測填 None
    pub weak_transient: bool, pub update: bool, pub deliberate_pause: bool,
    pub running: bool, pub action: bool, pub reading: bool,
    pub consent: bool, pub first_result: bool, pub sensitive: bool,
}
pub struct EvidenceSpan {
    pub version: u32, pub range: TickRange,
    pub retimed: bool, pub transcript_refs: Vec<String>,
    pub ui_refs: Vec<(String, MaskRect)>, // 不透明目標引用、output-frame 區域，沿用本 span 的區間
    pub occurrence: String, // 同一版的片段出現識別
    pub source: Option<SourceSpan>,
    pub timeline: Option<TimeSpan>,
    pub visibility: Visibility,
    pub signals: SignalFlags,
}
pub struct EvidenceSummary {
    pub weak_transient: bool, pub update: bool, pub deliberate_pause: bool,
    pub complete: bool, pub speech_activity: bool, pub running: bool, pub action: bool,
    pub reading: bool, pub consent: bool, pub first_result: bool, pub sensitive: bool,
}
pub enum IndexError {
    InvalidObservation,
    EmptyRange { start: u32 },
    OutOfRange { start: u32, end: u32, expected: u32 },
    Overlap { start: u32, previous_end: u32 },
    VersionMismatch { expected: u32, found: u32 },
}
impl VideoEvidenceIndex {
    pub fn new(version: u32, expected: u32) -> Self;
    pub fn push(&mut self, span: EvidenceSpan) -> Result<(), IndexError>;
    pub fn merge(&mut self, other: &VideoEvidenceIndex) -> Result<(), IndexError>;
    pub fn coverage_gaps(&self) -> Vec<TickRange>;
    pub fn is_complete(&self) -> bool;
    pub fn summary(&self) -> EvidenceSummary;
    pub fn spans_at(&self, tick: u32) -> Vec<&EvidenceSpan>;
    pub fn positions_of(&self, media: &str) -> Vec<TimeSpan>;
}
pub fn classify_visibility(
    timeline_time: Option<concat_core::Rational>, frame_rect: Option<MaskRect>,
    occluded_by_upper_layer: bool,
) -> Visibility;
```

**Failure modes**

- 每個 span 表示同一觀測窗口；同時事件用獨立旗標及引用陣列表示，拒絕窗口重疊。push 檢查版本；merge 檢查版本及 expected 一致。空白 occurrence、非有限或倒置的秒區間、不一致 expected 或前後聲道數不一致回 InvalidObservation；空區間、越界、重疊回對應錯誤。全部拒絕均不改索引。
- speech 由聲道彙總：任一為真就保留活動；空陣列或任一 None 未完整，其他聲道仍保留；僅全體已知且為假可視為無語音。弱瞬態不推論語音。逐字稿與重複辨識只保存版本內引用，不以平台資料改寫，UI 引用不負責推定身份。
- 版本不符：`VersionMismatch`，兩份索引都保留。
- `speech` 未知：允許儲存，但 `is_complete` 為 false；`speech_activity` 僅記是否有已知正例。
- 未取樣的 tick 不在任何 span：不得當作靜止、等待或無效內容。
- hold clip 或無來源：`Unknown`。遮擋、裁切不改變其他旗標。

**Acceptance criteria**

- `cargo test --locked --offline -p concat-project video_evidence` 全綠。
- 測試涵蓋：缺口、重複與越界、跨版 `merge` 的原子性、暫時授權、首次結果、無聲操作、同源多位置、遮擋、4:3 素材置入 16:9 的裁切、曲線變速下的時間往返、hold 記為 `Unknown`、缺音。
- `spectra coverage video-evidence-index --json` 無 missing。

**Scope boundaries**

- In scope：`src/crates/concat-project/src/video_evidence.rs`（含測試）與 `src/crates/concat-project/src/lib.rs` 的模組註冊。
- Out of scope：檔案格式、API／MCP、其他 crate、任何偵測器、速度判斷、剪輯決策。

## Risks / Trade-offs

- [tick 與秒的對應由呼叫端提供，索引可能與實際 fps 不一致] → 索引不假設 fps；測試使用明確換算，時間查詢仍經 `source_map`。
- [遮擋與可見性來自觀測，可能誤判] → 不確定一律記 `Unknown`，不推定可見。
- [旗標採 sticky 可能過度保留] → 這是刻意的：授權與隱私寧可保留；summary 分開欄位，不合成單一分數，也不推論剪輯決策。
