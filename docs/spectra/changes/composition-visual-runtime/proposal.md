> 狀態（2026-12-22）：reviewed/M2-wide 的文件審查已通過（0 Critical、0 Warning），M0、M1 已歸檔，user 已授權 apply。同日追加的兩項範圍（不實作歷史 pure-time-v1 evaluator、`creation-modules` 的 surfaceRef 參數）與 short-main-wide-time-v1.md §9 的補充規則另經 fresh critic 兩輪審查：READY WITH EDITS，0 Critical，指定修訂已全部納入。

## Why

M1能保存可組合graph，但結構有效／已發布不代表會正確出圖。M2建立真正isolated Picture evaluation與有界預覽影格，避免直接flatten、contain-fit、錯誤cache或容錯略項破壞作品語意。

## What Changes

- 新profile-v3／wire-v2使用有界Time128與core-owned module-only wide trace，覆蓋時間欄位、record refs、精確rational constant及另版wide-F64 curve；不改普通引擎API或重解舊hash。
- Versioned module-main envelope採明示exact1/60 floor及parent cap；retained ordinary timing／feature export extent交M3有限owner，不假稱只是wire加寬即可執行。
- 新語意與實測界線固定於short-main-wide-time-v1.md；i128 matrix成功不當作codec、decoder或mux已驗證。
- 執行M1七類node-v1並追加有限可信visual/motion descriptors，保留canonical graph及source maps。
- 新增isolated working surfaces、明確affine placement、group opacity/mask/effect與嚴格錯誤。
- 完整視覺模組固定/曲線改速、父子clock組合、content span與playback duration分離；versioned新nodes不改M1七schemas或舊pins。
- Canonical rational時間、native PTS選幀與同一prepared context供standalone PNG preview/exact sequence共用，支援慢速/mixed FPS/VFR，不冒充補幀。
- 追加 `surfaceRef` 參數型別，讓 Repeat 的 body 能放到呼叫端的 surface；七種 node-v1 與既有 digest 不變。
- 歷史 pure-time-v1 evaluator 本次不實作：wire1 envelope、Ref1 與非空 legacyRecords 一律回有位置的 unsupportedCapability。
- 提供M3沿既有linkage的完整map transport接縫；最低長度/TOUCH/rounded envelope accommodation明示，不退回只縮放duration。
- 使用M1固定資源與M0/M1認證/控制/receipt；加入resource admission、cache隔離、cancel draining及受權artifact delivery。

## Owns

- composition-evaluation
- module-authoring（僅preview/diagnostics新增要求）
- creation-modules（僅 surfaceRef 參數及其 compositionItem 輸出宣告，見 amendments/A-20261222-surface-parameter.md）

## References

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

- `creation-modules`: 只追加 surface-reference 參數型別及其 compositionItem 輸出宣告（ADDED），既有需求不改。
- `module-authoring`: 依已審查M1 planned契約追加preview/diagnostics要求；不改M1定義/發布語意，delta僅ADDED。

## Impact

新增host evaluator/jobs/resource adapters；擴充 src/crates/concat-render/src/plan.rs、src/crates/concat-render/src/gpu.rs 的isolated/affine接縫；重用 src/crates/concat-host/src/titles.rs、src/crates/concat-export/src/lib.rs、src/crates/concat-core/src/timeline.rs 的適用部分。擴充 src/crates/concat-core/src/retime.rs 的共享continuous map接縫與 src/crates/concat-media/src/decode.rs 的strict PTS adapter；不把 src/crates/concat-project/src/commands/linked_retime.rs 的平均速度carry當完整map。追加 src/crates/concat-api/src/message.rs、src/crates/concat-mcp/src/tools.rs 的有限介面。

M0/M1 已歸檔；介面漂移登記見 design.md。M3的clip-timing/export-pipeline有限交接依新BOUNDARIES與既有owner序列，不藉M2修改普通時序政策。本 change 的實作授權為 user 2026-12-22；不含 commit、push、provider 或外部服務授權。
