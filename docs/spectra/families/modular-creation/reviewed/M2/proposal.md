## Why

M1能保存可組合graph，但結構有效／已發布不代表會正確出圖。M2建立真正isolated Picture evaluation與有界預覽影格，避免直接flatten、contain-fit、錯誤cache或容錯略項破壞作品語意。

## What Changes

- 執行M1七類node-v1並追加有限可信visual/motion descriptors，保留canonical graph及source maps。
- 新增isolated working surfaces、明確affine placement、group opacity/mask/effect與嚴格錯誤。
- 一個frame-grid SampleContext供standalone PNG preview及exact PNG sequence/manifest共用。
- 使用M1固定資源與M0/M1認證/控制/receipt；加入resource admission、cache隔離、cancel draining及受權artifact delivery。

## Owns

- composition-evaluation
- module-authoring（僅preview/diagnostics新增要求）

## References

- creation-modules
- document-authority
- preview-rendering
- export-pipeline
- clip-timing
- time-mapping
- keyframes
- clip-mask
- effect-layers
- mcp-tool-surface

## Non-goals

Project instance writer/timeline module export接線（M3）、legacy template變更、進階typography（M4）、executor（M5）、HDR profile、cutout分析接線、任意shader、下載/生成資產、光流/shutter blur、一般nested media retime或改既有幀格政策。

## Capabilities

### New Capabilities

- `composition-evaluation`: faithful bounded standalone graph evaluation、嚴格資源/時間/色彩與快取。

### Modified Capabilities

- `module-authoring`: 依已審查M1 planned契約追加preview/diagnostics要求；不改M1定義/發布語意，delta僅ADDED。

## Impact

新增host evaluator/jobs/resource adapters；擴充 src/crates/concat-render/src/plan.rs、src/crates/concat-render/src/gpu.rs 的isolated/affine接縫；重用 src/crates/concat-host/src/titles.rs、src/crates/concat-export/src/lib.rs、src/crates/concat-core/src/timeline.rs 的適用部分。追加 src/crates/concat-api/src/message.rs、src/crates/concat-mcp/src/tools.rs 的有限介面。

M0/M1仍是planned snapshots，apply需M1 archive與drift。按BOUNDARIES e9本輪可先規劃/park，不取得實作或provider授權。
