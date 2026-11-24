## 1. 身分與接線

- [ ] 1.1 盤點Session持久寫入、Studio pending interaction與全部transport/async/event/artifact入口，建立有限revision與拒絕矩陣；驗證：比對session.rs、host.rs、hub.rs、json.rs、grpc.rs，所有入口有測試定位，確認contract-v1與apply授權／drift。
- [ ] 1.2 [after: 1.1] 實作「認證與全入口授權」並滿足 Authenticated dispatch-wide authority 的trusted-owner/delegated principal、owner-only grant發行及重新認證；驗證：authority_real_handshake以真TCP/Unix/啟用gRPC測owner/delegate/invalid/anonymous，不以payload actorId授權。
- [ ] 1.3 [after: 1.2] 將principal與scope接到search_later之前、dispatch、deferred reply、subscriber與artifact；驗證：authority_bypass_matrix與revoked_delivery全數拒絕越權，scoped read不洩完整EditorView，legacy owner/headless維持。
- [ ] 1.4 [after: 1.3] 實作「權威身分、公開版本與GUI整合」並滿足 Live authoritative identity and public revision 的穩定authority/epoch/handle及public revision；驗證：authority_revision_matrix涵蓋apply wrappers、rename、SelectTimeline、undo/redo、同名保存與UI-only不加版。

## 2. 原子變更

- [ ] 2.1 [after: 1.4] 實作有界且可回覆的GUI bridge、interaction busy gate與非阻塞Hub分支；驗證：authority_bridge_lifecycle涵蓋關窗/切專案/排程失敗/timeout，不另開Session、不強制flush使用者草稿；真JSON同connection在prepare barrier/data配額滿時仍可經reserved control處理revoke，legacy與authority channel分離。
- [ ] 2.2 [after: 2.1] 實作 Strict bounded server-prepared submission 的strict M0 command DTO、canonical intent digest及Batch/prepared配額；驗證：authority_command_subset拒絕非opacity patch、未知欄位、unsupported nested op、過量深度/bytes，legacy parser不變。
- [ ] 2.3 [after: 2.2] 實作「嚴格準備與原子安裝」的server snapshot preparation與完整持久diff；驗證：authority_stage_scope涵蓋ripple/linkage/tidy/HDR/marker/keyframe等間接效果，prepared handle不可偽造或跨caller使用。
- [ ] 2.4 [after: 2.3] 新增保留live history/mint的窄install接縫，先預留receipt/history再原子重驗及安裝；驗證：authority_atomic_install以雙caller/barrier及可恢復失敗注入證明無partial document/history/revision，成功後正常Studio更新。

## 3. 重試與終態

- [ ] 3.1 [after: 2.4] 實作「去重、取消與撤銷」並滿足 Namespaced same-epoch operation outcomes 的namespace ledger/lookup/outcome-read，容量滿拒新不淘汰；驗證：authority_receipts覆蓋同ID異principal、同principal換credential、payload collision、掉reply/過期mutation grant與新epoch；prepared已清除＋credential輪換時先由canonical intent辨識ledger hit，再檢查新mutation資格。
- [ ] 3.2 [after: 3.1] 實作 Ordered cancellation and conditional receipt undo 的operation cancel/task revoke/deadline排序；驗證：authority_cancel_races覆蓋cancel先/commit先、A committed/B pending、準備不餓死revoke、timeout不宣稱未提交；cancel-before-admission、prepared TTL後tombstone、task授權registry/terminal容量滿不回假成功皆有測試。
- [ ] 3.3 [after: 3.2] 實作具獨立operationId的top-receipt undo；驗證：authority_receipt_undo拒絕no-history、較新rename/edit/undo/redo與錯誤history身分，保留使用者後續工作；pending echo不被flush、inverse diff以當下scope檢查、容量失敗不改history、掉undo reply重送只執行一次。

## 4. 對外表面與獨立驗收

- [ ] 4.1 [after: 3.3] 滿足 Reply lifecycle and append-only tool surface，追加RPC/replies/schema與精簡MCP index/on-demand schema，依principal篩tools/list但不以此代替授權；驗證：authority_schema_parity、既有MCP預算與legacy工具回歸。
- [ ] 4.2 [after: 4.1] Owner以隔離GUI普通片段完成attach/read/prepare/commit/畫面/receipt/undo旅程與兩caller負例，執行相關tests/analyze/validate；驗證：同Session與revision、鎖/匿名/事件隔離/關窗終態的實際證據。不得使用真實專案、provider或模型；不可驗項明列，不把內容審查當實測。
