**驗收順序（Supersedes：逐項全案零缺漏後才能開工下一項）**：依使用者核准，1.1 至 4.1 仍依原順序逐項 TDD；`after` 以前項實作已通過定向測試為開工條件，不以提前勾選為條件。每步保留先失敗再通過的證據。各項要求的全案覆蓋零缺漏於本案全部功能完成後統一驗收；完整測試、審查及 `spectra coverage audio-beat-map --json` 確認 `missing = 0` 後，才按原順序整批勾選。任一未通過均不勾選。

## 1. 基本偵測與模組註冊

- [x] 1.1 對應 `Bounded mono PCM analysis returns source beats`。先寫紅測試 `beat_map::tests::finds_regular_pulses_with_known_offset`：在 `detect` 尚未實作時必須失敗。再以最小實作完成 onset 包絡與週期估計（採「以 onset 包絡與正規化自相關估計週期（方案 A），不採頻譜梳狀濾波加動態規劃（方案 B）」）、由「相位由格點 onset 質量決定」的相位選擇、拍點輸出，以及在 `src/crates/concat-project/src/lib.rs` 註冊 `pub mod beat_map;`；整體落在「有界分析與 std-only 模組」的邊界內。完成時 rate=1000、4000 樣本、125 起每 500 樣本脈衝回傳精確樣本、500 樣本週期與 125 相位，且分析受 120000 區塊上限約束。驗證：`cargo test --locked --offline -p concat-project beat_map::tests::finds_regular_pulses_with_known_offset`；測試標注 `// spectra-scenario: beat-maps / Regular pulse with a known offset` 與該 Example 的完整註記（以 capability / Scenario / Example 為準，不含 Requirement）。

## 2. 強弱、能量區段與拒絕

- [x] 2.1 [after: 1.1] 對應 `Strength and energy regions are reported`、`Confidence gates unreliable results`。先寫紅測試：強弱交替、能量區段邊界、靜音、無效 rate、高能量不規律。再實作 strength、energy_regions，以及「信心由自相關峰值與在格 onset 比例組成，並以門檻拒絕」的 confidence 與 limitation。完成時 24000/12000 交替為首強次弱，靜音回空且帶 `Silence`，rate=0 帶 `InvalidRate`，不規律高能回空且帶 `Irregular`。驗證：`cargo test --locked --offline -p concat-project beat_map`；測試標注 `// spectra-scenario: beat-maps / Alternating loud and quiet pulses`、`... / Energy region boundaries`、`... / Silence`、`... / Invalid sample rate`、`... / Loud but irregular sound`。

## 3. 變拍分段

- [x] 3.1 [after: 2.1] 對應 `Tempo changes are represented by sections`。先寫紅測試：週期 500 轉 250 的變拍，以及沒有穩定局部週期的不確定區間。再依「變拍以分段局部重估表示，不用單一 BPM」以滑動窗局部重估週期與相位、合併一致區間為 `BeatSection`，證據不足處標 `TempoUnstable` 且不捏造拍點。完成時至少兩段不同 `period_samples`，所有回報拍點都是真實脈衝。驗證：`cargo test --locked --offline -p concat-project beat_map`；測試標注 `// spectra-scenario: beat-maps / Two stable tempos`、`... / Unstable region`。

## 4. 校正版、誤差與覆蓋收尾

- [x] 4.1 [after: 3.1] 對應 `Manual correction preserves the detection`、`Missed beats and timing deviation stay observable`。先寫紅測試：起拍偏移、48 kHz 首尾脈衝（含最小負值與末塊單樣本）、首尾缺拍、單一漏拍不位移、時間偏差不超過該段週期的八分之一、長輸入截斷，以及校正後 `effective_beats` 回傳校正清單而 `detected` 不變，覆測連續校正版本、明示清空以及 Reject invalid corrections 每個拒絕條件。再實作「拍點位置保留原始樣本索引，並以 `sourceTime` 導出」、「人工校正版保留原始偵測」的 `Correction`、`CorrectionSource` 與 `effective_beats`，並標示 `Truncated`。完成時 `spectra coverage audio-beat-map --json` 顯示 0 missing，且 `cargo test --locked --offline -p concat-project beat_map` 全綠。驗證：上述兩個命令；測試標注 `// spectra-scenario: beat-maps / Corrected map`、`... / One pulse removed`、`... / Long input is bounded`。
