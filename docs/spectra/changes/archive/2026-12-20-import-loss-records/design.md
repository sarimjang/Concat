## Context

`doc.rs` 的 `migrate` 拒絕 version > 2；`settle` 會丟棄空 id 媒體、重複 timeline／track、無 id／無軌／無媒體 clip；`from_document` 對型別不符可整份失敗。durable-project-save 已有 unread 保留與 note，但範圍偏向存檔／開啟副本。

## Goals / Non-Goals

**Goals:** 每個遺失都有具名紀錄、原文可保留、residual 衝突可解釋、note 可被呼叫端取得、版本拒絕不覆寫。

**Non-Goals:** 不改格式版本、不改 settle 的合法拒絕、不改 UI、不改 MCP／API、不加依賴、不刪原檔。

## Decisions

1. **單一紀錄型別**：`Loss { kind, timeline, id, reason, kept_text: bool, next }`；同一原因多次丟棄要各一筆，不彙總成模糊總數。
2. **原文保留**：解析失敗的紀錄以原始 JSON 文字保存，key 使用位置或原 id，避免碰撞。
3. **residual 合併**：未知欄位寫回；同 key 有新舊值時保留舊值並記 `Conflict`，不靜默覆蓋。
4. **note 回傳**：`from_document` 的呼叫端取得 losses；log 只是副本，不是唯一去處。
5. **版本拒絕**：version > 2 回拒絕，原檔不動；不得先 settle 再拒絕。
6. **決定性**：固定排序（timeline、位置、id）。

## Implementation Contract

只新增 `concat-project` 模組與匯出；不改熱點語意、不新增 MCP／API。不得 `unsafe`、`allow` 或新依賴。

## Risks / Trade-offs

- 保留太多原文會增加檔案大小；以具名紀錄與上限處理。
- note 若被呼叫端忽略，仍可能覆寫；只能在契約與測試上要求。
- residual 衝突保留舊值可能與新程式不合；以 note 讓人判斷。

## Migration Plan

純加法，無格式版本變更；既有專案照常開啟，第一次存檔已有開啟副本。

## Open Questions

- 原文保留的上限與清理由誰定？本版由呼叫端宣告。
