已讀實際 profile、design、兩份 spec 與 tasks。

- **C1 核心型別問題已解決**：`CompositionItem<Target>`、逐 record source identity、`composite.list@1` 與禁止 M1 implicit splice 已明確。
- **W1 已解決**：目的 key ease、解 x(u)、exact-key 規則及非對稱 oracle 完整。
- **W2 已解決**：positive box、wrap 超高失敗、clip 不 soft-wrap、error 雙軸檢查已明確。

### 剩餘 Warning：image descriptor 留有舊接線矛盾

**位置：** `runtime-profile-v1.md` → “New node signatures” → `source.image`

仍寫「由 **picture.place＋composite.ordered** 明示 placement/crop」，但同檔新契約明定 `picture.place` 輸出只能由新 `composite.list` 消費，不能直接接 M1 inline items。

**最小修正：** 改為直接使用 M1 `composite.ordered` 的「Picture＋inline placement」；若使用 `picture.place`，則明示經合法 list construction 接 `composite.list`，不可省略型別橋接。

**剩餘：0 Critical、1 Warning。** 依兩輪修復上限，停止序列並交回此未解決項，不宣告全數關閉或 park 通過。未修改、執行 CLI／測試或宣稱 runtime 成功。
