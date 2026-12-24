## Context

S4a 輸出 `PlanSet`（原序／成果先行）；S5a 提供版本身份；Q1 檢查輸出。本機 `Editor` 已有快照式 undo（editor.rs:50、:405、:417），命令包含 SplitClips（commands/mod.rs:651）與 RemoveClips（:731），時間映射由 `source_map::engine_clip` 負責。S4b 把三者接成可撤銷、可驗片、只輸出一版的流程。

## Goals / Non-Goals

**Goals:** 在隔離版套用一次計畫；失敗即丟棄；只輸出已核准且身份完整的一版；Q1 非通過即阻擋；保留 Before／Accepted／Failed。

**Non-Goals:** 不改 Q1 門檻、不重算檢查、不發布、不支援 GUI 即時提交、不新增 MCP／API、不改時間映射或專案格式。

## Decisions

1. **隔離版即快照**：開啟隔離專案後，以實際 ID 與 `engine_clip` 編譯命令；一次套用形成一個 undo 步驟。撤銷就是回到建立前快照，原版不變。失敗時丟棄隔離版，不新增無效 undo。
2. **核准是單一版本**：接受 S5a 的 release key、parent、stage、revision、snapshot、media、transcript digest、settings、artifact digest。任一欄位過期、被撤回或與實際成品不符即拒絕；候選集或批次預覽不是核准。
3. **Q1 是阻擋器**：`Blocked`、`Failed`、`Unchecked` 均不得標為可發布，`Blocked` 優先；S4b 只讀 `Report`，不改門檻、不自行修復（Q2 才有上限修復）。
4. **失敗也要保留**：Before 是原版快照，Accepted 是核准版加身份，Failed 是每次失敗的隔離版與 Q1 報告；不得刪除或冒充。
5. **逐項核對間接變更**：linkage 連動、跨剪點字幕、遮罩、變速、音訊；只看一次 `applied` 不足。
6. **決定性**：同計畫重播不得再改；輸出順序固定，不依 HashMap。

## Implementation Contract

範圍只在 `concat-project` 新模組與匯出；不改 `commands/mod.rs`、`message.rs`、`tools.rs` 或 `BOUNDARIES.md` 語意。錯誤以既有 `Reason`／`Refusal` 樣式表達，不得 `unsafe`、`allow` 或新增依賴。

## Risks / Trade-offs

- 共用素材時同路徑換檔：以內容身份比對，不以檔名。
- 首版不支援 GUI 即時提交，可能與使用者期待不同；先做可驗證的隔離路徑。
- 部分失敗回滾可能留下暫存檔；以測試檢查。
- 核准後的間接變更可能未被 S4a 預見；S4b 必須重驗。

## Migration Plan

純加法，無資料格式遷移；移除模組即回舊行為。

## Open Questions

- Failed 版本的保留上限與清理政策由誰決定？
