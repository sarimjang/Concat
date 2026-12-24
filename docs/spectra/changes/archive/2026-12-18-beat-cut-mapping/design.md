## Context

B1 輸出 `BeatMap`：`Beat`、`BeatSection`（週期與相位都在來源取樣域）、`Strength`、能量區段、`effective_beats()`（含人工校正）與 `source_time()`。S1 的 `VideoEvidenceIndex` 提供 occurrence、來源與時間 span、可見性。E2 擁有剪點候選與 veto。時間換算由 `source_map::engine_clip`、`Clip::source_time_at`、`Clip::timeline_time_of` 負責。

## Goals / Non-Goals

**Goals:** 把可聽到的拍點定位成時間軸候選，保留來源身分與信心；弱拍、無拍、靜音與衝突時保持原節奏；輸出可供 S4a／E2 審閱。

**Non-Goals:** 不改 B1 偵測、不改 E2 veto、不移動端點、不選倍率、不寫時間軸、不渲染、不新增 MCP／API。

## Decisions

1. **只映射實際音源**：beat 的 `source_sample` 轉為 `sourceTime`，必須落在對應 media 的 S1 半開 span `[start, end)` 內；缺口、遮擋、裁切、晚到結果丟棄。同一 media 的多個 occurrence 逐一映射。
2. **只用既有映射**：timeline 位置經 `engine_clip`／`timeline_time_of`（影片輸出幀可用 `video_source_at`）；禁止 `start + (src − source_start)/speed`。
3. **強弱與信心分開**：`Strength::Weak` 保留但降權，需連續多拍或人工確認；`TempoUnstable` 或低信心不加。
4. **衝突只提示**：與語音、禁剪區、唯一操作或成果閱讀重疊時，輸出 hint 而非 cut；不繼承任何同意或強調。
5. **來源域週期**：`BeatSection.period_samples` 只在來源域；不得當 timeline 週期或 `clipFraction`。變速時 beat 身分不變，位置重算。
6. **版本與重播**：以 B1 版本與 `effective_beats` 為輸入；校正後重算，不以舊結果冒充。輸出固定排序。

## Implementation Contract

只新增 `concat-project` 模組與匯出。錯誤沿用既有 `Reason`／`Veto` 樣式；不得 `unsafe`、`allow` 或新增依賴。

## Risks / Trade-offs

- 相位漂移與 section 邊界；以半開區間與 section 內週期處理。
- 曲線變速下誤差累積；以引擎映射而非線性近似。
- 同名 media 多 occurrence 誤配；以 occurrence 逐一映射。
- 不規律高能造成假拍；沿用 B1 的 `Irregular` 與信心，不自行加拍。

## Migration Plan

純加法，無格式遷移；移除模組即回舊行為。

## Open Questions

- 對拍誤差容許值要由成品實測決定還是先定固定門檻？本版先回報偏差，不靜默位移。
