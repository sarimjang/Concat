## 1. 執行與權限基礎

以下皆為未執行的實作工作。必須先完成前置權限與實際工作生命週期，再驗證並行。離線測試只能證明執行與控制機制；模型品質、費用及效能需要另外核可的真實驗收，不得以工作游標或假延遲代替。

- [ ] 1.1 確認M0/M3/transitive archive/handoff、contract-v3與reviewed hashes，並確認trust/deployment與apply授權；M4按discovery可選；v1選一次M0 read捕獲有界projection，不依賴歷史snapshot接口。Cross-principal preview sharing維持unavailable，任何啟用必先有M2-owned grant介面review/handoff，不以M1權限替代。
- [ ] 1.2 [after: 1.1] 實作「有界資料與狀態機」的 Optional bounded execution records；驗證：strict schemas、ID分界、DAG cycles/depth/limits、kind/output/receipt-status矩陣、single reducer與accepted dependency binding，不讓模型動態增task。
- [ ] 1.3 [after: 1.2] 實作「Trusted broker與獨立worker」的 Restricted authenticated worker boundary；驗證：真principal、一次capture/local subset/缺字段newrun、revocation/TTL、actual readset/taint、native tool/secret/redirect/SDK retry禁止與all-route auth。
- [ ] 1.4 [after: 1.3] 實作 Explicit enrollment and dispatch reconciliation；驗證：journal-before-grant/dispatch、pending issuance race、nonce lookup/dedup、same op與new attempt區分、duplicate/stale結果及unknown provider send。

## 2. 可整合的實際工作

- [ ] 2.1 [after: 1.4] 建立trusted deterministic local executor與approved broker-owned provider adapter邊界；驗證：真獨立contexts與有用工作overlap，不能把local worker當AI效能結果，未核可provider不可call。
- [ ] 2.2 [after: 2.1] 實作「私有輸出、發布與文件整合」的 Private outputs and authority-backed integration；驗證：named sharing、private draft不能冒充published definition、preview variant ACL/TTL不得用draft grant、host-only verified publication/documentCommitOutcome及noEffect/unknown、committed-only與successIncludingNoEffect/definition current-rights、host-publish gate、rights不擴張與失敗不刪publication。
- [ ] 2.3 [after: 2.2] 接host-integrate/current Session/full diff/CAS；驗證：readset drift、pending echo busy、changed intent新op、lost reply ledger-first、partial outcomes與top-receipt補償限制。
- [ ] 2.4 [after: 2.3] 實作「分派、重試、撤銷與復原」的 Scoped cancellation and restart recovery；驗證：run/subgraph fence、逐authority ack、epoch change、journal corruption、無盲重送或cross-store rollback；accepted→expiry/auth loss/unknown之successor/Run狀態與finite review timeout、receipt不重建data；branch-local failure不取消獨立工作、timeout後unknownOperationEffects仍保留、late verified receipt只附加effects不重啟依賴/工作或改寫原execution outcome。
- [ ] 2.5 [after: 2.4] 實作「資源與未知成本」的 Retained resource and cost liabilities；驗證：aggregate reservation、stage acquisition、native draining、unknown execution/billing、provider-account across-run/restart、cleanup/terminal容量與control lane。

## 3. 控制與證據

- [ ] 3.1 [after: 2.5] 實作「實際活動與效能證據」的 Sanitized observable activity 與thin GUI/MCP controls；驗證：mode off ordering含reserved/dispatchPending/running/provider requests/retries，不假稱已停、reconnect snapshot/seq、scopedpresence無CoT/paths、tools budgets與legacy-only authoring不受影響。
- [ ] 3.2 [after: 3.1] Owner執行offline fault/security矩陣：forged principal、sibling access、tool bypass、data-saturated cancel、lost/duplicate replies、revoke/commit/enrollment races、restart/unknown liabilities與blocked native completion；以actual state/outcome證據驗證，不只模型摘要。
- [ ] 3.3 [after: 3.2] 實作 Measured parallel usefulness 的paired benchmark harness；驗證：相同DAG/quality/cache/resource/model條件、至少10組paired protocol、完整end-to-end/失敗/token/cost/peaks，不排除負結果。
- [ ] 3.4 [after: 3.3] 僅在另行provider/egress/data/cost授權後跑live AI/security/performance acceptance並相關tests/analyze/validate；未授權保持gate blocked，不把離線結果代替live證據或宣稱speedup。
