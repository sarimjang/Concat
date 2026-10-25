# Spike 2.3 ②：視窗與 API 兩份 Cutouts/Stabilizers 同寫快取

日期：2026-10-25，HEAD d5aac4a1。方法：讀碼（Explore agent 調查，主對話抽查 store.rs:137、jobs.rs:162、stabilize/store.rs:216-225、concat-api lib.rs:724-731 屬實）。
**未實跑**：重現需要同一行程內同時有視窗與 API（headless 只有一個 `Api`），要另開隔離的視窗實例，成本高於本結論的價值；標 [inferred] 的項目是推論。

## 結論

會同寫，而且沒有機制能可靠地擋下。

能觸發的路徑（單一行程內）：

1. API 在 `export.run` 中先跑 cutout/stabilize 的事前分析（concat-api/src/lib.rs:722-731）。
2. `project.close` 不檢查輸出是否還在跑，就直接釋放專案（lib.rs:580-591），輸出執行緒繼續跑（spike ① 已實證）。
3. 此時視窗開啟同一專案，會自動啟動分析（concat/src/studio.rs:6703-6736）。

結果：兩份 registry 同時寫同一個快取目錄。

## 機制

| 項目 | 事實 | 引用 |
| --- | --- | --- |
| registry | 視窗和每個 `Api` 各有一份；`SingleFlight` 只是物件內的 mutex，管不到另一份 | concat/src/host.rs:74-75；concat-api/src/lib.rs:295-296；concat-host/src/jobs.rs:40-56 |
| 唯一共享的訊號 | 磁碟上的 `running` tripwire。PID 是自己行程時，`tripped()` 回傳 true，所以只有「API 先開始、視窗後到」時，視窗會意外跳過（還會誤報「分析時 App 被關閉」）；API 端從不檢查 tripwire | concat-host/src/jobs.rs:132-170；studio.rs:6714、6798 |
| mask 寫入 | 直接 `std::fs::write` 覆寫，沒有暫存檔、沒有檔案鎖、沒有完成標記；讀取端開 store 時列一次目錄 | concat-vision/src/store.rs:92-113、137、268 |
| motion 寫入 | 寫 `motion.part` 再 rename；所有寫入者都用同一個 `.part` 檔名；整檔 read-merge-write | concat-vision/src/stabilize/store.rs:216-225；concat-host/src/stabilize.rs:157-159、217-223 |

## 會發生的問題

全部是「靜默錯誤」：輸出成功，但部分格子沒被去背或沒穩定化。

- 重複運算：兩邊分析同一批缺少的格子。
- 讀到寫到一半的 PNG：解碼失敗，回傳 `None`，那一格不去背、原樣輸出（store.rs:389-403）。[inferred：假設截斷的 PNG 一定解碼失敗，而不是讀出錯誤的資料]
- 讀取端還在用時遮罩被刪：模型變更時會 `clear()`（cutout.rs:251-252；store.rs:281-298），對方已列入的格子會原樣輸出。[inferred：需要 subject Auto，且兩邊選了不同模型]
- `running` 被提早刪除：先結束的一方會刪掉它（jobs.rs:170），連帶讓意外的防重複和當機偵測都失效。
- motion 更新遺失：後寫的一方會蓋掉對方已涵蓋的範圍，之後得重新量測。
- 共用的 `motion.part`：一方 rename 時可能把另一方寫到一半的檔案移走，導致第二次 rename 失敗、回傳錯誤，或把混合內容的檔案放上去。[inferred]
- 兩個行程之間通常會被 `OpenProjects::claim` 的跨行程鎖擋住，但同樣的「輸出中 close」缺口會釋放這把鎖。到了跨行程，`tripped()` 只看到對方行程還活著，完全沒有防重複。[inferred]

## 對 T6（2.4 project-ownership-handoff）的建議

1. **DD-7 成立，不能放寬**：2.7 在 cutout/stabilize 使用中不釋放專案。spike ① 的操作建議「`export.run` 後立刻 `project.close`」只對沒有 cutout/stabilize 的專案安全，或要等輸出過了分析階段才安全。
2. **快取寫入的修正**（新 bd，歸 handoff；vision-analysis 解凍後才能改它的 spec）：
   - mask 改為「寫暫存檔再 rename」，並加完成標記；
   - motion 的 `.part` 檔名要每個寫入者不同；
   - 跨 registry 防重複：共用同一個 registry，或用磁碟上的檔案鎖取代以 PID 判斷的 tripwire。
3. 先做 1（已在規劃中），2 再排進 handoff。T6 選「快照輸出＋自動釋放」仍然可行，前提是釋放的時間點在分析之後。
