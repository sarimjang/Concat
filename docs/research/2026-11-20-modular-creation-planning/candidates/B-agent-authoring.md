# Plan B：以型別化模組編譯器為核心，漸進延伸既有渲染器

**狀態：獨立候選，治理阻擋中；不是已註冊 Spectra change。**  
對應議題：concat-y84。以下所有 capability、Owns、References、詞彙與任務均為申請稿，沒有實作許可。

本次只讀指定 brief、格式參考、修訂版 HTML、相關規格與原始碼；未讀其他候選，未寫檔、執行 Cargo／Git、啟動應用或使用網路。因禁止網路，未呼叫外部 Advisor。未執行 Spectra CLI，亦不宣稱候選通過驗證。

---

# 1. Proposal

## Why

Concat 已有相當多剪輯與渲染原語，但 agent 尚缺少能定義、組合、封裝並持續修改作品結構的共同介面。目標是讓動態配方、字卡與風格包成為**可編輯模組的產物**，而非增加一份產品寫死的效果清單。

## What Changes

- 新增型別化、可巢狀引用的 canonical module graph；定義與實例分離，版本不可變。
- 新增編譯／診斷／能力探索契約：優先降低為既有渲染表示，只對無法忠實表示的語意延伸 render plan。
- 將內容、layout、style、motion、assets 分離；支援字體角色、排版重算及 shaping-aware 動畫。
- MCP 可建立與修改模組，不只套用模板；GUI inspector 與 MCP 操作同一份 canonical graph。
- 建立受權的 GUI Session 提交入口，具有版本前置條件、操作去重與條件式撤銷。
- 可選多 agent 執行模式使用同一 authoring API；真實並行任務與單一文件提交權威分開。

**儲存格式相容性變更需獨立批准：** 新模組文件不能依賴舊版忽略未知欄位後仍安全保存。

## Capabilities

### New Capabilities — proposed

1. `creation-modules`：定義、型別、巢狀組合、版本、實例生命週期與資產契約。
2. `creation-compilation`：驗證、降低、取樣、來源映射、快取與渲染能力診斷。
3. `creation-typography`：內容／排版／風格／動作分離與 shaping-aware 文字單位。
4. `creation-authoring`：MCP discovery、schema、draft、preview、publish 與 GUI authoring。
5. `document-authority`：共享文件快照、CAS 提交、去重、權限及撤銷。
6. `agent-execution`：可選執行器協定、任務 DAG、真實活動、取消與資源限制。

### Modified Capabilities — proposed registration requests

初始 slice 不改既有 `project.open`、時間映射或工具預算的規範；使用新契約與既有能力的 References。

後續若改變既有預覽／輸出、mask 或 keyframe 的既定語意，必須先申請相應 owner，再提供**完整 MODIFIED requirement**，不能用上述新 capability 繞過既有 owner。時間政策尚未選定，不在此稿偷渡變更。

## Owns — unapproved

申請由不同、依序註冊的 change 分別擁有上述六個新 capability。不是一個 change 同時實作全部能力。

## References — unapproved

申請登錄：

- `project-ownership`
- `mcp-tool-surface`
- `templates`
- `clip-timing`
- `time-mapping`
- `keyframes`
- `clip-mask`
- `effect-layers`
- `sound-layers`
- `preview-rendering`
- `export-pipeline`
- `timeline-markers`

`vision-analysis` 僅在後續接入既有 cutout 工作流時申請 reference；不擴張其凍結範圍。

## Non-goals — unapproved

- 不以固定效果選單定義創作能力；參考影片只作 conformance exercises。
- 不先做完整視覺 node editor、多人協作、CRDT 或通用 3D。
- 不把 flatten／consolidation 當 canonical source。
- 不內建任意 JavaScript 執行、下載模型或預設付費 agent provider。
- 不宣稱方向性模糊等於快門積分，或變速等於 optical flow。
- 不碰 Jev、settings、bands；Jev 維持 paused 10/12。
- 不保證六支參考影片像素級復刻，也不宣稱已驗證「66 套」模板。

## Impact

