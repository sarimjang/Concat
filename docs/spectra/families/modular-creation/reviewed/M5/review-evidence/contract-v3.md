# Modular creation family — planning contract v3

Status: 使用者核可作為M0–M5規劃的一致性基準；不是已實作spec，也不是executor/外部費用授權。
Authority: docs/spectra/BOUNDARIES.md a7/b1/c/e9。v3依user核可的spike後局部修訂規劃及amendments/A-short-main-wide-time.md，新增Time128/module-main bounded carry/retained ordinary timing與feature export extent範圍。三候選與數值證據已整合，新政策仍待freshcritic；不把規劃基準當runtime驗證或apply授權。M0/M1身分、安全、圖結構與權限不變；v2及reviewed/M2-retime保持歷史語意與hash。

## Immutable planning rules

1. 基礎模組→typed compound→可再次組合→配方/模板→可編輯實例。產品不是固定recipe菜單；MCP能創作，不只套用。
2. Single-agent保有全部已支援authoring。Multi-agent為可選真並行；不是多人共同編輯，不以游標動畫冒充執行。
3. Canonical graph/definitions/instances是來源，lowered clips/render plans/cache是衍生物。不得只保存flatten/baked結果。
4. Published definition固定內容digest與dependency closure；版本標籤不是floating latest。專案自帶使用中的definition closure。
5. Typed ports與單位/空間必須明示；shape-mask/cutout-matte不可混同。真cycle detection與depth/expansion/resource limits分開。
6. Group opacity/mask/effect必須保持isolated semantics；不得以逐child近似代替。不支援exact語意要拒絕，不silent skip。
7. Preview/export同resolved plan/context。timelineTime/sourceTime/clipFraction及engine map保持既有語意；不偷改已知幀格政策。
8. 新module canonical payload嚴格整體驗證，不套用legacy tolerant-drop/tidy。含module的新文件須feature-required version與retained-reader refusal gate；無module作品不自動改寫。
9. Override優先序default→instance binding→explicit override。Upgrade三方比較，衝突整批拒絕。Detach產生editable local definition，不是bake。
10. Fonts/assets固定身分、來源及包裝權限；缺資源不自動下載/生成。exact export不能靜默換字體。

## Canonical names and identities

- module definition / definitionDigest：immutable published typed graph。
- module instance / instanceId：pin、slotBindings、parameterBindings、overrides、placement、duration、seed。
- composition-surface：surface identity限定的intrinsic logical pixels；top-left/y-down，不改output-frame/clip-picture/media-source。
- documentHandle / sessionEpoch / documentRevision / baseRevision：live authority與公開提交版本，不等於private dirty/saved counter。
- operationId不是taskId。ledger key=(authorityKind,authorityId,epoch,authenticatedPrincipalId,operationId)。document Session與draft workspace有不同authority/epoch。
- payloadDigest綁operation kind、semantic target/task、base revision/draft digest、canonical intent/dependencies，不綁輪換credential或暫態preparedHandle。
- draftHandle：caller/workspaceEpoch/graphDigest綁定的immutable snapshot；transform產生新snapshot，不覆寫原handle。
- task grant / executor / presence：受權、實際執行、暫態表示三者分開，actor顯示名稱不是credential。

## Authority invariant

- 重用window transport/Hub/UI dispatch，提交到真正GUI Session；保留ProjectLock與legacy project.open拒絕，不另開同folder第二份文件。
- Public documentRevision涵蓋全部持久改變（apply/undo/redo、active timeline、rename），不涵蓋selection/playhead/scroll。版本檢查與staged install在同authority原子排序。
- Prepared work由server從immutable snapshot產生，綁caller/epoch/base/payload/dependency fingerprint；不相信worker聲稱validated的整份Project。
- Grant涵蓋完整diff，包括ripple/linkage間接影響；read/preview/artifact/publish另有scope。
- Trusted-owner與delegated-worker是真transport認證principal。Delegated在所有RPC/event/artifact default-deny，不得繞legacy read/edit/export或用payload actorId升權。
- 新shared authority/delegation在匿名automation下不可用；舊trusted-owner/headless行為維持。Worker不繼承owner token、完整主agent對話/環境或未授權工具。
- 最小own-operation receipt可在mutation grant撤銷/到期後由仍認證的原principal或授權lead讀取至epoch結束；不包含snapshot/資產/憑證。
- 同namespace ID+digest重送回原receipt，異digest拒絕；ledger滿拒新，不淘汰仍可重送的ID。Restart換epoch，不宣稱跨crash exactly-once。
- Operation cancel只針對一個operation；task revoke即使A已commit，仍禁止B及後續publish。已commit不暗中Undo。
- v1 receipt undo只允許當前頂端且無後續revision；否則undoConflict。不得連按全域Undo冒充撤某agent。

## Draft / publication invariant

