## 1. 隔離版與撤銷

- [x] 1.1 對應「A plan is applied only in an isolated version」：以實際 ID 與既有時間映射套用命令，形成單一 undo；部分失敗即丟棄且原版不變。以可逆命令套用後一次撤銷、第二個命令被拒兩個紅測驗證。

## 2. 核准與驗片

- [x] 2.1 [after: 1.1] 對應「Only one approved version is output」：核對完整 S5a 身份，過期、撤回、不符或候選當授權皆拒絕且不產生成品。以改一字、同大小換檔、過期三個測例驗證。
- [x] 2.2 [after: 2.1] 對應「Any non-pass verification blocks the output」：讀 Q1 `Report`，Blocked／Failed／Unchecked 全部阻擋且不改門檻。以預覽通過但隱私 Blocked、單幀區域 Failed 兩個測例驗證。

## 3. 保存與重播

- [x] 3.1 [after: 2.2] 對應「Every version is kept with its verdict」與「The same plan replays without further change」：保存 Before／Accepted／Failed，被否決替代不得升為接受版；同計畫重播無變更。以 veto 替代、重播兩次、跨重開一致三個測例驗證，並核對 `spectra coverage alternate-edit-versions` 無缺漏。
