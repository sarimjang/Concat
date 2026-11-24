# Plan A：原生可編輯合成文件優先

**狀態：獨立候選，未註冊、未授權實作。** 本文未讀其他候選；僅讀取指定評估、規格與相關源碼，沒有寫檔、執行 Cargo／Git、啟動程式或網路呼叫。因禁止網路，未呼叫外部 Advisor。本候選不是 Spectra CLI 驗證結果。

## 一、Candidate proposal

### Why

參考影片的共同需求不是新增幾種效果，而是讓 agent 能建立、封裝、再組合且持續修改創作結構。目前具備片段、效果、文字與原子編輯基礎，但在已檢查的模型中，未找到一般化、版本固定的巢狀合成定義／實例契約。

### What Changes

- 新增原生、宣告式、型別化合成文件；複合模組與基本模組使用相同輸入／輸出介面。
- 將內容、版面、風格、動作與素材參照分開；保存原始圖結構，不以展開片段或輸出影片取代。
- 定義不可變版本、參數、素材／字型槽、實例覆寫、明示更新、解除連結與往返保存。
- 由 Rust 編譯器產生既有渲染管線可消費的計畫；必要時增加隔離合成節點，而非預先烘焙。
- MCP 提供發現、建立、驗證、封裝、巢狀實例化與修改，不只「套用模板」。
- 新增受權文件提交契約；可選多 agent 模式透過外部執行器實際平行運作，共用單一權威提交路徑。
- **相容性影響：**含新模組的文件需要新文件版本；舊版不得靜默丟棄模組後覆存。

### Capabilities

#### New Capabilities — 全部為待核准名稱

| Capability | 責任 |
|---|---|
| `composition-document` | 定義圖、實例、型別、參數、版本、覆寫、更新與 detach |
| `composition-evaluation` | 編譯、時間評估、巢狀隔離、資源與快取 |
| `module-authoring` | MCP 發現、schema、草稿、驗證、封裝、實例操作 |
| `document-transactions` | 文件身分、CAS、去重、範圍、取消與條件式撤銷 |
| `agent-execution` | 可選執行器協定、任務 DAG、真實並行、狀態與存在資訊 |

#### Modified Capabilities

第一個切片不要求更改既有 capability 的 requirement，採新增契約並保留舊入口行為。若實作查明必須修改 `templates`、`project-ownership`、`preview-rendering` 或 `export-pipeline` 的既有保證，**先申請有限 owner 序列，再提供完整 MODIFIED blocks**，不得以本候選直接取得權限。

### Owns — 未核准申請

申請上述五個新 capability；各自只有一個初始 owner change，分屬後述 change family。不是一個 change 同時承包全部。

### References — 未核准申請

`templates`、`project-ownership`、`mcp-tool-surface`、`preview-rendering`、`export-pipeline`、`clip-timing`、`time-mapping`、`keyframes`、`clip-mask`、`effect-layers`。聲音模組開始前另申請 `sound-layers` reference；不修改其凍結規格。

### Non-goals

完整視覺節點編輯器、多人協作／CRDT、任意 JavaScript／shader 執行、內建指定 LLM provider、預製 66 種風格、光流、快門積分模糊、替所有既有時間行為重新訂政策。

Jev/settings/bands 完全不在範圍；不新增模型下載或生成服務授權。

### Impact

涉及 project 的新資料模型、host session、API/MCP 型別與橋接，以及 export/render 的可組合計畫。盡量新增獨立模組；`tools.rs`、`commands/mod.rs`、`message.rs` 僅追加，不重排既有項目。

---

## 二、Candidate design

### Context：已核對的基礎與限制

以下路徑均為本次實際讀取，不以評估報告取代源碼：

