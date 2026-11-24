# M0 parent review

All three complete candidates read. No contract-v1 amendment needed.

- A採用：真GUI Session與Studio呈現同時接通；pending inspector/preview echo必須考慮；no-op receipt不能撤掉前一筆history。修正：不因外部request強制flush使用者草稿；M0遇未完成interaction回busy，待自然提交後再檢查revision。
- B採用：receipt容量先預留、安裝與history/revision/receipt同一不可恢復失敗區段；Hub不可被prepare等待堵塞cancel。限制同epoch，不提升為durable transaction。
- C採用：授權早於search_later；queued events/delayed replies/artifacts送出時再驗scope；scoped read不回完整EditorView。真JSON TCP/Unix與gRPC都須覆蓋。
- 共通採用：strict M0 command subset、server staging保留live history/mint、canonical ledger namespace、outcome-read、task revoke與operationcancel分開。
- 不採用：把舊on_ui callback直接當RPC完成、另開GUI專案的API Session、僅tools/list篩選、worker提供已驗Project、先改文件再補receipt。

Source確認：Hub::start在dispatch前呼叫search_later，Task無principal，sink直接fan-out。json.rs有TCP與Unix Socket，grpc.rs有另一認證入口；不因只改JSON就宣稱全入口安全。Studio::commit_now可落實preview echo，after_change會更新索引/audio/preview/autosave；external read/commit採保守interaction gate，不替user提前提交。

整合稿的實作位置均為建議，沒有執行測試或修改程式。後繼M1只消費已審查authority契約，不提前假裝實作存在。
