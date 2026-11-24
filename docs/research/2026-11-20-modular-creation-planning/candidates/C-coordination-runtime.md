Now I have enough information to write the complete candidate proposal. Let me compose it:

---

# Candidate Plan C — 型別化模組組合平台（Typed Module Composition Platform）

> 狀態：候選草稿。Issue: concat-y84。無實作授權。
> 這份文件是獨立候選人（Plan C）的完整輸出。未閱讀其他候選輸出或親審評分標準。
> 所有 Owns / References / Non-goals 為提案請求，非已核可邊界。

---

## 一、Proposal

### Why

Concat 的 MCP 表面目前只能對固定欄位做原子編輯（`updateClip`、`setClipMaskRect`）或套用預先打包的模板（`template_instantiate`）。Agent 無法從基礎元件開始組合出新的複合模組，也無法宣告模組的型別化介面，讓另一個 agent 或更高層的組合引用它。動作記憶體（即「這個組合曾是哪個模組的實例」）不存在：每次生成都是破壞性的 flatten，模組邊界在存檔後消失。

需要的不是更多 effect 預設或更多模板欄位，而是一套**可程式化的組合協議**：primitive → 命名且型別化的 compound module → 更高層組合 → template → instance，整條鏈上的任一層都可以由 agent 以 MCP 操作。

### What Changes

- **ADDED capability `module-graph`**：在專案文件中引入 Module Definition、Module Instance 兩個一等實體；定義型別化端口（TypedPort）與參數綁定（ParamBinding）；管理定義版本與 instance 覆寫。
- **ADDED capability `module-mcp-surface`**：Module Discovery、`module_describe`、`module_compose`、`module_instantiate`、`module_param_set`、`module_detach` 等 MCP 工具；budget 受 `mcp-tool-surface` spec 約束（BOUNDARIES e5，只能新增）。
- **ADDED capability `module-compile`**：Module Definition 的 compile 與 evaluate 路徑：把一個 Module Instance 樹展開成 `ExportClip` 列表，並插入現有 `flatten_timeline` → `resolve` → render 管線。
- **ADDED capability `agent-execution`**：選用的多 agent 執行協議：`agent_dispatch`、`agent_status`、`agent_cancel`；任務範圍合約、原子版本檢查寫回（CAS commit）、等冪操作 ID、取消語意、資源預算宣告。
- **MODIFIED capability `templates`**：ADDED requirement：「Template 可從 Module Definition 生成，並保留可編輯的 Module Instance 結構，不限於 flatten 後的 snapshot」（不改既有 `template.save` 語意，只新增路徑）。

### Non-Goals（提案請求，待核可）

- 視覺節點編輯器（Node editor UI）不是前提。
- 多人類協作（colored cursors for human presence）不在範圍。
- 修改既有 `drop_retired_fields` / `upgrade_links` / undo 歷史機制。
- 新增任何需要外部 LLM API 呼叫的 agent runner；orchestrator/provider 由呼叫者決定。
- 修改 `timelineTime` / `sourceTime` / `clipFraction` 儲存格式（時間網格議題見 `docs/research/2026-11-18-time-grid/REPORT.md`，不在此處解決）。
- 修改 `ProjectLock` 或 `project-ownership` 語意。
- 新增任何 Jev 判斷路徑（Jev 相關工作屬 `jev-settings` / `jev-band-rules`）。

### Proposed Owns / References（UNAPPROVED）

**Proposed Owns**（需在 BOUNDARIES b 表新增，各自需獨立 change）：

- `module-graph`（新 capability）
- `module-mcp-surface`（新 capability）
- `module-compile`（新 capability）
- `agent-execution`（新 capability）
- `templates`（ADDED requirement only，delta 限於新路徑，不改既有 requirement）

**Proposed References**（需在 BOUNDARIES c 表 §References 欄登記）：

- `export-pipeline`（`flatten_timeline_in` / `resolve` 路徑擴充點）
- `mcp-tool-surface`（tool budget 限制；`edit_apply` index 只能新增）
- `project-ownership`（`ProjectLock` 語意不改；`OpenProjects::claim/release` 不觸碰）
- `clip-timing`（clip 的 `start`/`duration`/`source_start` 語意）
- `keyframes`（`ClipKey` / `ParamKey` / `clipFraction` 語意）
- `effect-layers`（`ClipKind::Layer` 與 `layer-mask` 語意）
- `time-mapping`（`timelineTime` / `sourceTime` 標準名稱）
- `clip-mask`（`shape-mask` / `mask-units` 語意）
- `transcription`（Module 內容可引用 transcript segment，但不改轉錄 API）

### Impact

- 新增 `concat-project/src/module.rs`（Module Definition / Instance / TypedPort 資料型別）
- 新增 `concat-host/src/module_compile.rs`（compile → ExportClip 路徑）
- 新增 `concat-mcp/src/tools/module_tools.rs`（module 相關 MCP 工具，遵守 e5 只新增）
- 新增 `concat-api/src/module.rs`（module 相關 message 型別）
- 擴充 `concat-host/src/session.rs`：增加 `saved_revision`（CAS commit 用），不改既有欄位語意（見 DD-8 的 `saved` 欄位已存在但私有）
- `concat-export/src/flatten.rs`：在 `flatten_timeline_in` 加 Module 展開前置步驟（只新增）

---

## 二、Design

### Context

**現況（FACT）**：

