## Context

依contract-v3、reviewed/M0/M1及reviewed/M2-wide（包含short-main-wide-time-v1）；歷史M2/M2-retime均保留不重解。本稿依三份M3候選、三份short-main amendment候選與實測結果整合，等待新的freshcritic；不把planned介面當已實作，apply仍需前置archive/handoff及授權。

已讀來源：concat-project doc.rs raw Value/tolerant settlement與active mirror；Editor::apply_within的tidy_touched/follow_first_hdr；model的1/60 clamp與main lane分類；commands/properties.rs make_room及linked_retime、commands/chapter_overlay.rs cap_after_main_removal；Session open的legacy migrations；host/templates.rs先建目的地/逐檔copy/容錯list；export resolve的獨立量化、preview effective frame、render Geometry::of contain-fit與GUI pending echoes。

## Goals / Non-Goals

Goal：可編輯canonical instances、完整視覺改速、升級/detach/Undo/重開、真timeline Picture及可攜模板。Non-goals：改M0/M1/M2契約、未採feature普通clip時間政策/Auto策略、進階文字/M5executor、module reverse/freeze/trim/split語意、補幀或bake、真專案/provider操作、跨store原子承諾。

## Decisions

### Feature integration authority

feature-integration-v1.md是本版M3的schema/mutation/contentSpan/extent/template及H1–H6交接細則。其62個現有Command名稱已逐一對照inventory，但這只是規劃覆蓋，不是各adapter已實作。M2-wide的record/numeric與舊hash不改。

### 單一canonical實例與版本

新增`moduleState:{schemaVersion:2,definitions,resources,instances}`。Definitions以digest保存完整published/local closure，來源/ACL為metadata而非重寫內容。Instance fields為instanceId、definitionDigest/outputPort、root input/parameter bindings、explicit overrides、seed、spatialPlacement、callerPlacement:Time128、M2 wire2完整temporal envelope及local editing provenance。Root record的persisted duration assertion是唯一時長；instance不可另有可寫duration。Clip.kind=module、moduleInstanceId，clip id/track是位置容器，start/duration僅M2規定的RN projections；canonical end由rational placement+duration算，raw end為binary64 addition，不強迫相等。其餘legacy transform/mask/effect/key/speed欄位須為明定neutral/default且不執行，不形成第二組module設定。

每instance在所有authoritative timelines中恰由一個module clip持有；duplicate新clip/instance身份，seed/customization複製，immutable依賴共用。未提供root invocation input可以是明確located unbound-input readiness狀態；definition graph本身仍須符合M1完整檢查，不能把dangling edge或missing nested call binding當unready。

含module或retained-timing required feature的文件用version3；requirements正常保存保持，只有legacy-only（無兩種feature）的文件沿v2，不只看當前active timeline。Retained ordinary timing、closed module-clip neutral表與mirror default normalization依feature-integration-v1。Raw bytes在轉Value之前檢duplicate keys、version/marker一致、unknown fields/versions、ID namespace、refs、M2閉合record/assertion/projection。timelines是authority，active ID必存在；top-level clips/tracks/video必與指定active timeline的已定serialization projection一致，不多算mirror中的instance owner。不得先drop、tidy或repair active selection。Disk/template/import/RPC所有ingress都走此gate。

已知canonical但缺資源/不支援runtime/color仍可保存重開，不能清pin或自動migration。未知canonical/numeric schema整體拒絕安裝/覆存/autosave。Legacy effect upgrade/retired字段清理只處理ordinary部分，不遍歷module graph pins。v3 writer前需retained old readers whole-refusal及file-unchanged gate。

### Lifecycle、readiness與完整authority

default→instance binding→explicit override；qualified anchor包含instance、pinned definition/local revision、call/repeat path、node/port、baseRevision。Stale或無唯一語意的repeat occurrence edit拒絕；render object不是可寫authority。

Typed intents固定為create、bindBatch、override/reset、move/laneMove、setPlaybackSpeed（constant或curve）、setPlaybackDuration、setContentSpan、upgrade、fork/detach、editLocalGraph、duplicate、remove。沿M0實際Session的pending-interaction busy、prepare/commit、complete diff、scope、revision/dependencies、canonical-intent ledger、cancel/revoke與history/receipt。不得走會flush GUI echo的普通apply/Undo捷徑，也不擴張M0原generic command whitelist。

