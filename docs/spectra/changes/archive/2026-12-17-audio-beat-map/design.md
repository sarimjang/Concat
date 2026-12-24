## Context

B1 需要在 Concat 內產生可校正的音源節拍圖。家族驗收要求音源拍點、強弱、估計節奏、信心、能量區段與人工校正版本；固定 BPM 不足以表示變拍，高能量但不規律的聲音不得當成可靠強拍。`BOUNDARIES` a8 已定義 `beatMap` 為音源 `sourceTime` 拍點與信心，不是固定 BPM、`timelineTime` 或 `modulePhase`。

本 change 只做 `concat-project` 內可測的本機純函式：新檔 `src/crates/concat-project/src/beat_map.rs`（含測試），並在 `src/crates/concat-project/src/lib.rs` 註冊模組。`concat-project` 目前沒有 `beat_map` 模組；本次不新增依賴，不改 lock、API、MCP 或專案文件格式，也不接檔案、時間軸或 GUI。輸入是有界的單聲道 `i16` PCM 與采样率。

## Goals / Non-Goals

**Goals:**

- 從單聲道 PCM 找出真實測到的拍點，保留原始樣本索引並可導出 `sourceTime`。
- 分列相位、週期、強弱、能量區段與信心；無可靠拍點時回空結果。
- 對靜音、無效採樣率、高能量不規律聲音明確拒絕，不以固定間距冒充偵測。
- 以分段表示變拍；無法穩定判定的區間標示限制而非猜測。
- 提供人工校正版，保留原始偵測與校正來源。

**Non-Goals:**

- B2 對拍計畫、動畫提示或任何時間軸套用。
- 檔案格式、`Command`/serde 變體、API/MCP 工具或 schema 變更。
- GUI、播放、波形顯示、跨模組接線或 `sound-layers` 修改。
- 音樂類型分類、音軌分離、模型推論、網路下載或固定 BPM 模板。

## Decisions

### 以 onset 包絡與正規化自相關估計週期（方案 A），不採頻譜梳狀濾波加動態規劃（方案 B）

**方案 A（採用）**：以約 1 ms 的 hop 計算每塊平均絕對振幅，取相鄰塊的正向差為 onset；在有界 lag 範圍內做正規化自相關，取接近最高分的最短 lag 以避免倍頻錯誤；再由格點上的 onset 質量決定相位。優點是 std-only、確定性、可解釋、可用合成脈衝精確驗證，成本為 `區塊數 × 最大 lag`。已知誤差：單一 lag 不跟隨變拍；振幅交替會讓真週期的分數低於倍數（需以交替脈衝對照實測），須以最短近最佳 lag 規則處理；非整數週期會累積相位漂移；持續音中的弱 onset 可能漏拍。

**方案 B（不採，非本版）**：以頻譜通量、梳狀濾波器與動態規劃做區域節奏追蹤。它對真實音樂、拍速八度與局部變拍較好，但需自製 FFT、更多可調參數與狀態，較難界定邊界與說明失敗原因，且不得引入外部 crate。A 的資料形狀已保留分段，未來可在同一介面換成本地追蹤器。

### 相位由格點 onset 質量決定

對候選週期的每個相位，累加整數倍格點上的 onset，取質量最大者。不用第一個或最後一個拍點推相位，避免首尾缺拍造成偏移。

### 信心由自相關峰值與在格 onset 比例組成，並以門檻拒絕

信心是 0 到 1 的值，至少綜合最高正規化自相關與「落在格上的 onset 佔全部顯著 onset 的比例」。低於門檻、少於三個拍點或沒有顯著 onset 時回空拍點；靜音與高能量不規律聲音各自帶對應限制，不共用「成功但空」的含糊結果。

### 變拍以分段局部重估表示，不用單一 BPM

全域週期只作起點。以滑動窗在局部重新估計週期與相位，合併相鄰且一致的區間為 `BeatSection`；局部信心不足的區間保留為不確定段並標示 `TempoUnstable`，不強行填入拍點。每段各自有 `period_samples`、`phase_samples` 與信心，故變拍不被表示成單一固定週期。

### 拍點位置保留原始樣本索引，並以 `sourceTime` 導出

`Beat` 存原始 `source_sample`，避免浮點累積誤差；`BeatMap::source_time` 經檢查有效樣本與非零 rate 後，交給 concat_core::Rational::new 表示樣本數與採樣率之比，再以 as_f64 顯示 `sourceTime`；無效時回 None。這是同一份位置的唯讀呈現，不建立第二套時間映射，也不涉及 `timelineTime`。