主要影響 project model／commands、host Session、文字 shaping、export flatten／resolve、render plan、GUI inspector 與 MCP schema。新增邏輯優先放新模組；既有熱點只作受批准的新增接線。

---

# 2. Design

## Context：確認過的起點

下列路徑均為本次實際讀取的絕對路徑：

- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/model.rs`：`ClipKind` 列出既有 clip 類別；本次未找到通用巢狀 composition 表示，不代表任何組合皆不可能。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/commands/mod.rs`：`apply` 的 `Command::Batch` 對 staged project 執行後才替換，提供文件 all-or-nothing。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/editor.rs`：`Editor::apply_within` 保存 undo snapshot；`drop_retired_fields` 是既有淘汰欄位清理入口。新動畫不得借用退休欄位。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/speed.rs`：`curve_of` 使用 `SpeedCurve::with_slopes`，已有平滑曲線基礎。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-text/src/lib.rs`：`TitleRun` 沒有 per-run font family；`WordRect` 是 pixel reveal 的矩形，不是獨立動畫 glyph API。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-export/src/flatten.rs`：`flatten_timeline_in` 將既有 clip 轉成 `ExportClip`；Text／Shape／ChapterOverlay 另行 rasterize 再加入。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat/src/panes/settings.rs`：server 建立自己的 `Api::with_dirs`，共享 exporter、open-project register、transcriber，沒有在此接入 GUI Session。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat/src/host.rs`：已有 `on_ui`、`on_ui_in_project`、`on_ui_gated`，可重用 event-loop 派送與 project epoch 檢查；它們不是現成的回覆式 CAS gateway，過期 closure 目前可直接丟棄。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-api/src/lib.rs`：`Api::apply` 經 `session_mut` 修改自己的 sessions map。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/session.rs`：`Session::revision` 是 private dirty tracking；不得直接視為完整公開版本協定。

修訂 HTML 的抽樣觀察是需求證據，不是引擎實作證據；本稿沒有觀看原片或驗證音訊節拍。

## Goals / Non-goals

目標是「agent 能創作新的組合，GUI 能接續修改，作品能再次封裝」，並沿用既有解碼、時間映射與渲染投資。第一版可以是 structured authoring＋一般 inspector。

不將完整動態、文字、風格與多 agent 一次塞入第一個 slice；但第一個 slice 的模型不能阻止這些後續能力。

## Decisions

### D1 — Canonical graph 是來源，lowered plan 是可丟棄產物

建議持久化：

```text
ModuleDefinition
  id, immutableVersion, contentHash, schemaVersion
  ports, exposedParameters, nodes, edges
  pinnedDependencies, assetManifest, requiredCapabilities

ModuleInstance
  instanceId, definitionRef
  slotBindings, parameterValues, overrides
  placement, durationPolicy, seed

Project
  moduleDefinitions / pinned package references
  editable instances
  existing timelines and clips
```

每個 node、port、parameter 使用穩定 ID。複合模組可作另一模組的 node；版本引用固定到內容 hash，不追蹤浮動 `latest`。DAG 拒絕遞迴；重複、錯開透過有上限的 declarative map／repeat 表達，不允許無界迴圈。

lowered clip／render node 帶 source map：

```text
instanceId → nodePath → parameterId → generated render objects
```

GUI 不直接修改生成 clip；其 inspector 寫回 graph parameter／override。無法反向映射的操作，要求明確「建立 local fork」或「匯出 baked derivative」，不能默默破壞來源。

### D2 — 型別包括媒體、單位、座標與取樣域

ports 不只分 number／string：

- `Visual`、`Audio`、`MediaRef`、`TextContent`、`ShapedText`
- `Layout`、`StyleTokens`、`FontRole`、`TimeMap`
- `ShapeMask`、`CutoutMatte`：保留不同空值與套用順序
- `Value<T>`、`Signal<T, domain>`、有界 `List<T>`

參數宣告型別、預設值、範圍、是否可動畫、是否影響 layout、單位及座標。禁止隱含把 `output-frame` fraction 當 `clip-picture` mask-units，也禁止混同 `sourceTime`、`timelineTime`、`clipFraction`。