Prepare先stage全結果，包括lane creation/linkage/markers及postprocessing/HDR結果，再驗與授權完整diff；commit一次安裝canonical state/history/revision/preallocated receipt。Readonly readiness不是revision，也不是render成功。

| 操作 | 最終驗證 |
|---|---|
| inspect/save/selection/rename/move/laneMove/remove/duplicate/detach保持圖/UndoRedo | canonical有效與scope成立即可；可保持已有runtime-unready，不要求decode |
| create/bindBatch/override/reset/local graph edit/upgrade | 原子驗final graph及全部affected canonical；允許已診斷unready，回post-state readiness，不能只驗selected instance |
| speed/curve/playbackDuration | M2 numeric/clock reconstructible，保留content span；不要求媒體decode成功，不可跳過numeric gates |
| contentSpan | 額外驗全部affected leaf coverage；無法證明coverage時拒絕，不默默截斷 |
| exact preview/export、module-template instantiate | 全部affected invocation與final context必ready；無silent omission |
| module trim/split/reverse/freeze及無adapter的generic transform/mask/effect/key patch | 明確unsupported，全批不安裝；不把它近似為改duration |

bindBatch允許private intermediate不ready，僅最後一次完整驗證；兩個missing resources可一起修，亦可先作結構有效的部分修復並清楚回剩餘diagnostics，不回exact成功。重綁先ingest immutable bytes；不下載、不以mediaId或locator浮動追新bytes。

Upgrade為old pin、local customization、明示incoming digest三方比對；同欄分歧/移除/改型/約束不合回conflict，全體resolution綁base/incoming fingerprint後一次提交，不自動latest。Compatible clock不變；content-span變更另intent，preservePrimitive/explicit replaceRoot與discard acknowledgement依feature-integration-v1，不原地改composed record span。Detach建立project-local editing ownership，保留graph、bindings/overrides、clock/placement/seed與rights；初始內容可同digest，但local ownership不冒充published edit權。Nested edit path-copy/rehash祖先，只repin選定instance，repeat body變更需明示影響範圍，不bake。

Live/Undo/Redo/prepared/export owners保留完整closure與resource pins；remove不得回收別人仍引用的bytes。重開不承諾保留舊session Undo history。

### 完整改速與postprocessing

完全消費M2 temporal-wire，不寫第二套mapping。SetPlaybackSpeed替換root primitive且保留contentSpan；setPlaybackDuration建立durationScale；contentSpan另作。Move只改rational caller placement，維持clock。Ordinary position calculations經已定f64→canonical adapter入值，不round到frame。

Module是picture/main-lane eligibility的新kind；不改Video/Image既有選擇規則。保留原f64 linkage/main/TOUCH/hidden/crossing/after與make_room shrink/grow/push順序；same-duration curve reshaping未push不觸發carry。

Endpoint provider分legacy main與module main；前者原Retime::at只供外框，後者用真實immutable map（含已transported main），不得使用placeholder clip.speed。Ordinary carried clips仍用既有rate/fade/key/fallback算式；carried modules走M2完整linkedTransport，驗domain/old/new states、重建legacyResult/extension provenance/flags，prior∘H_inverse只作一次，內部keys不再warp，不走media-rate fallback，不被第二次ripple。

Editor對module執行canonical驗證及projection重建，不呼叫破壞性的legacy duration tidy。Direct1/120保持；只有intentional carry採其明示policy：新module-main contained envelope以exact1/60作reference並cap到parent，legacy-compatible照舊。Retained ordinary也走canonical adapter；未採feature的ordinary tidy/HDR follow保持原行為；最後timeline color如不被module profile支援，只標unready，不偷偷改圖/色彩/clock。FPS或off-grid不自動unready；所有變更cache/plan失效與完整diff一併處理。

### Native timeline Picture與GUI

Module及retained-feature ordinary在普通clip時間獨立量化之前分支；後者保留ordinary kind並走feature source adapter，module則為typed render-plan entry，含canonical interval、prepared IR/pins、explicit spatial placement與provenance sink。使用現有FrameSpec/quantise/plan_frame選定的effective rational output instant（export對應frame index），交同M2 evaluator/native selector，不再自行floor/nearest。

