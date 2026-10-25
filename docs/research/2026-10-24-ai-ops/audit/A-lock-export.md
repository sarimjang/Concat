# Concat 專案占用/鎖定 與 輸出(export) API 盤點報告

範圍：`/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src/crates/*`（排除 `src/patches/`）。純讀檔分析，未改任何檔案。
路徑縮寫：`api`=`concat-api/src`、`host`=`concat-host/src`、`mcp`=`concat-mcp/src`、`srv`=`concat-server/src`、`exp`=`concat-export/src`、`media`=`concat-media/src`、`app`=`concat/src`。
標註：[VERIFIED-READ]=已讀程式碼確認；[VERIFIED-RUN]=實際執行指令確認；[UNVERIFIED]=推測，未以程式碼或執行證實。

---

## 0. 先決事實：你用哪種模式，結論不同

`concat --mcp` 有兩種後端（`mcp/backend.rs:30-93`）：

```
agent ──MCP stdio──> concat --mcp ──(auto)──> Window 後端: TCP JSON-RPC ──> 視窗內的 Hub ──> 唯一的 Api（單執行緒）
                                    └(退而求其次)> Headless 後端: 行程內自己的 Api（Api/Book/鎖都自成一份）
```

- 視窗模式：App 與 API 同一行程，共用 `OpenProjects`（記憶體登記表）與 `Exporter`（輸出槽）。F1 的「右下角警示說 API 正在開」就是這個模式（`Refusal::Here`）。
- Headless：獨立行程，只靠 `concat.lock` 檔互斥（`Refusal::Elsewhere`）。
- 硬體解碼只有視窗會開（見 §3），headless/CLI 等於純軟解。
- 你描述的情境（App 看得到 API 占用的警示）屬於視窗模式，下面 F1/F2 以視窗模式為主，必要處分支說明。

---

## F1：API 開著專案時，App 打不開「最近的專案」

### F1.1 現況（file:line）

兩層鎖，缺一層都不行：