1. `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/model.rs`，`ClipKind`：現有種類含文字、形狀、效果層等；此 enum 未提供通用 composition。
2. `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/editor.rs`，`Editor::apply_within`、`drop_retired_fields`：已有歷史；舊四個 animation 欄位被移除，不能復活當新系統。
3. `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/commands/mod.rs`，`Command::Batch`：契約明訂 staged copy、全部成功才提交、一次 undo。
4. `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-export/src/flatten.rs`，`flatten_timeline_in`：文字／形狀另行 rasterize；一般片段轉為 `ExportClip`。不能把這個片段清單誤稱為既有巢狀場景圖。
5. `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-text/src/lib.rs`，`TitleRun`、`WordRect`：前者未含 per-run font family；後者是詞框，不是獨立字形動畫。
6. `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/session.rs`，`Session`：`revision` 是私有 dirty-state 計數，包含可保存的 tab 狀態；不能直接宣稱公開 CAS 已存在。

修正版 HTML 是需求與效果分析來源，不是要求像素複刻的 UI handoff，因此不建立虛構 Design Source 尺寸表。

### Goals / Non-goals

目標是「同一份可保存、可驗證的原生結構，供單 agent、多 agent、preview、export 使用」。第一個成功案例必須是 agent 在已發布 primitive 集合內創造的**未預製組合**，並在重新開啟後仍能修改其內部。

非目標如 proposal；初始子集不包含聲音與任意時間重映射，不代表最終系統只能做靜態卡片。

### Decision A：文件保留圖，渲染展開不是文件

新增：

```text
ModuleDefinition {
  moduleId, versionDigest, formatVersion,
  ports, parameters, nodes, edges, outputs,
  dependencyDigests, assetManifest
}

ModuleInstance {
  instanceId, definitionDigest,
  inputs, parameterValues, overrides,
  placement, duration
}
```

- 定義與 dependency closure 為不可變內容定址資料；可讀版本號只是標籤，digest 才是 pin。
- project 內嵌已用定義，避免外部 registry 消失便無法開檔。
- primitive node 與 compound node 都有同一 port interface；後者參照另一 digest。
- 定義依賴及資料流都是 DAG。遞迴引用、未知節點、懸空 edge、重複 ID、過深 nesting 在提交前拒絕。
- 不同 instance 共用定義，但具有獨立 bindings／overrides。內部節點定位採 `(instance path, stable node ID)`，不依陣列位置。

**取捨：**不以任意既有 timeline 當模組。Timeline 有主軌、linkage、ripple 與全域選取語意；直接巢狀它會把這些行為帶入局部組合。新增明確 graph，再以 adapter 使用既有 primitive，比「所有 timeline 都能當 scene」限制更多，但語意較可控。

### Decision B：型別、版面與動作顯式分離

基本 port 類別為 `Picture`、`TextContent`、`LayoutBox`、`StyleTokens`、`MaskField`、`MediaRef`、`FontRef`；後續才加入 `Audio`。Picture 包含 extent、alpha／color-space 約定與時間需求，不能只是一個無型別 texture ID。

參數支援有限數值、布林、enum、顏色、字串、尺寸及 typed reference：

- 每個參數定義 default、range、unit、是否可動畫、作用階段。
- 不自動把字串轉數值、不自動把 audio 接到 picture。
- exposed parameter 顯式綁定節點欄位；沒有隱藏名稱推斷。
- 一個有效值來源為 default → instance value → instance override。動畫不是第四層遮蓋，而是該值來源中的 typed curve。
- 內容更新先重新 shaping／layout，再評估 motion；不沿用舊文案的字元索引硬套新文字。
- 隨機 primitive 必須具有保存的 seed；時間由評估 context 傳入，不讀 wall clock。

空間名稱沿用 `output-frame`、`clip-picture`、`media-source`。局部合成自己的 raster extent 視為該評估 context 的 `output-frame`，轉到父 context 必須有明示 placement；申請 glossary 增補「frame context」，不另偷創第四種公開座標名稱。

### Decision C：先實作可組合表面，再擴展高階字形能力

第一組 primitive：文字、形狀、素材槽、placement、既有 shape-mask、有限曲線、順序合成與 compound invocation。

風格以 token 與字型角色表示，版面以 alignment／padding／fit／overflow 政策表示。第一版不同字型角色可用不同文字層；**不承諾單一富文字 run 換字體已可用**。

