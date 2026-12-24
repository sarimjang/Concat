## Context

共用contract-v3與BOUNDARIES a7/b1/c/e9為本change基準。M0只擁有document-authority，不包含後繼module或executor。

已讀來源：Session::apply_within/undo/redo/prepare_save（src/crates/concat-host/src/session.rs）；Hub::start/call/subscribe（src/crates/concat-server/src/hub.rs）；JSON TCP/Unix與gRPC認證；host UI helpers；Studio::commit_now/after_change；Editor::staged/apply_within。

Hub在dispatch前呼叫search_later，Task無principal，事件直接fan-out。API的sessions map不是GUI Session；on_ui stale callback可直接丟棄。Editor已有staging，但不能以staged Editor替換live history。private revision也未覆蓋prepare_save改名。

## Goals / Non-Goals

Goal：以普通片段驗證一條真認證→scope→GUI Session→原子提交→receipt→畫面更新路徑，為後繼提供穩定介面。
Non-goals：模組、worker、draft store、多人協作、ProjectLock變更、任意script/IO命令、跨crash保證。新authority不縮減可信GUI或既有headless的功能。

## Decisions

### 認證與全入口授權

Transport建立不可由payload覆寫的trusted-owner/delegated-worker principal，經可信CallContext傳至Hub Task、deferred response及subscriber。JSON TCP/Unix與gRPC均在資料存取前驗證；匿名模式保留舊路徑但不提供shared authority/delegation。owner-only delegation管理不把master token交給delegate。

Delegated入口default-deny；允許清單涵蓋handle/task/resource，檢查早於search_later與dispatch。事件、延後資料回覆及artifact取得在送出時重驗；撤銷後不傳queued內容。tools/list篩選不是授權替代，legacy read/edit/export/import/settings一律不因存在就對delegate開放。

M0不提供OS隔離或worker launcher。實作測試以真loopback credentials證明principal路徑，不以手工注入身份取代。外部executor隔離是M5的另行核可門。

### 權威身分、公開版本與GUI整合

穩定authorityId在live Session建立，sessionEpoch不可在重啟後與舊值混淆；documentHandle綁caller/epoch/scope，不作ledger key。read只回授權projection，不直接傳完整EditorView或媒體路徑。

新增public documentRevision，與private dirty/saved/Studio display revision分離：成功apply/apply_within一次+1，set_video/SelectTimeline經共同出口不重複計；實際undo/redo及真正rename推進；相同名保存、純存檔、end_gesture、selection/playhead/scroll不推進。

保留ProjectLock與legacy project.open拒絕。新reply-bearing UI bridge透過既有event loop到Studio持有Session；Hub類似search_later採deferred answer，不等待UI而阻塞後續cancel/lookup。另新增明確的authority channel mode：JSON TCP/Unix reader以有界request-id map非阻塞admit authority requests，回覆可依id亂序，writer序列化完整frames；不可仍在reader呼叫同步hub.call。新MCP authority adapter使用可multiplex的專用connection，legacy工具仍用舊connection；authority channel拒絕混入legacy操作，避免legacy同步呼叫餓死控制訊息。啟用gRPC須有同等並行control能力。outstanding配額保留cancel/revoke/最小lookup控制容量，data配額滿不得阻擋已admitted操作的控制。排程失敗、換專案、關窗皆完成終態；驗收必須以同一真JSON authority connection在prepare barrier期間送revoke，不用第二條connection掩蓋reader阻塞。

若存在尚未完成的inspector gesture/text/preedit/preview echo，external read/prepare/commit回busy(userInteractionPending)，不替user強制flush。自然GUI commit後重新read/reprepare；若已prepare後GUIcommit，舊base必須衝突。成功authority mutation後接Studio既有after_change／preview echo清理／publish，不留下引擎已改而視窗未改。

### 嚴格準備與原子安裝

新入口使用strict DTO，只准UpdateClip.patch唯一opacity、具明確delete/ripple grant的RemoveClips、遞迴只含這兩者的bounded Batch。其他欄位（含無效果的未知欄位）、其他命令、檔案／匯入／輸出／settings操作拒絕；legacy parser不受影響。

配置有限request bytes、Batch depth/count、prepared count/bytes/lifetime、outstanding replies、receipt capacity；啟用設定不得無界，limits在capability/schema可查，不以未量測數字承諾效能。

Server擷取immutable snapshot，在off-thread staged Editor完成命令及tidy/HDR等既有後處理。preparedHandle是server生成，綁principal/authority/epoch/base/payload/dependencies；不能接受caller宣稱validated的Project。scope檢查整個持久diff，包括linkage/ripple、marker/keyframe、字幕／overlay刪除與其他後處理。

Commit序列點再次檢查interaction、caller/grant、epoch/base、cancel/revoke、dependency與完整diff；先預留history/receipt所需容量，再以窄install seam一起安裝project、history/mint狀態、public revision與receipt，之後才發事件。不得先改文件再做可恢復失敗的receipt配置；不得把staged Editor的空history替換live Editor。保證限可恢復失敗；process death/abort不升格為durable transaction。

### 去重、取消與撤銷

submit/retry envelope固定為{documentHandle,sessionEpoch,baseRevision,operationId,intent:{kind,semanticTarget,taskId?,commands,dependencies},payloadDigest,preparedHandle?}。Server從有界canonical intent重算digest，credential與preparedHandle不參與digest。Ledger保留原intent digest、operation kind、authority/target identity及最小receipt到epoch結束，不依賴prepared artifact存活。先驗authenticated principal與可讀outcome身分、重算intent digest並查ledger；hit時同digest回receipt、異digest拒絕，**不先檢查prepared expiry/current base/mutation grant**。只有miss的新mutation才檢查當前grant、base與prepared有效性；過期handle不妨礙合法matching retry。documentHandle的outcome identity檢查與mutation期限分開，撤銷後不因此恢復資料讀權。

