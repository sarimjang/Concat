# Concat 模組化創作：三方案、主審整合與獨立審查

Issue: concat-y84。**只做規劃，未授權實作；Jev維持10/12。**

目前狀態：三份完整候選、主審整合及全新reviewer審查均完成。首輪兩項Critical與七項Warning已修訂；第二輪另兩項Warning亦補齊並經定向複查確認。最終結論：**候選可供使用者決策，但尚未正式註冊／不可直接apply。**

## 先讀整合稿

- [總提案](integrated/proposal.md)
- [設計契約](integrated/design.md)
- [因果鏈與反證測試](integrated/causal-chains.md)
- [Family requirements與首次交付milestone](integrated/requirements-milestones.md)
- [第一個獨立change的13項任務草稿](integrated/tasks.md)
- [Owner／References／新詞／同步核可申請](integrated/governance-request.md)
- [源碼證據與限制](integrated/source-evidence.md)

整合方向：canonical typed graph是來源，render plan是可重建產物；模組可再組合、版本固定、實例可覆寫／升級／editable detach。使用既有渲染能力，但不錯誤flatten群組效果；單一agent保有完整能力，多agent是可選的真正並行執行模式。

第一個change僅建立共享document authority，使用普通片段驗收授權、版本、重試與取消。其後依序交付module kernel、visual runtime、instance生命周期、typography/style與optional agent execution；不是把整個平台塞入13個任務。

## 三份原始候選與主審

- [A：原生合成文件優先](candidates/A-native-composition.md)
- [B：agent-first型別化編譯器](candidates/B-agent-authoring.md)
- [C：較輕的clip展開／協作協定](candidates/C-coordination-runtime.md)
- [逐份主審紀錄](parent-review.md)
- [採納／拒絕來源對照](integration-decisions.md)
- [執行與原始稿雜湊](planning-run-manifest.json)

三路在同一批啟動；原C兩次服務過載，後改模型獨立重跑才取得第三份，不將失敗算完成。沒有把C的silent-loss／silent-skip／taskId去重或無依據加速數字拼進整合稿。

## 獨立審查

- [首輪原始報告](fresh-review-round1.md)
- [主審逐項修訂處置](review-disposition.md)
- [第二輪完整複查](fresh-review-round2.md)
- [最終定向確認](fresh-review-final.md)
- [首輪review input hashes](integrated-review-input-hashes.json)
- [第二輪review input hashes](integrated-review-round2-input-hashes.json)

Fresh reviewer使用全新context，只讀整合稿、共同需求brief、上位規範與必要source，不讀候選稿或主審採納評語。第二輪及最終確認是該reviewer對實際修訂的複查，不是新增一個看過主審評分的背書者。

## 驗證層級與待核可

本地結構檢查：13項初始任務依賴無環；6份family-target specs、28條requirements、66個scenarios；每條requirement均有milestone對照。程式僅檢查requirement名稱列入對照表，分配語意由主審與獨立審查核對；這不是Spectra CLI validation，也不是runtime驗收。

因新能力尚未登記，沒有修改BOUNDARIES、active change或現行spec；整合稿放在research目錄。正式立案需核可新的owner/reference/glossary與此次同步或新豁免；舊九項豁免不沿用。文件版本／取樣profile分別在對應milestone核可；executor信任／資料／費用決策在M5前核可，不阻擋M0的規劃。

本稿尚不能直接apply。沒有執行Cargo、應用程式、真實專案／模型／外部服務，也沒有commit/push。
