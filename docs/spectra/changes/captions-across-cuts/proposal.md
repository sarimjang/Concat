## Why

用素材時間加字幕（`captions_add` 的 `sourceStart`／`sourceEnd`）時，字幕只停在開頭所在的那個 clip（concat-egy.3.11）：

- 症狀 A：一個 clip 只切開、沒有刪內容，下一段在同一 lane 接著播同一段素材，畫面上看不出剪點；跨過剪點的句子卻在剪點就結束。
- 症狀 B：專案把每個 clip 的時間各自取整到微秒。不在微秒格上切開、速度又不是 1 時，前後兩段的素材區間可能差 1 µs：落在縫裡的素材時刻沒有命中（整批 `NotFound`）；落在重疊處則兩段都命中，字幕可能只剩最短長度。

## What Changes

- 素材時刻的每個命中多帶 `continuedBy`：在同一 lane、首尾相接（容差 `TOUCH` 1 µs）、播同一個素材項、素材也接續（容差 2 µs）的後續 clip id，依序列出；以及 `runEnd`：這串最後一個 clip 的結束時間。沒有接續的 clip 時兩個欄位都省略。RPC `timeline.mapSourceTime` 與 MCP `timeline_map_source` 的回覆因此多兩個可省略的欄位。
- `captions_add` 的素材時間字幕：結束點可以落在開頭 clip 或它的接續 clip 中；都不在時停在 `runEnd`（沒有接續時就是開頭 clip 的結束，與現在相同）。開頭的素材時刻沒有命中時，再用晚 1 µs 的時刻找一次，才回 `NotFound`。

## Non-Goals

- GUI 轉錄放字幕（它只轉錄一個 clip）。
- 改命中的排序或命中判定本身。
- 跨 lane、跨素材項，或中間有空隙的延伸。

## Owns

- `time-mapping`：只限 requirement「Mapping a media item's source time onto a timeline」「timeline.mapSourceTime request and reply」「MCP captions_add places captions in timeline or source seconds」（BOUNDARIES b 表 ⑤）。

## References

- `clip-timing`：split 讓後一段接續前一段的素材。
- `placement::TOUCH`（BOUNDARIES a3）。

## Capabilities

### New Capabilities

（無）

### Modified Capabilities

- `time-mapping`：命中帶接續的 clip；`captions_add` 的字幕延伸到接續的 clip。

## Impact

- 程式：src/crates/concat-project/src/source_map.rs（接續的 clip）、src/crates/concat-api/src/message.rs 與 src/crates/concat-api/src/lib.rs（回覆欄位，只新增）、src/crates/concat-mcp/src/captions.rs（放字幕）。
- 規格：docs/spectra/specs/time-mapping/spec.md。
- 相容性：回覆只多兩個可省略的欄位；沒有接續 clip 的時間軸上字幕位置不變。