新增「module local time」「group-local transform」等詞彙是 BOUNDARIES §a 的**申請**，未批准前不能當現行標準。prototype fixture 可限於已對齊幀格的既有時間域，不藉此決定全專案取樣政策。

值的優先序固定為：definition default → instance binding → explicit override。動態值以同一優先序選出 signal，再評估；不讓多個動畫來源暗中競爭。

### D3 — Lean lowering 優先，但不假裝所有場景都能攤平成 clips

編譯分層：

1. 解析與 schema／權限驗證。
2. 解析 pinned dependency closure、資產與字體。
3. 型別、cycle、數量、時間及資源檢查。
4. 生成 typed IR，保留隔離群組與來源身分。
5. 依 renderer capabilities 選 lowering。
6. 共用 preview／export evaluator 與 render plan。

**可先降低：** 素材引用、既有 transform、shape-mask、文字／圖形層、固定有界重複、支援的曲線、既有效果參數。

**不能草率攤平：**

- 群組 opacity 在子層重疊時，不等於逐子層乘 opacity。
- 群組 blur／blend、局部 layer effect 需要隔離合成範圍。
- 非等比縮放與旋轉複合可能產生現有欄位不能表示的 shear。
- 巢狀 time map 不一定可精確化為少量既有 key。
- shaping 後的 cluster transform 不能用拆 Unicode 字元圖片替代。

選擇：IR 允許 `IsolatedGroup`、完整 2D transform、文字單位與顯式時間映射；第一版遇到尚未支援的 node 回 `unsupported-capability`，不近似、不消失。後續以最小 render-plan extension 補 isolated offscreen pass 等語意，仍沿用解碼／GPU／輸出路徑。

**嵌入 scene engine 的真實優點：** 現成巢狀場景、layout、動畫求值，可能減少複雜合成演算法工作。

**代價：** 第二套字體、色彩、時間、GPU 資源與輸出一致性契約；source-map 回寫與沙箱成本；未必能沿用 native effects。若 lean lowering 的代表性試驗必須重建大量 scene engine，應重新比較，而非堅守「一律 flatten」。比較門檻是實測語意覆蓋、記憶體、延遲與維護接縫，不是預設某套引擎勝出。

### D4 — Motion、typography、style 共用組合基礎

motion 為 typed signal graph：curve、easing、時間窗、stagger、索引 selector、seeded randomness、時間映射與 property binding。能力來自原語及其組合，不是「斜切／旅行／旋轉」專用 op。

完整 roadmap 涵蓋：

- 內容與 shape-mask 各自變形；群組與子層動作。
- 重複切片、圓形排列、多欄、布林／路徑遮罩的分期原語。
- 現有 speed curve 重用；節奏標記為輸入，不預設已做音訊 beat analysis。
- shutter-time accumulation 為獨立 temporal sampling 能力，限制 samples、曝光範圍與解碼成本。
- optical flow 明確獨立、非初期承諾。

文字流程是 content → font resolution → shaping／line breaking → layout → cluster／word selectors → motion → paint。新增可識別的 shaping units，而非拿 `WordRect` 冒充完整文字動畫。混合字體第一步可用多 text node 與 font roles，真正同段 per-run family 另擴充。

style package 包含色彩、字體角色、spacing、stroke、shadow、裝飾及紋理資產；水彩圖片是可追溯 asset，不是 font flag。layout 宣告 overflow：wrap／fit／clip／error，換文字、比例、字體後重算。

### D5 — 實例更新、detach 與 round-trip 是一等操作

- publish 產生不可變版本；草稿可改但不影響既有實例。
- replace media 保留 slot identity，重新驗證素材種類、取景與長度。
- duration／aspect 更新觸發 layout 與 signal 求值，保留 explicit overrides。
- upgrade 做三方比較：舊定義、新定義、本機 overrides。被移除的 node／parameter 不靜默丟棄，回衝突清單。
- detach 產生專案內 local definition，保留整張 graph 與依賴 closure，切斷 upstream update 關係；**不是烘焙**。
- save／reopen／export package 保持 graph IDs、版本、bindings、overrides。
- 未知 capability 保留原始資料並阻止破壞性保存；不得冒充普通 Video。