- Drafts私有且immutable，分享需明確read/copy grant；validate綁精確digest及runtime/dependency fingerprint。
- Publish重驗指定snapshot，採per-operation receipts/task revoke；label與不同digest衝突拒絕。
- Publish與Project instance commit是兩個明示操作，無跨store atomicity宣稱；後者失敗時保留原ACL的artifact/receipt，不自動掛入Project或刪除published version。
- Draft/prepared artifacts有count/bytes/lifetime限額；published store滿拒新，刪除另須授權與live-pin檢查。

## Visual retiming invariant（v3）

- 保留既有timelineTime/sourceTime/clipFraction意義。新增moduleTime（模組內容時間，秒）、moduleContentSpan（有限正長內容區間）、modulePhase（相對該內容區間的比例）與moduleTimeMap（呼叫端時間→內容時間的明示映射）。不得把moduleTime當sourceTime或悄悄改ClipKey.at。
- 播放時長與內容span分離；固定正倍速與平滑正速度曲線改變播放映射，不丟棄內容span。單純改內容長度與改播放速度必須是不同intent。
- 所有視覺子內容在同一個已解析module clock下取樣；父映射與child映射按明示順序組合。Identity child map保持父時間關係；映射必須有限、可驗證、正向單調且在宣告範圍，不默認reverse/freeze。
- 文字/遮罩/動畫取modulePhase；葉媒體再經明確module-clock adapter與既有engine source_time_at求sourceTime，不重寫srcStart+speed近似公式。新版node/profile與舊reviewed M2 v1的差異必須明列，不能把新phase意義偷偷塞入舊schema。
- Stagger仍是明示motion offset，Curve域外hold、VisibilityWindow半開；用來安排字卡的delay不等於額外media retime。完整模組改速由moduleTimeMap統一驅動。
- composition-surface固定[0,width)×[0,height)，外部透明、v1 overflow clip；child不自動fit parent，expand/autogrow未支援則拒絕。
- Column-vector placement=T(position)·T(pivot)·R(angle)·S(scale)·T(-pivot)，deg、y-down正角順時針；child先求值/裁切，再placement，最後parent裁切。
- 不暗中量化canonical start/span/keys。M2新版須明訂rational output samples、映射後sourceTime的deterministic PTS/frame選擇與邊界/refusal規則，涵蓋慢速與不同FPS的合法情況；exact意義是符合宣告選幀契約，不等於optical-flow補幀。
- M3沿既有linkage membership/trigger範圍讓被包含模組一起改速，不因module kind略過；new module-main transport採versioned exact-rational floor/cap/containment。未採新feature的ordinary專案保持原policy；受影響ordinary clips保留typed timing feature，不以main是否仍存在決定保存語意。Trim/split等未決module操作仍需明確scope。
- 新Time128、root placement、timed call、leaf、instance與record版本明示；舊i64 records不能被outer envelope重新解釋。Storage-valid不代表所有checked arithmetic/資源/engine邊界必可執行，超界須diagnostic而非猜測rounding。
- 原始rational可保持；只有decimal來源不能猜回frame fraction。新rational constant與新版wide-F64 curve的duration derivation分開固定，不宣稱flat curve與constant採樣必等價。
- Feature-bearing輸出按共用effective sample/origin與half-open interval求extent，再與不變的legacy contribution合併供video/audio local endpoint；不保證每個短片段都有sample。
- 不包含光流、shutter blur、模組音訊/保音高、reverse或freeze；若需擴充另行決策。
- 文字未來須先font resolution/shaping/layout，再cluster/word motion；WordRect不是完整glyph animation。

## Multi-agent invariant

- Host task registry不放Project/undo。Task dependencies指定artifact/receipt identities，不以「前項退出」假裝成功。
- Mode off拒絕新增worker dispatch，保留single-agent authoring。On仍需authorized executor與獨立egress/費用授權。
- 候選v1 trusted broker＋restricted MCP/tool worker；不能強制限制的adapter不得用prompt承諾冒充。不宣稱OS級防禦同UID惡意程序或不可信broker。
- 每個worker有實際獨立execution context與可信/明示來源的事件。取消/失聯後晚到結果拒絕；resource permit直到實際工作結束才釋放。
- CPU/decode/GPU/export/cache分開admission；外部成本/資源是executor承諾/回報，不冒充provider硬上限。
- Presence以document/epoch/task與semantic anchors表示、過期清除、不搶user playhead；區分proposed/running/committed。
- Speedup比較等品質/同資料與總資源限制的end-to-end serial vs parallel（包含LLM、等待、整合、衝突、render/review），不發明40%門檻。

## Stage allocation and validation

Owner順序與References以BOUNDARIES新family表為準；完整family target及首次交付對照參考 research整合稿的requirements-milestones.md，但每個正式change只寫自身完整可驗收子集。

M0→M1→M2→M3→M4→M5 是本輪規劃順序。Apply仍需archive/owner交接；M5 apply只依M0/M3，不必等M4。Jev保持10/12不動。

若任一Plan/critic要求改此契約：先提出amendment、列出已parked及未開始change的影響、經主審/必要user決策後統一更新版本，重跑受影響review/CLI gates；不得只修後面的名字。
