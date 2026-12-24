## Context

P0 文件記錄 Threads 官方欄位與不可得項；AK 腳本會預填 `shares: 0` 或沿用舊值（fetch_threads.py:255、update_snapshots.py:17,62）。S5a 提供發行身份，S7 提供登記。

## Goals / Non-Goals

**Goals:** 每筆數字有來源與時間；缺值與真零分開；校正保留歷史；舊格式相容；身份穩定；決定性。

**Non-Goals:** 不改 AK 原始檔、不改 S5a／S7、不改 MCP／API／時間映射／幀格、不新增依賴、不連網、不操作帳號。

## Decisions

1. **三態**：`Observed(value, source, captured_at)`、`Carried(from)`、`Missing(why)`；不得以 0 代表 Missing。
2. **真零**：只有來源明確回報 0 且非預填才算 `Observed(0)`。
3. **校正歷史**：同一（帳號、貼文、指標、窗口）保留全部擷取，最新值另標；不覆寫。
4. **格式對應**：舊欄位以文件表對應；未知欄位放 residual 並保留。
5. **身份**：帳號＋貼文 id；檔名與時間只是來源資訊。
6. **觀察窗**：lifetime 值不得填入窗口；窗口需有來源時間。
7. **決定性**：固定排序，同輸入相等。

## Implementation Contract

只新增 `concat-project` 模組與匯出；不改熱點語意、不新增 MCP／API。不得 `unsafe`、`allow` 或新依賴。

## Risks / Trade-offs

- 舊資料缺 captured_at 時只能標 Unknown；不猜。
- 來源衝突時保留全部並標衝突，不選邊。
- 樣本少時趨勢無意義；本模組不判斷顯著性。

## Migration Plan

純加法，無格式遷移；不改任何既有檔案。

## Open Questions

- 校正保留上限由誰定？本版不自動刪除。
