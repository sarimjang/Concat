# Candidate C — composition-visual-runtime

規劃候選；M0/M1皆為已審查、未實作契約，apply須M1 archive及介面drift檢查。僅讀指定契約與原始碼；未讀其他候選，未執行Cargo/git/network或修改檔案。

## Proposal

**Why**  
M1能保存可重組typed graph，但結構有效不代表可產生畫面。M2建立真正的隔離Picture求值，同時避免重複呼叫快取混淆、資源路徑TOCTOU與取消後資源超賣。

**What**  
新增bounded evaluator、source maps、可信primitive runtime、共用resolved IR，以及可實際取得像素的standalone MCP preview/render。Canonical graph仍是來源，不以flatten結果取代compound。

**Owns**  
`composition-evaluation`；`module-authoring`僅preview/diagnostics的ADDED requirements。

**Refs**  
`creation-modules`、`document-authority`、`preview-rendering`、`export-pipeline`、`clip-timing`、`time-mapping`、`keyframes`、`clip-mask`、`effect-layers`、`mcp-tool-surface`。

**Non-goals**  
Project instance writer、legacy template變更、進階文字動畫、executor、任意程式／shader、下載／生成資產、一般nested retime、光流／shutter blur、修訂既有幀格政策；Jev不動。

**Capabilities / Impact**  
新增composition-evaluation；為module-authoring追加runtime diagnostics與standalone rendering。涉及host準備／資源管理、render隔離pass、export共用adapter、API/MCP追加入口；不改既有capability語意。

## Design：五項決策

1. **保留graph與隔離IR，不展平成獨立clips。**  
   M1七種node-v1 schema原封不動加evaluation；另註冊basic static text、image/video、Curve、Stagger、VisibilityWindow、Picture opacity／shape-mask／有限effect wrapper。每個Picture保留qualified surface、extent與node/port/call-path source map。Composite依序over；group先合成再一次套opacity。效果只處理該Picture，不污染兄弟。拒絕未知效果、cutout與shape-mask混用。替代方案「每child套group效果」不等價。

2. **固定裁切與完整仿射，不借用implicit contain。**  
   Child先在固定透明surface求值／裁切，再依`T(position)T(pivot)R S T(-pivot)`放入parent，最後parent裁切。IR保存矩陣；採逐層offscreen保留旋轉與非均勻縮放形成的shear，不能近似分解回TRS；後端無法忠實表示即拒絕。無autofit/autogrow。

3. **一份sample context供preview與exact。**  
   包含root digest、bindings、seed、start/duration、rational FPS/sample index、色彩／alpha規格、輸出尺寸與quality。`t=start+n/FPS`，`0≤n<duration×FPS`；start、duration、media boundaries/source-in須對齊，不量化。Nested繼承root `p`；`q=(p-index×delay)/span`，delay≥0、span>0；Curve域外hold，顯隱只由半開VisibilityWindow控制。Media只呼叫engine `source_time_at`，q不改sourceTime。Preview降解析／proxy／nearest須明示；exact禁用替代。

4. **immutable resource lease＋完整cache identity。**  
   Prepared handle綁principal/workspace epoch、canonical intent、graph/closure/runtime fingerprint、bindings/context及資源pins。只讀M1凍結bytes與固定font face/variations，不重開原locator、不fallback字體。Cache key含root、call path、local node/surface、全部有效bindings、sample、資源／字體digest、runtime及quality；跨principal不共享可觀測命中。授權在讀取、排程、cache命中及交付皆檢查；digest不是存取權。

5. **先admission，取消不提前釋放。**  
   Graph depth/expanded occurrences、surface pixels/live bytes、decoder數／記憶體、CPU/GPU、cache、jobs、輸出bytes及TTL各設有限可查配額；checked arithmetic，超額拒絕。分階段有界排程避免持permit等待另一無界資源。Cancel/revoke先禁止交付，工作進入draining；實際decoder/thread/GPU fence完成才釋放permit與pins。沿M0/M1 namespace、terminal retention、reserved control與最小receipt，不建立第二套authority。

## Actual standalone MCP contract

透過既有thin index／按需schema追加操作，名稱於實作drift確認後固定：

- **prepare**：精確draftHandle或授權published digest、output port、bindings與sample context；回server-generated preparedHandle、runtime availability及bounded diagnostics。
- **preview**：一個sample，回operation identity；完成後提供實際RGBA PNG artifact，不只回plan。
- **render**：同prepared IR的有限連續sample range，輸出有界PNG sequence＋manifest；M2不承諾影片encoder或timeline Project。Exact與preview共用求值／render adapter。
- **operation / cancel / artifact-read**：沿workspace authority；artifact分塊且重新授權，不回本地路徑。Receipt不含像素／資產；TTL後matching retry回原結果但不偷偷重render。
- Missing/unsupported整體失敗；diagnostic placeholder須另標`diagnosticOnly`，不得成為exact artifact。Discovery分開structural-valid、runtime-available與本次render-ready。
- 總tools/list `<150000 bytes`、單工具 `<36000 bytes`；不新增provider呼叫或以legacy preview繞scope。

## ADDED requirements / scenarios

