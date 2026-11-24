## M0 複審：4 項 Warning 全部 resolved

已重新完整閱讀實際修訂的 proposal、design、tasks、spec；未讀候選稿或 parent-review。

| 項目 | 結果 | 修訂證據 |
|---|---|---|
| W1 同 connection 取消阻塞 | **Resolved** | design「權威身分、公開版本與GUI整合」明定專用 multiplexed authority channel、legacy 分離及 reserved control intake；spec「Cancel is not starved by preparation」要求同一真 JSON connection、data 配額滿、barrier 未釋放前完成 revoke；task 2.1 對應。 |
| W2 prepared 過期後重試 | **Resolved** | design「去重、取消與撤銷」固定 bounded canonical-intent envelope、獨立保留 ledger metadata，明定 hit 比對早於 prepared TTL／current base／new mutation grant；spec 新增 expired preparation＋credential rotation 情境；task 3.1 對應。 |
| W3 receipt undo 安全接縫 | **Resolved** | design/spec 明列共同 interaction gate、當下 inverse-diff 授權、預留容量及原子 history/revision/receipt 安裝，禁止 GUI flushing undo；新增容量失敗與掉 reply 重試情境；task 3.3 對應。 |
| W4 cancel/revoke 終態容量 | **Resolved** | design/spec 明列 bounded cancel-before-admission tombstone、task authorization registry、epoch 內不重用／不清除、容量滿不回假成功及未知 task 行為；task 3.2 對應。 |

**未解決：0。新增 Critical／Warning：0。**

另確認 spec 已有 `Purpose`，tasks 已包含六個 requirement 的精確名稱對應；這是文件核對，**未執行或確認 CLI gates 通過**。

就本次四項修訂與其局部一致性而言，沒有剩餘 planning-review 阻擋；可交主審確認其餘規劃 gates 後 park。這不代表 runtime 驗證通過，也不構成 implementation 授權。

全程只讀；未 edits／Cargo／git／network。