後續文字 motion 擴充在 shaping 後操作 cluster／word group，保留 cluster-to-content mapping，測試連字、RTL、emoji、fallback、中文換行。不可用逐 Unicode code point 截圖替代。

水彩紋理是有來源、授權與 digest 的素材，不是新增一個「水彩字體」參數。外部 baked asset 必須標明可編輯範圍及來源包；renderer 不執行其中的程式。

### Decision D：覆寫、升級與 detach 都是顯式交易

- instance override 僅修改允許的 typed property；任意內部新增／刪除節點採「fork definition」，不以 JSON path 偷改共享定義。
- 發布新版本不自動升級實例。
- 更新使用三方比較：舊 definition、新 definition、instance overrides。
- 穩定 ID 與欄位型別仍相容時保留覆寫；刪除被覆寫節點、變更 port 型別或必填 slot 時回報衝突，整個更新不提交。
- detach 將有效結構複製為 project-local 私有 definition，保存新 ID mapping、參數與資產；仍是 compound graph，不變成影片。
- flatten-to-clips／bake 是不同且明示有損的操作，不冒充 detach。

資產與字型 manifest 記錄 digest、來源、授權描述、可否打包、解析狀態。禁止依未授權路徑讀檔或自動下載。字型缺失的 preview 可顯示帶診斷的 placeholder；精確 export 預設拒絕，除非明示選擇並 pin fallback。

### Decision E：共用編譯器，隔離合成不可錯誤代數化

流程：

```text
canonical graph + bindings
  → validate/type-check
  → resolved immutable graph
  → shared composition plan
  → evaluate at requested time
  → existing decoder/text/effect/render operations
```

可以證明等價的節點才降低為既有 `ExportClip`／`PlannedLayer`。群組 opacity、group mask、blend 或效果需要隔離時，新增 offscreen group pass；不能把群組 opacity 分攤到各 child。

例如兩個相疊的不透明 child，群組 opacity 0.5 不等於各 child opacity 0.5。這個差異是 initial slice 必測，不留到 UI 完成才發現。

preview 與 export 共用相同 compiled plan，差別只在明示品質／尺寸 context。快取鍵至少包含 definition closure、effective bindings／overrides、資產及 font digest、renderer/compiler version、色彩／尺寸／品質、sample time 與 seed。快取可刪，canonical graph 不可刪。

時間政策不偷渡：

- `timelineTime`、`sourceTime`、`clipFraction` 保持現義。
- media 映射呼叫既有 `Clip::source_time_at`；反向呼叫既有 `timeline_time_of`。
- 第一切片限制 composition 的 clip 邊界對齊目標幀格，無巢狀 retime；不符合者回診斷，不悄悄量化。
- 最終支援非幀格邊界、巢狀 retime、聲音與曝光採樣，另待時間政策決策與測試。
- 初期不得宣稱已解決整個 GUI／export 時間差。

`/Users/slc_javi/My Projects/app_develop/repo-study/Concat/docs/research/2026-11-18-time-grid/REPORT.md` 已記錄 `engine_clip` 與 `build_timeline` 的輸入量化差異；這是獨立 blocker，不靠 f64 或 shared compiler 一句話消失。

### Decision F：MCP 使用小型索引與按需 schema

新增小型 generic entry points，名稱為候選：

- `module_catalogue`：分頁摘要、primitive/version、port signature、限制、schema digest。
- `module_schema`：取一個 primitive／operation 的完整 schema。
- `module_read`：讀 definition／instance 的 canonical 結構。
- `module_validate`：純驗證草稿，回 typed diagnostics／estimated expansion。
- `module_author`：有限 op index，建立／連接／公開參數／發布／實例化／覆寫／更新／detach。
- `document_submit`：交易提交，不讓 author 工具暗中繞過 authority。

草稿放在有配額的 workspace，尚未提交便不進正式輸出。validate token 不是許可；提交仍重新核對 revision、scope 及依賴。

沿用 `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/docs/spectra/specs/mcp-tool-surface/spec.md` 的按需展開模式及 **total <150,000 bytes、entry <36,000 bytes** 契約。新工具若超額，縮減新增 surface，不擅自放寬既有 budget。

