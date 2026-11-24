# 因果鏈與可反駁驗收

FACT只表示已核對來源／使用者要求；ASSUMPTION待實測；PROPOSED是尚未核可的設計。因果鏈不構成實作結果。

| ID | 起點／來源 | 限制如何造成問題 | 選擇的機制 | 預期可觀測結果 | 可推翻的測試 |
|---|---|---|---|---|---|
| C01 | FACT：使用者要求能創造未預製組合；現有ClipKind沒有通用module variant | 只有最終clips時，定義身分與組合意圖不是一等資料 | PROPOSED D1：canonical typed graph＋pinned instances | 清cache重開仍能改內層參數並再封裝 | 不給recipe ID，由獨立agent依schema創作nested module；若需新專用產品碼或只剩clips，失敗 |
| C02 | FACT：existing templates是snapshot＋FillSlot | 媒體替換契約不等於定義版本／overrides升級 | PROPOSED D5：immutable versions、三方upgrade、editable detach | 不自動改舊實例，衝突不丟覆寫 | 移除被覆寫參數，upgrade須原子拒絕；detach一實例不影響另一實例 |
| C03 | FACT：ordered alpha composition非線性等價 | 把group opacity分給children會改變重疊區alpha | PROPOSED D3：最小isolated Picture pass | 重疊及非重疊覆蓋區group alpha一致 | 兩opaque rectangles、group0.5；輸出若交集0.75即推翻lowering |
| C04 | FACT：目前source-map與export輸入有幀格差異 | 共用函式也可能因參數量化不同取到不同來源格 | PROPOSED D4：明示aligned profile、重用map、拒絕未支援domain | 不暗改既有clipFraction或宣稱任意時間已一致 | 30fps、start0.01須拒絕而非改0；對齊案例以來源frame ID比對 |
| C05 | FACT：TitleRun無run-family、WordRect是矩形 | 單純拆字／矩形無法保證連字、RTL與emoji塑形 | PROPOSED D5：font roles→shaping units→motion | 換文案可重排且動畫不拆壞cluster | CJK/Arabic/ligature/emoji樣本對照cluster mapping與視覺輸出；字型缺失不可悄悄替換 |
| C06 | FACT：目前window transport到API，而API有自己的sessions；已有on_ui bridge | transport存在不代表GUI Session有可回覆交易入口 | PROPOSED D8：重用dispatch，受權attach到實際owner | 不另開第二份文件、不刪ProjectLock，UI/API看到同revision | GUIheldfolder仍拒絕legacyopen；authorized handle可改實際GUI文件；換專案有終態 |
| C07 | FACT：序列Hub不檢查caller的舊snapshot | 先後執行的stale intent仍可能覆蓋新狀態 | PROPOSED D9：同authority CAS＋complete staged diff | 同R兩提案一成功；越scope間接影響全拒絕 | barrier交錯GUIedit與兩提交；ripple碰scope外不允許partial commit |
| C08 | FACT：network reply可能遺失；task含多個操作 | taskId去重會吞掉合法第二步，或重送重複套用 | PROPOSED D9：operationId+digest、same-epoch receipt | reply丟失可查原結果；restart不假裝exactly-once | 重送同操作只一history、不同payloadcollision；同task兩op都能執行；容量滿拒新 |
| C09 | FACT：actor名稱可由呼叫方提供 | 顏色／role不能授權，scope欄位可能被冒用 | PROPOSED D8：caller-bound revocable delegation | worker只能使用自己的document/task grants | 改actorId、挪用grant、scope外讀取／preview／write皆拒絕 |
| C10 | FACT：全域Undo順序可能含使用者後續修改 | 按多次Undo來撤某agent會撤掉別人的工作 | PROPOSED D9：v1 top-receipt＋current revision限制 | 不覆蓋較新操作 | Acommit後useredit；undoA須conflict且useredit保持 |
| C11 | ASSUMPTION：創作任務有值得並行的部分 | 依賴、整合與GPU競爭可能抵銷worker收益 | PROPOSED D10：DAG＋executor-backed workers＋分資源admission | 真正overlap且可在相同品質下比較總耗時 | distinct-worker barrier證overlap；serial/parallel完整耗時含LLM及整合；沒加速不能宣稱加速 |
| C12 | FACT：錄影中的彩色游標不能證明實際提交 | 裝飾動畫可能誤導使用者理解進度 | PROPOSED D10：semantic presence＋event provenance＋TTL | 擬議、執行、完成、失聯可區分，不搶playhead | 停worker heartbeats，游標過期且不顯示完成；user未follow時playhead不動 |
| C13 | FACT：doc.rs有future-version whole-document refusal | 保持v2卻加重要module語意會讓相容性承諾失去保護 | PROPOSED D6：feature-required version與retained-old-reader gate | 新格式不被受支援舊reader部分讀寫 | 對保留舊binary開含modules文件，必須拒絕且檔案hash不變 |
| C14 | FACT：assets/fonts/cache是外部依賴 | 只存路徑或只保留cache會使重開／輸出不可重現 | PROPOSED D1/D5：closure＋pins＋permissions，cache可丟 | 清cache不丟結構；缺資源明確失敗 | 刪cache重開、換同路徑字型內容、包內path traversal、失去font授權等負例 |

## Fresh review 補強的因果鏈

| ID | 問題機制 | 修訂後介入 | 可反駁驗收 |
|---|---|---|---|
| C15 | document CAS不能保護另一份可變draft；validate後內容可能變 | 私有immutable draft handle＋精確digest publish；transform產生分支 | 同base兩分支均保留；用A validation發布B必拒絕；重送publish不產第二版本 |
| C16 | 只封新submit，worker仍可能繼承master憑證或走legacy讀寫 | 全dispatch/event/artifact default-deny＋trusted broker/restricted worker | 真transport delegated身份嘗試legacy read/edit/export/其他文件/私有檔案均拒絕；不合格executor不可啟用 |
| C17 | task內A已commit不能代表B也應通過；撤mutation權又可能失去回覆查詢 | task revoke總是阻止後續操作；同epoch最小outcome-read與mutation權分離 | A留存B拒絕；reply丟失後grant過期仍能由原authenticated caller/lead查最小receipt，別人不能猜查 |
| C18 | inherited time未定義會把2秒child/8秒parent解讀不同；surface自動擴張亦會改圖 | definition無獨立duration、root clipFraction、明確stagger/hold與fixed clip surface | parent第四秒Curve=0.5；childDuration拒絕；100×100 child不自動fit200×200parent |
| C19 | future-version gate擋不住新reader自己tolerant-drop壞graph | canonical payload整體strict validation，禁止partial覆存 | known-node壞欄位/dangling edge/digest mismatch均保留原始資料、不輸出成功部分作品 |

## 因果主張的邊界

- 新graph與MCP介面只提供創作的表達能力，不保證任意prompt都產出美觀內容。
- shared plan不保證不同quality/resolution輸出逐位元相同；比較必須控制context。
- 偵測worker overlap不等於加速；外部runner telemetry不等於provider帳單或可信執行證明。
- 來源中未找到能力不等於它無法實作；實作前仍需重新確認source與既有派送接縫。