1. `concat-project/src/model.rs` 的 `ClipKind` 有 Video / Audio / Image / Text / Layer / SoundLayer / Shape / Transition / ChapterOverlay。沒有 `Module` 或巢狀組合型別。
2. `concat-project/src/editor.rs` 的 `Editor` 管理 `Project`，透過 `Command` Batch 做原子寫入，undo 是 snapshot（Arc clone）。`revision`/`saved` 追蹤變更計數（FACT：`session.rs` 有私有 `revision: u64` 和 `saved: u64`）。
3. `concat-host/src/templates.rs` 的模板是 snapshot（project document），`FillSlot` 以同一個 clip id 替換媒體身份。模板展開後的結構和普通 clip 沒有結構差異。
4. `concat-mcp/src/backend.rs::Window::call` 轉送到 server；headless 走同一個 `Api::dispatch`。MCP 不知道 Module 的概念。
5. `concat-export/src/flatten.rs::flatten_timeline_in` 把 Project 展開成 `ExportClip` 列表。Text/Shape/ChapterOverlay 不在此展開，改走 titles 路徑。現在沒有 Module 展開步驟。
6. `concat-text/src/lib.rs` 的 `TitleStyle` 有 font_family、font_size 等欄位（FACT：per-run font family 不在 `TitleRun` 內，`TitleRun` 只有 color、weight、italic 等），`WordRect` 的 reveal map 不是獨立字形動畫（確認 brief 中的說明）。

**核心問題**：

- Agent 每次組合都要從頭重寫 clip 列表，沒有「這組 clip 是某個 motion 段落的 instance」這個概念。
- 沒有型別化的端口（port）合約：另一個 agent 無法知道「這個模組有哪些可設定的參數」。
- 模組定義版本不存在：引用關係沒有穩定的鉤點，更新後所有 instance 都不知道自己過期了。
- 多 agent 並行寫入的原子性只靠呼叫端自律，系統沒有 CAS 保護。

### Goals / Non-Goals

**Goals：**

1. 在專案文件引入結構化的 Module Definition（定義）/ Module Instance（實例）兩層，不改既有 clip 儲存格式。
2. 型別化端口：定義輸入（media slot、clip group、param value）與輸出（clip group）的型別，讓 MCP 工具可以在不知道實作細節的情況下組合。
3. 版本與更新：ModuleDefinition 帶不可變版本，instance 記錄定義版本，更新時可偵測 out-of-date。
4. 渲染時 Module Instance 透明展開：不改 `flatten_timeline_in` 的核心邏輯，只在前置步驟把 instance 展開成普通 clip，讓 export / preview 路徑不需要知道 module 的概念。
5. 選用的多 agent 執行：`agent_dispatch` 分派有限範圍的子任務，子任務完成後以 CAS commit 寫回（版本不吻合則拒絕），每個任務帶等冪 `task_id`，支援取消。
6. 功能完整性：motion（速度曲線 + 效果）、typography（TitleStyle 參數化）、asset（媒體插槽）、templates 都能作為 compound module 的組成元件，不需要特殊分支。

**Non-Goals：**

- Node editor UI 不是前提（MCP 就是 agent 的「節點連線」工具）。
- 人類多工作者（colored cursors）。
- 修改既有 clip 格式或 undo 機制。
- 多 agent 實作模式（orchestrator 由外部決定）。
- Jev 整合（屬 jev-band-rules / jev-settings 範疇）。

### Decisions

#### Module Definition 的儲存位置：專案文件內 vs. 外部目錄

**選項 A**：Module Definition 存在專案文件的一個新欄位 `modules: Vec<ModuleDefinition>`；instance 在 clip 層引用 `module_def_id`。
**選項 B**：ModuleDefinition 存在獨立的 JSON 檔案目錄，用 URI 引用。
**決定：選項 A**，原因：

- FACT：`concat-project/src/model.rs::Project` 是整個 document model 的根；`clone()` 是 undo snapshot 的基礎。選項 A 讓 Module Definition 自動參與 undo 保護。
- 選項 B 需要外部 IO、file locking、版本快取，與 ProjectLock 語意的互動複雜（BOUNDARIES §project-ownership 明確禁止在 `project.open` 語意上加副作用）。
- 代價：大型專案的 snapshot 體積略增（Arc clone 仍是 pointer，代價可接受）。

#### Module Instance 展開位置：flatten 前 vs. 渲染器內部

**選項 A**：在 `flatten_timeline_in` 前置步驟展開（`compile_modules(project) -> Project_with_flat_clips`）。
**選項 B**：在 `concat-export/src/resolve.rs` 的 resolve 步驟展開。
**決定：選項 A**，原因：

- FACT：`flatten_timeline_in` 以 `Project` 為輸入，Text/Shape/ChapterOverlay 已在此被過濾（`flatten.rs:52-59`）。把 Module 展開放在同一前置層，讓展開邏輯與渲染分離，易於測試（可以在不啟動渲染器的情況下 assert 展開結果）。
- 選項 B 與 `layerSpan` / `clipFraction` 的 Rational 量化邏輯交纏，增加故障範圍。

#### CAS commit 的版本來源：`revision` vs. `saved`

**選項 A**：使用 `session.rs` 的 `revision: u64`（每次 `apply` 遞增）作為 CAS 版本。
**選項 B**：引入新的 `module_revision: u64`，只在 module 相關 command 遞增。
**決定：選項 A**，原因：

- FACT：`EditorView` 的 `can_undo: bool` 已回傳（`session.rs`），但 `revision` 是私有欄位，不對外曝光。
- 方案：在 `EditorView` 新增 `pub revision: u64`（只新增欄位，不改既有語意）；`agent_dispatch` 回傳當時的 `revision`，`module_commit` 要求提供版本；版本不符則以 `conflict` 錯誤拒絕。
- 選項 B 增加複雜性：非 module 的 edit 仍可以讓 module 的 reference 失效（例如刪除被 module 引用的媒體）。

