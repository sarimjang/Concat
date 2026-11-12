## Why

兩份 spec 的 Known Gaps（已知限制）各有一條已經和程式不符，讀 spec 的人或 agent 會被誤導：

- sound-layers：寫著主軌 clip 改速時，蓋在上面的聲音圖層不會跟著重映射。linked-retime（2026-11-02 archive）之後，linkage 開啟時，完全落在被改速 clip 舊範圍內的聲音圖層會跟著重映射。
- clip-timing：concat-egy.3.16 那一條寫著 `timeline_read` 的摘要不回報 linkage。timeline-summary-linkage（2026-11-12 archive）之後已經回報 `timeline.linkage`。

sound-layers 在 BOUNDARIES b 表是凍結的；2026-11-12 user 選擇開一個小變更，只改這一條（concat-egy.3.17）。

## What Changes

- 依 linked-retime 與 source-time-mapping 的前例，在 apply 時直接改主 spec 的 Known Gaps 文字，不寫 delta spec：
  - docs/spectra/specs/sound-layers/spec.md：「A sound layer can still drift…」改寫為現況：linkage 開啟時改速會重映射完全落在舊範圍內的聲音圖層；仍不跟的情況（linkage 關閉、非主軌 ripple、跨越 ripple 點的聲音圖層、`ripple: false` 的加速、平均速度不變的曲線改形）保留。Evidence 指向 `follow_main`、`make_room` 的改速分支與 `linked_retime::carry`。
  - docs/spectra/specs/clip-timing/spec.md：concat-egy.3.16 那一條移除「`timeline_read` 不回報 linkage」的部分，保留「ripple delete 的回覆不說刪了哪些字幕」。

## Owns

- `sound-layers`：只限 Known Gaps 中 linkage 下聲音圖層偏移的那一條（BOUNDARIES b 表例外）。
- `clip-timing`：只限 Known Gaps 中 concat-egy.3.16 那一條（BOUNDARIES b 表 ③）。

## References

- linked-retime（已 archive）：改速時其他 lane 的重映射規則。
- timeline-summary-linkage（已 archive）：`timeline.linkage`。

## Non-goals

- 改任何 requirement 或程式。
- sound-layers 的其他內容（仍凍結）。

## Impact

- Affected specs: none（沒有 requirement 改變；只更正兩份主 spec 的 Known Gaps 文字）
- Affected code:
  - New: (none)
  - Modified: (none)
  - Removed: (none)
- Compatibility: no capability-level observable behavior changes
