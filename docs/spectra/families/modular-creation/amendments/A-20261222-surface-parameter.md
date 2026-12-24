# A-20261222-surface-parameter — M1 參數型別追加「畫布」

## 授權與狀態

User 於 2026-12-22 同意追加（「都照你的建議」）。依 A-20261121-module-retime.md 的 impact ledger，M1 核心 schema 變更須明列 amendment 並重審，本檔即該 amendment。M1 `creation-module-kernel` 已歸檔，因此由 M2 `composition-visual-runtime` 以 `creation-modules` 的有限 owner 交付，只限本檔範圍。**Fresh critic 兩輪（2026-12-22）後為 READY WITH EDITS，指定的文字修訂已全部納入，可以實作。**

## 為什麼需要

M2 規格要求 Repeat 的 body 以 `picture.place` 把每個 Picture 放到**同一個父 surface**，再交給 `composite.list`。M1 設計寫明 compound signature 代入「參數約束與 surface 變數」，但實際 `ParameterType` 只有 `scalar`、`color`、`surfaceDimension`，父 surface 無法傳進 body；body 自己的 surface 又因 occurrence path 含 index 而各不相同。沒有這個型別，任務 1.2 的 Repeat 情境無法成立。

## 變更內容（只追加）

| 項目 | 規則 |
|---|---|
| 型別 | `ParameterType` 追加 `{"kind":"surfaceRef"}`，無其他欄位。canonical 編碼用下一個未使用的型別編號 |
| 預設值 | `Parameter.default` 仍為必填。`ParamValue` 追加 `{"kind":"unbound"}`，canonical 編碼用下一個未使用的值編號。`surfaceRef` 的 default 必須是 `unbound`；其他型別使用 `unbound` 一律拒絕 |
| 綁定 | 只有 `compound.repeat@1` 可以綁 `surfaceRef`，值只能是**呼叫端自己宣告**之 surface 的 SurfaceRef。不收 literal、子呼叫輸出的 SurfaceRef，也不轉傳外層的 `surfaceRef` 參數。`compound.call@1` 與 `compound.timedCall@2` 呼叫含此參數的 definition 一律拒絕：timedCall@2 的輸出限 Picture；compound.call@1 之後沒有節點能消費單一 CompositionItem |
| 必填 | 呼叫端未綁 `surfaceRef` 參數即拒絕，不推測、不套用呼叫端的唯一 surface |
| Body 內用途 | `parameter.ref` 輸出該 SurfaceRef，只能接到 `picture.place` 的 target；該 target 只收 node output，不收 parameterRef binding，避免同一語意有兩種 canonical bytes。不得作為 rectangle、text、composite.ordered、composite.list 的 surface，也不得當 surface 寬高來源 |
| 輸出宣告 | `OutputType` 追加 `{"kind":"compositionItem","parameterId":…}`，canonical 編碼用下一個未使用的編號。指名的參數必須與產生節點的 target 相同；以 body 自有 surface 為 target 的 item 只能在 body 內消費，不能輸出；每個 occurrence 代入實際綁定的 qualified surface 後再核對。List 不可作為 definition output |
| 巢狀 | 內層 Repeat 先以 `composite.list` 合成到自己的 surface，再以 `picture.place` 放到父 surface。Repeat 的 body 內可照常使用 timedCall 的 Picture |
| Root | 含 `surfaceRef` 參數的 definition 可以發佈與打包，但不能直接當 root 準備或渲染，回有位置的診斷。拒絕放在 prepare，不放在發布與子定義共用的驗證 |

## 不變的部分

- M1 七種 node-v1 的欄位、port 語意、版本與 canonical 位元組不變。`compound.call@1` 照舊只收 literal 與 parameterRef；它呼叫含 `surfaceRef` 參數的 definition 時，一律拒絕。
- `schemaVersion` 維持 1，既有 definition 的 digest 不變，以 canonical digest golden 驗證：涵蓋七種節點、三種舊參數型別、兩種舊參數值與四種舊輸出型別。Golden 由加入本型別**之前**的程式（`refs/checkpoints/main-2026-12-22b`）產生。
- 舊版讀到新的型別或值時整份拒絕，不部分讀取。
- 身分、ACL、package、publication、receipt 規則不變。

## 影響

| 階段 | 處置 |
|---|---|
| M0 | 不受影響 |
| M1 | 主規格於 M2 歸檔時追加一條需求；既有需求不改 |
| M2 | 任務 1.2 交付；`specs/creation-modules/spec.md` 為 ADDED delta |
| M3 | instance 的 slot／parameter binding 不接受 `surfaceRef`；不增加 instance 綁定種類。create、upgrade、editLocalGraph 與 template instantiate 的最終 root definition 若宣告 `surfaceRef`，整批拒絕並回有位置的診斷，不得存成 unbound-input 的未就緒實例 |
| M4 | text.mapUnits 呼叫含 `surfaceRef` 的 definition 時拒絕；其餘不受影響 |
| M5 | 不受影響 |
