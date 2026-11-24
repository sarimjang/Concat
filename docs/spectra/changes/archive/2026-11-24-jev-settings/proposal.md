## Why

桌面目前沒有 Jev 金鑰與有效政策的設定入口，搜尋與狀態各用自己的預設設定。依 D-11 提供預設關閉的共同控制，避免 UI 與視窗 API 對是否允許送出資料各說各話。

## What Changes

- 新增桌面 Jev 設定：單一開關、寫入式金鑰替換與清除、明確操作的連線檢查、固定模型與本月估計用量／可調預算。
- 桌面 UI 與視窗 API 共用有效政策與世代；政策或金鑰變更使兩者 client、排名與舊結果失效。
- 視窗狀態與搜尋停用原因新增 user_disabled；headless 沿用環境變數與既有政策。

## Owns

- jev-settings：新增桌面設定互動。
- jev-client：僅桌面有效政策、世代與金鑰失效。
- jev-mcp-tools：僅視窗有效狀態與 user_disabled。
- asset-search：僅桌面政策接線與快取／進行中結果失效。

## References

無額外 capability；範圍遵守 docs/spectra/BOUNDARIES.md 的 D-11 與各 Owns 限制。

## Non-goals

公開金鑰管理 RPC、已存明文讀回、headless 規則改動、模型切換、共用分流與門檻、proxy、真實 Jev 校準、jev-band-rules proposal；不修改問題、排名或目錄內容。

## Capabilities

### New Capabilities

- `jev-settings`: 安全的桌面設定與明確連線檢查。

### Modified Capabilities

- `jev-client`: 桌面政策世代與送出邊界。
- `jev-mcp-tools`: 視窗狀態反映有效桌面政策。
- `asset-search`: 桌面搜尋共同開關及結果失效。

## Impact

預計涉及 src/crates/concat-host/src/jev/、src/crates/concat-host/src/secrets.rs、src/crates/concat-api/src/jev.rs、src/crates/concat-api/src/search.rs、src/crates/concat/src/studio/shelf_search.rs、src/crates/concat/src/panes/settings.rs、src/crates/concat/ui/dialogs/settings.slint 與 src/crates/concat/locales/。新增 host 擁有的 AppDirs.config/jev-policy.json（僅 enabled、monthlyBudgetUsd），不使用或重構一般 Preferences::save／settings.json；Policy Save 與 Key Save／Clear 分別只寫各自檔案。沿用既有 transport 與私有秘密儲存，不加套件。GUI mutation 後需重新編輯查詢才允許送出，不自動重播舊查詢。公開狀態只增加授權的停用原因；不增加 MCP 工具。本次僅建立規劃文件，不實作；九項工作同步豁免適用，前置 archive 已完成。