### 人工校正版保留原始偵測

`BeatMap` 同時保有 `detected` 拍點與可選的 `Correction`；`effective_beats` 回傳校正後清單，沒有校正時回傳原始偵測。校正只存在記憶體，不寫入專案文件，故不改檔案格式。

### 有界分析與 std-only 模組

分析最多前 120 000 個 hop 區塊，lag 範圍 4 到 4096 區塊；超過即截斷並標示 `Truncated`。所有型別為一般 Rust 資料，不依賴 serde、外部 crate 或作業系統資源，可在 `cargo test --locked --offline -p concat-project beat_map` 離線驗證。

## Implementation Contract

**Behavior**：`concat_project::beat_map::detect(pcm: &[i16], rate: u32) -> BeatMap` 為純函式、確定性、不 panic。相同輸入重播得到相同結果。無可靠拍點時 `beats` 為空，不得以固定間距補點。

**Interface / data shape**：

```rust
pub struct BeatMap {
    pub rate: u32,
    pub analysed_end: usize, // exclusive
    pub sections: Vec<BeatSection>,
    pub detected: Vec<Beat>,
    pub energy_regions: Vec<EnergyRegion>,
    pub confidence: f64,
    pub limitations: Vec<Limitation>,
    pub correction: Option<Correction>,
}
pub struct BeatSection {
    pub start_sample: usize,
    pub end_sample: usize, // exclusive
    pub period_samples: Option<f64>,
    pub phase_samples: Option<usize>,
    pub confidence: f64,
}
pub struct Beat {
    pub source_sample: usize,
    pub strength: Strength,
    pub confidence: f64,
}
pub enum Strength { Strong, Weak }
pub struct EnergyRegion {
    pub start_sample: usize,
    pub end_sample: usize, // exclusive
    pub mean_level: f64,
}
pub struct Correction {
    pub revision: u64,
    pub beats: Vec<Beat>,
    pub source: CorrectionSource,
}
pub enum CorrectionSource { Manual }
pub enum Limitation {
    InvalidRate,
    Silence,
    Irregular,
    Truncated,
    TempoUnstable,
    TooFewBeats,
}
```

`BeatMap` 另有 `effective_beats(&self) -> &[Beat]`、`corrected(&self, beats: Vec<Beat>) -> Result<Self, CorrectionError>`、`source_time(&self, beat: &Beat) -> Option<f64>`。以上為資料形狀；BeatMap 內部欄位不公開寫入，僅提供唯讀查詢。首次校正版本 1，再次成功加一，版本溢位、零採樣率、越界、非嚴格遞增樣本或非有限及範圍外信心均拒絕，原圖不變。空清單代表明示清除拍點。拍點可讀區間只到 analysed_end；首塊以前視為靜音，最後不足一塊仍檢查。切勿對 i16::MIN 直接取有號絕對值，採樣上限乘法避免溢位。

**Failure modes**：`rate == 0` 回空並帶 `InvalidRate`；全靜音帶 `Silence`；高能量但不規律帶 `Irregular` 且空拍；分析被截斷帶 `Truncated`；變拍段信心不足帶 `TempoUnstable`。限制是資料，不是隱性錯誤，也不含素材內容或路徑。

**Acceptance criteria**：`cargo test --locked --offline -p concat-project beat_map` 通過；測試涵蓋已知起拍偏移、變拍、靜音、無效採樣率、不規律高能、強弱拍、能量區段、首尾缺拍、漏拍與時間偏差、校正版與有界截斷。每個 spec scenario 都有對應測試並以 `spectra coverage` 核對。

**Scope boundaries**：只改 `src/crates/concat-project/src/beat_map.rs`（新檔）與 `src/crates/concat-project/src/lib.rs`（新增模組宣告）。不建立或修改專案文件結構、命令、RPC、MCP 工具、時間軸、GUI 或依賴。

## Risks / Trade-offs

- [單一週期模型在劇烈變拍或自由節奏會漏拍] → 分段局部重估並在不確定處回空與 `TempoUnstable`，不捏造。
- [弱拍或持續音中的 onset 不足] → 信心門檻與明確限制；未來可換方案 B。
- [振幅交替造成倍頻選擇錯誤] → 取最短近最佳 lag，並以合成交替振幅測例鎖定。
- [有界截斷使長片後段未分析] → `Truncated` 與 `end_sample` 明示未涵蓋範圍。
- [校正版可能被誤當成偵測結果] → 原始 `detected` 與 `correction` 分開保存，查詢經 `effective_beats`。
