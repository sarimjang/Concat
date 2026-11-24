# Fresh review round 1 disposition

原始審查保留於 fresh-review-round1.md。第一輪處置如下；其後reviewer已完成round2及定向最終確認，原始報告另存，不以本表取代。

| Finding | 處置 | 實際修改位置 |
|---|---|---|
| C1 worker可繞legacy/繼承權限 | 採用。全RPC/event/artifact default-deny；trusted-owner與delegated auth分離；候選v1 trusted broker/restricted tool worker，無法強制則unavailable。信任模型仍需user核可 | design D8/D10；authority dispatch-wide req；agent executor-boundary req；M0 1.3/1.4；governance G1.5 |
| C2 未定義draft authority | 採用。選私有immutable snapshots，不引入共享可變draft；exact validated digest publish，同epochoperation receipts，publish與Project提交分開且不假裝跨store atomic | design D7；module-authoring Private immutable draft authoring |
| W1 task/operation cancel混用 | 採用。task revoke總是阻後續、回已提交摘要；operation cancel才有alreadyCommitted | design D9；authority cancel req/scenario；M0 3.2 |
| W2 撤權後receipt查詢矛盾 | 採用。authenticated principal的own minimal outcome-read保留至epoch末；mutation授權與完整snapshot讀權另判 | design D9流程；authority receipts/access req/scenarios |
| W3 nested時間/畫布不精確 | 採用。definition沒有獨立duration、root p；stagger公式/hold/visibility；fixed surface clip與placement order | design D2/D4；composition initial nested profile含三個oracle |
| W4 安全承諾未進spec | 採用。snapshot/preview/artifact/receipt/event scope、presence publisher、package traversal/symlink/expansion負例 | authority、agent-execution、creation-modules specs |
| W5 owner/ref與spec分配 | 採用。逐M0–M5明列References；新增28條requirement→first milestone表，family target不得原樣當child delta；M3補composition-evaluation限定owner | governance G2/G4；requirements-milestones.md |
| W6 M0 auth與commands不可執行 | 採用。真transportprincipal接線前移；初期UpdateClip.opacity/RemoveClips/有界Batch與拒絕清單；Session持久變更矩陣 | tasks 1.3/1.4、2.2/2.4、3.2（共13項） |
| W7 known-node壞資料會被tolerant-drop | 採用。嚴格整體module payload驗證；壞node/edge/digest不partial-save | design D6；creation-modules Strict canonical payload |

另修正proposal Impact所有實際檔案定位為project-root-relative完整路徑。沒有修改BOUNDARIES、active changes、程式碼或既有專案。

## Round 2

Reviewer已確認首輪C1/C2與W1–W7的核心契約修正，認為候選足以供使用者決策，仍提出兩項Warning：

- R2-W1 ledger namespace：已補(authorityKind, authorityId, epoch, authenticatedPrincipalId, operationId)，語意payload digest及同principal重新認證規則；新增兩caller同ID、draft/document同ID與reauth三個scenarios。
- R2-W2 resource permit：已將邏輯task終態與實際resource cleanup分離寫成SHALL，新增cancelled/lost但GPU尚在運作時不得提前admit下一工作的負例。

這兩項正交契約補強已由同一位獨立reviewer做定向最終確認，均判Resolved，未發現修訂重新引入先前問題。沒有餵入候選或主審評分。最終結論限候選文件可供決策；治理、executor模型與其他授權、runtime驗證仍未完成。