資產記錄 hash、來源、授權聲明、包裝權限與角色。字體缺失時 preview 可顯示明確標記的替代結果；final export 必須使用 pinned font 或使用者明確接受、記錄的新 binding，不能悄悄改版。

### D6 — MCP 探索採索引＋按需 schema

候選 RPC：

```text
creation.discover
creation.schema
creation.read
creation.validate
creation.preview
document.submit
document.operation
```

修改以 typed commands 表達：createDraft、connectPorts、exposeParameter、publishModule、instantiateModule、overrideInstance、upgradeInstance、detachInstance。MCP 不內嵌所有 node schema；discover 分頁回 ID、版本、摘要及可用狀態，schema 只取指定能力。

沿用 `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/docs/spectra/specs/mcp-tool-surface/spec.md` 的預算：tools/list 總長低於 150,000 bytes、單項低於 36,000。新工具不代表可提高上限。伺服器驗證 typed payload，agent 看過 schema 不構成信任。

### D7 — GUI Session 是共享權威，不另開同資料夾

重用 `host::on_ui` 的 event-loop 接縫，但新增帶回覆與明確終止狀態的 dispatcher；不能直接用會丟棄 stale closure 的 `on_ui_in_project` 當 RPC 完成語意。

```text
submit {
  documentId, sessionEpoch, baseRevision,
  operationId, payloadHash, taskId, scopeToken,
  commands
}
```

在同一 authority critical section 內依序檢查：session／scope／cancel → operation 去重 → revision → staged validation → Batch commit → revision／receipt →事件。耗時 compile 在 snapshot 上進行；commit 時重新檢查其 fingerprint。

- 所有 GUI／MCP 文件修改、undo／redo 都經 revision gate；選取與播放頭不是文件修改。
- 新增 public monotonic revision 與 session epoch，不直接暴露 dirty counter。
- 同 operationId／同 payload 回原 receipt；同 ID／不同 payload 拒絕。
- 初期使用整份文件 CAS。A 提交後 B 過期即重讀重驗，不以「不同軌道」自動視為安全。
- operation journal 的保存與文件提交必須有 crash-recovery 契約；未完成持久 journal 前，只承諾同 epoch 去重，重啟後拒絕舊 epoch，不盲目重送。
- 普通撤銷仍為一次 Batch；「撤銷某 agent」以 inverse patch＋讀寫前置條件檢查，不能連按全域 undo。

保留 ProjectLock 與現行 `project.open` 拒絕規則。共享操作使用 document handle，不以再次 open 取得所有權。

### D8 — 多 agent 是執行層，不是創作能力開關

關閉時同一 agent 可完成完整 authoring workflow。開啟只允許已選定、已授權 executor adapter 分派獨立任務；不內定 Concat 自己啟動 LLM。

task 包含 dependency IDs、snapshot revision、可讀寫 node／property 範圍、deadline、成本與資源上限。runner 回實際 start／progress／finish、artifact hash、proposal；主 agent 驗證後走唯一 commit path。

取消與 commit 以 authority 排序：取消先到則拒絕 commit；commit 先完成則回 `already-committed`，再走條件式撤銷。失聯／超時不能顯示完成；取消的 runner 遲到結果不可提交。

presence 只反映真實 task events，帶 agent／task 名稱及語意座標；不搶使用者 playhead。worker concurrency、GPU／decoder slots、preview queue、cache bytes 分別限流。

## Implementation Contract：失敗與安全

錯誤統一帶 `code, nodePath, expected, actual, retryability`；包含 type mismatch、cycle、missing asset、unsupported capability、budget exceeded、stale revision、scope denied、operation mismatch、update conflict。

模組不執行任意程式；運算集合有界。拒絕 path traversal、未授權絕對路徑、symlink 逃逸與超量解壓。匯入 font／image 仍是非信任輸入。原片、提示詞及 project context 不因 runner 啟用而自動外送。

