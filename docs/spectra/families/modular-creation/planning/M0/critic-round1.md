## M0 fresh critic：暫不建議 park

已完整閱讀指定四份 M0 artifacts、`contract-v1.md`，並核對 BOUNDARIES 相關列與 transport、Hub、Session、Editor、GUI 來源。未讀 candidates、parent-review 或先前 endorsements；未修改檔案、執行 CLI/Cargo/git、使用網路或啟動 App。

**結果：0 Critical、4 Warning。以下皆須在 park 前補齊並再審。** 這是規劃審查，不是 runtime 驗證。

### W1 — Hub 非阻塞不等於同一 JSON connection 可以取消

**位置**
- `design.md`／「權威身分、公開版本與GUI整合」
- `tasks.md`／2.1、3.2
- spec／「Cancel is not starved by preparation」

**證據**
設計承諾 deferred answer 不阻塞後續 cancel/lookup；但 `concat-server/src/json.rs:330–341` 的 connection reader 在 `door.hub.call(call.request)` 同步等待回覆，之後才讀下一行。`Hub::call` 本身也以 `wait.recv()` 等待。

**反例**
同一已認證 JSON connection 送出 prepare，prepare 卡在 barrier；隨後送 revoke。即使 API actor 已經空閒，reader 仍未讀到 revoke。現有取消 scenario 可被「另開第二條連線」的測試通過，卻未滿足單連線呼叫者的取消能力。

**最小修正**
明定控制路徑：
- 新 authority 請求採有界、按 request ID 回覆的非阻塞 connection admission；或
- 明確要求並提供同 principal 的獨立控制 connection，定義連線額度耗盡時的取消保障。

tasks/scenario 必須覆蓋實際選定路徑，不能只證明 Hub actor 沒阻塞。

### W2 — 過期 preparedHandle 後，matching retry 如何判定尚未閉合

**位置**
- `design.md`／「嚴格準備與原子安裝」「去重、取消與撤銷」「Implementation Contract」
- spec／「Namespaced same-epoch operation outcomes」
- `tasks.md`／3.1

**證據**
prepared artifacts 有 lifetime；digest 排除 transient preparedHandle；重試必須先查 ledger，且原 mutation grant 過期後仍回原 receipt。但候選 RPC 只有名稱，未定義 submit retry 攜帶哪些足以重新辨識 canonical intent 的欄位，或 prepared artifact 被清除後保留何種綁定資料。

**反例**
提交成功、reply 遺失；preparedHandle 到期清除，mutation grant 亦到期。同 principal 重送原 submit：
- 若先解析已失效 handle，會錯誤拒絕 matching retry；
- 若只憑 operationId 回 receipt，則無法檢驗「同 ID 異 intent 必須拒絕」。

operation lookup 可以協助對帳，但不能替代已承諾的 matching-submit retry 語意。

**最小修正**
在 design 固定最小 submit/retry envelope 及判定順序：ledger hit 如何比較原 intent、哪些 metadata 留至 epoch 結束、何時才檢查 prepared expiry/base/new mutation grant。新增「prepared 已清除＋grant 過期＋同 credential 身分輪換」的 matching/mismatching retry scenario。

### W3 — Receipt undo 未明確納入 pending-interaction gate 與原子安裝契約

**位置**
- `design.md`／「權威身分、公開版本與GUI整合」「去重、取消與撤銷」
- spec／「Pending user interaction」「Ordered cancellation and conditional receipt undo」
- `tasks.md`／3.3

**證據**
interaction gate 明列 external **read/prepare/commit**；undo 另列為 RPC，僅明列 current authorization、top history identity、revision 條件。原子安裝 requirement 的上下文則是 prepared submission。

現有 `concat/src/studio/edit.rs` 的 `Studio::undo` 會先 `flush_commit()`、清 preview echo，再 undo；`studio/text.rs:344–350` 顯示 flush 會提交使用者草稿。

**反例**
agent receipt 仍在頂端、public revision 尚未改變，但使用者已有未提交 inspector echo。receipt undo 的既定檢查全部通過：
- 重用 GUI undo 會替使用者強制提交；
- 直接 Session undo 再清 echo，可能丟失使用者草稿。

此外，undo 若先改 history 再配置其新 receipt，同樣存在原子性缺口。

**最小修正**
明文將 receipt undo 納入共同 mutation 序列點：pending interaction 回 busy、完整逆向 diff 依當下 scope 授權、先預留 receipt/history 容量、原子更新 revision/history/receipt，再正常呈現。增加 pending echo、undo receipt 容量失敗、undo reply 遺失重試三個驗證情境。

### W4 — Cancel/revoke 的終態保存與有界容量政策缺失

**位置**
- `design.md`／「嚴格準備與原子安裝」「去重、取消與撤銷」
- spec／「Ordered cancellation and conditional receipt undo」
- `tasks.md`／3.2

**證據**
設計列出 prepared、replies、receipt 等有限配額，但未定義尚未 commit 的 cancelled operation／revoked task 身分保存方式、壽命及容量。現有 Hub `Task` 也沒有這類 registry；不能假設現成機制已提供。

**反例**
cancel 在準備完成或提交 admission 前先到達：
- 若只取消目前存在的工作，晚到 submit 可能照常安裝；
- 若 tombstone 隨 prepared TTL 清除，同 ID 晚到結果可能復活；
- 若永久保存所有任意 cancel/task ID，則形成未受限記憶體增長。

**最小修正**
補一個小型 operation/task 狀態表：不存在的 ID 如何處理、何時保留 terminal identity、保留至何時、與 receipt capacity 是否共用、容量滿如何 fail closed。明定未成功記錄撤銷時不得回成功。新增 cancel-before-admission、prepared 到期後晚到 submit、撤銷狀態容量滿測試。

## 已固定的治理條件，不列為缺陷

- BOUNDARIES a7/b1/c/e9 已容許 planning registration、此次同步豁免與提前 park；不要求先實作/archive M0 才能規劃後繼。
- proposal 的 Owns／References 與 family 列一致；只新增 `document-authority` delta。
- 不實作、不啟動 executor、不改 Jev、不動真實專案的界線明確。
- principal 早於 `search_later`、所有 transport 的 default-deny、delivery 重驗、真 GUI Session、完整 staged diff、保留 live history/mint、no-history undo 拒絕及跨 crash 不保證，均已有清楚規劃。
- 三候選／主審流程證據依隔離要求未查核；不能據此宣稱完成或缺失。
- CLI analyze/validate 即使通過，也只構成規劃 gate，不能證明 handshake、GUI、atomicity 或 cancellation 實際通過。
