# 獨立審查：需修訂，但方向符合需求

**Verdict：Request changes。** 整體確實是 agent 可創作的組合系統，而非固定配方清單，也沒有將多 agent 偷換成人類多人協作。主要缺口在授權邊界、草稿交易、取消語意及跨 milestone 契約；不是要求推翻架構。

**治理狀態另列：** 尚未註冊、owner／詞彙／同步授權未核准，是已知且如實揭露的阻擋，不算設計缺陷。即使取得這些核准，下列問題仍須修正。

以下路徑除另註外，皆相對於 `docs/research/2026-11-20-modular-creation-planning/integrated/`。

## Critical

### C1. Worker 限權尚未封閉既有入口與 executor 執行環境

**位置：** `design.md`「D8」「D10」；`specs/agent-execution/spec.md`「Optional authorized executor」「Scoped dependent task admission」

- **反例：** worker 只有某 clip 的 grant，但其 MCP 連線仍能呼叫 legacy API，或啟動環境繼承 coordinator 的完整連線憑證／專案檔案存取權。新 `document.submit` 拒絕越界，不代表其他讀取、預覽、發布或直接檔案路徑也會拒絕。
- **影響：** caller-bound grant 可能只是新 API 的限制，而非 worker 真正的資料與操作邊界。「保留 legacy 工具」與「worker 限權」目前缺少明確銜接。
- **最小修正：** 定義 delegated principal 在**全部 RPC dispatch** 的預設拒絕政策與允許清單；legacy 管理權只留給另行認證的 trusted principal。另明訂 executor 是可信非隔離環境，還是受限制的 worker 環境，列出憑證、檔案、網路及子程序可見範圍。
- **驗收：** scoped worker 嘗試 legacy read/edit/export、其他文件 attach、直接讀取未授權檔案，逐一證明拒絕或明確標示不在安全保證內。
- **決策：** API 封口可在既有意圖內澄清；executor 隔離／信任模型需要使用者確認。

### C2. 「獨立 draft-authority」沒有足以支撐協作與發布的交易契約

**位置：** `design.md`「D7」；`specs/module-authoring/spec.md`「One editable source」；`governance-request.md`「G2」M1

- **反例：** 兩個 agent 讀取同一 draft，一個修改 edge，另一個 expose parameter 後 publish。文件 revision 沒變，兩者都能通過文件 CAS；發布可能包含對方未看過的 graph，或覆蓋草稿修改。
- **影響：** 核心 authoring 入口繞開已詳述的單一權威契約；配額與 immutable published digest 無法解決發布前的 lost update。
- **最小修正：** 明選草稿是私有不可變快照，或共享 revisioned draft。後者至少需要 draft ID/revision、owner/grant、CAS、operation receipt、取消與 publish 指向精確 validated digest；並規定發布與 instance 提交失敗時如何處理已建立 artifact。
- **驗收：** 同 draft revision 的競爭修改、validate 後修改再 publish、重送 publish、跨 caller 讀取草稿。
- **決策：** 可在既有意圖內澄清，不需要重新討論產品方向。

## Warning

### W1. Task cancellation 與 operation cancellation 混用

**位置：** `design.md`「D9」；`specs/document-authority/spec.md`「Ordered cancellation and bounded undo」

- **反例：** task T 的 operation A 已提交，B 尚在準備。取消 T 若因 A 已提交而只回 `alreadyCommitted`，是否仍撤銷 B？目前同時要求「已提交回 alreadyCommitted」與「取消禁止 task 晚到結果」，缺少多操作情況的唯一答案。
- **影響：** 使用者以為停止 task，B 卻可能繼續提交。
- **最小修正：** 分開 operation cancel 與 task revoke；task revoke 永遠禁止後續操作，同時列出已提交 receipts，不暗中 undo。增加 A committed／B pending 的競爭案例。
- **決策：** 意圖內澄清。

### W2. 撤銷 grant 後查 receipt 的行為與重試承諾不一致

**位置：** `design.md`「D9」authority 流程；`specs/document-authority/spec.md`「Same-epoch idempotent operation receipts」

- **反例：** commit 成功但 reply 遺失，隨後 task grant 到期。流程先驗 grant 再查 ledger，worker 無法取得原 receipt；spec 卻說同 identity/digest SHALL 回原結果。
- **影響：** 執行結果不明，lead 容易另建 operation 重複執行。
- **最小修正：** 區分 mutation permission 與 outcome-read permission，定義誰在撤權後仍可查最小 receipt；禁止因此洩露完整舊 snapshot。
- **決策：** 意圖內澄清。

### W3. Nested composition 的時間與畫布語意仍不足以獨立實作

**位置：** `design.md`「D2–D4」；`specs/composition-evaluation/spec.md`「Explicit time and coordinate context」

- **反例：** 兩秒的 child compound 放入八秒 parent，child Curve 使用哪個 `clipFraction`？「繼承同一 evaluation time」不足以回答。另把 100×100 child 放進不同 extent 的 parent，超出 child bounds 的 Shape 是裁切、擴張 surface，還是保留透明畫布外內容？
- **影響：** 不同 compiler 都可聲稱符合文字，卻產生不同動畫與畫面；也會影響 cache/resource estimates。
- **最小修正：** 列明初期 profile 的 child duration 是否禁止獨立設定、Curve 的 owner、stagger 前後端取值規則，以及 surface bounds／overflow／placement transform order；不支援的組合明確拒絕。增加 nested temporal 和 spatial oracle。
- **決策：** 已選「初期限制 profile」，可在意圖內補精確定義；若要增加 nested retime 才需新決策。