### Requirement: Recursive isolated visual evaluation
The evaluator SHALL execute supported typed compounds recursively, preserve source maps and ordered isolated Picture semantics, and refuse unsupported exact semantics.

- **WHEN** generic Tile→Pair→third-level composition is evaluated with different Tile bindings  
  **THEN** distinct Pictures and source locations SHALL survive without recipe-specific logic.
- **WHEN** two overlapping opaque children receive group opacity 0.5  
  **THEN** overlap alpha SHALL be 0.5, not 0.75.
- **WHEN** nested transforms induce shear or child overflow  
  **THEN** output SHALL preserve the affine transform and fixed clipping, or fail explicitly.

### Requirement: Shared temporal and quality context
Preview and exact rendering SHALL consume the same resolved graph and root sample context, with declared quality differences only.

- **WHEN** nested stagger produces q outside the curve domain  
  **THEN** values SHALL hold endpoints without retiming media or implicitly hiding it.
- **WHEN** a boundary is unaligned or a required font/resource is unavailable  
  **THEN** preparation SHALL fail without quantization or substitution.

### Requirement: Authorized bounded preparation and execution
Preparation, execution, caching and artifact delivery SHALL use immutable authorized resources and finite admission limits.

- **WHEN** a live locator changes after preparation  
  **THEN** rendering SHALL use pinned verified bytes or fail, never consume replacement bytes.
- **WHEN** cancellation occurs during an uninterruptible decode  
  **THEN** delivery SHALL stop while permits remain charged until actual completion.
- **WHEN** permission is revoked before a cached artifact is read  
  **THEN** pixels, private diagnostics and existence information SHALL be withheld.

### Requirement: Real standalone authoring feedback
The authoring interface SHALL deliver bounded actual preview/exact artifacts without creating Project instances.

- **WHEN** an authorized MCP caller renders a supported draft  
  **THEN** it SHALL receive retrievable pixels and context metadata, not merely validation success.
- **WHEN** data admission is saturated  
  **THEN** same-connection cancellation and authorized minimal outcome lookup SHALL remain serviceable.

## 三條因果鏈／反證

1. Repeated definition不同bindings → qualified occurrence＋context cache key → 不串畫面；交換兩call尺寸／顏色後任一沿用舊圖即反證。
2. Mutable locator／font fallback → pinned immutable bytes＋exact resolution → 可重現；barrier換檔後像素改變或缺字偷偷換font即反證。
3. Cancel只停止等待而底層仍運作 → draining保留permit＋交付重驗 → 不超賣、不洩漏；取消後新工作超過實際decoder/GPU配額或晚到artifact可讀即反證。

## Tasks／dependencies

| # | 有界交付與驗證 | Depends |
|---|---|---|
| 1 | M1 archive/drift、固定runtime profile與limits；確認M0/M1契約不變 | — |
| 2 | IR、qualified identities、完整source maps；固定node-v1 conformance | 1 |
| 3 | root/sample context、alignment、Curve/Stagger/VisibilityWindow測試 | 2 |
| 4 | snapshot leases、font/media resolution、授權與TOCTOU負例 | 2 |
| 5 | CPU/decode/GPU/cache/job admission及draining狀態機 | 4 |
| 6 | rectangle與ordered isolated composites；opacity、clip、shear像素測試 | 2,5 |
| 7 | basic text/image/video adapters；engine mapping與缺資源拒絕 | 3,4,6 |
| 8 | bounded effect／shape-mask wrappers，隔離及unsupported負例 | 6 |
| 9 | 完整cache key、權限分區、quota/eviction/pin測試 | 3–8 |
| 10 | standalone PNG preview／sequence exact adapter與manifest | 7–9 |
| 11 | MCP prepare/render/artifact/control、schema budgets、retry/撤權測試 | 10 |
| 12 | 合成fixture端到端、真transport取消、故障注入及legacy回歸 | 11 |

## Source evidence／risks

以下皆為已讀source，不是執行驗證：

- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-export/src/flatten.rs:24–58`：容錯跳過missing media/track，文字另處理；不可直接當strict module lowering。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/titles.rs:350–380,481–489`：已有text/shape raster入口，但font按path載入；須新增snapshot resolver而非沿用mutable font cache。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/preview.rs:1–18,145–160`：decode/draw分線且Vulkan有queue限制；獨立render worker須遵守後端thread ownership。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-render/src/plan.rs:591–662,733–815`：現有Geometry含contain與TRS；FramePlan ordered layers／Treatment可復用，但不能假設已支援nested affine isolation。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-core/src/timeline.rs:313–344`：唯一source-time mapping可直接承接。

主要風險是隔離surface峰值、alpha/color一致性、font fallback封鎖與GPU完成通知。無需契約amendment；若實作只能逐child opacity、改node-v1或重讀live paths，必須停下提出amendment，不可降格宣稱完成。

### Critical Files for Implementation
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-render/src/plan.rs - 隔離Picture與完整placement接縫。
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-render/src/gpu.rs - 有界offscreen passes與完成後釋放。
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/titles.rs - 固定font資源與文字／shape raster重用。
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-export/src/lib.rs - 共用decode/render adapter。
- /Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-mcp/src/tools.rs - 真實bounded preview/render與artifact入口。
