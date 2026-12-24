# dependency-rights-v1：誰可以引用已發布的模組

任務1.7。Owner於2026-12-23選定規則：**自己發布的可以直接引用，但新模組的可讀對象不能比原模組更廣；別人的模組不能引用。** 屬權限規則，工程Tier 3。追蹤單concat-y94。

## 1. 現況

`Workspace::check_dependency_rights`只查`dependency_rights`表，而這張表在正式入口沒有任何寫入者。任何引用其他definition的模組（`compound.call`、`timedCall`、`repeat`）經API或MCP都會在`validateDraft`得到unauthorized。發布紀錄也沒有記下發布者。

## 2. 規則

對closure中root以外的**每一個**definition逐一判斷，不只直接引用的那一層：

1. `dependency_rights`表有（呼叫者, digest）的項目時，只依該項目判斷，行為同現況。項目可以用來拒絕，不因下一條而放行。
2. 沒有項目時，以下全部成立才放行：
   - 該digest有發布紀錄，且發布者就是呼叫者；
   - 呼叫者在該紀錄的ACL內；
   - 發布時，target的`audience`是該紀錄ACL的子集。`validateDraft`沒有target，不檢查這一項。
3. 其餘一律拒絕。未發布、只以resolver附上的definition也拒絕，要先發布。

`prepare_publish`與`commit_publish`各檢查一次，使用同一個函式。

**發布者**：第一次**成功**建立該digest紀錄的principal。`Workspace`增加`publishers: BTreeMap<String, Principal>`，只在`commit_publish`尚未有紀錄的分支、與紀錄同時寫入，之後不變；任何失敗路徑都不寫。相同digest再次發布只得到label，不改發布者，也不改ACL。它在`rotate_epoch`後保留。

- 不從ledger推導：ledger在換epoch時清空，且operationId由呼叫者自訂，兩人可以相同。
- 不放進`PublishedRecord`：那會改變`module.readPublished`的回傳，並讓讀者看到發布者是誰。

Principal以完全相等比較。Owner與被委派者是不同的principal，被委派者不能引用Owner發布的模組，反之亦然。

## 3. 看不見的紀錄視為不存在

`merged_resolver`目前把所有人的發布紀錄都交給驗證，不可讀的模組因此會以型別錯誤透露自己的參數。改為只加入呼叫者看得到的紀錄（在ACL內，或`dependency_rights`項目允許`can_read_use`），以及這些紀錄的closure。看不到的回missingDependency，與不存在的digest相同。可見集合一律以呼叫者計算，不是draft的擁有者；`create_draft`、`transform`、`validate_draft`、`prepare_publish`四處都適用，`commit_publish`沿用prepare時的集合。

這項承諾只及於引用。發布相同內容仍可得知該digest已被占用，前提是對方已持有完整內容，本版接受。

呼叫者自己以resolver附上的definition照常使用；既有的digest核對不變，內容與digest不符仍拒絕。

## 4. 錯誤訊息

新增變體`ModuleError::DependencyRefused(String)`：`code()`回`scopeViolation`，API對應unauthorized並原樣帶出訊息。既有的`ScopeViolation`與它的固定字串不變。

訊息要能讓呼叫者直接修正。被拒的dependency分兩組，每組的做法只寫一次；組內依digest字典序，兩組都有時以`; `連接：

| 組 | 訊息 |
|---|---|
| 規則2第一、二點不成立，或項目拒絕 | `not first published by you, or not readable by you: <digest>, <digest>…; publish each, or change it so it gets a new digest and publish that (publishing a digest again changes neither its publisher nor its readers)` |
| audience較廣 | `not readable by all of the target audience: <digest> (<principal>, <principal>…), …; publish to a narrower audience, or publish a changed copy of each to this audience (publishing the same digest again never widens it)` |

- 找不到的digest（不存在或看不到，兩者相同）在API回`missingDependency: nothing you can read has the digest <digest>; attach or publish the definition, or ingest the resource (publishing a digest again does not change who can read it)`。Digest來自呼叫者給的，或他本來就讀得到的內容。原本的固定句子不說缺哪一個，無從修正。
- 內容與digest或descriptor不符時，API只說`a definition or resource does not match the digest or descriptor it is given under`，不帶細節。
- 每組至多4個digest，其餘寫`and <n> more`；每個digest至多列2個principal，其餘同樣寫`and <n> more`。Principal的id經既有的`brief`縮短。因此整句不會超過`MAX_MESSAGE`而被從中截斷。
- 第一組對「未發布」與「別人發布的」相同，不透露是哪一種。第二組只出現呼叫者自己給的principal。

## 5. 威脅

資產：未授權者不得取得的definition內容、參數介面與內嵌資源。攻擊者：持有合法handle的其他principal，或提供錯誤參數的LLM。