cache key 包含 definition closure、bindings／overrides、asset／font hashes、compiler／renderer 版本、尺寸、時間取樣與色彩設定；有容量上限及 eviction。cache miss 能重建，cache loss 不影響 canonical source。

## Migration Plan

先加入 reader／writer capability gate 與 fixture round-trip，再允許建立新模組專案。舊專案未含 modules 時保持既有路徑；禁止自動把既有 clips 改寫成 modules。

新格式的 rollback 保留原始備份；另可輸出明確標記的舊版 derivative，但不能以 derivative 覆蓋可編輯來源。舊 binary 是否安全拒絕新文件須實測，不能只提高 version 數字便宣稱安全。

---

# 3. 可被反駁的因果鏈

| 證據與需求 | 現有限制 → 選擇機制 | 可觀察結果 → 反證方式 |
|---|---|---|
| **FACT**：修訂 HTML 要求模組再次組合；現有 `flatten_timeline_in` 是 export clips 轉換 | **PROPOSED**：canonical graph 與 compiled plan 分離 | nested module 保存重開仍可改內層 exposed parameter；若只剩 clips 或 IDs 消失，即推翻可編輯承諾 |
| **FACT**：V3 抽樣有整組旋轉與切片；未驗證原工程 | **ASSUMPTION**：2D 原語足夠代表性片段；**PROPOSED**：typed transform＋isolated group | 比較重疊子層的群組 opacity 與獨立 opacity；若 lowering 不等價，必須拒絕或擴 render plan，不能宣稱已支援 |
| **FACT**：`TitleRun` 無 font family；`WordRect` 是 reveal boxes | **PROPOSED**：font roles＋shaped units＋selector | 阿拉伯文、連字、emoji 不因動畫拆壞；以 shaping cluster／baseline 對照及視覺樣本反駁 |
| **FACT**：`Api::apply` 修改 API session；已有 `host::on_ui` | **PROPOSED**：重用 UI dispatcher 接縫，新增 atomic authority | GUI 與 MCP 看到同 revision；用交錯 GUI edit／雙 proposal 測試，任何 lost update 即失敗 |
| **FACT**：時間研究已確認微秒模型與輸出幀格差異 | **PROPOSED**：顯式 sampling profile，未決路徑報限制 | 對齊 fixture 可比較同幀；非對齊案例保留差異診斷。若偷偷改 source map，即違約 |
| **FACT**：多色游標不能證明並行 | **ASSUMPTION**：獨立 authoring 值得平行；**PROPOSED**：真 runner event＋單一路徑 commit | trace 顯示工作區間重疊，並測到符合品質門檻的 elapsed improvement；若沒有，不宣稱加速 |

---

# 4. English candidate delta-spec blocks

以下各段對應一個 proposed capability，尚非正式 spec 檔。

## `creation-modules`

## Purpose

Preserve editable composition structure across reuse, versioning, and instance customization.

## ADDED Requirements

### Requirement: Canonical typed module lifecycle

The system SHALL persist typed module graphs, immutable published versions, pinned dependencies, stable node identities, instance bindings, and explicit overrides. Detach SHALL preserve an editable local graph. Updates SHALL report conflicts before changing an instance.

#### Scenario: Nested reuse survives reopening

- **WHEN** an agent publishes module A, embeds A in module B, instantiates B, changes an exposed parameter, and reopens the project
- **THEN** both module structures, pinned references, and the instance override SHALL remain editable

#### Scenario: Incompatible connection

- **WHEN** an Audio output is connected to a ShapeMask input
- **THEN** validation SHALL identify the incompatible ports and SHALL leave the draft unchanged

#### Scenario: Updating an overridden parameter

- **WHEN** an instance overrides parameter `headingColor` and the proposed version removes that parameter
- **THEN** the update SHALL return an explicit conflict and SHALL preserve the previous instance

#### Scenario: Detaching an instance

- **WHEN** an instance is detached
- **THEN** a local editable definition SHALL retain its graph and dependencies without retaining automatic upstream updates

## `creation-compilation`

## Purpose