### Decision G：重用視窗派送，新增 authority 契約

實際找到可重用入口：

- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat/src/host.rs`：`on_ui`、`on_ui_in_project`、`on_ui_retained`。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat/src/panes/settings.rs`：server 建立獨立 `Api`，分享 exporter／open register／transcriber，沒有分享文件 session。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-server/src/hub.rs`：`Hub::start` 序列呼叫 `Api::dispatch`。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-api/src/lib.rs`：`Api::apply` 經 `session_mut` 存取自己的 map。

因此重用 transport、Hub 與 UI event-loop bridge，不新建第二個 socket server。新增具回覆／逾時／關閉通知的 typed document bridge；現有 `on_ui_in_project` 過期直接丟棄，不足以單獨承擔 RPC 回覆契約。

交易 envelope：

```text
{documentId, sessionEpoch, baseRevision,
 operationId, payloadDigest, taskId?, grantId, commands}
```

在真正持有 Session 的 event-loop turn／headless actor 內：

1. 檢查 epoch、grant、取消狀態。
2. 查 operation ledger：相同 ID／digest 回原收據；同 ID 不同 payload 拒絕。
3. 原子檢查 revision。
4. staged apply，驗證整個有效 diff 沒超出 scope，包括 ripple 間接影響。
5. commit、revision 遞增、記錄收據／歷史，才發事件。

GUI 編輯、undo、redo、模組編輯都必須推進同一公開 revision。新增公開 token，不把目前 private dirty counter 當已完成設計；第一版保守包含所有已保存狀態變動。

去重保證限定 session epoch；ledger 滿時拒絕新操作，不靜默淘汰仍可能重送的 ID。重開使用新 epoch，舊 envelope 一律拒絕。回覆遺失以 operation lookup 解決；不盲目重送。這不宣稱跨 crash exactly-once。

保留 ProjectLock；新增 attach 到已持有文件的能力，不讓 `project.open` 搶走 GUI claim。

### Decision H：外部執行器協定，而非內建 LLM runner

多 agent 預設關閉；單 agent 仍有全部 authoring／提交能力。

開啟後由已授權外部 lead／runner 透過 MCP 建立 DAG、取得受限 task grants、啟動獨立 worker。Concat 管理任務狀態、文件 scope、資源 token 與提交，不替使用者挑 provider，也不自動啟動付費程序。

任務狀態：queued → running → proposed → committed；另有 failed、cancelled、stale、blocked。依賴任務明確指定所需 artifact digest／commit receipt，不能只因前一任務「結束」便執行。

- worker 使用唯讀 snapshot 及私有草稿並行創作。
- lead 可把多個已完成、互相獨立的結果整合為一個當前 revision 的 Batch，降低逐一 CAS 重試。
- 過期提案須重讀／重新驗證，不能僅替換 `baseRevision`。
- scope 包含物件、屬性、允許命令、資料讀取及外部成本上限；顯示在 task 描述不等於服務端授權。
- worker lease 過期／取消後拒絕結果；取消與提交由同一 authority 排序。已提交的取消回 `alreadyCommitted`。
- CPU、decode、GPU、export、草稿空間各自限額。分析／authoring 能平行，GPU 不必同時搶占。
- selective undo 第一版僅在 target receipt 仍為當前 revision 時執行；有後續變更即拒絕。不能連按全域 undo 假裝「撤銷某 agent」。

presence 來自 worker/task 事件：role、lease、phase、語意物件與時間，不搶主 playhead。心跳只能證明存活，不能證明進度或並行。外部 runner 的 telemetry 標明來源；真正並行驗收需多個獨立執行上下文及重疊活動紀錄。

### Implementation Contract／Failure and security

所有失敗回結構化 `code, path, details, retryable`；包含 `typeMismatch`、`cycle`、`unsupportedNode`、`missingAsset`、`revisionConflict`、`scopeViolation`、`operationCollision`、`cancelled`、`resourceLimit`。正式輸出不可默默省略不支援節點。

