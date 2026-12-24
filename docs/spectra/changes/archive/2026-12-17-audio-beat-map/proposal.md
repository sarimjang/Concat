## Why

B1 需要可校正的節拍圖：固定 BPM 無法表示變拍，高能量但不規律的聲音也不應被當成可靠拍點。現有時間軸與專案文件沒有音源拍點、相位、強弱、能量區段或信心的本機表示，B2 對拍、E6 混音、E8 參考分析與 AU1 產生配樂因此沒有共同輸入。

## What Changes

- 在 `concat-project` 新增純函式模組 `beat_map.rs`（含測試），分析有界單聲道 PCM，輸出以音源樣本索引表示的拍點、相位、估計週期、強弱、能量區段與信心；無可靠拍點時允許空結果，不以固定間距冒充偵測。
- 明確拒絕無效採樣率、靜音與高能量但不規律的聲音；變拍不被假裝成單一固定週期，結果須標示可信範圍與未涵蓋區間。
- 提供由人工校正拍點產生的校正版，保留原始偵測、校正來源與單調版本，拒絕超出分析範圍的校正，不改檔案格式。
- 在 `src/crates/concat-project/src/lib.rs` 註冊模組；不新增依賴，不改 lock、API 或 MCP。

## Owns

- `beat-maps`: 音源拍點、相位、強弱、能量區段、信心與人工校正版本的本機純函式表示。

## References

- `time-mapping`: 只沿用既有時間域詞彙；本 change 不接檔案或時間軸，也不建立第二套時間映射。

## Non-goals

- B2 對拍計畫、動畫提示或任何時間軸套用（beat-alignment）。
- 檔案格式、專案文件、Command／serde 變體、API/MCP 工具或 schema 變更。
- GUI、播放、波形顯示與跨模組接線。
- 固定 BPM 假設、音樂類型分類、音軌分離、模型推論或網路下載。
- 修改 `sound-layers` 或既有時間映射政策；使用私人媒體或研究資料。

## Capabilities

### New Capabilities

- `beat-maps`: 有界單聲道 PCM 的音源拍點圖，含相位、週期、強弱、能量、信心、不規律拒絕與人工校正版本。

### Modified Capabilities

無。

## Impact

- `src/crates/concat-project/src/beat_map.rs`（新檔，含單元測試）
- `src/crates/concat-project/src/lib.rs`（只新增 `pub mod beat_map;`）
- 無依賴、lock、API、MCP 或檔案格式變更。