#### 多 Agent 執行的通訊模型：pull vs. push

**選項 A**：`agent_dispatch` 把任務定義（`TaskSpec`）寫入專案狀態，子 agent 以 pull 方式查詢 / 推進；`agent_status` 是唯讀查詢。
**選項 B**：event 通知（Event sink，現有的 export event 路徑）+ `agent_dispatch` 回 task id。
**決定：選項 B 為 presence 通道，選項 A 為 task 狀態**，原因：

- FACT：`concat-api/src/lib.rs` 的 `dispatch` 已有 background job 加 EventSink 的模式（export job 就是如此）。複用相同模式比引入新 pull loop 便宜。
- Task spec 存在專案狀態（選項 A 的優點）讓 `agent_status` 不依賴 in-process 狀態；event（選項 B 的優點）讓呼叫方不用輪詢。兩者不互斥：task spec 寫入專案作為 ground truth，event 是通知加速器。

### Implementation Contract

**行為**：

1. `module_describe` 傳回 Module Definition 的型別化端口清單，包含每個端口的名稱、kind（`media|clip_group|param`）、型別約束（`MediaKind`、`ClipKind[]`、`ParamType`）和版本號。
2. `module_compose` 以現有 clip group（`clip_ids[]`）和一個 module name 建立 Module Definition，並回傳 `defId` 和版本 `1`。
3. `module_instantiate` 以 `defId` + 端口填充（`port_fills`）建立 Module Instance，插入指定的 timeline；回傳 instance id 和 `revision`。
4. `module_param_set` 修改 instance 的端口覆寫，以 `task_id`（等冪 ID）防重送。
5. `module_commit` 以 CAS `revision` 把 agent 完成的子任務結果原子寫入；版本不符則回 `{"error":"conflict","currentRevision":N}`，不改寫任何狀態。
6. `module_detach` 把 instance 展開為普通 clip，刪除 instance record，保留 clip 值。
7. `agent_dispatch` 建立 `TaskSpec`（包含 `task_id`、`scope`、`resources`、`deadline_ms`）並以 Event 通知；`agent_cancel` 設定取消旗標，子任務在下次 poll 或提交時檢查。
8. 展開（compile）在 `flatten_timeline_in` 前呼叫 `module_compile::compile_instances(project)`，結果是帶普通 clip 的 `Project`，不寫回原始 Project，只用於本次 flatten。

**資料形狀**（新增到 `concat-project/src/module.rs`，不在 `model.rs` 加 variant）：

```
ModuleDefinition {
  id: String,              // minted, stable
  version: u32,            // immutable per definition content
  name: String,
  ports: Vec<TypedPort>,
  clips: Vec<Clip>,        // the definition's clip template
  font_slots: Vec<FontSlot>,
  media_slots: Vec<MediaSlot>,
}

TypedPort {
  name: String,
  kind: PortKind,          // Media | ClipGroup | Param
  constraint: PortConstraint,
}

ModuleInstance {
  id: String,
  def_id: String,
  def_version: u32,        // version at instantiation
  port_overrides: BTreeMap<String, PortValue>,
  timeline_start: f64,     // timelineTime
  lane_index: u32,
  task_id: Option<String>, // set when created by agent_dispatch
}

TaskSpec {
  task_id: String,         // idempotency key
  scope: TaskScope,        // which module instances / clip ids this task may edit
  resource_budget: ResourceBudget,  // max_clips, max_media_bytes
  deadline_ms: u64,
  status: TaskStatus,      // pending | running | done | cancelled | failed
  result_revision: Option<u64>,
}
```

**失敗模式**：

- Module Definition 引用不存在的 `mediaId` → `compile_instances` 回傳 `Err(UnresolvedRef)` → `flatten_timeline_in` 以跳過（與 media missing 一致）。
- `module_commit` 版本衝突 → `{"error":"conflict","currentRevision":N}`，不寫任何狀態。
- `agent_dispatch` scope 外 `module_param_set` → 拒絕 `{"error":"out_of_scope"}`。
- 循環 composition（Module A 引用 Module B 引用 Module A）→ `compile_instances` 以深度限制 16 偵測並報 `CycleDetected`。
- 資源預算超限（`max_clips` or `max_media_bytes`）→ `agent_dispatch` 子任務寫回時被拒。

**接受標準**：

- 有一個 round-trip 測試：`module_compose` → `module_instantiate` → `compile_instances` → `flatten_timeline_in` 產生和直接用 clip 相同的 `ExportClip` 列表。
- 有一個衝突測試：兩個 agent 各持舊 `revision`，第二個的 `module_commit` 被拒。
- MCP tool list 保持在 150,000 bytes 以下（BOUNDARIES §mcp-tool-surface）。

### Risks / Trade-offs

| 風險 | 緩解 |
|---|---|
| Module 展開增加 `flatten_timeline_in` 的呼叫成本 | compile_instances 只在有 module instance 時觸發；otherwise 是 O(1) pass-through |
| `revision` 曝光後被外部 agent 誤用為 liveness check | spec 明確說明 `revision` 只是寫入計數，不代表「可以執行」（同 `jevConfidence` 的規則，BOUNDARIES a6） |
| 大型 Module Definition 讓 snapshot 體積膨脹 | Arc clone 仍是 pointer 複製；測試加 snapshot size budget（< 10 MB for 1000-clip project） |
| `task_id` 等冪保護有時間窗口（crash between dispatch and write） | task_id 存在專案狀態，重啟後可查；log 記錄 task lifecycle |
| MCP tool budget 被新工具耗盡 | module 相關工具估算：4 × ~2KB = ~8KB；mcp-tool-surface 預算仍有 ~16KB 餘量（131,383 / 150,000 為上次測量值） |

