# Independent M2 Plan B — composition-visual-runtime

規劃候選，未實作、未驗證執行。僅讀取指定契約、reviewed M0/M1 與原始碼；未讀其他候選，未執行 Cargo/git/network/app。M0/M1 均視為 **planned contracts**；M2 apply 必須等待 M1 archive 並重新確認介面。

## Proposal

### Why
M1 能保存可再次組合的 typed graph，但 structural-valid／published 不代表能產生畫面。M2 補上真實視覺求值，避免 flatten、隱式 fit、時間重算及錯誤快取破壞作品語意。

### What
- 固定 M1 node-v1 schemas，增加 executable implementation；額外 primitive 只新增可信 registry entries／versions。
- 建立保留 compound 邊界的 resolved IR、isolated Picture、來源定位與 runtime diagnostics。
- 提供有界 standalone preview／exact frame-sequence adapter；不建立 Project instance。
- 重用現有文字、形狀、媒體解碼、效果與 GPU compositor；不繼承 tolerant omission。

### Owns
`composition-evaluation`；`module-authoring` 僅 ADDED preview／diagnostics。

### Refs
`creation-modules`, `document-authority`, `preview-rendering`, `export-pipeline`, `clip-timing`, `time-mapping`, `keyframes`, `clip-mask`, `effect-layers`, `mcp-tool-surface`。

### Non-goals
M3 Project writer／timeline instance／legacy template 修改；M4 typography；M5 executor；新時間政策、一般 nested retime、光流、shutter blur、任意程式或資源下載。

### Capabilities / Impact
新增 composition evaluation；module-authoring 增加受權預覽、runtime readiness 與定位診斷。既有 referenced capabilities 不寫 delta。主要影響 renderer 幾何、透明中間 surface、strict export adapter、固定字體載入與 host jobs。

## Design：五項決策

1. **保留結構，不展平成普通 clips。**  
   Resolved IR 含 primitive、ordered composite、compound occurrence、isolated effect/mask/opacity。每個 Picture 先在透明固定 extent 求值／裁切，再 placement、最後 parent 裁切。群組 opacity 只施於合成結果；效果只讀群組內 stack。替代方案「逐 child 套 opacity/effect」會改變重疊結果，拒用。

2. **顯式 affine，不借 contain-fit。**  
   使用 column-vector `T(position)·T(pivot)·R·S·T(-pivot)`；logical px、左上原點、y-down、deg 正向順時針。新增 explicit matrix geometry 路徑，保留 shear／reflection；不可分解後丟失資訊。M1 schema 不新增 shear 欄位，但巢狀矩陣不得近似。現有 `Geometry::of` 自動 contain、整數置中且 clamp scale，不可直接充當 adapter。無法忠實執行的 backend 明確拒絕。

3. **一份 SampleContext，兩個輸出入口。**  
   Context 固定 root graph/digest、root invocation identity、bindings digest、start/duration、rational FPS/sample time、seed、output extent/signal、runtime/resource fingerprint；quality 是明示 execution profile。root `p=clamp((t-start)/duration,0,1)`，巢狀 call 繼承 p，沒有 child duration。Stagger 僅 `q=(p-index×delay)/span`，`delay≥0, span>0`；Curve 域外 hold，VisibilityWindow 採明示半開 signal 區間。Media descriptor 建 engine Clip，以 `source_time_at` 取得 sourceTime，不讀 q。start/duration/source-in 與媒體邊界要求輸出幀格對齊，拒絕不對齊輸入，不量化修復。非格點 preview 必須顯示既有 sampling adapter 選定的 effective sample；exact adapter 使用 frame index，兩者比較同一 effective context，既有 time-grid gap 不在此修復。

4. **來源定位與資源身份不可混為 digest。**  
   Surface identity 沿 M1：root digest＋qualified call path＋local surfaceId；repeat 加 index，不把 self-digest 寫回 canonical graph。每個 IR/output/diagnostic 保留 definition/node/port、call path、binding provenance 與輸入資源 digest；此 source map 是創作來源定位，不是媒體時間映射。Cache key 另含 invocation/bindings、sample、extent、quality、seed、font face/variation 與 runtime fingerprint。只從 M1 immutable bytes/pins 讀取；不以原始 path 或 family name 作資源身份。

