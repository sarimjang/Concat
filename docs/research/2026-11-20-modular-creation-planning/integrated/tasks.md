# Initial bounded change task draft — M0 shared-document-authority

未授權執行。這不是整個family的tasks，也不是已註冊change。僅M0有下列任務；M1–M5依各自owner在前置archive後再正式細化。實作中若任務不能在單一工作上下文完成，依驗證切面再拆，不以一個大標題假裝小任務。

## 1. Contract與authority模型

1.1 核對G1/owner與直接source paths，盤點所有Session持久寫入（apply/undo/redo、rename、active timeline等）及非文件UI狀態；輸出可測mutation分類表。驗證目標：每個持久路徑有revision測試定位，選取／playhead不列入。

1.2 [after: 1.1] 新增受權document handle、sessionEpoch與public documentRevision的型別／查詢；保持private dirty/saved語意。驗證：重開換epoch、持久寫入推進revision、純UI操作不推進。

1.3 [after: 1.2] 先建立真transport authentication→trusted-owner/delegated-worker principal接線與握手contract test；payload不能改principal，匿名automation不提供共享authority。驗證：真loopback連線的owner/delegated/invalid credentials各自結果，不以手工注入principal代替。

1.4 [after: 1.3] 接上dispatch-wide default-deny/grant、operationId/payloadDigest與最小outcome-read規則。驗證：delegated legacy read/edit/export、跨document、偽造actorId、scope外artifact與過期mutation grant均拒絕；同epoch原caller仍可查最小own receipt，不含舊snapshot/憑證。

## 2. 可回覆的GUI Session提交

2.1 [after: 1.4] 以既有on_ui派送接縫實作帶reply/close終態的document bridge，維持ProjectLock與legacy project.open拒絕。驗證：GUI持有文件能經受權handle讀取，同一路徑不另開Api Session；關閉／切專案不永久pending。

2.2 [after: 2.1] M0 shared-submit只接受UpdateClip中唯一opacity欄位、RemoveClips（明確delete/ripple授權）及遞迴驗證後只含這兩者的有界Batch；其他patch欄位、imports/exports/settings/file operations、未知commands預設拒絕。可信GUI原有編輯能力不受此agent入口子集限制。建立immutable snapshot/staged result；耗時工作off-thread，prepared handle由server產生且綁caller/base/digest。驗證：nested Batch越界／unsupported op、篡改／過期handle拒絕，準備不改可見文件。

2.3 [after: 2.2] 在authority一次序列步驟完成版本／grant／完整diff scope檢查與stage安裝。驗證：同revision的兩個不同操作僅一成功；間接ripple改到scope外時整批拒絕；成功一次history。

2.4 [after: 2.3] 按下列有限矩陣接上public revision，維持既有private dirty/history內容；各路徑只由共同mutation出口計一次，不在wrapper重複累加。驗證每列與stale提交交錯，既有專案回歸不變：apply/apply_within成功一次+1；set_video→SetTimelineVideo經apply只+1；SelectTimeline經apply只+1；實際undo/redo各+1而no-op不加；prepare_save(name)確實改名+1而相同名不加；save/mark-saved本身不改文件則不加；end_gesture、selection/playhead/scroll不加。

## 3. 重試、取消與撤銷

3.1 [after: 2.3] 建立同epoch operation receipt/lookup與容量拒絕；不提供跨crash exactly-once。驗證：失去reply後同ID同payload只一history；不同payload拒絕；容量滿不淘汰可重送ID；新epoch拒絕舊操作。

3.2 [after: 3.1] 分開operation cancel與task revoke，串接deadline/commit終態，不把timeout當未提交。驗證：barrier控制單operation cancel先/commit先；task已有A committed而B pending時revoke仍拒B、保留A並回最小receipts；換專案／失聯不永久pending。

3.3 [after: 2.4, 3.2] 實作v1保守receipt undo：只允許目前頂端且沒有後續revision的batch。驗證：普通Undo仍有效，較新使用者修改不被agent undo撤掉，拒絕不改文件。

## 4. 接線與驗收

4.1 [after: 3.3] 追加精簡document read/submit/operation schema與MCP接線，重用既有transport；保留headless/legacy工具。驗證：schema parity、未知欄位／偽造grant拒絕、tools/list總長與單項預算不放寬。

4.2 [after: 4.1] 以隔離GUI普通片段完成同documentHandle的讀取、修改、畫面發布、Undo及兩caller競爭journey；無模型／真實專案／provider呼叫。驗證：同一權威revision，沒有第二份session，關窗有終態，scope/retry/cancel負例通過。

正式M0驗收後仍須verify/review及另行archive授權；不得把archive混入平台實作任務，也不得因此宣稱M1–M5完成。