Translate editable graphs into supported render operations without changing their meaning.

## ADDED Requirements

### Requirement: Faithful bounded compilation

The compiler SHALL retain a source map, enforce declared resource limits, and use one evaluation contract for preview and export. It SHALL reject unsupported semantics instead of silently flattening or approximating them.

#### Scenario: A previously unshipped composition

- **WHEN** an agent combines supported primitives into a bounded repeated reveal composition absent from the shipped examples
- **THEN** the system SHALL compile and render it without composition-specific product code

#### Scenario: Unsupported isolated group

- **WHEN** a graph requires isolated group opacity and the available renderer cannot preserve that operation
- **THEN** compilation SHALL return `unsupported-capability` at the group node and SHALL NOT substitute per-child opacity

#### Scenario: Resource exhaustion is predicted

- **WHEN** nested repetition exceeds the configured expansion limit
- **THEN** compilation SHALL fail before allocating the expanded render graph

#### Scenario: Cache invalidation

- **WHEN** a bound font hash changes while the text remains unchanged
- **THEN** the previous shaping and rendered-text cache entries SHALL NOT be reused

## `creation-typography`

## Purpose

Compose editable content, layout, visual styles, and text motion without breaking text shaping.

## ADDED Requirements

### Requirement: Shaping-aware style and motion

The system SHALL resolve fonts and shape text before applying cluster or word motion. It SHALL keep content, layout, style, motion, and asset bindings independently editable and SHALL expose overflow and font-substitution outcomes.

#### Scenario: Content replacement

- **WHEN** a short bilingual heading is replaced by a longer heading
- **THEN** layout SHALL be recomputed using the declared overflow policy while preserving style and motion bindings

#### Scenario: Joined text animation

- **WHEN** a selector animates text containing ligatures, Arabic joining, and emoji sequences
- **THEN** animation units SHALL follow shaped clusters rather than independently rasterized Unicode characters

#### Scenario: Missing pinned font

- **WHEN** final export cannot resolve a required pinned font and no replacement binding has been accepted
- **THEN** export SHALL report the missing binding and SHALL NOT silently substitute another font

## `creation-authoring`

## Purpose

Make creation capabilities discoverable and authorable through MCP and the shared GUI document.

## ADDED Requirements

### Requirement: Discoverable authoring without flattened-only state

The authoring surface SHALL support graph creation, connection, parameter exposure, validation, preview, publication, instantiation, overrides, updates, and detach. Capability discovery SHALL be paginated and detailed schemas SHALL be retrieved on demand.

#### Scenario: Authoring from discovery

- **WHEN** an agent discovers compatible primitives and retrieves their schemas
- **THEN** it SHALL be able to author and publish a compound module without selecting a shipped recipe

#### Scenario: GUI edits generated content

- **WHEN** the GUI changes an exposed property of a rendered module instance
- **THEN** it SHALL update the canonical binding or override rather than only changing a generated render object

#### Scenario: Tool budget exceeded

- **WHEN** the compact MCP tool entries reach either existing size limit
- **THEN** the tool-budget verification SHALL fail without increasing the limit automatically

## `document-authority`

## Purpose

Apply GUI and agent edits to one authoritative document without duplicate commits or stale overwrites.

## ADDED Requirements

### Requirement: Atomic scoped document submission

The authority SHALL check session identity, authorization, operation identity, cancellation, and base revision atomically with document commit. Successful submissions SHALL produce a revisioned receipt and one undo unit.

#### Scenario: Concurrent proposals

- **WHEN** A and B submit distinct operations based on revision 12 and A commits first
- **THEN** A SHALL produce revision 13 and B SHALL receive `stale-revision` without modifying revision 13

#### Scenario: Retried committed operation

- **WHEN** the same operation identity and payload are retried within the supported deduplication lifetime
- **THEN** the authority SHALL return the original receipt without creating another history entry

#### Scenario: Reused identity with another payload

- **WHEN** a previously submitted operation identity carries a different payload hash
- **THEN** the authority SHALL reject it with `operation-mismatch`

#### Scenario: Conditional agent undo