### W4. Candidate specs 沒有承接部分重要安全承諾

**位置：** `design.md`「D5」「D8」「D10」對照六份 `specs/*/spec.md`

- **反例：** 實作通過目前 scenarios，但 worker 能讀取未授權 preview artifact、猜測其他 task receipt、發送指向別人 task 的 presence，或 package 解包接受 symlink escape。
- **影響：** design 的承諾未形成完整、可定位的驗收義務；現有 spoofed submission 案例不足以涵蓋讀取與活動事件。
- **最小修正：** 新增 scoped snapshot/preview/artifact/receipt/event visibility、presence publisher authentication、package traversal/symlink/expansion refusal 的 normative requirements 與負例。分別列明各 milestone owner。
- **決策：** 意圖內澄清。

### W5. Owner 申請還缺逐 change 的確定 References 與 spec 分配

**位置：** `governance-request.md`「G2」「G4」；`specs/module-authoring/spec.md`「Discovery and complete supported lifecycle」

- **反例：** M1 擁有 authoring 子集，卻若直接歸檔整份 candidate spec，就同時承諾尚未實作的 preview、instances、upgrade、detach。G4 的「M1–M3 依涉及範圍 reference」也不足以直接寫入 BOUNDARIES §c。
- **影響：** 正式子 change 可能提前宣稱能力完成，或落入未申請的 reference／owner 範圍。
- **最小修正：** 增加 requirement→首次交付 milestone→後繼修改 milestone 對照表，逐列列明 References。明說目前六份 specs 是 family target，不是任一 child 可原樣 archive 的 delta。
- **決策：** 表格澄清可先做；正式 owner/reference 核准仍需使用者。

### W6. M0 任務數量合格，但授權接線與命令範圍仍不夠可執行

**位置：** `tasks.md`「1.3」「2.2」「2.4」「4.1」

- **反例：** 1.3 測試「caller-bound」只能用人工注入 principal；直到 4.1 才做 MCP 接線，才發現 transport 無法區分 delegated workers。2.2 的「最小普通片段命令子集」亦未指定，無法判定 scope/ripple 測試是否真涵蓋支援面。
- **影響：** 任務可以名義完成，卻在最後整合暴露 authority 設計缺口。
- **最小修正：** 在 1.3 固定可信 principal 如何進入 dispatcher 的 contract test；列出初期 commands 與明確拒絕清單。把 2.4 的全部持久寫入盤點結果轉成有限測試矩陣。
- **決策：** 意圖內澄清。現有 12 項數量本身不是問題。

### W7. 新 reader 的保真要求需涵蓋「已知 primitive 的壞資料」

**位置：** `design.md`「D6」；`specs/creation-modules/spec.md`「Version-gated preservation」

- **來源：** `src/crates/concat-project/src/doc.rs` 完整讀取確認：目前 reader 有 tolerant parse、settle、刪除不成立 clip 與 tidy 路徑。
- **反例：** version 3、primitive 名稱已知，但 graph edge 指向不存在 node，或 node 欄位解析失敗。現有「unknown required primitive」scenario 不涵蓋此例；若沿用 tolerant collection reader，可能留下部分 graph 並覆存。
- **影響：** 新版本 gate 擋得住舊 reader，擋不住新 reader 自己的部分資料遺失。
- **最小修正：** module canonical payload 要嚴格整體驗證；結構損毀時保存原始資料並禁止覆存，不使用 silently-drop/tidy 修復。補 malformed known-node、dangling-edge、digest mismatch round-trip 負例。
- **決策：** 意圖內澄清。

## 優點

- Canonical graph、pinned closure、explicit upgrade 與 editable detach，正面滿足「配方是產物」。
- Group-opacity oracle 很強：能直接推翻錯誤 flattening，而不只是比較兩條可能共犯錯誤的 pipeline。
- 明確處理 shear、不支援語意拒絕、缺字體 exact-export 失敗，沒有把近似渲染包裝成精確。
- 沒有把 private dirty revision 當公開 CAS；`Session::prepare_save` 的 rename 確實需要另行納入盤點。
- 重用 UI dispatcher 但補終態是合理方向；現有 `on_ui_gated`／`Shell::with` 確實可能直接丟棄 callback。
- 多 agent off 保留 authoring、on 需真實 executor，以及 overlap 不等於 speedup 的區分清楚。
- 相容性沒有只依賴版本號推論；明確要求 retained reader 驗證。
- C01–C14 大多具有反例導向測試；不足主要是尚未完整映射到 specs，而非因果敘述空泛。

## 覆蓋與未知

**完整讀取：**
- `brief.md`
- `integrated/` 全部 12 個檔案
- `docs/spectra/BOUNDARIES.md`
- 現行 `project-ownership`、`templates`、`mcp-tool-surface` specs
- 完整 `concat-project/src/doc.rs`、`concat-host/src/session.rs`、`concat/src/host.rs`

**未獨立核對：** source-evidence 其餘 API/backend、model/editor、文字、速度、flatten/resolve/render 與 blur 檔案。因此不為其所有 actual-source claims 背書，也未證明目前 renderer 能承接所提 IR。

未讀 candidates、parent-review、review-rubric 或其他 reviewer 輸出；未執行 Cargo、git、網路、應用程式或實際 runtime 驗證；未修改檔案。

**結論：** 保留整體方向；先補 C1/C2，再補跨文件契約與驗收矩陣。大部分修訂屬既定意圖內的精確化，真正需要新增使用者決策的是 executor 信任／隔離模型，以及原已揭露的治理、版本與 sampling 核准。
