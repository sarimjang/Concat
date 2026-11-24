# Round 2 獨立複查

**結論：候選已足以供使用者作方向與授權決策。** 第一輪兩項 Critical 與七項 Warning 的核心問題均有實質文字修正，不只是宣稱已處理。本輪未發現新的 Critical；仍有兩項可在既有意圖內補清的 Warning。

這是**候選文件一致性判斷**，不是 implementation／apply-ready 判定。正式治理、executor 信任模型與相關授權仍未通過。

## 第一輪 finding disposition

以下路徑皆相對 `integrated/`。

| Finding | 判定 | 實際文字依據 |
|---|---|---|
| **C1：worker 權限旁路** | **設計缺口已修正；待使用者核准與實作驗證** | `design.md` D8 將 RPC、event、artifact 全面 default-deny，區分真實 transport principal，匿名模式不提供共享 authority；D10 與 agent-execution 的 **Enforced worker tool and credential boundary** 明訂 restricted tool-broker 模型、不繼承 owner credential、不合格 adapter 不啟用。沒有冒稱 OS sandbox。 |
| **C2：draft 交易未定義** | **已修正** | D7 與 **Private immutable draft authoring** 明選私有 immutable snapshots；transform 分支、exact-digest publish、fingerprint 重驗、操作去重及 publish／instantiate 分開，皆有對應反例。 |
| **W1：task／operation 取消混用** | **已修正** | D9 與 **Ordered cancellation and bounded undo** 明訂 task revoke 即使已有 A commit，仍拒絕 B 與後續 publish；新增 A committed／B pending scenario。 |
| **W2：撤權後 receipt 不可查** | **已修正** | D9 與 **Dispatch-wide delegated access and outcome visibility** 保留同 epoch 的最小 own-operation outcome-read，與 snapshot／preview 權限分離；失效身分由 trusted owner 對帳。 |
| **W3：nested 時間／surface 歧義** | **已修正至候選所需程度** | D2/D4 及 **Initial nested temporal and spatial profile** 明訂 definition 無獨立 duration、root fraction、stagger 公式與 endpoint hold、固定 bounds、child 不自動 fit、裁切與矩陣順序，附具體 oracle。 |
| **W4：安全承諾未進 specs** | **已修正主要缺口** | document-authority 增加 receipt/artifact/event 的權限負例；module-authoring 增加 private draft read；agent-execution 增加 presence 身分／訂閱篩選；creation-modules 增加 package escape／expansion refusal。 |
| **W5：milestone／owner 分配模糊** | **已修正** | 新 `requirements-milestones.md` 逐 requirement 指定首次完整交付及早期子集，禁止提前歸檔完整 target。G4 有逐 change References；M3 增加 composition-evaluation 有限 Owns。正式核准仍另辦。 |
| **W6：M0 任務接線太晚、範圍不明** | **已修正** | `tasks.md` 現為 **13 項**；1.3 提前真 loopback authentication；2.2 明列 opacity-only UpdateClip／RemoveClips／bounded Batch；2.4 列出 revision 單次計數與 no-op 矩陣。 |
| **W7：known-node 損毀可能 tolerant-drop** | **已修正** | D6 與 **Strict canonical payload and safe packaging** 明確整體 strict validation，不使用 legacy drop/tidy；壞欄位、重複 ID、dangling edge、digest mismatch 均拒絕並保留原始資料。 |

上述「已修正」僅指候選契約，不表示測試已執行。

## 新增／剩餘 Warnings

### R2-W1：operation ledger 的命名空間仍需明定

**位置：** `design.md` D7、D9；document-authority 的 **Same-epoch idempotent operation receipts**

- **反例：** A、B 各自使用 `operationId="1"`。若 ledger 僅以 sessionEpoch＋operationId 索引，B 可能因 A 的操作被判 collision；private draft 又使用 workspaceEpoch，與文件 ledger 的關係未明。
- **影響：** 多 caller 互相碰撞、不同 store 的去重結果混淆；目前 outcome-read ACL 防止直接讀取別人 receipt，但不能自行解決索引歧義。
- **最小修正：** 明列 ledger key，例如 authority/store identity＋epoch＋authenticated principal＋operationId；payload digest 綁定操作種類與目標。說明重新認證但仍為同 principal 的 retry 行為，新增兩 caller 同 ID，以及 draft／document 同 ID 測試。
- **決策：** 可在既有意圖內澄清，無須新增產品決策。

### R2-W2：取消後保留 resource permit 尚未進入 normative spec

**位置：** `design.md` D10；agent-execution 的 **Cancellation expiry and mode changes**、**Scoped dependent task admission**

- **反例：** worker 已 lost，但 GPU 工作仍在跑；scheduler 因 task 終態立即釋放 permit，再放進另一個 GPU 工作。這違反 D10 的明確設計，現有 scenarios 卻只檢查狀態與晚到提交。
- **影響：** 名義 admission 限額與真實資源佔用脫節。
- **最小修正：** 將「permit 持有至實際工作結束」寫成 SHALL，並加上 canceled/lost-but-still-running 的 admission 負例；區分 task 邏輯終態與 resource cleanup 終態。
- **決策：** 意圖內澄清。

## 是否適合交給使用者決策？

**是。** 現在可以清楚決定：

- 是否核准此 capability／owner／References family 與同步安排。
- 是否接受初期 frame-aligned、固定 surface、無 nested media retime 的限制。
- 是否接受 proposed trusted broker＋restricted worker 模型，以及後續 executor／資料／費用授權。

不需要為上述兩個剩餘 Warning 重新開產品方向討論。它們應在相應正式 child proposal 前補齊。

## 覆蓋與限制

完整重讀本輪 `integrated/` **全部 13 個檔案**，包含新增 `requirements-milestones.md`。未讀 candidates、parent-review、rubric、integration-decisions；未修改檔案，未執行 Cargo、git、網路或 runtime 驗證。本輪沒有重新擴大 actual-source 查核；第一輪未獨立核對的來源限制仍然成立。