- **WHEN** an inverse operation depends on a property changed by a later edit
- **THEN** selective undo SHALL report a conflict and SHALL preserve the later edit

## `agent-execution`

## Purpose

Allow authorized parallel agent work without making parallel execution necessary for creation.

## ADDED Requirements

### Requirement: Optional genuine parallel execution

Disabling parallel execution SHALL preserve all creation operations. Enabling it SHALL require an authorized executor, enforce task dependencies and resource limits, and derive activity displays from actual execution events.

#### Scenario: Independent tasks overlap

- **WHEN** two independent tasks are dispatched under an authorized concurrency limit greater than one
- **THEN** execution traces SHALL record their actual overlapping execution intervals independently of document commit order

#### Scenario: Cancellation precedes submission

- **WHEN** task cancellation is accepted before its submission reaches the commit point
- **THEN** the authority SHALL reject that submission and every late result for the canceled task

#### Scenario: No authorized executor

- **WHEN** parallel execution is enabled without a configured and authorized executor
- **THEN** the system SHALL report that execution is unavailable and SHALL NOT launch a paid or network worker

#### Scenario: Lost worker

- **WHEN** a worker stops reporting before task completion
- **THEN** presence SHALL show a lost or expired state and SHALL NOT report the task as completed

---

# 5. Change-family roadmap 與順序

所有階段均先取得 BOUNDARIES §b／§c 登錄及 §g 同步或新豁免。

| 階段 | 有界交付 | Owner／archive 順序 |
|---|---|---|
| A | 共享 document snapshot／CAS／去重／條件撤銷 | 新 `document-authority`；如需修改 project-ownership，先等其既有 owner archive 並獲准交接 |
| B | typed graph、版本、instance、基本 lifecycle | 新 `creation-modules`；完成 archive 後才能由下一 change 擴寫同 capability |
| C | lean compiler、source map、原語垂直切片、MCP authoring | 新 compilation／authoring owner；依賴 A、B archive |
| D | isolated group、mask／transform／motion 擴充 | compilation 後繼 owner；涉及既有規格另申請 owner，不同時搶寫 |
| E | typography／style、shaped units、font manifest | 新 typography owner；依賴 B、C，與 D 只在 owner 不重疊時並行 |
| F | provider-neutral runner adapter、task DAG、presence、速度實測 | 新 agent-execution owner；依賴 A、C，不能以假游標先行結案 |
| G | temporal sampling／shutter blur、進階路徑等 | 先決時間政策與相關 owner；不是 C 的隱藏任務 |

**初始垂直切片**：一個 agent 發現原語 → 建立未預製的「重複遮罩素材＋雙文字角色＋錯開 motion」→ 封裝兩層 module → 綁定素材 → GUI 改字／顏色 → 更新衝突 → detach → save/reopen → preview/export。只承諾已支援 lowering 子集；不以此宣稱完整文字動畫或 temporal blur 完成。

## 初始任務候選：15 項，非正式追蹤清單

