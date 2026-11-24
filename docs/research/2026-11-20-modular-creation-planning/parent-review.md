# 主審比較紀錄

Status: 三份全文均已由主審讀取並比較。此檔是審查／取捨紀錄，不是整合提案。C 在原模型兩次服務過載後以另一個 Plan 模型重新獨立產出；失敗執行不算候選。

## A — Native composition foundation

### 採用價值
- Canonical definition/instance 與衍生 render plan 分離；定義 closure 隨專案保存，避免只存 registry 指標。
- 明確說明 group opacity 不能分攤為 child opacity，提出 overlapping-alpha oracle；這是可反駁的正確性條件。
- 整份文件 CAS、同 epoch operation 去重、ledger 滿拒絕而非靜默淘汰、重啟換 epoch，不虛稱跨 crash exactly-once。
- 權限檢查涵蓋 ripple 等間接影響；取消與提交排序、保守的 selective undo 限制清楚。
- 發現現有 on_ui bridges 可重用，同時指出 stale closure 無回覆不是 RPC 契約。

### 必須修正
- 「初始14任務」跨 F0/F1 與 archive，與 change-family 分工混在一起；不能當成單一初始 change 的 tasks。
- 多個 primitive、隔離 pass、MCP 完整生命週期各塞一項，仍過大。整合稿只為第一個有界 change 提供 executable-size tasks，其餘列 milestone contract。
- 把子合成的 local surface 重新稱 output-frame 可能混淆上位 glossary 的 timeline output-frame；需新詞的顯式申請，不能用 context 轉義偷渡。
- grantId 仍缺與實際 caller/worker credential 綁定細節；宣告 actor/task scope 不足以防 spoofing。
- 外部 executor 的費用與 CPU/GPU限制，需區分 Concat 可直接強制的資源與外部執行器承諾／回報的限額。

## B — Agent-first compiler / lean lowering

### 採用價值
- Canonical graph → typed IR → source map → supported lowering 的接縫明確；GUI 改來源，不直接改衍生物。
- 提出 shear、巢狀 time-map、group-opacity 與 glyph shaping 的不等價案例，不把「重用既有引擎」當成萬能承諾。
- unsupported semantics 必須顯式拒絕，不靜默近似；cache 包含定義、字型／素材、色彩、sample context。
- instance 更新三方比較、圖結構 detach、字體 binding 與 text shaping 的分層清楚。
- 外部 scene engine 作比較選項而非預先綁定；是否採用用語意覆蓋／效能試驗決定。

### 必須修正
- 首批宣稱 compound output 可再接其他節點，卻把所有 isolated-group 支援留後續，可能讓「可再組合」名實不符；整合稿需支援最小正確隔離合成，或精確列明首批可接的 port/operation，不能兩者都含糊。
- 15項初始任務仍混入 authority、storage、compiler、MCP、GUI 與 undo 多個 change；需要拆分。
- instance durationPolicy、scopeToken、supported dedup lifetime 等仍須單一具體契約，不可留作彈性名詞。
- 相較A，細粒度 inverse-patch selective undo 複雜；第一版採保守可證明範圍，後續才擴張。

## 主審獨立源碼修正

- `src/crates/concat-project/src/doc.rs::DOCUMENT_VERSION` 現為2；`migrate` 明確在文件 version 大於支援版本時整份拒絕。A/B 未具體利用此既有 gate。整合稿應重用它，提出含 modules 的下一版本與舊專案維持原路徑；以保留的受支援舊 binary 執行拒絕測試，不能宣稱任意歷史 binary 都安全。
- `Session::apply_within/undo/redo` 已更新 private revision，但 `prepare_save(name)` 另改 settings.name；公開 revision 語意必須盤點全部可持久變更，而不是只替 edit.apply 套wrapper。

## C — Typed module composition platform

### 可保留的窄範圍優點
- 明確要求無 module 專案保持 identity/no-op 路徑，可作相容性回歸。
- 對真正可等價降低的子集，與手工 authoring 的 render plan／輸出作對照，是有用的 oracle。
- 任務狀態需要可查詢，事件不能是唯一完成證據；但不採把 runtime TaskSpec 塞進可撤銷專案的儲存方式。

### Critical：不採用的契約
- 保持 document version 2、讓舊版忽略 module 結構，並接受『只損失 module structure』，直接違反持續可編輯核心需求；目前 doc.rs 已有 future-version refusal，可重用而非刻意繞過。
- ModuleDefinition 以 clips 為唯一 body、compose 只從既有 clip_ids 推斷 ports，沒有充分的 primitive discovery／typed edge authoring；不足以支撐使用者要求的創作系統。匯入 clips 可作後續 adapter，不能取代 canonical typed graph。
- unresolved/cyclic instance 在輸出時跳過，會產生表面成功但缺內容的成片；改採明確拒絕或顯式標記的診斷預覽，不作靜默 fallback。
- depth limit 16 不是 cycle detection，會誤判合法深圖，也不能代替定義依賴圖的 cycle 檢查；深度／數量／資源限額須各自驗證。
- task_id 當多個操作共同去重 ID，且可省略，沒有 payload collision 檢查；同一任務第二個合法編輯可能被當重送。GC 最近N筆後可再次提交亦破壞保證。
- TaskSpec 放 Project 並不解決 crash 原子性；心跳／狀態也不該污染作品與 Undo。設計沒有完整 GUI Session authority path，也缺與caller綁定的授權契約。
- K=2要求40%加速與衝突率5%是未依據量測的數字，且排除LLM執行時間，不能回答使用者要的整體完成速度；拒絕此指標。

### Warning／內部矛盾
- 宣稱<=15初始任務，實列16項，且跨A/B/C/D四個change；不採其任務拆分。
- Impact說新增saved_revision供CAS，後文又用revision；以saved counter作CAS會漏未存編輯，整合稿明確分離。
- compile簽名先回Project後又要求Err；版本又同時稱immutable與原地redefine。整合稿須選定單一契約。
- tool剩餘預算及snapshot尺寸使用未驗證數字；不能拿歷史測量當現況、不能以Arc宣稱整個新增Vec都無複製成本。
- 無真正executor協定卻把dispatch事件當並行，且沒有清楚enabled/off gate；不符合可選真多agent需求。

## 整合採用方向（待整合稿具體化）

- 以A的canonical lifecycle、正確群組合成、保守交易／去重為骨架。
- 採B的typed IR、source map回寫、能力化lowering與文字分層；首批不能以unsupported藉口把必要的compound可再組合能力全部延後。
- 採C的無module identity regression與可降低子集的手工等價oracle；拒絕其silent-loss、silent-skip、TaskSpec-in-Project及未根據的速度門檻。
- 主審補上：目前document version refusal實況、caller-bound grants、可強制與外部回報資源的區別、同epoch去重的明確界線、GUI全可持久寫入的revision盤點。
- 只為第一個獨立change列可執行任務；完整產品以owner有序的change family交付。模板及參考效果是表達能力驗收，而非原語命名清單。

