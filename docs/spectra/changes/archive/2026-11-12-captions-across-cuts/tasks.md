## 1. 接續的 clip

- [x] 1.1 先寫測試（應失敗）：concat-project source_map 測試 `a_split_clip_is_continued_by_its_other_halves`，照「A clip split in three」與「A gap is not a continuation」斷言 `continued_by`／`run_end`。驗證：實作前失敗。
- [x] 1.2 實作 requirement「Mapping a media item's source time onto a timeline」的接續 clip：`SourceHit` 加 `continued_by`、`run_end`，`map_source_times` 依同 lane、首尾相接（`TOUCH`）、同素材項、素材接續（2 µs）計算。驗證：1.1 通過，`cargo test -p concat-project source_map` 全過。 [after: 1.1]
- [x] 1.3 實作 requirement「timeline.mapSourceTime request and reply」：`concat-api` 的 `SourceHit` 只新增 `continuedBy`（空時省略）與 `runEnd`（無接續時省略），由 `map_source_times` 帶出。驗證：concat-api 測試斷言 split 後的回覆帶兩個欄位、沒有接續時 JSON 不含它們。 [after: 1.2]

## 2. 字幕延伸

- [x] 2.1 實作 requirement「MCP captions_add places captions in timeline or source seconds」：`Captions::place` 的結束點在開頭 clip 或接續 clip 中找，否則用 `runEnd`；開頭沒有命中時以晚 1 µs 的時刻再找。先寫 captions 單元測試（split 13→17 得 3..7、13→25 得 3..10、縫裡的開頭不再 `NotFound`），實作前失敗。驗證：`cargo test -p concat-mcp` 全過。 [after: 1.3]

## 3. 收尾

- [x] 3.1 workspace 測試全過，規格 Evidence 指向新程式。驗證：`cargo test --workspace` 0 failed，`spectra validate captions-across-cuts`。 [after: 2.1]

## 4. review 修正（2026-11-12，依 /spectra-verify 與 /spectra-review）

- [x] 4.1 命中改帶 `run`（這串第一個 clip 的 id）與 `runEnd`，取代 1.2／1.3 的 `continuedBy` 清單（長串時回覆不會變大）；同一 clip 有多個候選接續時取時間軸上最早的。字幕結束點再查早 1 µs 的時刻（落在縫裡時不再跑到整串結尾）。`timeline_map_source`、`captions_add` 的說明各補一句（只新增）。補測試：speed 1.5 不在微秒格的 split 仍是同一串、結束點在縫裡、e2e 的真實 split 回 `run`。驗證：`cargo test --workspace` 0 failed、`spectra validate captions-across-cuts`。 [after: 2.1]
