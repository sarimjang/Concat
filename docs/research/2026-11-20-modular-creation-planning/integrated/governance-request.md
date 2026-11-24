# 尚待核可的治理／拆分申請

不是 BOUNDARIES.md 的修改。未註冊 active change；不擅自套用舊九項同步豁免。

## G1 — 先決授權

1. 核准本 family 的新 capability、有限 References 與新詞；不更動現有標準詞的意義。
2. 決定此 family 的 upstream sync 或另給規劃／實作豁免。沒有此授權，不執行 fetch/rebase/merge。
3. 核准含 modules 文件的下一版本、受支援舊 reader 清單與備份／降版方式。
4. 核准第一批 visual profile 的 frame-aligned 限制；一般 source-time/grid 政策另案決策。
5. 多agent上線前核准executor信任模型：候選v1採trusted broker＋受限制MCP/tool worker，不給worker owner credential／任意本機工具；不宣稱OS級對抗同UID惡意程式。不具強制限制能力的adapter不可啟用此模式。trusted-but-unconfined模式需另案，不能默認。另選定executor與資料／費用授權；toggle不等於新增provider授權。

G1.1/1.2 是正式立案的共通門；M0 不等待未來 provider 選擇。文件版本決策在 M3 writer 開放前、visual sampling 決策在 M2 前、executor/egress 決策在 M5 前分別核可，不能把不相干的後期決策當成 M0 的隱藏前置。

## G2 — Change family 與 owner 順序（候選）

| Change | 有界交付 | Proposed Owns | Prerequisite |
|---|---|---|---|
| M0 shared-document-authority | 普通片段即可驗收的GUI-owned snapshot/submit/receipt、scope、關閉與重試契約 | document-authority | G1治理授權；不以module引擎為前置 |
| M1 creation-module-kernel | typed definitions/dependencies、bounded drafts、publish/read/schema；不開放module專案writer | creation-modules；module-authoring（definition authoring子集） | M0 archive；Source graph與命令接縫核可 |
| M2 composition-visual-runtime | 最小正確Picture composition、isolated output、等價lowering/source map、同context preview/export | composition-evaluation；module-authoring（preview/diagnostics） | M1 archive，module-authoring owner交接 |
| M3 module-instance-lifecycle | version-gated專案instances、overrides/update/detach、GUI參數、closure-aware package/template路徑 | creation-modules；composition-evaluation（限timeline instance接線）；module-authoring；templates（限定新增module bundle行為） | M1/M2 archive；templates有限owner核可 |
| M4 creation-typography-style | shaping units、內容／版面／風格／動作可組合、必要新ports/renderer能力 | creation-typography；creation-modules/composition-evaluation/module-authoring（限定擴充） | M3 archive；各舊owner已archive |
| M5 optional-agent-execution | executor協定、real workers/DAG/grants/resources、presence、效益量測 | agent-execution | M0/M3 archive；executor/egress授權。可與M4不同owner工作並行，但共享熱點檔修改需序列化 |

同capability後繼 change只能在前者archive後正式propose；此處的候選 roadmap 不等於同時註冊六個changes。每個子change的正式tasks再作垂直拆分，不把M0–M5塞入一份15項清單。

## G3 — 申請的新詞

- module definition：不可變published typed graph；draft不是published definition。
- module instance：帶pin/bindings/overrides的作品實例，不是烘焙輸出。
- composition-surface：帶surface identity的intrinsic logical-pixel extent；不改output-frame/clip-picture/media-source。
- document handle/sessionEpoch/documentRevision：受權文件身分與同epoch提交版本，與dirty saved counter分離。
- operation receipt：同epoch操作結果／digest記錄；不等於task，也不宣稱跨crash exactly-once。
- task grant/executor/presence：分別是可撤銷授權、實際worker啟動與事件來源、暫態活動表示。

新公開時間域如需module local time，另提精確映射與owner；初期只用design D4的明示profile，不自行重定義clipFraction。

## G4 — References與邊界

下列是逐change的確定References申請；新增時再回到BOUNDARIES核可，不以「依需要」擴張：

| Change | Proposed References |
|---|---|
| M0 | project-ownership、clip-timing、keyframes、mcp-tool-surface |
| M1 | document-authority、mcp-tool-surface、templates |
| M2 | creation-modules、document-authority、preview-rendering、export-pipeline、clip-timing、time-mapping、keyframes、clip-mask、effect-layers、mcp-tool-surface |
| M3 | document-authority、project-ownership、preview-rendering、export-pipeline、clip-timing、time-mapping、keyframes、clip-mask、effect-layers、mcp-tool-surface |
| M4 | document-authority、templates、preview-rendering、export-pipeline、keyframes、clip-mask、mcp-tool-surface |
| M5 | document-authority、creation-modules、composition-evaluation、module-authoring、project-ownership、export-queue、mcp-tool-surface |

六份candidate specs是**family target**，不是任何child可原樣archive的delta；首次完整交付及中間子集見requirements-milestones.md。M4開始前若需新文字baseline或新的既有capability owner，另外申請；M5只reference已建立契約，不取得改寫權。

- project.open與ProjectLock不改成多owner。若既有requirement字面上禁止新attach入口，先申請限定delta。
- templates的現有owner序列不能因「只新增」就略過；M3先取得明確範圍。
- preview/export舊clip行為用golden守住；需要修改既有requirement時先申請其owner，不用新capability繞過。
- tools.rs、commands/mod.rs、message.rs只新增，不重排或改名。
- 不改Jev/settings/bands、不推動既有未完成change、不承諾圖形/音訊進階能力已支援。

## G5 — 本輪可交付與不可宣稱

可交付：三個獨立候選、主審取捨、整合契約、fresh-review findings/disposition、明確核可問題。
不可宣稱：Spectra CLI已驗證此未註冊candidate、正式owner已授予、可直接apply、預估工期/加速數字已實測、已獲外部服務授權。