5. **Standalone prepared job，而非假 Project export。**  
   輸入精確 snapshot/output/context/profile，輸出 caller/epoch 綁定 prepared handle；preview 回有界影像，exact adapter 串流有界 frame sequence 至受權 artifact sink，回 minimal receipt，不呼叫 legacy Project export。CPU/decode/GPU、expanded graph、surface bytes、decoder/cache/jobs、artifact count/bytes/TTL 分開 admission；off-thread 執行。同 connection 保留 cancel/revoke/lookup 容量；取消後晚結果丟棄，permits/pins 到實際完成才釋放。取得資源前及交付前驗 read/use/preview/artifact scope；receipt 不恢復影像讀權。

初期新增可信 descriptors：基本 text/image/video、Curve/Stagger/VisibilityWindow、bounded repeat、isolated opacity、明確空間的 shape-mask 與有限效果白名單。不是任意 shader；cutout-matte 不冒充 shape-mask。字體以固定 face bytes 進既有 shaping/render，缺字或不支援 variation 拒絕 exact，不偷偷 fallback。

## ADDED Requirements / Scenarios

### composition-evaluation

**R1 — Executable typed compositions**  
The runtime SHALL preserve M1 node-v1 signatures and evaluate generic nested calls without recipe-specific code or canonical flattening. Structural validity SHALL remain distinct from runtime availability.

- **WHEN** parameterized Tile is used twice in Pair and Pair is composed again  
- **THEN** explicit ordering, distinct call surfaces and changed bindings SHALL produce distinct correct outputs.

**R2 — Isolated pictures and faithful coordinates**  
Pictures SHALL retain fixed transparent extents, explicit affine placement and child-before-parent clipping. Group opacity, masks and effects SHALL operate on the isolated result.

- **WHEN** two overlapping opaque children have group opacity 0.5  
- **THEN** overlap alpha SHALL be 0.5, not 0.75.
- **WHEN** nested nonuniform scales and rotations produce shear  
- **THEN** rendering SHALL preserve it or refuse, never silently decompose it.

**R3 — Shared temporal context**  
Nested calls SHALL inherit root clipFraction. Stagger SHALL affect only its motion signal; Curve SHALL hold endpoints and VisibilityWindow SHALL be half-open. Media SHALL use engine `source_time_at`.

- **WHEN** stagger exceeds the curve domain while media plays  
- **THEN** motion SHALL hold, visibility SHALL follow its explicit window, and media time SHALL remain engine-derived.
- **WHEN** a required boundary is off-grid  
- **THEN** preparation SHALL fail without quantization; root end SHALL be outside its active interval.

**R4 — Preview/exact parity and strict failure**  
Preview and exact output SHALL consume the same resolved IR and effective SampleContext. Proxy, nearest-frame and reduced-resolution choices SHALL be explicit; exact output SHALL forbid them and diagnostic placeholders.

- **WHEN** exact preview and exact frame-sequence rendering use the same sample/profile  
- **THEN** pre-encoding pixels SHALL agree within a declared backend tolerance.
- **WHEN** one of several sources fails or a font/effect is unavailable  
- **THEN** exact output SHALL fail, not return a partially omitted composition.

**R5 — Provenance and cache identity**  
Resolved operations SHALL retain qualified source maps. Cache reuse SHALL include all evaluation-affecting bindings, resources and context.

- **WHEN** identical definition digests are called with different dimensions, colors or seeds  
- **THEN** cache reuse SHALL not alias their results; diagnostics SHALL identify the correct occurrence.

### module-authoring

**R6 — Authorized bounded standalone evaluation**  
Preparation and delivery SHALL enforce M0/M1 principal, workspace epoch, scoped grants and terminal identity contracts without Project writes. Resource access SHALL use frozen authorized bytes.

- **WHEN** preview permission is absent  
- **THEN** no resource accessor or decode work SHALL run.
- **WHEN** a resource’s original path changes after preparation  
- **THEN** only pinned immutable bytes SHALL be used, or the operation SHALL fail.

**R7 — Cancellation and resource accounting**  
Limits SHALL cover expanded work, live surfaces, decoders, cache, jobs and artifacts. Cancellation SHALL preserve control responsiveness and retain reservations until work actually stops.

- **WHEN** GPU/decode work remains pending after cancellation and data admission is saturated  
- **THEN** revoke/lookup SHALL remain available, late delivery SHALL be blocked, and capacity SHALL not be prematurely reused.
- **WHEN** artifact permission expires but an authenticated caller requests its own minimal receipt  
- **THEN** authorized outcome lookup SHALL succeed without returning image bytes.