發布前限制 graph nodes、depth、expanded nodes、surface pixels、字形數、記憶體與磁碟量；超額在配置前拒絕。asset import 防路徑穿越、symlink escape、zip bomb；模板文字是資料，不是工具許可。既有 server token 不直接賦予任意 task grant。

### Migration Plan

新 feature document version、原子保存與保留舊檔回復點；無模組專案不強制轉換。既有 template 保持 snapshot／FillSlot 語意，新模組包不偷偷替換它。未知版本拒絕編輯；未知 primitive 可保留資料供診斷，但不能「成功輸出」空白。

舊版可能不安全讀新資料，因此 rollback 是開回遷移前副本；另提供明示有損 export copy，不宣稱無損降版。

---

## 三、因果鏈與可反駁驗證

| 證據類型與需求 | 現況限制 → 機制 | 可觀測結果／反證 |
|---|---|---|
| **FACT**：`ClipKind` 未含一般 composition | 平鋪結果沒有 reusable definition → 保存 immutable DAG 與 instance | 刪除衍生 cache、重開後更改 exposed title；若需重建圖或改專用程式，失敗 |
| **FACT**：`flatten_timeline_in` 主要產生片段清單 | child opacity 展開不能普遍代表 group opacity → isolated group pass | 重疊圖形 alpha oracle；若交集比 group 預期更不透明，推翻實作 |
| **FACT**：`TitleRun` 無 per-run family；`WordRect` 是框 | 字框不等於 shaping-safe motion → 層級字型角色，後續 cluster animation | 連字／RTL／emoji 動畫前後 shaping 保持；拆裂 cluster 即失敗 |
| **FACT**：Hub 序列化 API，但 session 非 GUI 文件 | 排隊不處理 stale intent → GUI-owned atomic CAS bridge | 同 R 兩提交只能一成功；插入 GUI edit 後舊提交必拒絕 |
| **FACT**：私有 revision 包含保存狀態 | 不具公開身分／重試語意 → epoch＋revision＋operation ledger | 回覆遺失重送只產生一筆歷史；若重複 instantiate 即失敗 |
| **ASSUMPTION**：外部 agent 有可平行的獨立工作 | 並行可能受整合／GPU拖慢 → 私有草稿、依賴與資源分流 | 同品質 serial 對照；若總耗時未降低，只能報「並行成立、加速未成立」 |
| **PROPOSED**：首次子集足以證明創作而非套模板 | effect 清單無法證明生成能力 → 未預製 nested composition 驗收 | agent 組合 text＋shape＋mask＋motion，封裝後再當輸入；若需要新 product-specific code，失敗 |

方向性 blur 的事實依據為 `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-effects/packages/concat.motion-blur/effect.toml` 的 `length/angle`；速度曲線依據為 `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/speed.rs::curve_of`。兩者不構成快門積分或光流證據。

---

## 四、English candidate delta-spec blocks

以下以 capability 分組；註冊後各自成檔，不代表現在已有 owner。

### `composition-document`

## Purpose

Preserve editable module definitions and instances as native project data. Enable reusable compositions without replacing their structure with rendered media.

## ADDED Requirements

### Requirement: Canonical typed composition graph

The system SHALL preserve immutable definition digests, stable node identifiers, typed connections, exposed parameters and pinned compound dependencies. It SHALL reject cycles, unresolved references and incompatible port types before changing the document.

#### Scenario: Compound used as an input

- **WHEN** an agent publishes composition A and connects an instance of A to composition B
- **THEN** saving and reopening SHALL preserve both definitions, their dependency digest and editable bindings

#### Scenario: Invalid connection

- **WHEN** a TextContent output is connected to a MediaRef input
- **THEN** validation SHALL identify the incompatible edge and publication SHALL leave the document unchanged

### Requirement: Explicit instance lifecycle

The system SHALL preserve instance overrides across compatible explicit updates. It SHALL reject conflicting updates atomically. Detach SHALL produce a private editable graph without changing other instances.

#### Scenario: Compatible update

- **WHEN** version 2 changes a default color and an instance overrides only the title
- **THEN** explicit update SHALL preserve the title override and adopt the new default color