傳回owned/leased linear-premultiplied working Picture及intrinsic extent，不是PNG/假media path/title still。只做明示placement/parent clipping，不走contain-fit。Preview/export共用M2 clocks、membership witnesses、engine trace、PTS及sample/qualified occurrence provenance；沿相同auth/quota/TTL契約提供詳情。Exact module失敗不能繼承ordinary preview的skip成功。

Auto/Half的政策與節流不改：module內部native exact，再於既有render size作reduced outer composition並標近似；不稱等於Full後縮圖、不宣稱新增M2 reduced renderer。Full與export只在effective sample、extent/color/backend/resources/其他layers quality均相同時宣稱exact parity。資源不足顯示diagnostic/stale-display，不默默省略或強制整條timeline Full。

匯出extent、共同origin/音訊sample終點與checked native counters依feature-integration-v1 H3–H5；不能只補extent卻讓resolver丟掉短clip。必要時對所有required retained audio contributors（含unmuted Video音軌）明確AudioExtentUnsupported，不暗改M2規則或裁掉音訊。Text/Shape、chapter pieces與treatment/bus/transition的typed lineage依supplement producer表傳遞，不能只在最後resolver猜回feature。

GUI提供module timeline item、typed bindings、多資源repair、upgrade conflicts、local graph/source-anchor navigation、speed/playbackDuration/contentSpan分開控制及adjustment/readiness indicators；正常commit後沿Studio refresh。外部authority遇pending echo只回busy。

### Module模板與明示slots

另增moduleTemplate.save/list/instantiate（也接收只有retained feature的文件），generic thin index按需schema，不為每動作擴大tool列表。維持template.json/assets/optional poster並加strict module manifest；template snapshot可以canonical-valid但有required slots/unready，不冒充可直接播放Project；其templateSnapshot wrapper與manifest linkage依feature-integration-v1，project.open不能直接繞過required fills。普通FillSlot只動ordinary placeholders，永不改module ResourceRef pins。

Slot={slotKey,kind:resource|value,targets,policy}。Targets只允許root input/parameter的完整typed binding或instance.playbackDuration（value Time128，以M2 durationScale處理），不允許任意私有node/clock字段patch。Target正規化成instance+canonical mutation address；重複/ancestor overlap/多個clock-root寫入皆拒絕；與target上的explicit override衝突在save拒絕，不偷偷打破override precedence。Fan-out必declared且每個target都接受同value，最後原子驗。

Policy是closed union：required（無default，必explicit fill）或default（必有明示valid default）。不准target fallback。保存template clone時：required目標去除捕獲的root binding值，保留manifest obligation；default目標materialize其明示default；非slot目標不改。Source Project不變。Definition/reset defaults仍可存在且必packing；它們不替required slot免填。PlaybackDuration required slot保持canonical clock作capture baseline，但instantiate一定要明示duration覆寫，不能沿baseline略過fill。

Fills分{slotKey,file}/{slotKey,value}及既有ordinary {mediaId,file}；unknown/duplicate/missing required/錯type/overlap皆在private staging拒絕。Default omission採manifest default。先probe/ingest所有fills，套原ordinary FillSlot batch，再套module binding/duration intents；完整closure、所有affected instances及最終timeline context ready才建立新Project。Ordinary短素材hold語意不改；同file對module不合coverage時新建立整批失敗。

Closure涵蓋transitive/local/published definitions、clock operands、所有有效/definition reset/default/manifest default資源與fonts，不只當前可見pixels。每一項驗read/use與target-audience redistribution/packing，無私人locator/fetch。移動bundle只改locator table，不改hash；實際內容改變新digest，不改published bytes。Required slot清除後真正不再reachable的捕獲binding不需打包，但不能藉此漏掉reset/default依賴。

Legacy template.save/instantiate在module或retained-feature marker出現時寫入前拒絕並指向專門操作。Legacy list只列legacy-only ordinary bundles；module-bearing/已識別invalid-module不偽裝zero-slot-ready。Module-aware list回kind、slots/policies、pending fills、canonical/runtime readiness或sanitized invalid-manifest；缺manifest但template.json有module marker必報invalid-module。UI合併兩種列表並明確分類。普通模板排序/slots/FillSlot保持；templates四條MODIFIED（含layout）明列有限例外。