**R8 — Thin discovery and actionable diagnostics**  
Discovery SHALL report executable profiles and finite limits through compact indexes/on-demand schemas. Diagnostics SHALL be bounded and source-mapped without private paths.

- **WHEN** a published graph contains unsupported runtime features  
- **THEN** discovery/preparation SHALL report unavailable capability, not successful rendering.
- **WHEN** tool schemas are measured  
- **THEN** total SHALL remain below 150000 bytes and each entry below 36000 bytes.

## 三條因果鏈／反證

1. Flatten 消除群組邊界 → isolated Picture＋explicit affine → 重疊與巢狀座標正確。**反證：**alpha 0.75、child 被自動放大、shear 消失。
2. 分別取樣／child duration／digest-only cache → 共用 SampleContext＋engine map＋qualified keys → preview/exact 同一內容。**反證：**同有效 sample 不同 sourceTime，或兩個不同 bindings 共用錯誤畫面。
3. Mutable path／提前釋放 permit／晚交付 → frozen pins＋實際完成 accounting＋delivery reauthorization → 可控資源與不洩露結果。**反證：**換檔影響既有 job、取消風暴突破限額、撤權後仍取得影像。

## Tasks（12 項，含依賴）

| # | 工作與驗證 | 依賴 |
|---|---|---|
| 1 | M1 archive/apply 授權、介面 drift；固定 R1–R8 acceptance matrix | — |
| 2 | Frozen schemas、runtime registry/profile；未知版本拒絕 | 1 |
| 3 | Qualified resolved IR、bindings substitution、source maps、展開預算 | 2 |
| 4 | SampleContext、alignment gate、engine media mapping；hold/curve/end/stagger fixtures | 3 |
| 5 | Explicit affine 與 isolated surface；alpha/shear/clip/no-fit GPU tests | 3 |
| 6 | 固定資源的 text/shape/image/video adapters；字體與 TOCTOU 負例 | 4,5 |
| 7 | Curve/repeat/visibility、isolated mask/effect 白名單；unsupported refusal | 6 |
| 8 | CPU/decode/GPU/cache/jobs/pins 配額與取消完成 accounting | 3,6 |
| 9 | Workspace prepared jobs、grants、receipts、delivery gates；同連線 barrier races | 8 |
| 10 | 共用 preview/exact sequence adapter；partial decode/device-loss 拒絕與 parity | 7,9 |
| 11 | Thin MCP index/schema、bounded diagnostics、artifact access；budget/auth tests | 10 |
| 12 | Synthetic Tile→Pair→第三層端到端、失敗注入、legacy regression；交接 M3，不寫 Project | 11 |

## Source evidence / Risks

- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-render/src/plan.rs:590–660,762–805`：現有 contain geometry 不適用；`FramePlan.canvas` 已支援透明。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-render/src/gpu.rs:812–818`：實際有 transparent/straight-alpha 路徑；不能被 compositor trait 的「always opaque」舊註解誤導。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-export/src/flatten.rs:20–55`：tolerant skip 且排除 text/shape；只重用適合的 leaf lowering，不直接拿來驗證或展平 module。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-export/src/lib.rs:2868–2990`：preview 量化並容忍部分 decode 失敗；strict adapter 必須繞過 omission，重用 ReaderPool／FrameRequest／效果填充接縫。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/titles.rs:350–390`：已有 in-memory text/shape rendering；新 adapter 不需臨時 Project。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-text/src/lib.rs:445–481,1529`：目前系統字體載入／fallback 與可增長 canvas 必須改為固定 face 的獨立入口、明確裁切。

最高風險為 affine GPU 接線、透明效果鏈、固定字體選擇及有界 decode cancellation；以上僅源碼確認，未執行測試。目前不需修改 family contract；若只能靠 implicit fit、font substitution 或改 sampling policy 才能完成，須停止並提出 amendment，列出 M1／M3／M4 影響後重審。

### Critical Files for Implementation
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-render/src/plan.rs — explicit affine 與 isolated Picture 計畫。
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-render/src/gpu.rs — 透明 surface、群組合成與矩陣執行。
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-export/src/lib.rs — strict preview/exact adapter 與實際 decode/effect 重用。
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-core/src/timeline.rs — 唯一媒體時間映射。
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-text/src/lib.rs — 固定 font-face bytes 與基本文字繪製。
