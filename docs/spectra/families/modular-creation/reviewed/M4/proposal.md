## Why

使用者需要能自行組合、重用與修改的文字動態，而不是只能選固定標題特效。文字必須先保留連字、組合符號與雙向排版的完整形狀，再套用可組合的動畫；字型與樣式也必須跟著模組保存，不能換台機器就變樣。

## What Changes

- 增加typed文字／字型樣式／paint／layout／unit modifier registry descriptors，以generic graph建構與發布。
- 完整contextual shaping後才產生安全文字單位，logical/visual order分開，不能以codepoint切圖冒充塑形。
- 使用pinned font bytes/face/axes與明示fallback，靜態metrics、有限支援範圍及strict overflow。
- 通用modifier compound重用既有Scalar曲線與modulePhase，不新增寫死的動畫recipe。
- 接既有M3 anchors/repair/override/history/slots及M2 admission/cache/native Picture，不新增另一個style authority。

## Owns

- creation-typography
- creation-modules（只限新typed typography/style descriptors）
- composition-evaluation（只限typography evaluation）
- module-authoring（只限typed文字/style authoring）

## References

- document-authority
- templates
- preview-rendering
- export-pipeline
- keyframes
- clip-mask
- mcp-tool-surface

## Non-goals

改M1 node-v1、M2 text.basic/Time128/profile-v3或M3 requiredFeatures集合；system fallback、下載/生成字型、任意shader、animated metrics/reflow/paint、autofit、vertical text、legacy Text migration、M5 executor。新名詞已登記BOUNDARIES，不改既有時間詞義。

## Capabilities

### New Capabilities

- `creation-typography`: strict pinned contextual layout、cluster-safe units、通用文字modifier與bounded raster。

### Modified Capabilities

- `creation-modules`: trusted typed style/文字descriptor及完整font dependency traversal（ADDED）。
- `composition-evaluation`: prepared typography identity、native Picture與resource limits（ADDED）。
- `module-authoring`: generic建構、typed controls與安全text anchors（ADDED）。

## Impact

主要接縫為src/crates/concat-text/src/lib.rs、src/crates/concat-text/Cargo.toml、src/crates/concat-host/src/titles.rs、src/crates/concat/src/studio/text.rs、src/crates/concat/ui/inspector/text-panel.slint。需補足grapheme/word segmentation的pinned本機依賴/資料與version fingerprint；規劃不授權下載。MCP/API只追加按需schema，templates只consume已定closure/slot契約，不改legacy FillSlot。

依contract-v3及reviewed/M1/M2-wide/M3；本輪僅planning，可review/park，apply仍需M3 archive及全部owner handoff和明示授權。
