## Targeted final check

- **R2-W1：Resolved。** `design.md` D9 與 document-authority receipt requirement 已明訂 authority/store、epoch、authenticated principal、operation ID 命名空間；semantic digest 排除輪換憑證與暫態 prepared handle。三個新增 scenarios 覆蓋跨 principal、跨 store 同 ID，以及重新認證重試。未削弱既有 outcome-read ACL、撤權或去重保證。
- **R2-W2：Resolved。** agent-execution cancellation requirement 已將 permit 保留至實際工作結束／確認清理寫成 SHALL；cancelled GPU scenario 明確禁止提前 admission。與「邏輯取消立即禁止晚到提交，但不假裝工作已停止」一致。

**最終 candidate-only verdict：可供使用者決策；本次兩項 Warning 均已於文件契約層解決，未發現這些修改重新引入先前已解決的問題。**

仍未註冊、不是 apply-ready；BOUNDARIES／owner／同步、版本與 sampling、executor 信任模型及資料／費用授權等核准門檻維持。此次僅核對指定文字，未執行 runtime 驗證，也不擴大先前 actual-source 查核範圍。無檔案修改或 Cargo／git／網路操作。