| 層 | 實作 | 位置 |
| --- | --- | --- |
| 行程內記憶體表 | `OpenProjects(Arc<Mutex<BTreeMap<String, Claim>>>)`，key=正規化路徑；`Claim{holder: Window | Api, _lock}` | `api/lib.rs:146-163`（Claim 146、OpenProjects 163） |
| 認領/拒絕邏輯 | `OpenProjects::claim()`：同行程但 holder 不同 → `Refusal::Here(holder)`；沒人持有 → 試跨行程鎖 | `api/lib.rs:169-205` |
| 釋放 | `release()`（任何人都可釋放）；`Api::close` 成功後呼叫 | `api/lib.rs:579-592`、`release` `api/lib.rs:203` |
| 跨行程鎖檔 | `concat.lock`：`flock`（Windows 為 `LockFileEx` 鎖遠端 1 byte），檔內寫 `pid\nrole\nstarted_ms\n` | `host/lock.rs:84-141`（寫入文字 `lock.rs:123`） |
| 鎖持有者讀取 | `owner_in()` 只解析前兩行（pid、role），**第三行 started 已在檔內卻沒被讀** | `host/lock.rs:236-243`；`struct Owner` 在 `lock.rs:51` |
| 非阻塞探測 | `ProjectLock::holder(folder)`（共享鎖探測；目前只有測試使用） | `host/lock.rs:146-158`；僅測試呼叫 `lock.rs:277-339` |
| API 端開專案 | `Api::open` → `adopt` → `open.claim(path, Holder::Api)`；失敗回 `ErrorCode::Refused` 附說明 | `api/lib.rs:535-576`（claim 在 548） |
| **App 端拒絕開啟** | `Studio::open_project`：`claim(path, Holder::Window)`；`Refusal::Here(_)` → 回字串 `studio.projectOpenThroughRemote`（**丟棄 holder，且沒有 since/誰**）；`Refusal::Elsewhere(owner)` → 只顯示 pid | `app/studio.rs:8353-8393`（claim 8372-8376、Here 8378-8380、Elsewhere 8384-8391） |
| **警示顯示** | 三個呼叫點把 `Err` 丟給 `studio.notify(&error, true)`（右下角 toast）：Recents 點擊 `app/panes/start.rs:316-319`、Open 資料夾 `start.rs:408`/`463`（Create 路徑）；啟動參數開專案 `app/lib.rs:2432` | `notify()` 本體 `app/studio.rs:9069-9073` |
| 文案 | `studio.projectOpenThroughRemote`＝"This project is open through the Remote API"（26 個 locale） | `app/locales/en.json:745`、`zh-TW.json:745` |
| 視窗與 server 共用登記表的接線 | `Host.open_projects`、`api.share_open_projects(...)` | `app/host.rs:61,89`；`app/panes/settings.rs:629,662` |
| 已知預告 | 「live mode」(#337)：讓 agent 編輯視窗當前專案，目前未做 | `docs/MCP.md:49`、`mcp/backend.rs:9-11`、`api/lib.rs:553` |

[VERIFIED-READ] 重要細節：

1. `Api::close()`（`api/lib.rs:579-592`）**不檢查正在跑的輸出 job**；`ExportJob`（`api/lib.rs:918` 結構、`932` run）只持有 `request/masks/steadies/Arc<Cutouts>/Arc<Stabilizers>/events`，**不引用 Session 或 Api**；標題在 spawn 前就畫好（`api/lib.rs:732`）。
   → 現況下 `project.save → export.run → project.close{save:false}` 就能在輸出繼續跑的同時釋放專案；`export.status` 仍可查（Book 是 per-Api，不是 per-session，`api/job.rs:35-44`）。這是**免改碼的 workaround**，也是「快照輸出」方案的現成基礎。
   注意：此結論來自讀碼，**未實際執行驗證**。
2. API 的 edit 只在記憶體，直到 `project.save`（`mcp/protocol.rs:59` 的 INSTRUCTIONS）。App 開檔只讀磁碟，所以強制接手而不先存檔會丟 agent 的未存編輯。

### F1.2 根因 / 為何要互斥（資料一致性）

- `projects::save` 寫「整份」`concat.json`（`host/projects.rs:251-300`，tempfile+rename 原子，但是整檔取代）。兩個 Editor 各自持有完整文件在記憶體，各自 save → **後存者蓋掉前者全部改動**（`host/lock.rs:5-8`、`api/lib.rs:153-157` 都註明；audit 2026-09-23 #5）。
- `projects.rs:265-272` 明說：save 的版本排序票據（ticket）只在行程內有效，跨行程沒有序，「需要兩邊都遵守的鎖」→ 即 `concat.lock`。
- 視窗還有 autosave（`app/studio.rs:2859-2875`，變更後 1.5s 單次觸發）：若 App 與 API 同時持有同一專案，autosave 會週期性覆寫 API 的存檔。
- 所以互斥本身是對的；真正的缺口是**可見性與可交接性**：Here 路徑丟掉 holder 資訊（`studio.rs:8378`）、Elsewhere 路徑沒讀 started、兩者都沒有「接手」流程。

### F1.3 方案比較

| # | 方案 | 要改的檔案/函式 | 預估 diff | 風險 | 備註 |
| --- | --- | --- | --- | --- | --- |
| A1 | **顯示占用者資訊**：Claim 加 `since`（`SystemTime`）與 `label`；`Refusal::Here` 帶資訊；Elsewhere 解析 lock 第 3 行 `started`；toast 文案顯示「API 自 HH:MM 起占用」 | `api/lib.rs` `Claim`(146)/`claim`(169)/`Refusal`(116)/Display(127)；`host/lock.rs` `Owner`(51)+`owner_in`(236)；`app/studio.rs:8378-8391`；26 個 locale 各 +1~2 行（至少 en、zh-TW） | Rust ~40-60 + locale ~30-50 行 | 低。`Refusal` 是 pub enum，加欄位會破壞下游 match（`studio.rs`、測試 `api/lib.rs:1723-1760`）→ 需同步改 | 純資訊，不解決「打不開」 |
| A2 | **接手按鈕（僅 Here 情境）**：toast 改為 `Confirm` 對話（`studio.rs:881` 已有確認面板機制）；確認後 `host.server.hub().call(Request::ProjectClose{path, save:true})`（`srv/lib.rs:310` `Server::hub()`）→ 再 `claim(Window)` → 繼續原 open 流程 | `app/studio.rs:8353-8393`（open_project 分支）、新增 `Confirm::TakeOver` 變體（`studio.rs:2112` 一帶）、`app/host.rs`（暴露 hub）、`api/lib.rs` `not_open()`(1135) 的錯誤文字改為「已被視窗接手」讓 agent 看得懂、locale | ~90-140 + locale ~40 | **中**：(1) `hub.call` 會阻塞 UI 執行緒到 Api 執行緒空閒（`srv/hub.rs:111-131`，Api 單執行緒序列化；長呼叫如 preview.frame 會卡 UI）→ 應放工作執行緒；(2) save:true 若失敗須中止接手；(3) agent 之後的呼叫會得到 notOpen，agent 腳本需處理 | 解決 F1 主訴（視窗模式）。Elsewhere 無此能力 |
| A3 | **快照輸出 / 輸出後自動釋放**：`export.run` 新增 `releaseProject: bool`（或 `release: "save" | "discard"`）；`Api::export`建好 request 後（`api/lib.rs:764` 附近 spawn 之後）呼叫 `self.close(path, save)` | `api/message.rs` `ExportSpec`(265)；`api/lib.rs` `export`(664-772)；MCP 描述 `mcp/tools.rs:431`（schema 由 serde 型別自動生成，欄位自動出現，但手寫 description 要補） | ~25-45 + 測試 ~50 | 低～中：[UNVERIFIED] 視窗與 API 各有一份 `Cutouts`/`Stabilizers`（只共享 exporter 與 open_projects，`settings.rs:661-662`），輸出中視窗重新開檔並觸發遮罩分析時，兩邊可能同時寫同一個 mask cache | 與 F2 的 timelineId 搭配最順：agent 一次呼叫完成「指定時間軸→快照→釋放」。免改碼 workaround 見 F1.1 第 1 點 |
| A4 | **唯讀開啟**（視窗以唯讀方式開被 API 占用的專案） | `app/studio.rs` 需新增唯讀旗標，並關閉：autosave（`2816/2859`）、開新專案時 `save_and_release`（`8361`）、proxy sweep（`8406-8419`，會刪檔）、所有編輯指令入口；lock 層要新增共享鎖模式 | ≥200 行，橫跨 UI | **高**：`Session` 沒有唯讀概念（`rg read_only` 於 session.rs/studio.rs/projects.rs 無結果）；漏關一個寫入路徑就是資料損毀；顯示的是磁碟舊版，使用者可能誤以為是最新 | 不建議 |
| A5 | **Live mode (#337)**：第三個後端，讓 agent 直接編輯視窗當前專案 | `mcp/backend.rs`、`app/studio.rs`、新協定 | >500 行 | 高 | 長期正解，已被官方列為計畫，非本次範圍 |

### F1.4 建議

1. 立即：用免改碼 workaround（`save → export.run → close{save:false}`），並在 agent 的 SOP 寫明。
2. 短期（一個 PR）：**A1 + A3**（資訊可見 + 輸出後釋放），低風險、直接消除「輸出期間 App 打不開」。
3. 中期：**A2**（接手），僅視窗模式；Elsewhere 只顯示 pid/role/since，不嘗試跨行程交接（無 IPC，且 `--mcp auto` 在視窗開著時本來就會選 Window 後端，headless 衝突較少見）。
4. 不做 A4；A5 等 #337。

### F1.5 需要的測試

- `host/lock.rs` tests（`lock.rs:277-339`）：新增 `owner_in` 解析第三行 started 的測試（含舊格式只有兩行的相容）。
- `api/lib.rs` tests（`1723-1760`，現有 `claim`/`holder`/`release` 測試）：Here 帶 since/label；close 後 claim 成功；A3 的 `export.run{releaseProject}` 後 `holder()==None` 且 `export.status` 仍回 running→done。
- `concat-server` `json.rs` tests（約 `640-840`）：透過 RPC 走 A3 全流程。
- `concat-mcp/tests/e2e.rs`：`export_start`(`e2e.rs:272`) 帶新參數 → `export_wait`(`e2e.rs:280`)。
- A2：app 層無現成 UI 測試範本 [UNVERIFIED 是否可自動化]，至少為「接手流程」寫 studio 層的單元測試（claim→takeover→claim）。

---

## F2：輸出 API（timeline、佇列、完成通知）

### F2.1 現況（file:line）

| 項目 | 位置 |
| --- | --- |
| RPC 方法定義 `export.run{path, ...ExportSpec}` | `api/message.rs:205`（`ExportRun`，spec `#[serde(flatten)]`）；`export.cancel` 同檔 ~214；`export.status` ~223 |
| `ExportSpec` 欄位：`output,crf,preset,width,height,rateNum,rateDen,codec,tenBit,colorRange,hdr` — **沒有 timelineId** | `api/message.rs:265-309` |
| 回傳 `Started{job,path,output}` | `api/message.rs:394` |
| `JobStatus{state,stage,frame,total,fraction,...}`、`JobState{Running,Done,Cancelled,Failed}` | `api/message.rs:420`、`~405` |
| 分派 | `api/lib.rs:476-481` |
| `Api::export()` 本體 | `api/lib.rs:664-772`：`writable`(665)、`session.project().active().clips.is_empty()`(666-672)、`session.settings()`(`api/lib.rs:~675`)、`session.video().color_space`(~695)、遮罩/穩定請求(~716-730)、標題(732)、`export::request(session,…)`(~735)、`exporter.begin()`(740-742，忙碌則 `ErrorCode::Busy`)、`jobs.mint()`、`book.start`、spawn 執行緒(~762-771) |
| 執行緒內工作 `ExportJob::run`：遮罩分析→穩定分析→`export::run`→發 `Event::ExportDone/Failed` | `api/lib.rs:932-962` |
| job registry `Book`（running map、states、finished 保留 32 筆） | `api/job.rs:29-57`；`Book::record` 由 Api 建構時包進事件 sink（與呼叫端 closure 無關，headless 傳空 sink 也會更新）→ `api/lib.rs:282-291` |
| job id 產生 `j1,j2…`（per-Api 計數） | `Jobs::mint` `api/lib.rs:890-895` |
| 輸出槽 `SingleFlight`（同時一個，第二個回 "already running"） | `host/jobs.rs:15-57`；`Exporter` `host/export.rs:~130-155`；API 與視窗共用 `share_exporter` `api/lib.rs:349`、`settings.rs:662` |
| 進度回報：渲染中每 15 幀或每 1 秒一次 | `exp/lib.rs:1882-1893`（`progress_due`）；轉成 `Event::ExportProgress`（`api/message.rs:36 一帶`、`rpc` 轉通知 `api/rpc.rs:123-130`） |
| MCP `export_start`（對應 `export.run`，描述寫「active timeline」） | `mcp/tools.rs:427-433` |
| MCP `export_wait`（長輪詢：每 250ms 呼叫 `export.status`，預設 60s、上限 600s，並發 `notifications/progress`） | `mcp/tools.rs:30-36`、`export_wait` `tools.rs:821-880`、進度通知 `mcp/protocol.rs:425-447` |
| `selectTimeline` 屬 view-state：不入 undo、**但會存進文件**（`activeTimelineId`） | `project/commands/mod.rs:1001-1008`、`commands/timelines.rs:134-146`、`project/doc.rs:357` |

### F2.1b 根因

- 無法指定時間軸：`ExportSpec` 沒有欄位（`api/message.rs:265`），且 `Session::flattened_clips()` 寫死傳 `None`（`host/session.rs:306`）；其餘 `.active()` 綁定見 F2.2。
- 無法排隊：`Api` 是單執行緒且沒有計時器，只在收到 Task 時動作（`srv/hub.rs:6-11`），沒人能在 job 結束時自動叫起下一個；輸出槽只有 `SingleFlight` 的「忙碌即拒絕」（`host/jobs.rs:38-48`）。
- 視窗模式 MCP 收不到完成事件：RPC 已推播事件，但 `srv/client.rs:8-10` 把事件讀過即丟。
- MCP 唯一的主動回報面是 `export_wait`，且是呼叫端發起、上限 600s（`mcp/tools.rs:33-36`）。

### F2.2 確認：真的無法指定 timeline？

**確認無法**。[VERIFIED-READ]

- `ExportSpec` 無對應欄位（`api/message.rs:265-309`）；`rg "timeline_id|timelineId" concat-api/src concat-mcp/src concat-server/src` 唯一命中是 `timeline_background` 工具（`mcp/tools.rs:344`），與輸出無關。
- 底層其實早就支援：`flatten_timeline_in(project, timeline_id: Option<&str>, dir)`（`exp/flatten.rs:37`，`pick_timeline` `flatten.rs:200-208`），但 `Session::flattened_clips()` 寫死傳 `None`（`host/session.rs:306-311`）。
- 其餘仍綁 `active()` 的輸出路徑共 6 處：
  `host/session.rs:177-186`（`settings()`）、`session.rs:189-191`（`video()`）、`api/lib.rs:666`（空檢查）、`host/titles.rs:228`、`host/cutout.rs:163`、`host/stabilize.rs:93`。
- 因此 agent 現行流程「`edit.apply{op:selectTimeline}` + `project.save` + `export.run`」確實會**改動磁碟上的 activeTimelineId**（view-state 但有存檔）。

### F2.3 方案：新增 `timelineId`

做法（最小改動，符合「少新增抽象」）：

1. `ExportSpec` 加 `#[serde(default)] pub timeline_id: Option<String>`（`api/message.rs:~300`）；MCP schema 由 serde 型別生成（`mcp/schema.rs`），工具自動多出欄位；只有手寫 description（`mcp/tools.rs:431`「active timeline」）要補。
2. `Api::export`：未知 id → `ApiError::invalid`；有 id 時 `let mut pinned = session.project().clone(); pinned.active_timeline_id = id;`（`Project.timelines: Vec<Arc<Timeline>>`，`project/model.rs:2609-2616`，clone 便宜）；之後 `settings/video/空檢查/標題/遮罩/穩定/flatten` 都改吃 `&pinned`。
3. `host/export.rs:62 request(session, …)` 改收 `(project, settings, video, flattened_clips)` 或加 `request_for(&Project,…)`；`Session::flattened_clips_of(&Project)`。
4. 不寫入文件，所以 agent 不再需要 selectTimeline+save。

- 預估 diff：Rust ~60-90 行（message.rs ~6、api/lib.rs ~35、host/export.rs ~15、session.rs ~10、MCP 描述 ~3）+ 測試 ~80 行。
- 風險：低。向後相容（欄位可選）。需注意色彩空間/幀率取該 timeline 自己的 `video`（`session.video().color_space` 目前是 active 的）。
- 測試：`host/tests/export.rs`（已有 `flattened_clips` 比對測試 `export.rs:608` 與 export 整合測試）加多時間軸專案、指定非 active 時間軸輸出，檢查輸出長度/尺寸；`api/lib.rs` 測試加「不存在的 timelineId → invalid」、「輸出不改 activeTimelineId」；`mcp/tests/e2e.rs`。

### F2.4 方案：輸出佇列

限制（[VERIFIED-READ]）：

- `Api` 活在單一執行緒、只在收到 Task 時動作，沒有計時器（`srv/hub.rs:6-11, 80-107`）。
- 輸出槽與視窗共用（視窗自己的輸出也用同一個槽），所以「槽空了」不一定是 API 的 job 結束造成。
- Headless 後端是同步呼叫 `api.dispatch`（`mcp/backend.rs:195-203`），沒有 Hub。

| # | 方案 | 做法 | 改動點 | diff | 風險 |
| --- | --- | --- | --- | --- | --- |
| Q1（建議） | **Api 內佇列** | `export.run` 加 `queue: bool`（忙碌時不回 Busy，改入列，狀態 `JobState::Queued` + `position`）。Api 持 `VecDeque<QueuedExport>`（保存已建好的 `ExportRequest` 快照＋masks/steadies）。出列觸發：(i) 每次 `dispatch` 開頭 `reap` 後呼叫 `drain_queue()`（headless 與輪詢自然推進）；(ii) Hub 提供 waker，`ExportJob::run` 結尾發完終止事件後 `wake()` → 往 `Sender<Task>` 丟內部 Tick（視窗模式即時推進）。`drain` 必須 `exporter.begin()` 失敗就保留（槽可能被視窗輸出占住），不能假設槽空。取消佇列中的 job：從 VecDeque 移除並 `Book.record(Cancelled)`（現行 `Api::cancel` `api/lib.rs:776` 只認 `jobs.threads` 且呼叫 `exporter.cancel()` 取消槽，需改為使用 Book 的 per-job flag `job.rs:cancel_all` 同款） | `api/message.rs`(JobState、ExportSpec)、`api/lib.rs`(export/cancel/dispatch/ExportJob)、`api/job.rs`(Queued 狀態、`start` 需區分)、`srv/hub.rs`(waker + Tick Task，~20 行)、`mcp/tools.rs:431,444`(描述) | ~150-220 + 測試 ~100 | 中：快照在入列時固定（與 A3 一致，是優點）；入列後使用者再改專案不影響；標題快照佔記憶體（Arc 幀）；Book 只保留 32 筆（`job.rs:~25`） |
| Q2 | 槽層佇列（`SingleFlight` 改成等待佇列） | 改 `host/jobs.rs`，視窗與 API 同享 | ~120 | 高：視窗輸出語意改變（目前「忙碌即拒絕」是刻意設計 `jobs.rs:5-12`），波及 UI | 不建議 |
| Q3 | MCP 層批次工具 `export_batch`（依序 start+wait） | 只改 `mcp/tools.rs` | ~60-90 | 低，但綁住 MCP 連線；RPC 客戶端用不到；多集時單次呼叫超過 600s 上限需分段 | 可作過渡 |
| Q4 | 維持現狀，agent 腳本自行串（現在的做法） | 無 | 0 | 無 | 你現在的痛點 |

建議：Q1。若想先做小的，Q3 + timelineId。

### F2.5 方案：完成通知

[VERIFIED-READ] 現況：

- **RPC 已經會推播**：每條連線在 `srv/json.rs:327-343` 訂閱 Hub；`Event`（`api/message.rs:646`）經 `api/rpc.rs:123-130` 轉成 JSON-RPC notification（method=事件 tag，如 `exportDone`/`exportFailed`）。直接連 RPC 的客戶端本來就收得到完成事件。
- 缺口 (a)：`srv/client.rs:8-10` 的 Client 把事件「讀過去並丟棄」→ 視窗模式的 MCP（用這個 Client）收不到。
- 缺口 (b)：MCP 端沒有「伺服器主動完成通知」；只有 `export_wait` 內的 `notifications/progress`（`protocol.rs:425-447`）。
- `export_wait` **本身就是你要的長輪詢**（上限 600s，`tools.rs:33-36`）。

| # | 方案 | 做法 | 改動 | diff | 風險 |
| --- | --- | --- | --- | --- | --- |
| N1（建議） | 強化 `export_wait` | 接受 `jobs: [..]` 與 `mode: "any" | "all"`；逾時回目前狀態（已有`note`） | `mcp/tools.rs:821-880` + schema | ~40-60 | 低；與 Q1 搭配，agent 一次等一整批 |
| N2 | 檔案旗標 | 輸出完成後在 `output` 旁寫 `<output>.done.json`（受 `writable()` roots 限制） | `api/lib.rs` ExportJob::run 結尾 | ~25 | 低；腳本/外部工具可用檔案監看，不需連線。會多一個檔案 |
| N3 | RPC 事件保留 | 文件化 `exportDone` 通知；補一個 `export.wait{job,timeoutSeconds}` RPC 方法（Api 單執行緒不能阻塞，需在 Hub 層實作等待，~60 行） | `srv/hub.rs`/`json.rs` | ~60-90 | 中：不能在 Api 執行緒內阻塞，要在 transport 層掛起 |
| N4 | MCP 主動通知 | Client 保留事件，MCP 迴圈轉成 `notifications/message` | `srv/client.rs`(+reader 執行緒)、`mcp/protocol.rs` | ~120-180 | 中高：[UNVERIFIED] 多數 MCP 主機不會因 server 通知而喚醒模型，實益存疑 |
| N5 | Webhook `notifyUrl` | Api 在完成時 HTTP POST | `host/Cargo.toml` 已有 `ureq 2`（`host/Cargo.toml:30`，concat-api 是否可依賴 host 的 ureq：concat-api 已依賴 concat-host，故可）；ExportJob::run 結尾 | ~70-100 | 中：SSRF/外洩（token 持有者可讓本機行程對任意 URL POST）；需限制 loopback 或白名單；`rg webhook | notify_url | callback_url` 於 api/server/mcp 無既有實作 |

建議：**N1 + N2**；N3 僅在有非 MCP 的 RPC 客戶端需要時做；N4、N5 不建議。

### F2.6 MCP export_start 的 job id 能被 RPC export.status 查到？

**是，共用同一個 registry**。[VERIFIED-READ]

- 視窗模式：MCP(Window 後端) → TCP JSON-RPC → 同一個 `Hub` → 同一個 `Api` → 同一個 `Book`；`export_start` 只是 `export.run` 的包裝（`mcp/tools.rs:431-433`）；job id 由 `Jobs::mint`（`api/lib.rs:892`）per-Api 產生。任何通過 token 的連線都能 status/cancel 任何 job，**沒有 per-client 擁有權**。
- Headless 後端：行程內自己的 `Api`/`Book`，id 也從 `j1` 開始，**與視窗的 id 會重名但互不相通**。
- 副作用：`Api::cancel`（`api/lib.rs:776`）驗證 job 存在後呼叫 `exporter.cancel()` 取消的是「槽」而非該 job 的 flag；在共用槽（視窗也會輸出）+ 佇列情境下應改用 Book 的 per-job flag（Q1 一併處理）。

### F2.7 F2 建議與改動總表

建議順序：timelineId →（搭配）A3 `releaseProject` → Q1 佇列 → N1 + N2。

| 項目 | 檔案 | 預估 diff |
| --- | --- | --- |
| timelineId | message.rs, api/lib.rs, host/export.rs, host/session.rs, mcp/tools.rs 描述 | 60-90（+測試 80） |
| releaseProject | message.rs, api/lib.rs, tools.rs 描述 | 25-45（+50） |
| 佇列 Q1 | message.rs, api/lib.rs, api/job.rs, srv/hub.rs, tools.rs | 150-220（+100） |
| export_wait 多 job N1 | mcp/tools.rs | 40-60（+30） |
| done 旗標 N2 | api/lib.rs | ~25（+20） |

測試落點：`host/tests/export.rs`、`api/lib.rs` tests、`concat-server/src/json.rs` tests（含事件順序 `json.rs:~828` 範例）、`concat-mcp/tests/e2e.rs`（`export_start` 272、`export_wait` 158/280）、`api/job.rs` tests（`Book` 狀態機：Queued→Running→Done、Queued 取消）。

---

## 3. 效能（輸出約 20 fps：1080p、VP9 webm 來源、pixelate 遮罩+疊加層、CRF18 H.264）

### 3.1 解碼

- 函式庫：FFmpeg 透過 `ffmpeg-the-third`（`media/Cargo.toml`：libavformat/codec/filter/swscale/swresample；README 稱 concat-media 是「唯一知道 FFmpeg 存在的 crate」）。入口 `Decoder::open`（`media/decode.rs:~690-760`），輸出經 libavfilter 縮放到目標尺寸後轉 RGBA。
- 硬體加速**有**，但條件多：
  - 平台預設裝置：macOS=VideoToolbox、Windows=D3D11VA、Android=MediaCodec、Linux 預設無（VAAPI 僅可手動，因 i915 曾卡死 GPU，`media/hardware.rs:28-31, 94-101`）。
  - 開關 `set_hardware_decode(true)` **只在視窗設定頁 Restore 時呼叫**（`app/panes/settings.rs:236`；全 repo 只此一處）。→ **headless MCP / concat-cli 完全是軟解**；視窗模式（API 在視窗內）整個行程繼承偏好。[VERIFIED-READ]
  - 即使開了，`hardware_wins()`（`hardware.rs:197-216`）：8-bit H.264 一律走軟解（M5 實測 CPU 比晶片+回拷快），其餘（含 VP9）才要求硬體。VP9 能否真的走 VideoToolbox取決於該 FFmpeg 建置有無 hwaccel 設定（`hardware_format()` `hardware.rs:~596-622`）；沒有就**靜默退回軟解**（`hardware.rs:44-49` 文件）。你的 VP9 實際走哪條：[UNVERIFIED]（需看 log 的 "video decode on VideoToolbox"，`hardware.rs:425-433`）。
  - **含 alpha 的 WebM 強制走 libvpx 軟解**，不走任何硬體（`media/decode.rs:584 alpha_decoder`、`703-716`，issue #429）。若你的 webm 疊加層有 alpha，這條很可能就是熱點 [UNVERIFIED 是否含 alpha]。
  - 硬體解出的幀要 `av_hwframe_transfer_data` 拷回記憶體，尚無 zero-copy（`hardware.rs:51-57`）。
  - 軟解的 libavcodec 執行緒：frame+slice 執行緒、`thread_count = options.threads`(預設 0=自動)（`decode.rs:868-880`）。
- 輸出路徑對每個 clip 開一個 paced decoder，一幀拉一幀（`exp/lib.rs:1699-1815`）；變速/倒放的 clip 走 `ReaderPool` 逐幀 seek（`lib.rs:~1708-1745`）。

### 3.2 編碼

- H.264 在桌面：`encoders()` 順序 `["libx264", "h264_videotoolbox"]`（macOS，`media/encode.rs:121`），所以**用 libx264（軟編）**，且刻意如此（註解 `encode.rs:96-100`：硬體 H.264 位元率較差）。輸出傳 `hardware: true`（`exp/lib.rs:1661`）只影響 HEVC/AV1（`encode.rs:126, 136-140`）。
- API 預設 preset=`medium`、crf=20（`api/lib.rs:62-64`）；你傳 crf 18。
- **強烈懷疑的瓶頸（x264 實際只用 1 執行緒）**：
  - `EncodeOptions.threads` 文件寫「零＝讓它數核心」（`encode.rs:285-288`），但程式只在 `threads > 0` 時才設 `thread_count`（`encode.rs:700-702`）；為 0 時 AVCodecContext 保持 FFmpeg 預設。
  - [VERIFIED-RUN] 本機 `ffmpeg -h full`（`/opt/homebrew/bin/ffmpeg`）顯示 `-threads ... (default 1)`；decode.rs:868-873 的註解也說「libavcodec 的 API 不告知就單執行緒」。x264 自己的預設是自動(0)，而 Concat 只在 `threads > 0` 時才寫 `thread_count`（`encode.rs:700`），永遠不會寫 0；因此不論 wrapper 的判斷式怎麼寫，x264 收到的都是 context 預設的 1。結論：Concat 的 x264 以單執行緒執行（由上述三項事實推得，非猜測）。
  - [VERIFIED-RUN] 外部對照（非 Concat 本身）：`ffmpeg -f lavfi -i testsrc2=size=1920x1080:rate=30 -frames:v 60 -c:v libx264 -preset medium -crf 18 -threads 1 -f null -` → 約 9 fps；`-threads 0` → 約 30 fps。`testsrc2` 是合成畫面（高頻雜訊，比實拍難編），且此數字只含編碼+來源產生，故 9 fps 低於你整條管線的 20 fps 並不矛盾；能確立的是方向（單緒 vs 多緒差數倍），不是比例。這是**最高價值的修正**：在 `encode.rs:700` 對軟體編碼器明確 `thread_count = 0`（~3-6 行）。實際對 Concat 輸出的加速幅度 [UNVERIFIED，需實測]。
- RGBA→YUV 轉換用 swscale，在輸出執行緒內同步做（`encode.rs:1371 scaler`、`1604-1660 write_frame`）；swscale 是否多緒 [UNVERIFIED]。

### 3.3 Render 是否單執行緒管線

是，**幀迴圈是單一執行緒、完全序列**（`exp/lib.rs:1699-1880`）：

```
for frame in 0..total:
   per layer: decoder.next_frame()      (解碼，僅 libavcodec 內部多緒)   lib.rs:~1790
   composite_treated -> GPU draw + 讀回  (render_and_read: 一次 submit、一次 poll(Wait))  lib.rs:1834 / render/gpu.rs:3658
   encoder.write_frame()                 (swscale + x264)                lib.rs:1863-1865
```

- 沒有解碼預取執行緒、沒有編碼執行緒、沒有雙緩衝讀回；GPU 讀回在每一幀都等待完成（`gpu.rs:1435-1442` `wait`、`3658` 起）。三段時間相加而不是重疊。
- 可平行化的點（皆為 [UNVERIFIED] 的預期，需 profiling）：
  1. 編碼獨立執行緒 + 有界 channel（`Encoder::write_frame` 是 trait 方法 `encode.rs:28`，邊界清楚）。
  2. 各 clip 的 paced decoder 彼此獨立（`HashMap<ClipId, Decoder>` `lib.rs:~1691`），可預取下一幀。
  3. GPU 讀回雙緩衝，讓第 N 幀讀回與第 N+1 幀繪製重疊。
  4. 時間軸分段並行輸出再 concat（改動最大，也最容易受 transition/效果時間偏移影響）。
- 遮罩(pixelate)/疊加層屬於 GPU 效果鏈（`passes_at` `exp/lib.rs:1900`、cutout `job.cut` 在 CPU 上對解碼幀處理 `lib.rs:~1770`）；若 pixelate 遮罩走 cutout/CPU 路徑會更慢，是否如此 [UNVERIFIED]。
- 先量測再動：`export: drawing on <adapter>` 有 log（`lib.rs:~1621-1627`）；建議加 per-stage 計時（decode/composite/readback/encode）再決定投資 1~4 哪一項。

### 3.4 效能建議（依 CP 值）

1. 修 `thread_count`（~5 行，預期最大單點收益）。
2. 確認執行模式：用視窗模式（硬解開啟）而非 headless；`concat_version` 工具會顯示 `mcp.mode`。
3. 檢查 VP9 來源是否含 alpha（含 alpha → libvpx 軟解）。
4. 加分段計時 log，之後評估編碼執行緒化（~100-150 行）。

---

## 4. 搜尋紀錄（找不到/確認不存在的項目）

- 唯讀開啟：`rg -i "read_only|readonly|read-only"` 於 `app/studio.rs`、`host/session.rs`、`host/projects.rs` → 僅註解/測試命中，無此功能。
- Webhook/回呼：`rg -i "webhook|notify_url|notifyUrl|callback_url|reqwest|ureq|hyper"` 於 concat-api、concat-server、concat-mcp、host/api/server 的 Cargo.toml → 無既有 webhook；`ureq` 僅 host 用於抓模型。
- 輸出佇列：`rg -i "export.*queue|queue.*export|VecDeque"` 於 `api/src`、`host/export.rs`、`host/jobs.rs` → 只有 Book 的 finished 列表使用 VecDeque，無輸出佇列。
- 輸出 timelineId：`rg "timeline_id|timelineId"` 於 `api/src`、`mcp/src`、`srv/src` → 與輸出無關。
- 已搜目錄：`concat-{server,api,mcp,export,project,host,media,render,cli}`、`concat`（App）；排除 `src/patches/`。
- 未實跑 Concat 本身（未啟動 App、未量測實際輸出 fps）；所有「Concat 內部」效能結論皆為讀碼推論，只有 ffmpeg 外部對照為實測。

## 5. 風險/未解

- 免改碼 workaround（輸出中 `project.close`）為讀碼結論，未實跑。
- 視窗與 API 各有一份 `Cutouts`/`Stabilizers`，輸出期間視窗重開專案可能同時寫 mask cache：[UNVERIFIED]。
- `hub.call` 阻塞 UI 執行緒的問題需在 A2 實作時處理。
- 26 個 locale 的缺字 fallback 行為（缺 key 時是否退回 en）未驗證：[UNVERIFIED]。
- `Api::cancel` 目前取消「槽」而非特定 job（`api/lib.rs:776`），引入佇列前必須改。
