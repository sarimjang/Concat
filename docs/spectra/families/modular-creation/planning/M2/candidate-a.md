# Independent M2 Plan A — composition-visual-runtime

規劃候選，非實作完成；M0/M1均為 reviewed planned contracts。保留 contract-v1 與 M1 全部 node-v1 schemas，無 amendment request。未讀其他候選，未修改檔案或執行 Cargo/git。

## Proposal

**Why**  
M1可發布結構有效的compound，尚不能證明它能正確出圖。既有flat clip路徑會遺失group隔離、套用contain-fit，且容忍缺項；不能直接作為模組runtime。

**What**  
新增純求值Picture IR、qualified source maps、isolated compositing，以及有界standalone preview／exact-frame artifact adapter。讓generic Tile→Pair→第三層compound真正重新組合，不以recipe辨識或flatten冒充。

**Owns**
- `composition-evaluation`
- `module-authoring`：僅preview／diagnostics新增要求

**References**  
`creation-modules`、`document-authority`、`preview-rendering`、`export-pipeline`、`clip-timing`、`time-mapping`、`keyframes`、`clip-mask`、`effect-layers`、`mcp-tool-surface`。

**Non-goals**  
Project instance writer、legacy templates、進階typography、executor、任意code、網路／素材生成、optical flow、shutter blur、一般nested media retime。

**Capabilities／Impact**  
新增composition evaluation；追加module-authoring要求，不改其M1發布契約。需新增evaluator、strict resource adapters與GPU isolated-surface接縫；API/MCP僅append。Apply以M1 archive、介面drift及另行授權為門。

## Design：五項決策

1. **保留圖，求值成分層IR。**  
   `Picture`攜extent、qualified surface、ordered operations及source map；identity由root digest＋call path＋local ID派生，不寫回self-hash。bindings、root context、resource/runtime fingerprints均入cache key；未來repeat須加入index。拒絕只依definitionDigest快取，也不把canonical graph改成clips。

2. **隔離是實際render target，不是child opacity乘法。**  
   子圖在透明、固定extent的surface完成；group effect／mask／opacity只作用一次，不能讀parent backdrop。先child求值／裁切，再  
   `T(position)·T(pivot)·R·S·T(-pivot)`，最後parent裁切。新增explicit pixel-space affine path，避開`Geometry::of` contain-fit；矩陣保留shear，不能分解就拒絕，禁止近似TRS。Intermediate維持宣告working color及premultiplied alpha；最終輸出才encode／tone-map。

3. **擴充registry，不修改M1節點。**  
   原七類v1直接取得evaluation實作。新增可信版本化descriptors：basic text、image/video、Picture group opacity、shape-mask、cutout-matte adapter、ordered effect chain、Curve／Stagger／VisibilityWindow及有限Repeat。明示ports、units、surface、constraints與runtime support；shape-mask不混成cutout。文字重用既有shaping/raster，不提供cluster動畫；effects僅承諾已驗證的封閉集合，未知項整體拒絕。

4. **standalone context與同一exact adapter。**  
   Request指定snapshot/output、bindings、seed、root start/duration、rational fps/sample index、output extent/color及quality。取樣`time=start+k/fps`，`0≤k<duration×fps`；start/duration、media boundaries/source-in須對齊，拒絕不量化。Nested call繼承root `p`；Stagger `q=(p-index×delay)/span`，Curve域外hold，VisibilityWindow明示半開區間。Media以root-span engine clip呼叫`source_time_at(time)`，q不介入sourceTime。Preview與exact消費同IR/context；低解析／proxy／nearest須標記，exact禁止。Exact adapter產生有界逐幀artifact與manifest，不建立Project或宣稱timeline export已接通。

5. **先授權／預算，再資源工作。**  
   Server從immutable M1 snapshot準備artifact，綁principal/workspaceEpoch/digest/context/fingerprints；受控immutable blobs與font face/variations取代live paths。發布不等於runtime-ready。Admission分別限制expanded graph、surface pixels/bytes、decoder、CPU/GPU、cache、jobs及artifact TTL；cancel pending仍持permit直到實際完成。所有IO／decode離開UI與control intake；accessor前及delivery再驗read/use/preview/artifact scope。最小receipt不含圖像，TTL不刪operation terminal identity。

### 因果鏈與反證

| 因果鏈 | Falsifier |
|---|---|
| flatten遺失group邊界→child分別淡化→isolated surface後套opacity | 兩個重疊opaque child、group=.5，重疊alpha成.75而非.5 |
| local ID／digest不足→不同calls cache alias→qualified path＋bindings/context key | 同Tile不同尺寸／顏色、交換求值順序後互相污染 |
| tolerant resolver／mutable path→缺效果或換檔仍成功→strict preflight＋frozen resources | missing shader／font、換檔或撤權後仍交付「exact成功」 |

## Specs

### `composition-evaluation` — ADDED Requirements

**Requirement: Faithful typed evaluation**  
The runtime SHALL preserve M1 node-v1 contracts and evaluate generic nested compounds into ordered, isolated Pictures with qualified source maps. Cache identity SHALL include resolved bindings and root evaluation context.

**Scenario:** WHEN two calls share a definition but differ in bindings, THEN their extents, pixels and diagnostics SHALL remain distinct through third-level recomposition.

**Requirement: Exact isolation and geometry**  
Pictures SHALL retain fixed half-open bounds and transparent exterior. Children SHALL be clipped before explicit placement; parents SHALL clip afterward. No implicit fit SHALL occur. Group treatments SHALL operate on the isolated result once. Unsupported affine, mask or effect semantics SHALL fail rather than approximate.

