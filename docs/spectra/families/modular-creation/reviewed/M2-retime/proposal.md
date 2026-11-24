> 完整改速修訂已整合三候選，待freshcritic：依contract-v2與A-20261121；historical reviewed/M2不覆寫，舊CLI/critic結果不代表新版通過。尚不可apply。

## Why

M1能保存可組合graph，但結構有效／已發布不代表會正確出圖。M2建立真正isolated Picture evaluation與有界預覽影格，避免直接flatten、contain-fit、錯誤cache或容錯略項破壞作品語意。

## What Changes

- 執行M1七類node-v1並追加有限可信visual/motion descriptors，保留canonical graph及source maps。
- 新增isolated working surfaces、明確affine placement、group opacity/mask/effect與嚴格錯誤。
- 完整視覺模組固定/曲線改速、父子clock組合、content span與playback duration分離；versioned新nodes不改M1七schemas或舊pins。
- Canonical rational時間、native PTS選幀與同一prepared context供standalone PNG preview/exact sequence共用，支援慢速/mixed FPS/VFR，不冒充補幀。
- 提供M3沿既有linkage的完整map transport接縫；最低長度/TOUCH/rounded envelope accommodation明示，不退回只縮放duration。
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

Project instance writer/timeline module export接線（M3）、legacy template變更、進階typography（M4）、executor（M5）、HDR profile、cutout分析接線、任意shader、下載/生成資產、光流/shutter blur、模組音訊/保音高、reverse/freeze或改非模組既有幀格政策。

## Capabilities

### New Capabilities

- `composition-evaluation`: faithful bounded standalone graph evaluation、嚴格資源/時間/色彩與快取。

### Modified Capabilities

- `module-authoring`: 依已審查M1 planned契約追加preview/diagnostics要求；不改M1定義/發布語意，delta僅ADDED。

## Impact

新增host evaluator/jobs/resource adapters；擴充 src/crates/concat-render/src/plan.rs、src/crates/concat-render/src/gpu.rs 的isolated/affine接縫；重用 src/crates/concat-host/src/titles.rs、src/crates/concat-export/src/lib.rs、src/crates/concat-core/src/timeline.rs 的適用部分。擴充 src/crates/concat-core/src/retime.rs 的共享continuous map接縫與 src/crates/concat-media/src/decode.rs 的strict PTS adapter；不把 src/crates/concat-project/src/commands/linked_retime.rs 的平均速度carry當完整map。追加 src/crates/concat-api/src/message.rs、src/crates/concat-mcp/src/tools.rs 的有限介面。

M0/M1仍是planned snapshots，apply需M1 archive與drift。按BOUNDARIES e9本輪可先規劃/park，不取得實作或provider授權。