#### Scenario: Removed override target

- **WHEN** version 2 removes a node overridden by an instance
- **THEN** update SHALL report the missing target and preserve the version 1 instance

#### Scenario: Detached instance

- **WHEN** one of two instances is detached and its internal layout is changed
- **THEN** the other instance SHALL retain its original definition and layout

### Requirement: Asset and font fidelity

The system SHALL pin asset and font identities and preserve provenance and packaging permissions. It SHALL NOT fetch missing resources without authorization.

#### Scenario: Missing pinned font

- **WHEN** an exact export cannot resolve a pinned font and no explicit fallback is pinned
- **THEN** export SHALL fail with a font diagnostic instead of silently substituting a font

### `composition-evaluation`

## Purpose

Evaluate native compositions through a shared deterministic rendering plan. Preserve compositing semantics while bounding resource consumption.

## ADDED Requirements

### Requirement: Shared deterministic composition evaluation

Preview and export SHALL consume the same resolved composition plan. Evaluation SHALL use explicit time, quality and random-seed inputs. Isolated group operations SHALL preserve group semantics.

#### Scenario: Group opacity

- **WHEN** two overlapping opaque shapes are composited into a group with opacity 0.5
- **THEN** the group output alpha SHALL be 0.5 in both overlapping and non-overlapping covered regions before compositing onto the parent

#### Scenario: Unsupported primitive

- **WHEN** a graph contains a primitive unsupported by the current renderer
- **THEN** exact preview and export SHALL return an unsupported-primitive diagnostic instead of omitting the node

### Requirement: Explicit sampling and bounded evaluation

The initial evaluator SHALL reject unsupported off-grid composition boundaries and nested retiming. It SHALL enforce configured graph-expansion and render-resource limits before allocating the rejected work.

#### Scenario: Off-grid initial composition

- **WHEN** a composition begins at 0.01 seconds on a 30 fps timeline
- **THEN** the initial evaluator SHALL report an unsupported boundary without rewriting the stored start time

#### Scenario: Expansion exceeds the configured limit

- **WHEN** a compact graph expands beyond the configured node limit
- **THEN** compilation SHALL fail with the expanded count and limit before render-surface allocation

### `module-authoring`

## Purpose

Expose native module creation and editing to agents through discoverable, bounded MCP interfaces.

## ADDED Requirements

### Requirement: Discoverable complete authoring

MCP SHALL expose primitive discovery, per-operation schemas, graph creation, connection editing, parameter exposure, validation, publication, instantiation, overrides, updates and detach. Multi-agent mode SHALL NOT be required for these operations.

#### Scenario: Previously unshipped composition

- **WHEN** one agent constructs and publishes a new supported graph without a preset identifier
- **THEN** the graph SHALL instantiate, render and remain editable after reopening without product-specific code changes

#### Scenario: Schema budget

- **WHEN** the complete tool list is serialized as compact JSON
- **THEN** its total SHALL remain below 150000 bytes and every entry SHALL remain below 36000 bytes

### `document-transactions`

## Purpose

Provide a single authoritative and scope-checked commit contract for document edits across GUI and agent callers.

## ADDED Requirements

### Requirement: Atomic scoped idempotent commits

The authority SHALL atomically validate session epoch, revision, grant, cancellation state and the complete staged effect before committing. Operation identifiers SHALL be deduplicated within their session epoch.

#### Scenario: Competing proposals

- **WHEN** two distinct operations target revision 7 and the first commits revision 8
- **THEN** the second SHALL fail with a revision conflict and SHALL NOT alter revision 8

#### Scenario: Lost reply and retry

- **WHEN** a committed operation is retried with the same identifier and payload digest
- **THEN** the authority SHALL return its original receipt without creating another edit or history entry

#### Scenario: Indirect scope escape

- **WHEN** a permitted clip edit would ripple an unauthorized clip
- **THEN** the entire staged edit SHALL fail with a scope violation

### Requirement: Conditional cancellation and undo

Cancellation SHALL prevent a not-yet-committed task result from committing. Conditional undo SHALL refuse when later document changes exist.

