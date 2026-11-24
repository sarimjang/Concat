# Agent-operable modular creation and optional parallel execution

**狀態：整合候選／治理阻擋中，尚未註冊為 Spectra change，未授權實作。**
Issue: concat-y84。需求來源為同目錄上層 brief 與使用者修訂後的評估。這是 change family 的總提案；不得把整個 family 當成一個可 apply 的任務清單。

## Why

使用者要的是讓 agent 能創造、組合、封裝與再次修改模組的創作系統。動態配方、字卡與創意模板是系統的產物，不是寫死的效果選單。現有片段、shape-mask、曲線、文字、效果與型別化編輯可重用，但還需要共同的組合語意與持續可編輯的來源結構。

多 agent 是可選的執行加速模式，不是多人共同編輯。多個 worker 可平行分析與產生 artifact；文件提交仍需要一個受權、版本一致的入口。彩色游標只呈現真實活動，不代替並行或成功提交的證據。

## What Changes

- 新增 canonical typed module definitions／instances；primitive 與 compound 可使用相容的 typed ports 再組合。
- definition 版本固定、依賴 closure 可攜；instance bindings／overrides／明示更新／editable detach 均有契約。
- 內容、layout、style、motion 與資產分離；字卡與動態共用組合核心，不建立兩套不相通的引擎。
- canonical graph → validated IR → 等價 lowering／隔離合成 → 共用 preview/export evaluation。缺少能力明確拒絕，不靜默跳過或烘焙。
- MCP 支援 discovery、按需 schema、author、validate、preview、publish、instantiate、update、detach；GUI 參數編輯寫回相同 canonical state。
- 重用現有 window transport／UI dispatch，補齊 GUI-owned Session 的 atomic revision+scope commit、回覆、operation receipt 與 session-bound 去重。
- 可選多 agent 協定：caller-bound delegation、任務依賴、外部 executor adapter、取消／失聯、資源 admission、真實活動與加速量測。
- 含 module 結構的專案使用下一個文件版本；重用目前 doc.rs 的 future-version refusal。沒有 module 的既有專案不自動轉換。

## Capabilities

### New Capabilities（名稱／owner 均待核准）

| ID | 責任 |
|---|---|
| `document-authority` | GUI/headless authority、公開 epoch/revision、scope、原子提交、去重與受限撤銷 |
| `creation-modules` | typed graph、定義／實例、不可變版本、依賴與資產、覆寫／更新／detach |
| `composition-evaluation` | IR、等價 lowering、隔離合成、取樣 profile、字體／素材解析及快取／資源限制 |
| `module-authoring` | MCP discovery/schema/drafts/preview、GUI source-map 編輯與生命周期操作 |
| `creation-typography` | shaping-safe units、內容／排版／風格／動作的組合擴充 |
| `agent-execution` | 可選 executor/task DAG/grants/resource admission、結果／presence 與實際並行量測 |

### Modified Capabilities（有限範圍申請，不直接寫既有 delta）

- `templates`：在允許含 modules 的專案使用 legacy bundle 路徑前，核准保存／解析 pinned definition closure 與資產的有限擴充；不重新定義舊 FillSlot。
- `project-ownership`：保留 project.open/ProjectLock 的單一 owner；若新增 attach/submit 與現有 requirement 的字面範圍衝突，先核准限定的新增 authority 入口，不刪鎖。
- `preview-rendering`、`export-pipeline`：只在新增 module instance 的讀取／診斷／精確渲染確實需要改既有 requirement 時，申請有限後繼 owner；不能用新 capability 規避舊契約。

## Owns（提案申請）

上列新能力依 governance-request.md 的 change-family 逐階段分配，每個 capability 同時只有一個 owner。本文不取得任何 owner 權限。

## References（提案申請）

`project-ownership`、`templates`、`mcp-tool-surface`、`preview-rendering`、`export-pipeline`、`clip-timing`、`time-mapping`、`keyframes`、`clip-mask`、`effect-layers`。聲音與 cutout 擴充時才追加 `sound-layers`／`vision-analysis` reference；凍結範圍不因本稿解除。

## Non-goals

- 多人共同編輯、離線多人合併、CRDT；這些不是使用者需求。
- 固定 66 套風格、參考影片像素級復刻、完整視覺 node editor。
- 任意 JS／下載 shader／外部程序執行；primitive 由可信的本機實作註冊。
- 內建特定 LLM provider、自動上傳素材、模型下載或新的費用授權。
- 偷改 timelineTime/sourceTime/clipFraction、既有 key tolerance、Jev/settings/bands。
- 第一批的光流、shutter-time blur、一般 3D、無界遞迴或自動細粒度 merge。
- 復活 animationIn/Out/Combo/Loop 等退休欄位。

## Impact

候選實作位置：
- src/crates/concat-project/src/doc.rs、src/crates/concat-project/src/model.rs、src/crates/concat-project/src/editor.rs 及新增 modules 子模組。
- src/crates/concat-host/src/session.rs、src/crates/concat-host/src/templates.rs 及新增 authority/module registry/compile adapter。
- src/crates/concat/src/host.rs、src/crates/concat/src/studio.rs 與其文件派送子模組，以及一般 inspector／presence 表示。
- src/crates/concat-export/src/flatten.rs、src/crates/concat-export/src/resolve.rs 與 src/crates/concat-render/src/plan.rs。
- src/crates/concat-text/src/lib.rs 的後續 shaping-unit 擴充。
- src/crates/concat-api/src/message.rs、src/crates/concat-mcp/src/tools.rs、src/crates/concat-project/src/commands/mod.rs 等熱點只追加，不重排既有項目。

## 因果與驗收入口

見 causal-chains.md：每項設計要有可反駁的驗證，不以「模組化就更靈活」「更多 agent 就更快」作結論。主要 gate 是未預製組合、重開後可編輯、正確隔離合成、原子拒絕 stale/scope escape、真實 worker overlap，以及等品質端到端 serial/parallel 比較。

## Readiness

三份候選已由主審比較並整合；fresh reviewer首輪C1/C2與W1–W7、第二輪R2-W1/W2均已修訂並在文件契約層確認。最終candidate-only結論為可供使用者決策，不是implementation/apply-ready。正式註冊被以下事項阻擋：BOUNDARIES 新詞／owner／reference、此 family 的 upstream sync 或新豁免、含 module 文件版本與 compatibility baseline、executor／外部資料與費用授權。現有九項豁免不適用。未執行 Spectra analyze/validate，不能宣稱正式 ready。