ledger key=(authorityKind,authorityId,epoch,authenticatedPrincipalId,operationId)。M0只實作document authority；後繼draft workspace有不同authorityKind/id/epoch。payloadDigest由servercanonical intent計算，含kind/semantic target/task/base/dependencies，不含credential/preparedHandle。重新認證若為同principal/epoch保持身分；相同actor名稱不授權。

先驗認證與最小outcome-read後查ledger，再判新mutation grant。相同ID/digest回原receipt，異digest拒絕；容量滿拒新不淘汰。receipt只含status、operation identity/digest、commitRevision、historyEntryId或no-effect標記及有限診斷，不附snapshot/秘密。mutation grant撤銷後，仍認證原principal與授權lead可查自身最小結果到epoch結束。

operation cancel與其commit排序：cancel先到不安裝，commit先到alreadyCommitted。task revoke一定阻止後續B/publish，即使A已commit，並回授權可讀的已提交摘要。timeout只是等待期限，不等於未提交；same-epoch lookup可對帳，epoch消失回sessionChanged，禁止盲目重送。

receipt undo是另一個具operationId/intent digest的mutation，完整套用共同interaction gate、scope與原子安裝：pending user echo回busy且不flush；server準備inverse diff並以當前grant驗證；先預留receipt/history容量，再原子移動history、更新revision與新receipt，之後正常呈現。需target為目前頂端historyEntryId且無後續documentRevision；no-op/no-history receipt不可撤到前一筆history，否則undoConflict。不直接呼叫會flush user echo的GUI undo。Undo不改舊receipt事實；丟失undo reply後matching retry仍只執行一次。

Cancel/revoke終態由有界authority狀態表保存至epoch結束，不跟prepared TTL一起清除。operation capacity包含reserved/preparing/committed/rejected/cancelled身份；授權caller可在未知operationId到達前以cancel保留cancelled-before-admission tombstone，先保留容量才回成功，之後該namespace/id的任何新submit都拒絕。容量滿回resourceLimit且不宣稱取消成功；取消已存在operation只改其狀態、不另需slot。M0 grant發行時建立有界task-authorization record（不是M5 runtime TaskSpec）；已知task revoke保留旗標至epoch末，未知task回notFound，TaskId不在epoch內重用。task/grant record容量滿拒絕發新grant。不得清terminal身份來讓晚到結果復活；新epoch統一使舊身份失效。控制cancel/revoke本身以target作冪等狀態轉移，不遞迴建立取消操作的receipt。

## Implementation Contract

候選RPC為document.attach/read/prepare/submit/operation/cancel/revoke/undo及owner delegation管理；MCP採精簡operation index＋按需schema，不把所有schema內嵌tools/list。資料欄位固定沿contract-v3。實作時append API/RPC/Command schema，不重排既有enum或放寬工具預算（total<150000、entry<36000 bytes）。

錯誤為有限code＋定位／重試語意，不包含credential、未授權資料或panic/provider原文。必要負例：identity spoof、legacy/search/event/artifact bypass、stale/expired handles、scope escape、operation collision、receipt full、cancel races、reply loss、unknown fields、no-op undo。

## 因果鏈

- token無role且有提前search分支→可信principal在全部入口先驗→delegate無旁路；真loopback與撤銷queued event若洩露一筆scope外資料即反證。
- GUI有未提交preview echo→interaction gate及自然commit版本推進→不暗中覆蓋或替user提交；prepare後插入GUIgesture/rename，舊submit須busy/conflict且無agent history。
- clipIds不足以描述ripple效果→完整staged diff授權→越界整批拒絕；刪主軌連動未授權字幕/overlay時文件/history/revision不因agent變動。
- 安裝後再配置receipt會裂開→容量預留與同序列點安裝→丟reply可對帳且不重複history；在每個可恢復失敗點注入錯誤驗證。

## Risks / Trade-offs

Staged-install與GUI呈現接線最難，需保留mint/history/gesture及所有後處理。整份revision與interaction gate刻意保守，可能降低吞吐，先以正確性換取後續可量測優化。真全部transport/event授權是必要範圍，不以只改TCP宣稱完成。

## Migration Plan

先加新身份/DTO與測試，接通全入口保護，再接Session/GUI與新MCP能力；舊trusted-owner/headless保持。僅規劃階段豁免同步；apply需新授權、drift及來源確認。M0驗收/archive後後繼才可apply；規劃可依e9先park。

## Reconciliation 2026-12-19

自本計畫建立後，三個變更已歸檔並改動共用熱點：

- `project-durability`：存檔協定（讀回、`.prev`、`.new` 接手、開啟副本）與「同 process 舊 snapshot 不得覆蓋新 snapshot」。M0 的 revision／epoch 排序必須與它一致，特別是 `Session::prepare_save`。
- `release-identities`：release identity 含 project revision。M0 的 `documentRevision` 是不同語意，不得混名。
- `alternate-edits`：隔離版本、一次 undo 回原點、重播 no-op。M0 的 install seam 與 receipt undo 必須能表達這些，且 `Outcome::applied` 要準確。

其他：

- 文件基準由 `contract-v1` 改為 `contract-v3`。
- 主樹 12/17–20 的成果尚未提交，`spectra drift` 看不到；行號以主檢出為準。
- apply 前需重跑 drift，並向 owner 申請授權與前置檢查。

待決：

- rename 是否推進公開 revision（與 `project-durability` 的排序契約）。
- receipt 的最少欄位與 principal 分區。
- prepared diff 與 `alternate-edits` 的隔離版如何共用。