#### Scenario: Cancellation wins

- **WHEN** cancellation is recorded before the task's commit check
- **THEN** the result SHALL be rejected without document mutation

#### Scenario: Later edit prevents selective undo

- **WHEN** an agent receipt produced revision 8 and the current document is revision 9
- **THEN** conditional undo of that receipt SHALL refuse without undoing revision 9

### `agent-execution`

## Purpose

Support optional real parallel agent execution through an authorized runner protocol while retaining a single document authority.

## ADDED Requirements

### Requirement: Optional authorized parallel execution

The system SHALL support independent worker leases, task dependencies, scoped grants and configured resource limits. Disabled multi-agent mode SHALL prevent worker dispatch while preserving single-agent authoring. External execution and costs SHALL require explicit authorization.

#### Scenario: Independent tasks overlap

- **WHEN** an authorized runner starts two independent tasks with available worker capacity
- **THEN** both tasks SHALL be able to execute in distinct worker contexts before either completes and SHALL return separately identified artifacts

#### Scenario: Dependency fails

- **WHEN** a required predecessor fails without producing its required artifact
- **THEN** its dependent task SHALL remain blocked and SHALL NOT be reported as running

#### Scenario: Late worker result

- **WHEN** a worker submits after its lease expires or its task is cancelled
- **THEN** the result SHALL be rejected and SHALL NOT be committed

### Requirement: Evidence-backed activity

Presence SHALL identify its event source and task state. It SHALL NOT claim execution from decorative cursor movement or heartbeat alone.

#### Scenario: Worker disappears

- **WHEN** a worker lease expires without a completion event
- **THEN** its presence SHALL become expired or disconnected and SHALL NOT remain labeled as actively editing

---

## 五、Change-family governance 與初始切片

### 授權與 archive 順序

以下全部是對 `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/docs/spectra/BOUNDARIES.md` §a/b/c/e/g 的**申請**：

1. **F0 `document-authority`**：Owns `document-transactions`；References `project-ownership`。保留原 claim/open 行為。
2. **F1 `native-composition-slice`**：Owns `composition-document`、`composition-evaluation`、`module-authoring`；F0 archive 後正式 propose。交付下述垂直切片。
3. **F2 `composition-rich-primitives`**：F1 archive 後交接 `composition-document`／`composition-evaluation`，擴充素材、版面、mask 與 shaping-safe motion；正式 scope 再拆小，不能以 family 名稱無限加需求。
4. **F3 `optional-agent-execution`**：Owns `agent-execution`，References 已歸檔前三類契約；F0/F1 archive 後可與不共 owner 的 F2 並行。
5. 若 F3 發現需改交易契約，另排 `document-transactions` owner 交接，不在 F3 偷寫其 delta。

同 capability 的下一個 change 只能在前者 archive 後 propose。candidate drafting 不受此阻塞，但正式註冊／readiness 仍被 ownership 與新同步授權阻塞。九項既有 waiver 不涵蓋此 family。

### 初始垂直切片：14 項候選任務

無 checkbox；正式追蹤只在授權 change 的 tasks。