### Open Questions

- `module_compose` 是否應允許跨 timeline 的 clip 組合？（建議 v1 只允許同一 timeline，不解決跨 timeline 語意）
- `TaskSpec.scope` 的粒度：clip id 列表 vs. lane 範圍 vs. time range？（建議 v1 以 `instance_ids[]` 表示，呼叫者不能寫入 scope 外的任何 instance）
- Module Definition 是否允許 font slot（`concat-text` 的 `TitleStyle.font_family` 目前是字串，非 slot 概念）？（ASSUMPTION：v1 只允許 media slot，font 以 TitleStyle 參數的 `Param` port 覆寫，不另立 font slot 型別）

### Migration Plan

Module-related fields 加在 Project 的新欄位 `modules: Option<Vec<ModuleDefinition>>`（`serde(default, skip_serializing_if = "Vec::is_empty")`），舊版 Concat 讀到時忽略（FACT：既有 model.rs 大量使用 `#[serde(default)]`）。
Module Instance 在 clip 層以 `module_instance: Option<ModuleInstanceRef>` 加入（同樣 `skip_serializing_if = "Option::is_none"`），舊版 build 讀 clip 時忽略此欄位，clip 的 `start`/`duration` 等欄位不受影響，只是渲染時不知道這是 module 的 instance。
文件版本維持現有版本號（2），不需要升版。若未來 Module Instance 的欄位語意改變才需要升版，到時由 design 決定。

---

## 三、因果鏈（Causal Chains）

以下每條鏈以 `FACT` / `ASSUMPTION` / `PROPOSED` 標示，並給出可以反駁該主張的探針。

---

**Chain 1：巢狀組合的缺失如何阻止 agent 重用**

- **FACT**：`ClipKind` 沒有 `Module` variant（`model.rs:62-100`）。每次 agent 要重用一組 clip，必須重新發送完整的 `Command::Batch`。
- **FACT**：`template_instantiate` 只支援媒體插槽替換（`FillSlot`），展開後 clip 的 module 邊界消失（`templates.rs:274-365`）。
- **PROPOSED**：引入 `ModuleInstance` reference 欄位（clip 層），讓 agent 可以在不重新描述 clip 內容的情況下標記「這個 clip 屬於哪個 module instance」。
- **Observable consequence**：`module_describe` 傳回的 port 列表讓一個從未見過這個專案的 agent 知道可以設定哪些參數，不需要掃描完整的 clip 列表。
- **Refutation probe**：若 `module_describe` 回傳的 port 列表與實際 clip 欄位不一致（drift），則 chain 1 失敗。測試：round-trip compose → describe → 比對 port 名稱與 `ClipKey.property` 名稱。

---

**Chain 2：無 CAS 保護的並行寫入會靜默損毀**

- **FACT**：`concat-api/src/lib.rs::Api` 是 not thread-safe by design，依賴呼叫方序列化（lib.rs:L33-35 doc comment："not thread-safe by design: a transport that serves several callers owns the one Api and serialises through it"）。
- **FACT**：`EditorView` 目前不曝光 `revision`（`session.rs`，`revision` 是私有欄位）。
- **ASSUMPTION**：多 agent 情境下，兩個 agent 各自在本地做完工作後先後送出 `module_commit`，第二個會在不知情的情況下覆蓋第一個的修改。
- **PROPOSED**：`EditorView` 新增 `pub revision: u64`，`module_commit` 要求提供 `expected_revision`；版本不符則拒絕。
- **Observable consequence**：concurrent test（兩個 `Editor::staged(project)` 分別 apply 後各送 commit）：第二個 commit 被拒，`currentRevision` 值與第一個 commit 後的 `revision` 一致。
- **Refutation probe**：若 `revision` 在非 module 的 edit（例如 `setClipOpacity`）後也遞增，且 `module_commit` 在這種情況下被錯誤拒絕，則需要重新評估版本粒度。

---

**Chain 3：展開位置影響 render 路徑的可驗證性**

- **FACT**：`flatten_timeline_in` 以 `Project` 為輸入，Text/Shape/ChapterOverlay 在此被過濾（`flatten.rs:52-59`）；展開結果是 `Vec<ExportClip>`，之後進入 `resolve` 做 Rational 量化。
- **PROPOSED**：`module_compile::compile_instances(project) -> Project` 在 `flatten_timeline_in` 前調用，結果只用於本次 flatten，不寫回 `Editor`。
- **Observable consequence**：一個含 Module Instance 的 Project，經過 compile → flatten 後產生和不用 module 直接寫 clip 完全相同的 `ExportClip` 列表（bitwise 相同，測試可以 assert）。
- **Refutation probe**：若 `compile_instances` 在某些 clip 設定（例如有 speed curve 的 clip）下產生不同的 `start`/`duration` 值，則展開邏輯不正確。

---

**Chain 4：等冪 task_id 防重送的前提**

- **ASSUMPTION**：agent 在網路異常後重送 `module_param_set`，沒有等冪保護時會重複套用同一個參數。
- **PROPOSED**：`module_param_set` 接受可選的 `task_id: String`；相同 `task_id` 的請求若已處理（result 在 `TaskSpec` 內），回傳第一次的結果而不重複 apply。
- **Observable consequence**：送兩次相同 `task_id` 的 `module_param_set`，第二次回傳第一次的 outcome，`revision` 不再遞增。
- **Refutation probe**：若 `task_id` 只存在 in-process 記憶體（crash 後遺失），則保護失效。方案：task spec 存入 Project 文件，重啟後可查（見 `TaskSpec` 的資料形狀）。

---

**Chain 5：typography 與 motion 共用組合基礎的可行性**