### Pre-Session workspace commit與獨立open

moduleTemplate save/newProject creation採M1 authorityKind=draft-workspace、stable authorityId/workspaceEpoch及M0 principal/operationId namespace；不是不存在的destination Session。Source capture另經document authority read scope及revision snapshot；source與destination交易不跨store原子。

Canonical intent含operation kind、task/semantic target、source/template snapshot digest、stable destination identity/name（capability只供授權，不把token放入intent digest）、fills/default policy/audience及dependencies；不含credential/prepared handle。Authenticate/outcome-read+ledger matching先於新mutation grant/base/expired preparation；同identity異intent衝突。New work先reserve operation/terminal/tombstone、destination與staging capacity，再private ingest/validate。最終ordering point重驗grant/revoke/cancel/fingerprints/audience/target absence。

同目的FS的完整staged folder包含所有data、strict manifest/Project及authoritative commit record（preallocated durable object identity、ACL、minimal outcome、intent identity）。支援no-replace atomic directory rename的平台以該rename為唯一visibility point；不支援所需原語則明示不支援，不用逐檔copy冒充原子。Stage用獨立受控區域且不被library/project discovery/open當已提交物件。Ledger/catalog index可從這個record對帳，不假設DB+FS跨store同時commit；同epochlost reply/reconcile不得再create。Internal receipt/ACL metadata不得被portable package泛目錄copy外洩。

Cancel/revoke先贏不commit，commit先贏回alreadyCommitted；之後read revoke仍阻讀。Identity/tombstones留epoch末、滿額拒新不驅逐retry保護；restart換epoch，不承諾跨crash exactly-once。未刪staging/expired/committed bytes持續quota，cleanup backlog有界。普通Session save仍atomic file replacement，保留舊文件直到成功，不與外部publication作跨store交易。

Creation outcome固定{projectId,created:true,opened:false}及受權的minimal identity；open是另一次明示existing ownership/ProjectLock操作，不能由creation retry自動重開。Open failure不刪已提交Project，也不宣稱creation失敗。ModuleTemplate instantiate不沿legacy自動open例外，ordinary template instantiate仍保持原行為。

## Implementation Contract

新API/typed intents/schema append-only；M0原generic whitelist不擴張；tools/list<150000、entry<36000 bytes，private diagnostics不含paths/credentials。完整raw validation涵蓋所有入口；canonical-valid、numeric-valid、resource/runtime-ready、exact-context-ready分開。未實作前不宣告discovery available。任何前置介面drift回owner，不暗改M2 wire。

## 因果鏈

- tolerant parse/mirror重算→strict raw v3 gate→不丟canonical資料；duplicate/錯mirror仍覆存即反證。
- duration獨立寫/legacy tidy→root clock authority與projection guard→1/120與repeated carry可重開；clock hash漂移即反證。
- endpoint ratio/key warp→完整一次transport→非線性中間事件正確；只端點對、中段錯即反證。
- sequential readiness→atomic final-state repair→兩缺資源可修；中間步驟要求ready即反證。
- destination-first writes/retry autoopen→single visibility record＋獨立open→不曝partial/不重建；lost reply多出Project或重開即反證。
- native module≠Full timeline→reduced outer composition標近似→Auto保持；把Half宣稱Full parity即反證。

## Risks / Trade-offs

主要風險是所有讀入口、main-lane新kind分類、postprocessing/ripple順序、numeric clock持久重建、native Picture生命週期、workspace filesystem commit及packaging rights。不同FS平台須驗no-replace rename與durability前提；沒有runtime證據前不能以文件通過宣稱可用。

## Migration Plan

先strict version/retained-reader與M0/M1/M2及chapter-overlay-follow-end規則消費的archive/handoff gate，再canonical/authority/retime、timeline/GUI，最後bundle workspace操作。所有implementation tasks保持unchecked。v3保存保留備份；legacy-only且無retained required features者仍v2。未來archive時templates的既有「僅media slots」Known Gap只限定ordinary templates，不藉機改其他無關Known Gaps。下一步freshcritic與CLI，不archive或實作。