1. **1.1** 定義 epoch、revision、receipt 及 `Atomic scoped idempotent commits`；驗證：同 revision 競爭、同 ID 重送／異 payload 的測試。
2. **1.2 [after: 1.1]** 實作視窗 typed reply bridge，沿用 `on_ui` 派送且關閉／逾時有終態；驗證：GUI session 被修改、API session 未被另開、ProjectLock 保留。
3. **1.3 [after: 1.2]** 完成 `Conditional cancellation and undo` 與 staged scope 檢查；驗證：間接 ripple 越界全批拒絕、取消交錯、後續 edit 阻擋 undo。
4. **1.4 [after: 1.3]** 獨立 owner 驗收 F0，完成其 archive 及交接審查；驗證：指定 acceptance 紀錄與 ownership review，不與實作測試混算。
5. **2.1 [after: 1.4]** 實作 `Canonical typed composition graph` 的保存／載入與版本拒絕；驗證：nested round-trip、cycle/type/reference 負例。
6. **2.2 [after: 2.1]** 實作 `Explicit instance lifecycle`；驗證：compatible update、override conflict、detach isolation。
7. **2.3 [after: 2.1]** 實作 `Asset and font fidelity` 最小 manifest；驗證：缺字型拒絕、禁止越界路徑、無自動下載。
8. **2.4 [after: 2.1]** 實作 text／shape／placement／shape-mask／curve／ordered composite primitive；驗證：typed ports、參數 precedence、seed 重現。
9. **2.5 [after: 2.4]** 實作 `Shared deterministic composition evaluation` 與隔離 group pass；驗證：重疊圖形 group opacity oracle。
10. **2.6 [after: 2.5]** 實作 `Explicit sampling and bounded evaluation` 與 cache context；驗證：off-grid 拒絕、膨脹配額、改 font／seed／quality 必失效。
11. **2.7 [after: 2.2, 2.3, 2.6]** 實作 `Discoverable complete authoring`；驗證：工具 schema parity、budget、單 agent 全生命週期。
12. **2.8 [after: 2.7]** 提供一般 instance 參數／診斷入口，不做節點編輯器；驗證：修改 exposed value 改 canonical instance，undo 恢復。
13. **2.9 [after: 2.8]** 建立未預製「動態遮罩標題＋巢狀徽章」驗收 artifact；驗證：無新增專用程式碼、雙實例、換文字、封裝再使用、清 cache 重開。
14. **2.10 [after: 2.9]** owner 獨立 preview/export／長文案／缺字型／undo 驗收；驗證：固定 frame context 畫面比對及完整 reopen 記錄，再決定 F1 archive。

目前只提出測試，未執行任何一項。

---

## 六、風險、替代方案與驗收門檻

**拒絕「先做 recipe 展開器、日後再保留結構」**：展開後再從片段推回 instance overrides 容易失去語意；native graph 必須從第一次保存開始存在。

**拒絕「外部 HTML renderer 作唯一核心」**：能較快做特殊風格，但會把字型、資產、安全與 editable semantics 放到另一套 runtime；保留為明示 baked adapter，不主導 canonical model。

**拒絕第一版 CRDT**：需求是 agent 平行工作，不是離線多人任意合併；整份 revision CAS 比未驗證的細粒度自動 merge 更容易保證不覆蓋意圖。

**主要風險：**

- 隔離 surface 成本 → 編譯期估算＋執行期硬限額＋代表性 overlap 測試。
- 根 revision 過度衝突 → 平行產生 artifacts、lead 整批整合；量測後才考慮 read-set refinement。
- 原生 graph 範圍無限膨脹 → primitive 必須有 typed contract、成本上限、至少一個 conformance case 才入 catalogue。
- 上游文件版本與 renderer 熱點 → 新模組優先；必要既有語意修改先取得有限 owner。
- 時間域與字型可攜性 → 明示限制，不以接近畫面冒充精確可重現。

**多 agent 加速量測：**同一固定輸入、相同 primitive/version、相同品質驗收與資料權限，以 serial 和 parallel 完成同一任務集；交替執行、分開冷／暖 cache，記錄 end-to-end elapsed、worker 重疊區間、整合與 CAS 重試、失敗、資源峰值及外部成本。只比較通過同一品質標準的結果。不得以 worker 數量或 cursor 數量宣稱加速；若 parallel 沒更快，公開原因，不改稱成功。

**需核准的 gates：**新 glossary／owner/reference、此 family 的同步或 waiver、文件版本策略、primitive 首批範圍、時間限制與後續政策、外部 runner／資料／費用授權、獨立 GUI/render 驗收。未核准前只能繼續候選審查。

### Critical Files for Implementation

- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/model.rs` — canonical definition／instance 與文件相容性入口。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/session.rs` — 權威 revision、交易與歷史整合。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat/src/host.rs` — 重用 UI 派送並補齊可回覆的文件 bridge。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-export/src/flatten.rs` — 原生圖進共用輸出計畫的 adapter 邊界。
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-render/src/plan.rs` — isolated group、巢狀評估與正確合成語意。
