## Context

依contract-v3與reviewed/M0/M1/M2-wide/M3，M4可選；這些不是已實作API。現有Hub/search_later/deferred路徑需先有M0 auth；Session的真正revision/history由M0/M3管理；Book會淘汰finished jobs，SingleFlight只處理實際job ownership，不能冒充DAG/receipt journal或remote completion。

## Goals / Non-Goals

Goal：真正可選並行authoring、最小權限、immutable outputs與可對帳integration；只有符合品質與資源條件的量測才宣稱加速。Non-goals：多人編輯、強制multi-agent、任意executor/native tools、OS sandbox、未授權provider/publication、跨authority atomicity、改renderer/既有字型時間規則。

## Decisions

### 有界資料與狀態機

execution-contract-v1.md為normative schema/state/security/acceptance契約。Run固定DAG；logicalTaskId與M0 authorityTaskId明確分離，每attempt各authority有自己的enrollment，operationId只作操作identity。Dependencies先固定selectors/schema，accepted後綁定digest；不是一開始假知道LLM輸出hash。

單reducer按事件序列轉移execution/disposition/settlement；模型輸出不宣稱deterministic。Ready依stable topo order，integration不由完成先後搶寫。Start own namespace ledger-first，不與M0/M1 store混為一談。

### Trusted broker與獨立worker

選broker-owned model/tool loop，不用任意agent CLI。每attempt獨立context與真principal，model只能輸出untrusted structured tool requests；trusted adapter關閉所有native shell/fs/browser/plugin/provider tools。不能enforce者unavailable。Provider secrets只在trusted transport，所有出站內容再驗consent/data categories。

Worker只讀M5一次capture的有界authorized payload及其local subsets、M1/M2 opaque refs；不假設M0有歷史snapshot accessor，未捕獲欄位須新capture/newrun。無live mutable document讀取、sibling workspace、owner transcript或delegation。Tool allowlist與underlying authorities雙驗，auth先於search/deferred/events。Outputs保守繼承actual readset的audience/data限制，不能透過新literal/digest洗權限。

這是model-tool confinement，不是防same-UID惡意程式或compromised broker的OS隔離；若要其他executor必另作安全部署決策。

### 私有輸出、發布與文件整合

Worker不publish、不寫Project。Named recipient sharing需預授權並由broker執行，沒有天然coordinator讀權。Output access依variant分流：draft用M1 read/copy，definition內容另驗權限，commit只回verified minimal receipt，preview pixels/details只依M2；cross-principal preview sharing預設unavailable，需M2-owned介面交接後才啟用，否則integrator另行render自己的授權draft。Private draft digest不能直接假裝published dependency；需要definition的DAG透過host-publish gate與獨立M1 scope/receipt，預設不公開發布。Host-integrate另經真Session/M3 prepare/full diff/CAS；不能繞busy或用per-object CAS代替global revision。

Actual readset由broker紀錄，worker不能宣稱自己沒讀某依賴。Current state準備與conflict後replan分開；任何changed-intent要新operation identity，lost reply維持原identity查ledger。Publish成功但install失敗保留publication原ACL/receipt；補償另授權，不能自動全域Undo。

### 分派、重試、撤銷與復原

先持久reserve/enrollment/nonce再side effect，pending grant issuance也算cancel對帳的一部分。Executor本地dedup不等於provider HTTP exactly-once；不明send保留unknown，沒有provider能力就不盲重送。Duplicate results一致回原disposition，矛盾/late/old-fence不接受。

Cancel先fence新工具/結果，再收各authority task revoke與executor ack vector；notFound加in-flight grant不是成功撤銷。已commit不改歷史。Restart換execution epoch、pause dispatch並依journal對帳；底層epoch變了回sessionChanged，不能從artifact存在或查不到receipt推論是否commit。Accepted output不能在原run換掉。Dependency authBlocked→bounded needsReview，可明示恢復同binding；expiry/missing/epoch loss→needsReplan及descendant failure，unknown→bounded reconciliation。原acceptance/receipt不改，不rerender救回TTL；Run依已接受/已commit與未滿足tasks報success/partial/failed/cancelled，settlement另列。

### 資源與未知成本

有限limits/reserve-before-dispatch、stage resource acquisition、control容量及native draining依M2規則。Unknown remote execution占concurrency與cost reservation；billing-only未知也不釋放cost。Across-run/provider-account accounting保留restart前liability，TTL/取消不等於工作終止或磁碟清除。報估計/保留/回報/未知，不保證第三方硬現金上限。

Mode off以reducer event為界：拒new run/attempt，尚未journal executor dispatch者保留reserved且blockedReason=modeOff，已dispatched者可在原bounds繼續provider/tool requests，unknown dispatch先對帳；不假稱已執行全部停止；取消另操作。Serial continuation也不能在unknown舊attempt仍可能作用時偷偷重做。

### 實際活動與效能證據

GUI/MCP區分configured、authorized、running、output accepted、document committed與settlement；presence是經驗證、scoped、TTL-bound事件，不動playhead或輸出private reasoning。Reconnect靠inspect與seq，不靠missing event判成功。

Offline real workers驗plumbing；有用CPU/graph工作必真的overlap，不以sleep演出。Live AI驗收需另核可，至少10 paired trials，serial-DAG與parallel使用相同DAG/inputs/quality/cache/model/總資源額度，計入全部queue/retry/validation/merge/review，失敗不排除。沒有同品質證據不宣稱speedup；monolithic單agent策略比較另外列。

## 因果鏈

- native工具旁路/繼承owner context→broker-controlled工具面與最小snapshot→無未授權IO；偽actor/search/artifact旁路成功即反證。
- 併行直接寫/先回先贏→private outputs＋serialized current-state integration→不遺失user edits；stale overwrite或shadow Session即反證。
- timeout當未執行/取消釋放額度→nonce lookup＋unknown reservations/draining→不重複副作用與超賣；lost ack重派或restart清費用即反證。
- 裝飾游標/只量worker latency→真execution＋paired end-to-end gates→加速可查；只timer overlap或排除失敗即反證。

## Risks / Trade-offs

Trusted adapter的實際tool禁用、grant enrollment race、journal recovery、跨authority不同步與provider未知計費是主要風險。私有publication會永久占M1 quota，不能取消就刪；serial integration保守但不削弱CAS。規劃沒有任何live provider或效能結果。

## Migration Plan

先M0/M3及transitive handoff/drift，trusted executor與consent再核可；schemas/reducer/journal→broker/real local executor→DAG/sharing/gates→recovery/accounting→GUI→另核可live驗收。M4按discovery可選，hotspots序列化。所有implementation tasks未完成前不得宣告可用。