- **FACT**：`TitleStyle` 在 `concat-text/src/lib.rs:61-120` 有完整的可序列化欄位（`font_family`、`font_size`、`color` 等）。
- **FACT**：`concat-project/src/speed.rs` 的 `SpeedPreset` 是靜態常數，`curve_of` 把 `SpeedPoint[]` 轉成 `SpeedCurve`。
- **FACT**：`ClipKey`（`keyframes` spec）允許 opacity、scale、offset、mask* 等 13 個屬性被 key。
- **PROPOSED**：Module Definition 的 `TypedPort` 允許 `PortKind::Param` 綁定到任意 `ClipKey` 屬性名或 `TitleStyle` 欄位名；`compile_instances` 在展開時把 port override 值寫入對應 clip 欄位。
- **Observable consequence**：一個 typography module（`port: font_size=0.08, color="#fff"`）被 `module_param_set` 修改後，compile 展開的 clip 的 `text.font_size` 等於新值。
- **Refutation probe**：若 `TitleStyle` 欄位名和 `ClipKey.KeyProperty` 名稱空間衝突（例如都有 `opacity`），則需要命名空間前綴。需要在 spec 中明確定義 `Param` port 的命名空間規則。

---

**Chain 6：Module 展開不改 render golden 的可驗證性**

- **FACT**：`concat-export` 的 golden test 有 7 個場景（`golden/sync-20261105`），是 bitwise 比較基準。
- **PROPOSED**：`compile_instances` 對不含任何 Module Instance 的 Project 是 no-op（early return）。
- **Observable consequence**：所有現有 golden 在加入 Module 前置步驟後仍 bitwise 通過，因為 no-op path 不觸碰 clip 列表。
- **Refutation probe**：若 `compile_instances` 的 no-op path 有任何副作用（例如 Arc clone 導致 mutable borrow），則 golden 失敗。

---

## 四、英文規格要求與場景（Delta-spec 形狀，Proposed Capability IDs）

### Proposed Capability: `module-graph`

#### Requirement: Module Definition stores typed ports and versioned clip templates

The system SHALL store Module Definitions in the Project document as `modules: Vec<ModuleDefinition>` (omitted when empty). Each definition SHALL carry an immutable `id` (minted, stable), a monotonically increasing `version` (u32, starts at 1 and incremented on each `module_redefine` call), a `name` string, a list of `TypedPort` entries, a list of `Clip` templates, and optional `MediaSlot` entries. The document version SHALL remain at 2; old builds SHALL ignore the new field.

#### Scenario: Old build opens a module-enriched project

- **WHEN** a Concat build predating this capability reads a project document containing `modules`
- **THEN** `modules` is ignored, every clip in the timeline is read as a normal clip, and no data is lost beyond the module structure

#### Scenario: Module Definition round-trip

- **WHEN** a Module Definition is saved to the project document and the document is re-read
- **THEN** every port name, kind, constraint, version, and clip template is recovered without mutation

---

#### Requirement: Module Instance references a definition and carries port overrides

