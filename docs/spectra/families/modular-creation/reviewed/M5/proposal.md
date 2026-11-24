## Why

獨立的模組創作工作可以同時進行，但多個活動標籤或游標不代表真的並行，更不代表權限與結果安全。本階段提供可選的真實執行服務：有界分派、獨立工作脈絡、私有草稿與明確對帳；單一agent仍可完成全部創作。

## What Changes

- 新增versioned Run／logical Task／Attempt／authority enrollment與固定DAG，執行狀態、結果接受與資源結算分開。
- Trusted broker控制模型與工具迴圈；worker不能寫文件、發布、啟動export或繼承owner上下文／credentials。
- 結果需經sharing、validation與另授權的host-publish/host-integrate gates，不放寬M0 global CAS或M1權限。
- 對失聯、重試、取消、restart及未知計費保留可查的identity/reservations，不假裝跨authority原子撤銷。
- GUI/MCP只顯示實際且經授權的活動；以等條件serial-DAG／parallel量測辨別是否真的有加速。

## Owns

- agent-execution

## References

- document-authority
- creation-modules
- composition-evaluation
- module-authoring
- project-ownership
- export-queue
- mcp-tool-surface

## Non-goals

多人共同編輯、mandatory recipes、任意CLI/executable agent、OS sandbox保證、未授權publication/provider/egress、直接worker文件寫入、全域Undo或跨store rollback、新renderer或固定speedup承諾。M4為可選registry能力，不是M5必需前置。

## Capabilities

### New Capabilities

- `agent-execution`: optional bounded workers、authenticated broker、DAG/result reconciliation、accounting與可信activity。

### Modified Capabilities

None；只消費前置authority/authoring/runtime契約，缺接口先回owner而非暗改。

## Impact

新增host execution registry/broker/adapter/journal（預計src/crates/concat-host/src/agent_execution.rs），追加src/crates/concat-api/src/message.rs與src/crates/concat-mcp/src/tools.rs的thin controls；接src/crates/concat-server/src/hub.rs的已授權dispatch/deferred/control、src/crates/concat-host/src/jobs.rs及session.rs的實際ownership/lifetime、GUI activity。既有Book與SingleFlight不是新ledger或provider終止證據。

僅規劃；apply需M0/M3及transitive owner archive/handoff、trust/egress另核可。實際AI效能驗收需後續明示provider/cost/data授權，不因本提案自動取得。
