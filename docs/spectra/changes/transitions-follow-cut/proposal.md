## Why

轉場（上游 9ce13fff 的 `Transition` clip）放在畫面上方的 lane，置中在一個剪接點上；文件沒有把它綁到剪點，匯出時才用 `cut_under` 找它下方的剪點。linkage 開啟時，主軌的 ripple 刪除、修剪或改速會移動剪點，但跨過編輯點的 clip 依規則不動，於是剪點移出轉場下方：放慢或刪掉超過轉場長度一半時，匯出把轉場套在單一鏡頭上；加速則讓轉場從新剪點開始而不是置中（concat-egy.18）。user 2026-11-12 決定：linkage 開啟時，跨剪點的轉場跟著剪接點移動，維持置中。

## What Changes

- `follow_main`（linkage 開啟、主軌的編輯）對其他 lane 上的 `Transition` clip 改以中心點判斷：插入時中心在插入點或之後就整個後移；刪除時中心依它之前被刪掉的長度前移，中心落在被刪範圍內就落到剪點。長度不變。
- 其他種類的 clip 規則不變；linkage 關閉、非主軌的 ripple 仍不動轉場。
- clip-timing 的 Known Gaps 中 concat-egy.18 那一條改寫為剩下的情況（依 linked-retime 等前例，apply 時直接改主 spec）。

## Non-Goals

- linkage 關閉或非主軌 ripple 時的轉場。
- 匯出的 `cut_under`。
- 在文件中把轉場綁到剪點（新欄位）。

## Owns

- `clip-timing`：只限「Linked lanes follow the main lane」中轉場 clip 的規則，與 Known Gaps 中 concat-egy.18 那一條（BOUNDARIES b 表 ④）。

## References

- 無。

## Capabilities

### New Capabilities

（無）

### Modified Capabilities

- `clip-timing`：linkage 下轉場依中心跟著剪點。

## Impact

- 程式：src/crates/concat-project/src/commands/clips.rs（`follow_main`）。
- 規格：docs/spectra/specs/clip-timing/spec.md。