The system SHALL allow each `Clip` to carry an optional `module_instance: ModuleInstanceRef` field (omitted when absent). `ModuleInstanceRef` SHALL contain `def_id`, `def_version` (the definition's version at instantiation time), `instance_id` (minted), and `port_overrides: BTreeMap<String, PortValue>`. Two clips with the same `instance_id` belong to the same module instance. A clip missing the referenced `def_id` SHALL be rendered as if no module membership exists; a warning SHALL be logged.

#### Scenario: Detach converts instance to plain clips

- **WHEN** `module_detach` is called with a valid `instance_id`
- **THEN** every clip in that instance has its `module_instance` field removed, the clips' concrete values are unchanged, and the Module Definition is not removed

#### Scenario: Version mismatch is detectable

- **WHEN** a Module Instance's `def_version` differs from its Definition's current `version`
- **THEN** `module_describe` returns `{"stale": true, "instanceVersion": N, "currentVersion": M}` for that instance

---

#### Requirement: Compile expands Module Instances before flatten

The system SHALL provide `module_compile::compile_instances(project: &Project) -> Project` that returns a structurally equivalent Project where every Module Instance is replaced by its expanded clips with port override values applied. The result SHALL NOT be written back to the Editor. For a Project with no Module Instances, the function SHALL return a clone of the project unchanged (identity path). Cycles (Module A contains a clip whose `module_instance` points to Module B which contains a clip pointing back to A) SHALL be detected by depth limit 16 and produce `Err(CycleDetected)`, causing `flatten_timeline_in` to skip the offending instance.

#### Scenario: Compile produces the same ExportClips as direct clip authoring

- **GIVEN** a Module Definition containing a Video clip at `start=0, duration=5.0, scale=1.2`
- **WHEN** a Module Instance of that definition is compiled
- **THEN** `flatten_timeline_in` on the compiled project yields a `Vec<ExportClip>` bitwise equal to what `flatten_timeline_in` would yield if the clip had been added directly with `start=0, duration=5.0, scale=1.2`

---

### Proposed Capability: `module-mcp-surface`

#### Requirement: module_describe returns port schema for a definition

The system SHALL offer the read-only MCP tool `module_describe` taking `def_id`. It SHALL return the definition's `name`, `version`, and an array of ports each with `name`, `kind` (`media|clip_group|param`), and `constraint` (e.g. `{"mediaKind": "video"}` or `{"paramType": "f64", "min": 0.0, "max": 1.0}`). Unknown `def_id` SHALL return an error with code `not_found`.

#### Scenario: Agent discovers module parameters without reading clips

- **WHEN** an agent calls `module_describe` with a valid `def_id`
- **THEN** the returned port list lets the agent call `module_param_set` without inspecting the project's clip list

---

#### Requirement: module_compose creates a definition from a clip group

The system SHALL offer `module_compose` taking `path`, `clip_ids[]`, and `name`. It SHALL create a Module Definition (version 1) from the named clips, infer ports for keyable properties found in those clips, and return `def_id` and `revision`. The clips SHALL remain in the project unchanged; the definition is an additional record. If any `clip_id` is not found in the project, the call SHALL fail with `not_found` before creating anything.

#### Scenario: Partial clip_ids fails atomically

- **GIVEN** a project with clips `c1`, `c2`, `c3`
- **WHEN** `module_compose` is called with `clip_ids: ["c1", "cx"]` where `cx` does not exist
- **THEN** the call fails, no Module Definition is created, `c1` is unchanged

---

#### Requirement: module_param_set applies port overrides idempotently

The system SHALL offer `module_param_set` taking `path`, `instance_id`, `port_name`, `value`, and optional `task_id`. When `task_id` is provided and that task id has already been applied, the system SHALL return the original outcome without re-applying. When the port does not exist in the definition, the call SHALL fail with code `invalid`. The override SHALL be recorded in `ModuleInstanceRef.port_overrides` and SHALL take effect on the next `compile_instances` call.

#### Scenario: Duplicate task_id is idempotent

- **GIVEN** `module_param_set` with `task_id="t1"` has been applied, returning `revision=5`
- **WHEN** the same call is re-sent with `task_id="t1"`
- **THEN** the response is the same `revision=5` and the project's revision does not advance

#### Scenario: Unknown port is rejected

- **WHEN** `module_param_set` is called with `port_name="nonexistent"`
- **THEN** the call fails with code `invalid` and nothing in the project changes

---

### Proposed Capability: `agent-execution`

#### Requirement: agent_dispatch creates a bounded task with explicit scope

The system SHALL offer `agent_dispatch` taking `path`, `task_id` (idempotency key), `scope` (an array of `instance_ids` or `clip_ids` the task may edit), and `resource_budget` (`max_clips: u32`, `max_media_bytes: u64`). It SHALL create a `TaskSpec` in the project, return the `task_id` and current `revision`, and emit an event `task.dispatched`. A re-sent `task_id` SHALL return the existing TaskSpec without creating a duplicate.

#### Scenario: Out-of-scope write is rejected

- **GIVEN** a task with scope `["inst1"]` has been dispatched
- **WHEN** a subtask agent calls `module_param_set` targeting `instance_id="inst2"` with the task's `task_id`
- **THEN** the call is rejected with code `out_of_scope` and no parameter changes

---

#### Requirement: module_commit applies a completed subtask result atomically

The system SHALL offer `module_commit` taking `path`, `task_id`, `expected_revision`, and the set of edits (as a `Command::Batch`). If the project's current `revision` does not equal `expected_revision`, the system SHALL refuse with `{"error":"conflict","currentRevision":N}` and apply no edits. If the `task_id` scope is exceeded by the batch, the system SHALL refuse with `out_of_scope`. On success, it SHALL apply the batch, advance `revision`, record `result_revision` in the TaskSpec, and emit `task.done`.

#### Scenario: Conflict on stale revision

- **GIVEN** project is at revision 7; task A was dispatched at revision 7
- **WHEN** an unrelated edit advances revision to 8; task A calls `module_commit` with `expected_revision=7`
- **THEN** commit is refused, `{"error":"conflict","currentRevision":8}` is returned, task A's edits are not applied

#### Scenario: Successful commit advances revision

- **GIVEN** project is at revision 7; `module_commit` is called with `expected_revision=7` and a valid batch
- **WHEN** the batch is conflict-free and within scope
- **THEN** project revision becomes 8, TaskSpec records `result_revision=8`, event `task.done` is emitted

---

#### Requirement: agent_cancel sets the cancellation flag for a task

The system SHALL offer `agent_cancel` taking `path` and `task_id`. It SHALL set `TaskStatus::Cancelled` on the named TaskSpec. A subtask agent holding a cancelled `task_id` that subsequently calls `module_commit` SHALL receive `{"error":"cancelled"}` regardless of revision. Already-done tasks SHALL be unaffected by `agent_cancel`.

#### Scenario: Cancelled task commit is refused

- **GIVEN** task T is dispatched then cancelled via `agent_cancel`
- **WHEN** the subtask agent calls `module_commit` with task T's `task_id`
- **THEN** commit is refused with `{"error":"cancelled"}` and no edits are applied

---

## 五、Change-Family 路線圖與初始垂直切片

### Change 家族（波次建議，均為尚未登記的候選）

| # | Change | Wave | Owns | Prerequisite |
|---|---|---|---|---|
| A | **module-graph-foundation** | 新 W | module-graph | BOUNDARIES b 表新增；無前置 |
| B | **module-compile-integration** | 新 W+1 | module-compile | A archive |
| C | **module-mcp-tools** | 新 W+1 | module-mcp-surface | A archive；mcp-tool-budget 已 archive（FACT：已 archive 2026-11-06） |
| D | **agent-execution-protocol** | 新 W+2 | agent-execution | A, B, C archive |
| E | **module-template-bridge** | 新 W+3 | templates（ADDED 只限新路徑） | A, B archive；templates 當前 owner 完成後 |

**歸檔順序約束**（依 BOUNDARIES b 表規則 1）：每個 capability 恰好一個進行中 change；上述 change 的 Owns 兩兩不相交（module-graph / module-compile / module-mcp-surface / agent-execution 為新 capability，templates 只新增不改既有）。

---

### 初始垂直切片（<= 15 tasks，change A + B + C 的 v1 核心）

以下為提案任務描述（非 Spectra 已授權任務，不使用 checkbox 格式追蹤）：

**Group 1：Module Definition 資料模型（Change A）**

1.1 在 `concat-project/src/module.rs` 實作 `ModuleDefinition`、`TypedPort`、`ModuleInstance`、`ModuleInstanceRef`、`PortValue`、`TaskSpec`、`TaskStatus` 的 serde 資料型別；驗證：unit test 對每個型別做 JSON round-trip，assert 欄位一致。

1.2 在 `concat-project/src/model.rs` 的 `Clip` struct 新增 `module_instance: Option<ModuleInstanceRef>` 欄位（`#[serde(default, skip_serializing_if = "Option::is_none")]`）和 `Project` struct 新增 `modules: Vec<ModuleDefinition>`；驗證：既有 unit test（`cargo test -p concat-project`）全數通過，無 regression；舊格式文件不含 `modules` 欄位時仍能讀取。

1.3 在 `concat-project/src/commands/` 新增 `ModuleCompose`、`ModuleInstantiate`、`ModuleParamSet`、`ModuleDetach` 四個 `Command` variant（遵循 BOUNDARIES e5，只新增 variant）；驗證：`edit_schema` 能查到各 op 的 schema，`edit_apply` 的 index 更新後 tool list 仍在 150,000 bytes 預算內（量測並記錄）。

1.4 實作 `compile_instances(project: &Project) -> Project`：對無 Module Instance 的 project 是 no-op clone，對有 instance 的 project 展開 clip 並套用 `port_overrides`；驗證：round-trip test（compose → instantiate → compile → flatten 與直接 clip 比對，assert `ExportClip` vec 長度和 `start`/`duration`/`scale` 相等）；cycle detection test（深度 > 16 的遞迴引用回傳 `CycleDetected`）。

**Group 2：Session Revision 曝光（Change A）**

2.1 在 `concat-host/src/session.rs::EditorView` 新增 `pub revision: u64` 欄位，從私有 `revision` 填入；驗證：`EditorView` JSON 序列化包含 `revision` 欄位，既有的 `can_undo` / `can_redo` / `project` 欄位不受影響（snapshot 測試）。

2.2 在 `concat-host/src/session.rs::Session` 新增 `pub saved_revision() -> u64` method（返回 `saved` 欄位，名稱避免與 DD-8 的 `saved` 混淆）；驗證：存檔後 `saved_revision()` 等於當前 `revision`。

**Group 3：Compile 整合至 flatten（Change B）**

3.1 在 `concat-export/src/flatten.rs::flatten_timeline_in` 的進入點加 `compile_instances` 前置步驟（僅當 `project.modules.is_empty() == false` 時調用）；驗證：7 個現有 golden 場景 bitwise 通過（`cargo test -p concat-export --test golden`）。

3.2 為 `module_compile` 路徑加 failure propagation：`compile_instances` 回傳 `Result`；`CycleDetected` 以 log 警告記錄後跳過該 instance，繼續展開其他 instance；驗證：unit test 以含循環的 project 呼叫 `flatten_timeline_in`，結果為部分展開（非 panic，非完全空）。

**Group 4：MCP 工具（Change C）**

4.1 在 `concat-mcp/src/tools/module_tools.rs`（新檔，遵循 e5 只新增）實作 `module_describe` MCP 工具；驗證：在含 1 個 Definition 的 project 上呼叫，回傳的 port 名稱和型別與 `ModuleDefinition.ports` 一致；在 `def_id` 不存在時回傳 `not_found`。

4.2 實作 `module_compose` MCP 工具；驗證：以有效 `clip_ids` 呼叫後，`project.modules` 新增 1 個 Definition，version 為 1；以含不存在 clip_id 呼叫後，project 無任何改動。

4.3 實作 `module_instantiate` MCP 工具；驗證：呼叫後 timeline 上指定的 clip group 有 `module_instance` 欄位，`def_version` 等於 Definition 的當前 version，回傳 `instance_id` 和 `revision`。

4.4 實作 `module_param_set` MCP 工具，含 `task_id` 等冪保護；驗證：以相同 `task_id` 送兩次，`revision` 只遞增一次；以不存在的 `port_name` 呼叫回 `invalid`。

4.5 實作 `module_detach` MCP 工具；驗證：呼叫後 instance 的所有 clip 的 `module_instance` 欄位為 `None`，clip 的 `start`/`duration`/`opacity` 等值不變。

4.6 在 `concat-mcp/src/tools.rs` 的 `tools/list` handler 新增 module 工具（只新增，遵循 e5）；驗證：tool list 總長 < 150,000 bytes（量測並記錄新數值）。

**Group 5：Agent Execution（Change D，依賴 Group 1-4）**

5.1 在 `concat-api/src/module.rs` 新增 `agent_dispatch`、`module_commit`、`agent_cancel` 的 message 型別；驗證：JSON schema 包含 `task_id`、`scope`、`resource_budget`、`expected_revision` 欄位。

5.2 實作 `module_commit` 的 CAS 邏輯：比對 `expected_revision` 和 session 的 `revision`，不符則回 conflict；驗證：concurrent test（兩個 `Editor::staged(project)` 各自 apply 後嘗試 commit，只有一個成功）。

---

### 依賴圖

```
1.1 → 1.2 → 1.3
1.1 → 1.4
1.2 → 2.1 → 2.2
1.4 → 3.1 → 3.2
1.3 → 4.1 → 4.2 → 4.3 → 4.4 → 4.5 → 4.6
4.4 → 5.1 → 5.2
2.2 → 5.2
```

---

## 六、覆蓋度、取捨、風險與核可門

### User Requirements Coverage

| 使用者需求 | 覆蓋方式 |
|---|---|
| Agent 發現 primitive 能力、組合複合模組 | `module_describe` + `module_compose` |
| 複合模組作為進一步組合的輸入 | `ModuleInstanceRef` 允許 Module 包含另一個 Module instance 的 clip（compile 時遞迴展開） |
| Motion recipes / typography / template 是系統輸出而非固定清單 | compile path 適用所有 ClipKind（Video、Text、Layer 等），typography 以 `PortKind::Param` 綁定 TitleStyle 欄位 |
| 保留可編輯模組結構，非只 flatten | Module Instance 欄位在文件存活，只在 flatten 前才展開 |
| MCP 是一等組合表面 | module 相關工具直接在 MCP 新增 |
| 選用多 agent 協作，非強制 | `agent_dispatch` 是選用工具；不用時系統退回單 agent 完整能力 |
| 真實並行執行降低完成時間 | `agent_dispatch` + `module_commit` 讓多個 agent 同時計算不同 scope 的部分，各自 commit；**注意**：CAS 衝突率與並行收益需要量測（見下方量測協議） |
| 原子版本檢查提交 | `module_commit` 的 CAS 邏輯 |
| 操作等冪 / 防重送 | `task_id` 在 `module_param_set` 和 `agent_dispatch` |
| 取消語意 | `agent_cancel` |
| 資源預算宣告 | `TaskSpec.resource_budget` |

### 被拒取捨

| 取捨 | 原因 |
|---|---|
| Module Definition 存外部目錄 | 與 ProjectLock 語意互動複雜；Arc snapshot undo 無法自動保護 |
| 在 resolve.rs 展開（而非 flatten 前） | resolve 與 Rational 量化耦合，故障範圍大，測試困難 |
| 為多 agent 嵌入 Jev confidence | Jev 整合屬 jev-band-rules / jev-settings，不在本 change 範圍 |
| `module_revision` 獨立計數 | 增加複雜度，非 module edit 仍可讓 module reference 失效 |
| 強制 LLM orchestrator | 使用者的 orchestrator/provider 決策未決，不能假設 |

### 風險

| 風險 | 嚴重度 | 緩解 |
|---|---|---|
| compile_instances no-op 路徑有 Arc clone 副作用 | 中 | 在 no-op 路徑直接 return 傳入 ref 的 `Cow<Project>`，不 clone |
| MCP tool budget 被耗盡 | 高 | 新增前量測（4.6 任務必須先量測）；若超限則減少 description 長度 |
| `revision` 曝光後 agent 誤解語意 | 低 | spec 明確：revision 只是寫入計數，無 liveness 意涵 |
| 循環 compose 造成 compile 無限遞迴 | 高 | 深度限制 16，測試覆蓋 |
| `TaskSpec` 存入 Project 讓文件膨脹 | 中 | TaskSpec 在 `module_commit` 後以 `gc_completed_tasks()` 移除（保留最近 N 筆） |

### 核可門（Approval Gates）

以下事項需要在提案正式登記前取得授權，本文件不主張任何已授權狀態：

1. **BOUNDARIES b 表新增**：`module-graph`、`module-mcp-surface`、`module-compile`、`agent-execution`、`templates`（ADDED 範圍）的 owner 登記。
2. **BOUNDARIES c 表新增**：References 欄對應各 capability 的引用關係。
3. **BOUNDARIES a 節詞彙更新**：`ModuleDefinition`、`ModuleInstance`、`TypedPort`、`PortKind`、`TaskSpec`、`task_id` 需要在 a 節登記標準名稱（本文已使用，但需正式化）。
4. **g1 上游同步豁免**：若本 change 與當前豁免清單（2026-11-15 授權的九項）不重疊，需新申請豁免或在同步後 propose。
5. **quantity（tool budget）核可**：4.6 任務完成後量測，若超出 150,000 bytes 需 user 決定是否縮減說明或拆分工具。

### 並行加速量測協議（無發明數字）

**比較基準**：單一 agent 序列完成 N 個 module_param_set + N 個 module_commit（串行）vs. K 個 agent 各自負責 N/K 個 instance 並行完成的 wall-clock 時間。

**量測變數**：N（module instance 數）、K（agent 數）、CAS 衝突率（`conflict` 回應次數 / commit 嘗試次數）。

**成功標準**：K=2 時，wall-clock 時間 < 串行時間 × 0.6（即 40% 以上加速）**且** CAS 衝突率 < 5%。若衝突率 > 5%，應縮小 scope 粒度（每個 agent 負責更少的 instance）。

**排除干擾**：量測僅計算 `module_param_set` + `module_commit` 的 elapsed time，不計 agent 自身的 LLM inference 時間（後者由呼叫方控制，不在本 change 範圍）。

---

### Critical Files for Implementation

- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-project/src/model.rs` - Clip / Project struct 在此新增 `module_instance` / `modules` 欄位，是所有 undo snapshot 和 serde round-trip 的根
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-export/src/flatten.rs` - `flatten_timeline_in` 是唯一需要插入 `compile_instances` 前置步驟的位置，直接決定 render 正確性與 golden test
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-host/src/session.rs` - `EditorView` / `revision` 在此曝光，是 CAS commit 機制的版本來源
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/concat-mcp/src/backend.rs` - MCP 工具路由點，新 module 工具須在此接入，同時須確認 `mcp-tool-surface` budget 約束
- `/Users/slc_javi/My Projects/app_develop/repo-study/Concat/docs/spectra/BOUNDARIES.md` - 所有 Owns / References / Glossary 請求的核可源頭，本計畫的任何登記都必須先修改此檔（需 user 核可）
