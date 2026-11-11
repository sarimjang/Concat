## Context

`OpenProjects` 與 `concat.lock` 已避免兩個 holder 同時儲存 `concat.json`，但 UI 只看到固定拒絕文字。跨行程 lock file 已寫第三行 started milliseconds，`Owner` 卻只讀 pid／role；同行程 `Claim` 也不記開始時間。視窗選取另一個專案時會先保存並釋放目前專案，再嘗試 claim 目標，因此 claim 失敗會把使用者留在「沒有專案」狀態。

輸出工作持有專案快照，可在 API session 釋放後繼續。輸出事前分析與視窗自動分析各有自己的 `Cutouts`／`Stabilizers` registry；目前的 `SingleFlight` 只保護單一 registry。mask 直接寫正式 PNG，stabilization 共用 `motion.part` 且以 read-merge-write 更新，無法抵抗另一個 registry 或行程同寫。

## Goals / Non-Goals

**Goals:**

- 使用者能看懂專案由誰、從何時占用，並安全接手同一視窗內嵌 API 的 session。
- 接手不遺失 API 的未儲存編輯，也不讓視窗與 API 同時持有專案。
- 目標 claim 或接手失敗時，視窗原本開啟的專案保持不變。
- cutout／stabilize 同一 cache key 在同行程多 registry與跨行程下都只有一個 writer；等待者重讀完成結果。
- cache 的正式檔只在完整寫入後可見；中途終止留下的暫存檔不影響讀者或下一個 writer。

**Non-Goals:**

- 不強制解除另一個活著行程的 OS lock。
- 不新增唯讀開啟、不改 export snapshot/release 決策。
- 不改 mask、motion 的正式檔名、cache key、模型選擇或分析演算法。
- 不將鎖機制擴張到 Enhance、Reverse、Frames 等其他 cache。

## Decisions

### 占用資訊用一個可序列化 owner 形狀傳到底

`Owner` 擴充 `started_ms: Option<u64>`；跨行程從 `concat.lock` 第三行讀取。同行程 `Claim` 在成功 claim 時記錄同一種 epoch milliseconds。`Refusal::Here` 攜帶完整 owner，而不是只帶 `Holder`；`Refusal::Elsewhere` 繼續使用 lock owner。UI 接收 role、pid、started_ms，負責本地化顯示。

替代方案是 UI 在拒絕後自行讀 `concat.lock`。這拿不到同行程 API 的資料，還會在 UI 重做 lock parser，不採用。

### 先取得目標，再釋放目前專案

一般開啟流程先 claim 目標；claim 成功後才保存並釋放目前 session。保存失敗時釋放剛取得的目標 claim，原 session 保留。目標 session 建立失敗也釋放目標 claim。這避免目前實作在目標被占用時先把畫面上的專案關掉。

### 只允許接手同一行程的 API holder

`Refusal::Here(Api)` 顯示「接手」；`Here(Window)` 仍是程式錯誤／重入，不提供動作；`Elsewhere` 只顯示 pid、role、開始時間與關閉另一行程的指引。

接手動作在 worker thread 透過 embedded server `Hub::call(ProjectClose {save:true})` 執行，不能阻塞 UI thread。成功回覆後回 UI thread重新 claim 目標，再走正常開啟流程。任何 API save/close error 都顯示且不改 holder。

不新增 `project.takeover` RPC：現有 `project.close{save:true}` 已有正確的 save-before-release 原子順序；takeover 是視窗編排，不是遠端 caller 可以強制執行的新權限。

### Cache lease 同時處理同行程與跨行程 writer

新增以 canonical cache directory 為 key 的 `AnalysisLease`：

- 行程內先經 process-global keyed mutex／condition variable 排隊，避免同一行程的兩份 registry 互相依賴平台 lock 的同 PID 語意。
- 取得行程內席位後，開啟 cache directory 內固定的 `.analysis.lock` 並取得 OS exclusive lock；鎖檔保留在磁碟，只靠 handle drop 釋放，避免刪除/recreate identity race。
- 等待每 50 ms 檢查取消旗標；取消不取得 lease。
- lease 涵蓋 model 選擇、missing 重算與整個該 cache key 的分析寫入。等待者取得 lease 後重新 open store／motion 並重算 outstanding；已完成的格子不重做。

鎖粒度是每個 mask store（media + subject）或 stabilization store（media + analysis version），不同素材／subject 仍可並行。

替代方案是讓視窗與 API 共用同一 registry。它只能解同行程，無法處理 headless 與視窗兩行程在 lock 釋放後同寫，不採用。

### 正式 cache 檔以同目錄唯一暫存檔 atomic publish

mask PNG 先寫 `<millis>.png.part-<pid>-<counter>`，flush 完成後 rename 成 `<millis>.png`；`times` 與記憶體 cache 只在 rename 成功後更新。正式 PNG 本身就是完成標記，讀者不掃 `.part-*`。