| ID | 威脅 | 不變量 | TLC |
|---|---|---|---|
| T1 | 用較廣的audience發布父模組，把私有子模組帶出去 | 任何成功的發布，其audience是每個依規則2放行的dependency的ACL的子集 | no |
| T2 | 只檢查直接引用，漏掉第三層 | closure每一個都檢查 | no |
| T3 | 重複發布別人的digest，或使用相同operationId，冒充發布者 | 發布者只在第一次提交時寫入，此後不變 | no |
| T4 | 以自己的digest夾帶別人的內容 | digest由內容重新計算，不符即拒絕 | no |
| T5 | 從錯誤訊息或錯誤碼探測別人的模組 | 看不到與不存在的回覆相同 | no |
| T6 | prepare與commit之間條件改變 | commit以當時狀態重驗；發布紀錄與發布者不可變 | no |
| T7 | 他人先發布相同digest，使原作者無法讀取或引用 | 本版不阻止，因為digest就是內容的身分；原作者可改動內容取得新digest。正式入口目前只有Owner，不會發生；開放被委派者之前須重新裁定（concat-8v1） | no |

TLC為no：狀態只有「首次寫入後不變」的集合，單一執行緒持有`&mut Workspace`，沒有交錯。

**不在範圍**：

- 任何讀得到內容的人（draft的Read或Copy、發布紀錄的ACL）都能改一個值得到新digest，再以自己名義發布。本規則只限制引用，不限制複製；控制點是要不要給讀取權。
- 內嵌資源以blob digest取用，不分principal：知道digest與descriptor的人可在自己的definition宣告它。這是既有行為，記於concat-8v1，開放被委派者之前處理。
- 正式入口目前只有Owner；被委派者的情形以kernel與host測試驗證。
- 不新增授權指令，`set_dependency_rights`維持內部使用，其scope比對不變。

## 6. 驗收

| 項目 | 期望 |
|---|---|
| Owner發布Tile（audience為owner），再發布引用它的Pair（owner） | 成功；經API與MCP各驗一次，三種呼叫節點都要 |
| 同上，Pair的audience加上w1 | 拒絕，訊息列出w1；沒有紀錄、label或staging殘留 |
| Tile的audience為owner、w1；Pair為owner | 成功 |
| 三層：A（owner）、B引用A、C引用B且audience加上w1 | 拒絕，A與B都列出 |
| w1引用Owner發布且w1可讀的Tile | 拒絕，使用第一列訊息 |
| w1引用自己看不到的已發布digest，與引用不存在的digest | 回覆逐字相同（digest除外）。createDraft與transform直接測；validateDraft與preparePublish：createDraft時附resolver、之後不附；另測Owner建立父draft並分享Read給w1，由w1驗證 |
| 只以resolver附上、未發布的Tile | createDraft成功，validateDraft拒絕 |
| 以Tile的digest附上不同內容 | 拒絕，原有錯誤碼 |
| w1（在原ACL內）以相同operationId再次發布Owner的digest，再引用它 | scopeViolation；發布者與ACL不變。w1不在ACL內時為missingDependency |
| w1先發布T，Owner後發布同一digest | Owner得到收據，發布者仍為w1，Owner不能引用（T7的現況） |
| w1的發布因store fault或labelConflict失敗，Owner再發布同一digest | 發布者為Owner |
| Owner再次發布Tile並加上w1，再發布audience含w1的Pair | 仍拒絕，訊息說明重新發布不會放寬；改動Tile後發布的新digest可以成功 |
| 以明示項目prepare後，把項目改為不可用再commit | 拒絕，staging清空，沒有紀錄 |
| 發布者不在自己的ACL內 | 不附resolver時createDraft回missingDependency；附上時createDraft成功、validateDraft回scopeViolation |
| `dependency_rights`項目為不可用，而dependency是自己發布的 | 拒絕 |
| 換epoch後引用先前發布的模組 | 成功 |
| 兩組各有6個dependency被拒，audience有5個無權的principal、id為最長可能值 | 每組4個加`and 2 more`，每個digest列2個加`and 3 more`；全文未被截斷，經API與MCP相同 |
| 既有的rights測試 | 不改斷言即通過 |
| 小規模窮舉：A、B引用A、C引用B，每層3個發布者×8種audience，共24³＝13,824組，每組用新的Workspace；某層發布失敗時，其上各層仍以resolver附上並照樣嘗試 | 每次發布的結果與獨立寫的參考判斷一致；任何principal經readPublished（含closure）或prepareDelivery取得某definition，該principal必在那個definition的ACL內 |

窮舉不能證明T2與T3：每個已發布的父模組都經過同一條規則，只查最近一層也會得到相同結果，而且其中沒有重複發布。這兩項由三層與重複發布的個別測試證明。

窮舉的組合數固定，不使用亂數，在記憶體內執行，不讀寫檔案。