1. **1.1** 明確核可 owner／reference／詞彙及新同步決策；驗證：使用者批准紀錄與無重疊 owner 檢查。
2. **1.2 [after: 1.1]** 定義 session epoch、revision、operation receipt 與 scope schema；驗證：契約範例涵蓋 stale／retry／cancel。
3. **1.3 [after: 1.2]** 實作 atomic submission 與 GUI 所有文件寫入接線；驗證：交錯 GUI／MCP 測試沒有 lost update。
4. **1.4 [after: 1.3]** 實作 event-loop 回覆與 session 關閉失敗回覆；驗證：關窗／換專案不留下永久 pending RPC。
5. **1.5 [after: 1.1]** 實作 Canonical typed module lifecycle 的 serialization、型別與 cycle 驗證；驗證：nested graph round-trip／invalid-edge fixtures。
6. **1.6 [after: 1.5]** 實作 pinned versions、asset／font manifest 與安全解析；驗證：missing dependency、hash mismatch、path escape 拒絕。
7. **1.7 [after: 1.5, 1.6]** 實作 bindings／overrides／upgrade conflict／graph-preserving detach；驗證：三方更新與 detach fixtures。
8. **1.8 [after: 1.5]** 定義 Faithful bounded compilation IR、source map 與 unsupported 診斷；驗證：group-opacity 反例不被錯誤 lowering。
9. **1.9 [after: 1.8]** 實作既有 media／transform／shape-mask／bounded repeat／curve lowering；驗證：小型手工等價 plan 對照。
10. **1.10 [after: 1.6, 1.9]** 接入同一 preview／export evaluation 與受限 cache；驗證：對齊幀格 fixtures、font hash invalidation、cache eviction。
11. **1.11 [after: 1.4, 1.7, 1.10]** 實作 Discoverable authoring without flattened-only state 的 MCP 流程；驗證：從 discovery 完成未知組合及既有 schema-budget 測試。
12. **1.12 [after: 1.7, 1.10]** GUI inspector 寫回 instance 與來源定位；驗證：更改 exposed property 後重編譯／重開仍保留。
13. **1.13 [after: 1.3, 1.7]** 實作 Conditional agent undo 與去重生命週期；驗證：重送不新增 history、後續覆寫阻止 selective undo。
14. **1.14 [after: 1.11, 1.12, 1.13]** 加入端到端 fixture 與舊格式回歸；驗證：原語組成未預製作品、不新增專用產品 op、來源 graph 保留。
15. **1.15 [after: 1.14]** Owner 執行隔離 GUI／輸出驗收；驗證：實際畫面、修改／撤銷、缺字體提示與 preview/export 對照紀錄。

任務完成後的正式 Spectra requirements／design headings 對照由各註冊 change 重新整理；本候選不冒充完整 tasks.md。

---

# 6. 覆蓋、風險與決策門

- **創作而非模板選擇**：typed graph＋discovery＋未知組合驗收。
- **完整 motion／typography／style 方向**：共用 signal／layout／shaping 契約，分期補 primitive，不限制成固定菜單。
- **持續可編輯**：canonical graph、版本、overrides、三方更新與 graph-preserving detach。
- **共享 GUI authority**：重用現有 UI dispatcher 接縫，保留 ProjectLock，新增原子版本提交。
- **可選真多 agent**：外部或內建 executor 尚待決；同能力、不同執行方式。
- **自動套用**：已授權、可逆、通過驗證的 submission 可直接提交；衝突、破壞性操作、範圍與外部費用另行處理。

主要風險是 lowering 語意不完整、canonical model 與 GUI 編輯脫節、巢狀展開成本、字體不可重現、時間政策未決，以及 runner 並行反而爭搶 GPU。

**平行效益驗證：** 用同一 brief、相同素材、能力版本、品質 rubric、runner 設定與資源總上限，比較單 agent serial baseline 與真多 agent。分別記錄 authoring、等待、重試、衝突、render、review 與總 elapsed；保留 cold／warm cache 條件，多次交錯執行。只比較達到相同品質門檻的結果，另列費用與失敗率；未量到縮短就不能宣稱加速。

**尚待批准：**

1. 新能力 owner／reference 與 glossary amendments。
2. 本計畫專屬上游同步或豁免；既有九項 waiver 不適用。
3. 儲存格式及舊版防破壞策略。
4. 非幀格對齊的時間政策。
5. lean lowering 試驗後是否需要更完整 scene runtime。
6. executor ownership、資料外送、預算與 provider。
7. 真實素材、字體與 GUI／export 驗收範圍。

**結論：候選可進一步審閱，正式註冊與 implementation readiness 仍被治理門阻擋。**

### Critical Files for Implementation

- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/model.rs` — canonical 定義／實例與既有 project model 的整合邊界。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/session.rs` — 文件 revision、原子提交、history 與 dirty state 的分離。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat/src/host.rs` — 可重用 GUI event-loop dispatcher；需補回覆與失敗契約。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-export/src/flatten.rs` — lean lowering 與現有 preview/export 路徑的主要接縫。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-text/src/lib.rs` — shaping-aware 文字單位、font roles 與排版／動畫分離。