motion 寫 `motion.part-<pid>-<counter>`；在 lease 內從最新正式 `motion` 建立/合併結果後 atomic rename。失敗刪除自己的 partial，不碰其他 writer 的檔案。取得 analysis lease 後，立即刪除該 cache 目錄頂層所有 `.part-*`：只有持 lease 的 writer 會在此目錄寫 partial，所以此時看到的 partial 必然來自已中止的 writer。筆刷資料寫在 `strokes/` 子目錄，不在清理範圍。讀者一律忽略 partial，正確性不依賴清理成功。

`model` 檔也在同一 lease 內更新；不同模型不可能同時 clear/write 同一 store。

### 測試以兩份 registry 與兩個 process 驗證，不只測 helper

同行程整合測試建立兩個 `Cutouts` 或 `Stabilizers`，同時要求同一 cache key，使用 barrier 放大競態；斷言只發布完整檔、結果包含兩邊要求的範圍且沒有 partial 被讀取。

跨行程測試由同一 test binary 的 child mode 啟動兩個 writer，驗證 OS lease。另以 writer 在 publish 前終止，驗證正式檔未出現、下一 writer 可完成。

同行程中，另一份 registry 持 lease 的分析仍在進行時，它留下的 running 標記帶本行程 pid；`Tripwire::tripped` 只有在本行程沒有持有該目錄 lease 時，才把本行程 pid 的標記視為 crash。否則視窗會跳過自動分析並顯示假的「已略過」通知。`concat-host/tests/analysis_handoff.rs` 以兩份真實服務驗證此情境。

`verify-concat` journey 一次只能驅動一個 headless engine、不能操作視窗，因此跨行程競爭由 cargo 跨行程測試證明，視窗接手由 human-verify checkpoint 證明（tasks 5.4）。

## Implementation Contract

- **Behavior**：被 embedded API 占用的專案顯示 owner 與開始時間；使用者按接手後，API 先保存並關閉，視窗才開啟。另一行程占用時不提供強制接手。目標開啟失敗不關閉目前專案。
- **Interface / data shape**：`concat_host::lock::Owner { pid: Option<u32>, role: String, started_ms: Option<u64> }`；同行程 refusal 攜帶相同資訊。API wire 的既有 `project.close{path,save:true}` 不變。UI 新增 handoff dialog 狀態與本地化文字，但不新增公開 MCP tool。
- **Cache protocol**：每個 cache directory 一個 `.analysis.lock`；partial 名稱含 pid 與行程內 counter；正式 mask／motion layout 不變。只有持 lease 的 writer可 set model、clear、put mask 或 publish motion。
- **Failure modes**：API save/close、Hub unavailable、claim retry、session open 或 cache lease 失敗都向呼叫端／UI 顯示；不靜默接手。等待 lease 可取消。partial write/rename 失敗不更新 in-memory completion，並清理自己的 partial。
- **Acceptance**：API 未儲存編輯在接手後存在於視窗文件；API 再操作回 not-open；claim 全程最多一個 holder。同行程與跨行程雙 writer、writer crash、不同 cache key 並行測試通過；mask PNG 均可解碼、motion covered ranges 不遺失。workspace、golden、project ownership journeys 與 export/cutout/stabilize journeys 通過。
- **In scope**：project ownership owner/refusal shape、Studio open/handoff flow、embedded Hub worker call、cutout/stabilize cache writer coordination與 atomic publish。
- **Out of scope**：跨行程強制 takeover、export release 改動、分析演算法、其他 cache。

## Risks / Trade-offs

- 長片分析會長時間持有單一 cache key lease；同 key 的第二個分析等待，但不同 key 不受影響。量測等待時間與取消延遲，確認 50 ms 輪詢足夠。
- lock holder crash 會留下 `.analysis.lock` 與 partial 檔；OS lock 自動釋放，正式讀者忽略 partial。下一個取得 lease 的 writer 會清掉殘留 partial；正確性不依賴清理成功。
- 接手需要 background Hub call 與 UI 回呼，若視窗在等待時關閉／切換，回呼必須以 request token 或目標 path 驗證仍是同一次操作。
- Windows rename 對已存在目標與檔案分享模式較嚴格；atomic publish helper 要用既有跨平台 replace 慣例或先在 lock 內安全替換，並有 Windows-compatible 測試語意。

## 修訂紀錄（2026-11-11）

- **Supersedes**「開啟 store 時 best-effort 清理過期 unique partial（以時間／owner 判斷）」→ 改為「取得 lease 後清除該目錄頂層全部 partial」。依據：lease 保證取得時沒有其他 live writer；實作即為此規則（tasks 4.4）。
- **Supersedes** tasks 5.2 的「雙行程 cache contention journey 與 takeover window journey」→ 改為 cargo 跨行程測試加 human-verify checkpoint（tasks 5.4）。依據：現有 journey 工具不支援兩個 engine 與視窗；經 user 同意。
- 接手回覆以每次請求的號碼（`Studio.takeover`）驗證，取代只看 project epoch（tasks 2.5）；目標 session 先載入再釋放目前專案（tasks 2.4）。
