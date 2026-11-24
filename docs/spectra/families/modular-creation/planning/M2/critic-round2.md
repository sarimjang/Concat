已重讀 M2 全部 7 個檔案，包含 `runtime-profile-v1.md`。以下僅評估規劃契約，不代表實作或 runtime 通過。

## 原六項狀態

| 原 finding | 狀態 |
|---|---|
| 1. 新 primitive descriptor 完整性 | **部分解決，仍有 Critical／Warning**，見下 |
| 2. root→output 映射 | **已解決**：exact 1:1、extent 不符拒絕，preview 同樣 exact |
| 3. artifact／outcome 原子性 | **已解決**：新增共同 commit-record、預留 outcome、cancel/revoke 排序 |
| 4. media 精確選幀 | **已解決**：同 FPS、gap-free CFR、unit speed 與明確 PTS/index 限制 |
| 5. leaf color／alpha | **已解決**：入口表、未知 metadata binding、零 alpha 與灰階 oracle |
| 6. cleanup 失敗計帳 | **已解決**：未實際刪除仍占 quota、backlog 有界、滿額拒新 |

相關 normative scenarios 與 tasks 已補入。

## Critical — 尚未解決

### C1. `PlacedPicture`／Repeat list 沒有符合 M1 的 consumer 契約
**位置：** `runtime-profile-v1.md` → “New node signatures”；`design.md` →「保留結構的IR與registry」

M1 `composite.ordered` 固定接受有序 items，**每項為 Picture＋顯式 placement**。新增文件卻說：

- `picture.place` 輸出 `PlacedPicture(S→T)`，可直接接 M1 items。
- Repeat 輸出 `List<T>`，body 可輸出上述 placement 結果。

尚未定義 `PlacedPicture` 如何對應既有 item record，也沒有 List 展開／連接規則。Repeat 各 occurrence 的 surface identity 又不同，不能直接假定它們具有同一個 surface-qualified `T`。

**反例：** Repeat 兩個 Tile，各自 place 到同一 target。直接接 M1 composite，要麼 type mismatch，要麼實作者偷偷增加 list-splicing／隱式轉換，違反不改 node-v1 的承諾。

**最小修正：** 明確定義與既有 item record 的相容映射、異質 qualified surfaces 的 list 型別及展開規則；若 M1 不支援，新增版本化 list compositor，勿宣稱直接接 M1 items。加入可合法建圖及跨 surface 拒絕案例。

## Warning — descriptor 仍有歧義

### W1. Curve 的 ease 屬於哪個 segment 未固定
**位置：** `runtime-profile-v1.md` → “New node signatures” → `scalar.curve`

keys 是 `(at,value,ease)`，但未說區間使用左 key 或右 key 的 ease，也未明定 cubic-bezier 是解 `x(u)=normalizedPhase` 後取 `y(u)`。

**反例：** 相鄰 keys 的 ease 不同，同一 sample 可得到不同值，兩種實作仍符合目前文字。

**最小修正：** 固定 segment ease 歸屬、bezier 求值定義及 key 命中規則，補非對稱 easing oracle。

### W2. `text.basic` 的 box／overflow 行為尚不完整
**位置：** `runtime-profile-v1.md` → “New node signatures” → `text.basic`

box `w/h` 沒有正值限制；`overflow(wrap/clip/error)` 沒有說明 wrap 後超過 box 高度時如何處理，以及 clip 是否禁止換行。

**反例：** 文字換行後超過 box 底部，可被裁切、繼續畫到 surface 邊界或失敗，皆缺明文裁決。

**最小修正：** 指定 `w/h>0`，固定各 mode 的換行、box clipping、垂直溢出與錯誤規則，加入長行／多行超高案例。

## 結論

**尚不可視為 findings 全數關閉：剩 1 Critical、2 Warnings，應於 park 前解決。**  
M1 archive／drift／apply 授權仍是獨立規劃門；standalone output 不建立 M3 Project 的邊界一致。

未讀候選／parent review，未修改或執行 CLI、Cargo、git、網路及測試。