**Scenario:** WHEN overlapping opaque children have group opacity 0.5, THEN overlap alpha SHALL be 0.5.  
**Scenario:** WHEN nested nonuniform scaling and rotation produce shear, THEN the affine path SHALL preserve it or return unsupportedCapability without pixels labelled exact. Parent backdrop changes SHALL not alter isolated child effects.

**Requirement: Explicit temporal context**  
Nested calls SHALL inherit root clipFraction without child duration remapping. Stagger, endpoint hold and half-open visibility SHALL follow contract-v1. Media SHALL use engine `source_time_at`; motion signals SHALL not retime it. Unaligned restricted boundaries SHALL be rejected without changing existing time-grid policy.

**Scenario:** WHEN delayed motion holds before its first key, THEN media time SHALL continue according to the engine map; visibility SHALL change only through its explicit window.

**Requirement: Strict runtime readiness and shared output semantics**  
Runtime preparation SHALL validate all nodes, closure, resource identities and supported backend operations before rendering. Preview and exact output SHALL share IR/context. Missing resources, unsupported operations and backend failures SHALL not be silently omitted.

**Scenario:** WHEN a structurally valid publication lacks its pinned font or effect implementation, THEN preparation SHALL return a source-located failure; a diagnostic placeholder SHALL never qualify as exact output.

### `module-authoring` — ADDED Requirements

**Requirement: Bounded standalone visual requests**  
Authorized callers SHALL preview a precise immutable snapshot and request bounded exact frame artifacts without Project instances. Prepared handles SHALL bind caller, epoch, graph, context and dependency fingerprints. Results SHALL expose quality, sample context and sanitized diagnostics.

**Scenario:** WHEN preview and exact requests use identical exact settings, THEN frame selection and composition SHALL match under declared backend numerical tolerances; no Project SHALL be created.

**Requirement: Scoped resource and asynchronous lifecycle**  
Authorization SHALL precede resource accessor calls and work admission and SHALL be rechecked at delivery. Finite advertised limits SHALL bound graph expansion, surfaces, decoders, cache, jobs and artifacts. Cancellation SHALL suppress late delivery while retaining permits until actual completion. M0/M1 operation namespace, retry, reserved control and terminal retention rules SHALL remain intact.

**Scenario:** WHEN decode blocks and authorization is revoked, THEN cancellation SHALL remain serviceable, late pixels SHALL be withheld, and capacity SHALL remain charged until decode finishes.  
**Scenario:** WHEN artifact TTL expires after a lost reply, THEN matching same-epoch retry SHALL return the minimal original outcome, not recreate unauthorized artifact access.

**Requirement: Thin discovery**  
Discovery SHALL distinguish structural validity from executable capabilities and expose schemas on demand, retaining total tools/list below 150000 bytes and each entry below 36000 bytes.

**Scenario:** WHEN an unsupported node version is discovered or requested, THEN its runtime status SHALL be explicit and execution SHALL fail closed.

## Tasks：12項

| # | 工作／驗證 | Depends |
|---|---|---|
| 1 | M1 archive/drift gate；鎖定schemas與全要求驗收矩陣 | — |
| 2 | Pure IR、qualified source maps、binding substitution；generic三層重組 | 1 |
| 3 | Rational root context、grid拒絕、Curve/Stagger/visibility、engine media map測試 | 2 |
| 4 | 新primitive descriptors及strict readiness；未知／缺資源全拒絕 | 2 |
| 5 | Frozen blob/font adapters；face/variation、TOCTOU、無fallback測試 | 4 |
| 6 | GPU isolated surfaces、affine/no-fit；alpha=.5、shear、雙重placement負例 | 2,4 |
| 7 | Mask/effect boundary與working-color接線；backdrop隔離、透明邊緣測試 | 5,6 |
| 8 | Resource admission、cache keys/pins、pending-cancel accounting與故障注入 | 3,5,7 |
| 9 | Standalone prepared preview/exact artifact adapter；共同context逐幀比較 | 8 |
| 10 | M0/M1 auth、receipts、delivery/control接線；真transport撤權／expiry測試 | 9 |
| 11 | Thin API/MCP index、schema及有界diagnostics；budget與旁路測試 | 10 |
| 12 | Owner整合驗收、legacy回歸、M3接縫交接；不得宣稱timeline instances | 11 |

## Source evidence／Risks

- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-render/src/plan.rs:585–643`：既有geometry會contain-fit與居中，不能直接承載composition placement。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-render/src/gpu.rs`：已有premultiplied working storage與output conversion；新增intermediate不可重複輸出轉換。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/titles.rs:366–378`：可重用text／shape raster，但需另接固定font資源，不直接借Project快取。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-export/src/flatten.rs:23–60`及`/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-export/src/resolve.rs:514–530`：存在skip/filter容錯，M2必須繞過而非沿用為strict evaluation。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-render/src/reference.rs:4–15`：CPU reference僅測試且不執行effects；不能拿它宣稱完整GPU parity。

主要風險為GPU surface生命週期、alpha/color邊界、font fallback及取消後資源占用。以上均為擬驗證，未執行測試。

### Critical Files for Implementation
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-render/src/plan.rs - 新IR與explicit affine/no-fit接縫。
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-render/src/gpu.rs - 真隔離surface與group處理。
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/preview.rs - 非阻塞preview與decoder/GPU整合。
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/titles.rs - 固定font／text／shape raster adapter。
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-core/src/timeline.rs - 唯一media source-time映射依據。
