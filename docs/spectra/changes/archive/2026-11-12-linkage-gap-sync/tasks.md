## 1. 更正 Known Gaps

- [x] 1.1 sound-layers 的「A sound layer can still drift…」改寫為現況：linkage 開啟時主軌改速會重映射完全落在被改速 clip 舊範圍內的聲音圖層；linkage 關閉、非主軌 ripple、跨越 ripple 點、`ripple: false` 的加速與平均速度不變的曲線改形時仍不跟。Evidence 改為 `follow_main`、`make_room` 改速分支、`linked_retime::carry` 的現行範圍，首尾行逐一確認。驗證：內容複查，`spectra validate --specs` 通過。
- [x] 1.2 clip-timing 的 concat-egy.3.16 條目移除「`timeline_read` 不回報 linkage」，保留 ripple delete 回覆不說刪了哪些字幕；確認仍引用的 tools.rs 範圍落在 `clips_remove` 說明上。驗證：內容複查，`spectra validate --specs` 通過。
