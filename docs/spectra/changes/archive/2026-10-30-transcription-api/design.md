## Context

現況（2026-10-27，main 66b62671）：

- 轉錄在 `concat-speech` 的 `Transcriber::transcribe`：阻塞、一次一個（`SingleFlight`）、把整個時間窗解成 16 kHz 單聲道 f32 一次讀進記憶體，回傳 `Vec<Segment{start, end, text}>`，時間以時間窗起點為 0。沒有語言參數，多語言模型一律自動偵測，`.en` 模型固定英文。
- 只有 `concat`（GUI crate）依賴 `concat-speech`。`concat-speech` 依賴 `concat-host`，所以 host 不能反過來依賴它；它也無條件帶進 TTS 用的 sherpa-onnx。
- `concat-api`、`concat-mcp`、`concat-server`、`concat-cli` 沒有任何轉錄程式碼。出貨的 headless MCP 是 `concat --mcp headless`，在已連結 whisper 的 `concat` binary 內，但 `concat_mcp::run` 自己建 `Api`，沒有注入點。
- 視窗模式：API server 在 GUI 行程內另建一個 `Api`，只共用 exporter 與 open_projects。全 API 在一條 `concat api` 執行緒上逐一處理請求；專案準則是「會讓大家等的方法做成 job」。
- 模型：六個 ggml 模型（tiny／base／small 與各自的 `.en`），存放與下載位置由 `concat-speech` 決定（#20 model-location 之後才可調整）。設定頁的轉錄模型列只顯示「從設定頁按下的下載」的進度。
- user 的資料夾目前沒有任何轉錄模型（2026-10-27 查看，`whisper-models` 是空的）。

限制：

- BOUNDARIES #19：只擁有 `transcription`（新）與 time-mapping 的那一句；export-queue（`Book`、`JobStatus`、`export.*`）不是本 change 的。
- e5：`src/crates/concat-api/src/message.rs`、`src/crates/concat-mcp/src/tools.rs` 只能新增；`src/crates/concat-api/src/lib.rs` 也是熱點。
- 出貨的 `--profile app` 是 `panic = "abort"`：視窗模式下，轉錄路徑的 panic 會結束 user 的視窗。
- 視窗模式斷線重連會重送請求，除非列入 `resendable()` 的排除清單。
- Claude Code 的 MCP 結果：超過 10,000 token 警告，超過 25,000 token（或沒標註的工具超過 50,000 字元）就另存成檔；stdio 沒有單次呼叫逾時，主對話中超過 2 分鐘的呼叫會轉到背景。

## Goals / Non-Goals

**Goals:**

- AI 透過 MCP 對專案裡的一個 media 轉錄，拿到 `sourceTime` 秒的逐段文字，可直接交給 `captions_add` 變成字幕，或用 `timeline_map_source` 對到時間軸。
- 長錄影在背景轉錄，不卡住其他 API 呼叫，可以取消，結果分頁回傳。
- 預設用 whisper large-v3-turbo q8_0；缺模型時當下下載，視窗開著時顯示在設定頁。
- `concat-cli`、`concat-server` 不因此連結 whisper；`concat-api` 與 `concat-mcp` 的測試不需要真的模型。

**Non-Goals:**

- 照 proposal 的 Non-Goals：SRT 經 API、GUI 的其他改動、模型位置（→ #20）、繁簡轉換與提示詞、章節判斷與其他分析、字級時間戳與信心值、轉錄中先回傳部分結果、轉錄事件、視窗模式共用字幕面板的轉錄器。
- 改變 GUI 字幕面板的轉錄行為（`captions.rs` 只補 `language: None`）。

## Decisions

### 注入轉錄服務，不讓 concat-api 依賴 concat-speech

`concat-api` 定義 `Transcription` trait 與 `Api::provide_transcription`；`concat` crate 提供包住 `concat_speech::Transcriber` 的實作，在兩個地方注入：視窗 API server 的建構閉包（比照 `share_exporter`），以及 `concat --mcp headless`（透過 `concat-mcp` 新增的 `run_with`）。

- 不採「`concat-api` 直接依賴 `concat-speech`」：`concat-cli`、`concat-server`、`concat-mcp` 全部會連結 whisper.cpp 與 sherpa-onnx，違反 `concat-speech` 獨立成 crate 的理由，也讓 API 測試要能載入 ggml。
- 不採「在 `concat-speech` 加 feature 把 TTS 分開」：要改上游的 Cargo 結構，衝突面大，而且仍讓 API 依賴 whisper。
- 不採「trait 放在 `concat-host`」：host 不需要知道轉錄；放在 API 讓依賴方向單純（使用者是 API）。
- 好處：API 與 MCP 的測試用假的服務，跑得快、不用模型（Testability 優先）。

### 轉錄有自己的 job 紀錄，不用匯出的 Book

`concat-api` 新模組 `transcription.rs` 自己記錄：目前的 job（最多一個）、最近結束的 4 個 job 與它們的逐段文字、job 的執行緒。`Api::finish` 會一併等它的執行緒；`Stopper` 會一併取消它。

- 不採重用 `job::Book`、`JobStatus`、`export.status`：那是 export-queue 的 capability，`JobStatus.output` 必填，形狀是匯出的；改它會越過 BOUNDARIES。
- 不採把 `Book` 泛化：同樣碰到別人的 capability，而且收益只有這一個用途。

### 背景 job，MCP 工具預設等 60 秒

API 的 `transcription.start` 立刻回傳 job 編號，轉錄在自己的執行緒跑。MCP 的 `transcription_start` 開始後預設等 60 秒（最多 600 秒，0 不等），短片一次拿到第一頁；`transcription_wait` 用來繼續等或翻頁。這與 `export_start` 不等待不同，是 user 2026-10-27 核准的用法。

- 不採同步加上限、由 AI 切段：同步會占住唯一的 API 執行緒，取消請求排在它後面，切點的句子會斷。
- 等待用輪詢 `transcription.status`（每 250 ms，比照 `export_wait`），因為 MCP 兩種模式都收不到 API 事件。

### 逐字稿分頁，每頁最多 100 段、4,000 bytes 文字（取代「每頁 8,000 bytes 文字」）

`transcription.status` 從 `from` 開始放段落，再放一段就會超過 100 段、或文字總長超過 4,000 UTF-8 bytes 時停（至少一段），回 `count` 與 `next`。MCP 用既有的 `Outcome::json`（同一份內容放進文字與 structuredContent 各一份；文字那份是縮排過的 JSON），與其他工具一致。

- 取代原決定「逐字稿分頁，每頁 8,000 bytes 文字」：任務 2.3 依原決定實作，任務 5.3 依量測改成現在的規則。原決定只限制文字長度，並假設每段約 20 字、約 130 段一頁。2026-10-27 實測推翻這個假設：turbo q8 轉 1 小時中文語音，有一頁 465 段、每段平均只有 17 bytes 文字，時間與欄位名稱比文字本身還長；那一頁的文字副本 48,931 bytes（44,845 字元），換算約 12,700–17,300 token，只算一份就超過 10,000 token 的警告線，也接近 Claude Code 文字結果超過 50,000 字元就另存成檔的門檻。只限制文字長度時，段落越碎，回覆越大，所以加上段數上限。
- 為什麼是 100 段、4,000 bytes：拿兩份實測逐字稿離線重新分頁（scratchpad 的 `measure/replay-pages.py`；用原規則重新分頁時，每頁大小與實測逐 byte 相同），最壞一頁兩份合計約 5,600–7,800 token；1 小時中文 17 頁，10 分鐘中英混合 3 頁。用新 binary 實際重跑 10 分鐘的片子，三頁（100、100、89 段）的頁界與兩份副本的 bytes 都和離線重新分頁的結果相同。人工的極端頁（100 段、每段 13 個中文字、時間是 5 位數的秒）一份約 3,700–5,100 token，兩份合計最多約 9,000 token。若 JSON 的符號以更悲觀的每 2 bytes 1 token 計，實測最壞一頁一份約 5,900、兩份約 10,300 token：一份仍遠低於 10,000，兩份合計就沒有餘裕了。
- 換算 token 的比例是假設，Claude Code 的實際計法未查證（[UNVERIFIED]）：下限中文每字 1 token、其他每 4 bytes 1 token；上限中文每字 1.5 token、其他每 3 bytes 1 token。Claude Code 計入哪一份也未查證，所以連兩份合計也壓在 10,000 token 以下。
- 不採「以段落編碼後的 JSON 長度為上限」：頁數相近（1 小時中文 15 頁），但要懂序列化細節才看得懂規則，測試也會綁在 JSON 輸出的長度上。
- 不採整份一次回傳：2.8 小時的錄影推估有數千段，超過 25,000 token 會被另存成檔，而且不是每個 MCP client 都這樣處理。
- 不採寫成檔案再讓 AI 讀：會在 user 的資料夾留下檔案，也牽涉 headless 的寫入範圍。
- 不採精簡文字格式：要在 MCP 端另做一種輸出，換來的節省不確定，因為不知道 Claude Code 讀哪一份。

### 缺模型時當下下載，視窗走設定頁的下載流程

job 發現模型沒安裝時，先下載再轉錄（狀態 `fetching`）。服務的 `fetch` 由各模式自己實作：

- 視窗：服務把下載交給設定頁（UI 執行緒上的新訊息）。設定頁先 `refresh` 模型清單；已安裝就立刻回成功；同一個模型已在下載時，只登記等待；否則走原本的 `download()`，並記下「這次下載是 API 開始的」。所以那一列顯示進度、完成時跳「模型已就緒」、失敗時顯示原因。設定頁把 `ModelProgress`（MB）換成 bytes 轉給等待的 job，`ModelFinished` 的結果也轉過去。
- 視窗的取消：API 開始的下載，送出原本的 `ModelCancel`，`.part` 留著下次續傳（`concat_host::models` 以 Range 續傳）；user 先開始的下載不受影響，job 只是不再等。user 在設定頁停掉下載時，job 以 `failed` 結束，原因照設定頁的。取消之後、那次下載真正停下之前收到的請求，見「視窗的取消：暫緩新請求到被取消的下載結束」。
- headless：直接呼叫 `Transcriber::download_model`，進度（bytes）寫進 job 狀態；取消用 `cancel_download`。
- 副作用照舊：設定頁完成下載、而 GUI 還沒選轉錄模型時，會把它設成 GUI 的預設模型（`ModelFinished` 的既有行為），spec 已寫明。
- 不採「只在設定頁下載」或「呼叫要帶 download 旗標」：user 2026-10-27 選了「缺了就自動下載，但介面要顯示」。
- 不採由 API 自己的 `Transcriber` 下載再請 GUI 顯示：設定頁的進度只來自它自己發起的下載，另做一套顯示等於兩份狀態。

### 視窗的取消：暫緩新請求到被取消的下載結束

2026-10-28 的 `/spectra-review`（Warning）與 `/spectra-verify`（建議 2）指出：視窗模式下，job 被取消時，`cancel_fetch` 立刻結束 job 的等待並送出 `StopWaiting`，設定頁對 job 開始的下載呼叫 `cancel_download()`，而這只設定轉錄器的取消旗標。下載執行緒每讀完 64 KB 才檢查一次旗標（`concat_host::models`；連線逾時 20 秒、讀取逾時 30 秒，網路卡住時要等到逾時），在那之前那一列仍標成下載中，`ModelFinished` 也還沒回來。這段空檔開始的新 job：

- 要同一個模型：被登記成加入那次下載，拿到「download cancelled」而 `failed`。這是 bd concat-egy.5.5.1 記的情況：2026-10-27 任務 4.2 獨立驗收時在 scratch 重現，兩個請求間隔 0 µs 時 1,000 次失敗 543 次，間隔 3,000 µs 時 0 次（實測）。
- 要別的模型：設定頁開始第二個下載，但 `Transcriber::download_model` 一次只准一個（`downloads.begin`），新 job 以「a model download is already running」`failed`。

另外，`cancel_download()` 不分模型，`StopWaiting` 只看這個模型的下載是不是 API 開始的。`download()` 在工作執行緒開始前就把那一列標成下載中（`fetched = Some(0.0)`），被一次一個的規則擋下的那一列要等自己的 `ModelFinished` 才清掉；job 開始的下載結束後、它的 `ModelFinished` 處理前，user 也可能已經開始另一個下載。這兩種情況都會有兩列同時標成下載中，而轉錄器正在下載的不一定是 job 的模型。`concat-speech` 沒有提供「現在下載的是哪個模型」，看得到的只有設定頁各列的狀態。

決定：在設定頁那一端處理，因為只有它同時知道「job 不再等」與「下載真的結束」這兩個時間點。

- `StopWaiting` 只在兩個條件都成立時呼叫 `cancel_download()`：這個模型的下載是 API 開始的，而且設定頁標成下載中的轉錄模型只有它一個。`Sheet` 為此新增一個查詢：哪些轉錄模型列標成下載中。兩列同時標成下載中時不停任何下載：寧可讓 job 開始的下載照常下載完（模型會裝好），也不停掉 user 開始的下載。
- 停了一個下載之後，`Fetches` 記住它，直到它的 `ModelFinished` 回來。轉錄器一次只有一個下載，所以最多記一個。
- 這段期間收到的 `Wait`：照舊先 `refresh`；設定頁沒列的立刻回錯誤，模型已安裝就立刻回成功；其他的先暫緩，不加入也不開始下載。
- 暫緩的請求要等設定頁處理完被停下載的 `ModelFinished`，也就是清掉那一列的下載狀態（`fetched = None`）並 `refresh` 之後，才依序照一般請求處理：開始或加入下載。順序要緊：`ModelFinished` 的處理一開始就呼叫 `fetches.finished`，那時那一列還標成下載中；在那裡就處理的話，同一模型的請求會加入已經結束的下載，永遠等不到回覆。
- 暫緩中的 job 放棄等待時，只把它移出暫緩清單，不停任何下載。
- 被取消的 job 照舊立刻回報 `cancelled` 並空出名額，新的 `transcription.start` 立刻被接受；新 job 暫緩期間的狀態是 `fetching`，沒有進度。
- 取消在下載真正開始前送到（2026-10-28 第二次 `/spectra-review`，bd concat-egy.5.5.2）：`download()` 先把那一列標成下載中，再把下載排進視窗的 3 條共用工作執行緒（`concat/src/host.rs` 的 `workers`，也跑監看畫面、預讀與縮圖或分析）；轉錄器要等工作執行緒執行 `download_model`、以 `downloads.begin` 換上新的停止旗標，才有下載可停。在那之前送到的 `cancel_download()` 不做任何事（`SingleFlight::cancel` 閒置時不動作），`Fetches` 卻已記成正在停止：整個模型照樣下載完並跳出「模型已就緒」，暫緩的請求在這段期間沒有進度。補法與 headless 相同（headless 的下載進度 callback 看到 job 的取消旗標已立起，就再停一次）：`Fetches::progress` 也拿 `Sheet`，收到被停模型的下載進度、而且設定頁標成下載中的轉錄模型只有它一個時，再呼叫一次 `cancel_download()`。條件與第一次停止相同，因為 spec 要求另一列也標成下載中時不停任何下載。收得到這個模型的進度，表示它的下載已經佔住轉錄器的下載名額，這次停止一定停到它；之後每筆進度都會再呼叫一次，重複呼叫無害。`panes/settings.rs` 的 `ModelProgress` 處理照 `ModelFinished` 的做法，把 `Fetches` 暫時移出 pane 再呼叫。上限：下載在伺服器回應之後才回報第一筆進度，之後每 2 MB 一次（`concat_host::models` 的 `attempt`）；每個來源都在連線或等回應時就失敗的下載不回報進度，不會被再停一次，但它以錯誤結束，暫緩的請求最多等到各來源逾時的總和（每個來源連線 20 秒、讀取 30 秒）。
- 暫緩只針對被取消停下的下載（2026-10-28 第二次 `/spectra-verify` 建議 2，spec 已寫明）：設定頁正在下載某個模型時，不論是 user 開始的還是另一個 job 的，要另一個未安裝模型的 job 照舊讓設定頁開始它的下載，被一次一個的規則擋下，以「a model download is already running - wait for it or cancel it first」`failed`。不改成暫緩：job 要等的可能是 user 自己開始的長下載，要另做一套等待與進度顯示，不在本 change 的範圍；錯誤訊息說明了原因，呼叫者可以等那個下載結束再開始。
- 不採「讓 job 的等待延續到設定頁回覆下載已結束」（headless 就是維持 `fetching` 到下載回來）：job 的取消因此要等 UI 執行緒；關閉時 `Stopper::cancel_all` 會取消轉錄、`Api::finish` 會等它的執行緒，每一條關閉路徑都得確認不會卡在視窗的事件迴圈上。
- 不採「`cancel_download` 帶模型，由轉錄器判斷要不要停」：要在 `concat-speech` 記下正在下載的模型，等於改上游的既有邏輯（見 Risks 的「只新增欄位與表列」）。
- 驗證：`concat` 的 `Fetches` 單元測試涵蓋同一模型、別的模型、兩列同時標成下載中時不停任何下載三種情況。既有測試 `a_cancel_stops_only_a_download_the_job_started` 的情境是兩列同時下載中（user 開始的 `base` 與 job 開始的 `tiny`），實際上 `tiny` 的下載會被一次一個的規則擋下，那次 `cancel_download()` 停掉的是 user 的 `base`，所以它的情境要改成只剩 job 的下載時才放棄。user 2026-10-28 決定不重做任務 5.4 的視窗人工檢查：這次只改了 job 的請求何時交給設定頁原有的 `download()`，那一列的進度與「模型已就緒」的顯示方式沒有改。第 7 組（2026-10-28）另加 `FakeSheet` 測試：被停模型的進度會再停一次；另一個模型的進度、下載結束之後的進度，以及另一列也標成下載中時的進度都不會。user 同日也決定第 7 組之後不重做視窗人工檢查，理由相同：只改了何時再叫轉錄器停止，畫面的顯示沒有改。

### turbo q8 加進模型表，當 MCP 的預設

`KNOWN_MODELS` 在 `small` 之後加 `large-v3-turbo-q8_0`（874,188,075 bytes，SHA-256 `317eb69c…e259a1`，多語言），`models/manifest.toml` 加對應一列，`scripts/models.py --check` 要通過。Concat 釘住的 Hugging Face commit `5359861c` 已有這個檔案；鏡像沒有時，下載會依序改試下一個來源。設定頁的準確度星數：`large` 開頭的模型給最高分。MCP 省略模型時用它；GUI 的預設模型規則不變。

- 不採完整版（1.6 GB）：q8 的品質接近完整版，檔案小一半。
- 不採 q5（574 MB）：品質略降，user 選 q8。
- 模型表原本的註解寫「不提供比 small 大的，因為在 CPU 上很慢」：turbo 的說明文字要寫明「在 Mac 的 GPU 上最好，只用 CPU 時很慢」，並更新那段註解。

### 視窗模式不共用字幕面板的轉錄器

視窗 API 的服務自己建一個 `Transcriber`。共用 GUI 的 `Host.transcriber` 時，API 轉錄中 user 按字幕面板的「開始」會得到「already running … cancel it first」，而 `captions.rs` 以 `contains("cancel")` 判斷取消，面板會被靜默關閉；修它就是改 GUI，超出 #19 的例外。後果（兩個轉錄器可同時跑、模型各載一份）記為 concat-jfk。下載不受影響：視窗模式的下載一律經設定頁、也就是 GUI 的 `Transcriber`。

### 用 job 自己的取消旗標分類錯誤

`transcribe` 與 `fetch` 回傳的錯誤是英文字串。job 結束時：自己的取消旗標已設 → `cancelled`；否則 → `failed`，`error` 是那個字串。不比對字串內容（`captions.rs` 的 `contains("cancel")` 就是反例）。開始前能檢查的（沒有聲音、音軌編號、時間窗、模型、語言、忙碌）在 `transcription.start` 先擋下，回對應的 `ErrorCode`。

### 不發轉錄事件，只靠查詢

不新增 `Event` variant。MCP 兩種模式都收不到事件（視窗的 client 讀了就丟，headless 的 sink 是空的），而新增 variant 要改 `job.rs` 的 `Book::record` 窮舉比對，那是 export-queue 的程式碼。JSON-RPC 的訂閱者目前沒有轉錄的通知，記為 Non-Goal。

### headless 也先問 API 有沒有轉錄能力

`Headless::serves` 不再一律回 true：對 `transcription` 這個名字，改問自己 API 的 `version().capabilities`。這樣獨立的 `concat-mcp` binary（沒有服務）和舊版視窗用同一句拒絕，而且在送出前就擋下。其他能力的行為不變。

### 只加語言參數，不做繁簡與提示詞

`TranscribeRequest` 新增 `language: Option<String>`（`serde(default)`），GUI 傳 `None`，行為不變。代碼用 whisper-rs 的 `get_lang_id` 檢查。`.en` 模型配非 `en` 在 API 先拒絕。

- 不做繁簡轉換：user 說最後產出是繁體或英文，由 AI 撰寫，逐字稿只給 AI 讀。
- 不做 `initial_prompt`：whisper-rs 0.16 沒有 `carry_initial_prompt`，提示詞只影響開頭幾個 30 秒的段落，效果不可靠。

### 段落用 sourceStart／sourceEnd，與 captions_add 同形

逐字稿每段是 `{sourceStart, sourceEnd, text}`。MCP `captions_add` 把 `start`／`end` 當成時間軸秒數、把 `sourceStart`／`sourceEnd`（加 `mediaId`）當成素材秒數；段落若叫 `start`／`end`，AI 原樣交給 `captions_add` 時會被當成時間軸秒數，片段不在素材起點時字幕就放錯位置，而且不會報錯。

- 不採 `{start, end, text}`（與 `concat-speech` 的 `Segment` 同名、較短）：上述的靜默錯誤。
- 不採另做「轉錄並加字幕」的工具：BOUNDARIES 把它列在本 change 之外，`captions_add` 已能處理素材秒數。

### job 編號用 t 開頭，查詢可省略 job

編號 `t1`、`t2`…，與匯出的 `jN` 分開，避免 AI 把匯出 job 拿去查轉錄。`status`、`cancel`、MCP 的 `transcription_wait` 都可以省略 `job`，指最近開始的那個：視窗連線在 `transcription.start` 回覆前斷掉時，AI 不知道編號，用這個找回來。

### verify 預先放入模型，不在每次 run 下載

verify-concat 每次 run 都是新的 scratch HOME。helper 新增把檔案預先放進 run 的 HOME 的選項；tiny 模型只下載一次到共用 fixtures（核對 SHA-256），journey 從那裡放入。turbo q8 只在量速度的任務下載一次。測試語音用 macOS `say` 產生（中文台灣與英文），不放進 repo。

## Implementation Contract

#### 行為

- 有服務的 `concat` 程式：`version` 列出 `transcription`；四個 RPC 與四個 MCP 工具照 spec `transcription` 運作。
- 沒有服務的程式（`concat-cli`、獨立 `concat-mcp`）：`transcription.*` 回 `Failed`「this Concat cannot transcribe」；MCP 工具在送出前以 `Invalid` 拒絕。
- GUI：設定頁多一列 turbo；API 觸發的下載顯示在那一列與「模型已就緒」；字幕面板的轉錄行為不變。

#### 介面

`concat-api`：

```rust
pub trait Transcription: Send + Sync {
    fn models(&self, dirs: &AppDirs) -> Result<Vec<TranscriptionModel>, String>;
    fn knows_language(&self, code: &str) -> bool;
    fn fetch(&self, dirs: &AppDirs, model: &str,
             progress: Box<dyn FnMut(u64, Option<u64>) + Send>) -> Result<(), String>;
    fn cancel_fetch(&self);
    fn transcribe(&self, dirs: &AppDirs, order: &TranscriptionOrder,
                  progress: Box<dyn FnMut(TranscriptionStage) + Send>)
        -> Result<Vec<TranscriptSegment>, String>;
    fn cancel(&self);
}
impl Api { pub fn provide_transcription(&mut self, service: Arc<dyn Transcription>); }
```

RPC（`message.rs` 只新增 variant；欄位 camelCase）：

| 方法 | 參數 | 回覆 |
| --- | --- | --- |
| `transcription.models` | — | `{models: [{id, label, bytes, englishOnly, installed}], default}` |
| `transcription.start` | `path, mediaId, audioStream?, sourceStart?, duration?, model?, language?` | `{job, mediaId, sourceStart, duration, model, language}` |
| `transcription.status` | `job?, from?` | `{job, state, mediaId, sourceStart, duration, model, language, received?, total?, stage?, done?, segments?, count?, next?, error?}` |
| `transcription.cancel` | `job?` | 同 `transcription.status`（`from` 0） |

`state` 是 `fetching`、`running`、`finished`、`failed`、`cancelled` 之一；`segments` 每段 `{sourceStart, sourceEnd, text}`，是素材的 `sourceTime` 秒，取到毫秒，與 `captions_add` 的素材秒數字幕同形。

MCP（`tools.rs` 只新增）：`transcription_models {}`；`transcription_start {path, mediaId, audioStream?, sourceStart?, duration?, model?, language?, timeoutSeconds?}`；`transcription_wait {job?, from?, timeoutSeconds?}`；`transcription_cancel {job?}`。`timeoutSeconds` 預設 60、上限 600。

`concat-mcp`：`pub fn run_with(mode: Mode, prepare: impl FnOnce(&mut Api)) -> Result<(), String>`，`run(mode)` 等於 `run_with(mode, |_| {})`；`prepare` 只在 headless 被呼叫。`resendable()` 排除 `transcription.start`，拒絕重送時的訊息指向 `transcription_wait`（不帶 job）。能力常數 `TRANSCRIPTION = "transcription"`。

#### 失敗模式

| 情況 | 結果 |
| --- | --- |
| 專案未開 | `NotOpen` |
| `mediaId` 不存在、檔案不見 | `NotFound` |
| 沒聲音；`audioStream` 不是 media 某條音軌的串流編號；時間窗不合法（含 media 長度未知又沒給 `duration`）；未知模型；語言不是 `auto` 也不是 whisper 的代碼；`.en` 配非 `en` | `Invalid`，訊息說明是哪一項 |
| 另一個轉錄正在下載或執行 | `Busy` |
| 下載失敗、解碼失敗、whisper 失敗 | job `failed`，`error` 是原因 |
| 取消 | job `cancelled`，沒有逐段文字 |
| 不認識或已忘記的 job | `NotFound` |
| 沒有服務 | `Failed`（API）；MCP 送出前 `Invalid` |

#### 驗收

- `cargo test -p concat-api -p concat-mcp -p concat-speech -p concat`（scratch HOME，釘 CARGO_HOME）全過：`concat-api` 用假服務涵蓋 spec 的每個 scenario（忙碌、預設、分頁、保留、取消、關閉、沒有服務）；`concat` 的設定頁等待者測試涵蓋已安裝、加入既有下載、只取消 API 開始的下載。
- `python3 scripts/models.py --check` 通過。
- verify-concat journey `transcription-tiny.json` PASS：真的轉錄中英文語音、segments 落在語音所在的 `sourceTime`、第一頁交給 `captions_add` 後字幕落在 `timeline_map_source` 算出的位置、行程以 0 結束且 log 沒有 abort。
- 視窗模式人工檢查（human-verify）：scratch HOME 的視窗，透過 MCP window 模式轉錄、模型未安裝，設定頁那一列顯示進度，完成時跳「模型已就緒」，job 完成。
- 在 M5 Pro 上量 turbo q8 的即時倍數與 1 小時音訊的 VAD 耗時，記進本文件。
- 第 6 組（2026-10-28，verify 與 review 之後）：`concat` 的 `Fetches` 單元測試涵蓋「視窗的取消：暫緩新請求到被取消的下載結束」的三種情況；設定頁星數的單元測試（`tiny` 2、`base.en` 3、`small` 4、`large-v3-turbo-q8_0` 5）；`concat-mcp` 的 `timeout_seconds` 單元測試（省略或 `null` 為 60、900 取 600、-1 與 `"x"` 回 `Invalid`）；`concat-api` 補三個斷言（取消執行中與下載中的 job 時，回覆的 `state` 分別是 `running` 與 `fetching`；下載中再開始回 `Busy`）。視窗人工檢查不重做（user 2026-10-28）。
- 第 6 組全部改完之後，在最終的程式上重跑 `cargo test --workspace`、clippy、verify-concat helper 的 Python 測試，以及 journey `transcription-tiny.json` 的兩種跑法（不放模型、放入 tiny），並記下當時的 HEAD 與未提交的檔案。
- 第 7 組（2026-10-28，第二次 verify 與 review 之後）：`concat` 的 `Fetches` 單元測試涵蓋「取消在下載真正開始前送到」：被停模型的進度再停一次，另一個模型的進度、下載結束之後的進度，以及另一列也標成下載中時都不停；`concat-speech` 的測試涵蓋 turbo 摘要不符的下載：回錯誤、模型仍未安裝、不留下檔案。改完之後同樣在最終的程式上重跑全部測試、clippy、helper 測試與兩種跑法的 journey。視窗人工檢查不重做（user 2026-10-28）。

#### 範圍

在範圍內：

- `src/crates/concat-speech/src/transcribe.rs`：`language` 欄位、turbo 一列、模型表註解、`small` 的說明文字；`models/manifest.toml` 一列。
- `concat-api`：新模組 `transcription.rs`；`message.rs`、`lib.rs` 的新增；`rpc.rs` 的測試。
- `concat-mcp`：`tools.rs`、`backend.rs`、`lib.rs`、`tests/e2e.rs`、`protocol.rs` 的說明；`schema.rs` 工具清單大小測試的總量上限（見 Risks）。
- `concat` crate 的接線：轉錄服務的實作（新模組）、`main.rs` 改用 `run_with`、`panes/settings.rs` 的 server 閉包注入、替 API 下載的訊息、turbo 的星數、`panes/captions.rs` 的 `language: None`。
- `docs/MCP.md`；`.claude/skills/verify-concat/` 的 helper 與 journey。
- 第 6 組：`concat/src/transcription.rs` 的 `Fetches` 與 `Sheet`；`panes/settings.rs` 的 `JobDownloads` 與 `ModelFinished` 的處理（交出暫緩的請求），以及把 `SettingsPane::refresh` 的星數規則抽成函式；`concat-mcp/src/tools.rs` 與 `concat-api/src/transcription.rs` 只加測試。
- 第 7 組：`concat/src/transcription.rs` 的 `Fetches::progress`；`panes/settings.rs` 的 `ModelProgress` 處理；`concat-speech/src/transcribe.rs` 只加測試。

不在範圍內：

- 字幕面板與設定頁的其他 UI、`captions.rs` 的取消判斷（concat-jfk）。
- `concat-host` 的 `models.rs` 與 `jobs.rs`、`.part` 的跨行程保護（concat-mkv）。
- export-queue 的 `Book`、`Event`、`export.*`。
- 模型位置與 Hugging Face 快取（#20）。
- `timeoutSeconds` 的解析與 `export_wait` 重複：e5 讓 `tools.rs` 只能新增，延後到 bd concat-5ze。
- 重做任務 5.4 的視窗人工檢查（user 2026-10-28 決定不重做）。

## Risks / Trade-offs

- [視窗模式下轉錄在 GUI 行程內，出貨版 panic 會結束整個視窗] → 新程式不對執行期資料用 `unwrap`／`expect`；whisper 的錯誤一律轉成字串。
- [whisper 執行緒數是核心數減 2（最多 8），與 GUI 播放搶資源] → 沿用 GUI 字幕的既有設定；不另外限制。
- [整個時間窗讀進記憶體：每小時約 230 MB（16 kHz × 4 bytes，算術），2.8 小時約 645 MB，另加 whisper 的 mel 與模型] → 2026-10-27 實測（條件見 Open Questions）：turbo q8 轉 10 分鐘時行程的 peak memory footprint 1.25 GB、1 小時 1.85 GB（十進位，1 GB = 10⁹ bytes）。依這兩點線性外推，2.8 小時約 3.1 GB（估計，未量）。分段讀取仍是 Non-Goal；記憶體 8 GB 的機器轉長片前要留意。
- [讀取聲音、載入模型與 VAD 都不能中途取消，取消與關閉要等它們跑完] → spec 寫明；journey 用幾秒的素材。2026-10-27 實測 1 小時音訊：讀取 2.05 秒、載入模型 1.28 秒（沒有區分模型檔是否已在系統快取裡）、VAD 24.2 秒（whisper 的 log：`vad time = 24231.03 ms processing 57600000 samples`）。讀取完之後有一次取消檢查，下一次要到 whisper 的 `full()` 開始後；中間的載入、VAD 與 whisper 先算整段音訊的 mel（從階段時間推得約 1.1 秒）都不中斷。所以轉 1 小時的片子時，取消最多約要等 27 秒；2.8 小時依比例約 72 秒。兩者都是從各階段的時間推得的估計，沒有直接量取消要等多久。
- [第一次用預設模型要下載約 874 MB] → user 已同意；進度顯示在設定頁或 job 狀態。
- [每頁大小以假設的比例換算 token；Claude Code 的實際計法、計入文字或 structuredContent 哪一份，都未查證] → 任務 5.3 實測後改成每頁最多 100 段、4,000 bytes 文字，連兩份合計也壓在 10,000 token 以下（見「逐字稿分頁，每頁最多 100 段、4,000 bytes 文字」）。代價是頁數變多，每頁要呼叫一次 `transcription_wait`：1 小時中文 17 頁（實測逐字稿離線重新分頁），2.8 小時約 48 頁（估計）。
- [四個 MCP 工具讓每個 AI session 一開始就要讀的工具清單變大：2026-10-27 量測 158,898 → 164,081 bytes（四個工具約 5.2 KB；以每 token 約 4 bytes 估計約 1,300 token，未量測），超過 `schema.rs` 測試 `the_tool_list_fits_an_agents_context` 原本的 160,000 上限] → 說明文字已縮短一次（165,739 → 164,081 bytes）；總量上限改為 170,000，單一工具 64,000 的上限不變。
- [turbo 在只用 CPU 的建置（Windows、Linux 沒有 GPU 後端）很慢] → 說明文字寫明；GUI 預設不變，只有 MCP 預設用它。
- [whisper 在靜音或音樂段落可能產生幻覺文字] → 沿用 GUI 的過濾（空字串、方括號）與 VAD 夾取；不另外處理。
- [`concat-speech` 是上游程式，同步時可能衝突] → 只新增欄位、表列與函式，不改既有邏輯。例外有三，同步上游時要對照：(1) `small` 的說明文字從「Best quality offered, any language.」改成「Noticeably better wording, any language.」，因為 turbo 加入之後它已不是表上最好的模型；這段文字顯示在設定頁的轉錄模型列。2026-10-28 的 verify（W5）指出原本沒有記錄。(2) `Transcriber::transcribe` 原本寫在行內的語言選擇改成呼叫新的 `whisper_language()`，並在有指定語言時先用新的 `knows_language()` 檢查，不認得的語言碼回錯誤（任務 1.1）；不指定語言時行為不變（測試 `whisper_hears_the_language_asked_for`）。(3) 模型表上方「不提供比 `small` 大的模型」那段註解改寫，說明 turbo 為什麼是表上唯一更大的模型（見「turbo q8 加進模型表，當 MCP 的預設」）。(2)、(3) 是 2026-10-28 第二次 verify（建議 1）指出原本沒有列。
- [視窗模式兩個轉錄器可同時跑] → concat-jfk。
- [兩個行程同時下載同一模型會共用 `.part`] → concat-mkv。
- [設定頁等待 UI 執行緒回覆時，視窗正在關閉] → 視窗結束時行程跟著結束；job 等待時同時檢查自己的取消旗標。
- [whisper-rs 0.16 的 `set_progress_callback_safe` 不釋放交給它的進度 callback，callback 抓住的東西會留到行程結束] → job 交給轉錄器的兩個進度 callback 只以弱參照持有轉錄器與 job 紀錄（`Work::transcribe`）；回歸測試 `callbacks_a_transcriber_keeps_do_not_keep_it`。2026-10-27 實測：改之前 `concat --mcp headless` 轉錄後結束時 SIGABRT（`GGML_ASSERT([rsets->data count] == 0)`；lldb 確認 `whisper_free` 從未被呼叫），改之後結束碼 0、log 沒有 abort。

## Migration Plan

- 沒有資料遷移；不改專案檔格式。
- 要從視窗模式用 MCP 轉錄，需要建置並安裝本 change 之後的 Concat；舊版視窗會被事先拒絕。headless（`concat --mcp headless`）用新 binary 即可。
- 回復：revert 本 change 的 commit。已下載的模型留在磁碟上，不影響舊版。

## Open Questions

- 無阻擋事項。
- 任務 5.3 的實測（2026-10-27）：
  - 條件：Apple M5 Pro、記憶體 48 GiB、15 核心。量測時機器忙碌：load average 6.6–8.6，FSEvents 與一個 Python worker 各占約 100% CPU、Claude Code 約 60–80%，轉錄引擎以 `nice 19` 執行，所以速度是下限。素材是 `say` 合成的語音（中文 Meijia、英文 Samantha，段落間停 0.5 秒），比真實錄音乾淨，真實錄音的段落長短可能不同。兩次都指定 `language` 為 `zh`。
  - 10 分鐘中英混合：289 段、文字 6,139 bytes；轉錄 51.6 秒，扣掉讀取與載入的轉錄階段約 12.0 倍即時（整體 11.6 倍）；peak memory footprint 1.25 GB。
  - 1 小時中文：1,521 段、文字 36,505 bytes；轉錄 307.9 秒，轉錄階段約 11.8 倍即時（整體 11.7 倍）；VAD 24.2 秒；peak memory footprint 1.85 GB。
  - 頁面大小：原規則（只限 8,000 bytes 文字）下，1 小時中文分成 5 頁，最大一頁 465 段、文字副本 48,931 bytes、structuredContent 33,077 bytes；10 分鐘的片子只有 1 頁，文字副本 31,048 bytes。新規則見「逐字稿分頁，每頁最多 100 段、4,000 bytes 文字」。
  - 量測程式與紀錄在 scratchpad 的 `measure/`（`run-measure.py`、`replay-pages.py`、`measure-all.log`）與 `verify-evidence/measure-turbo-mixed10/`、`verify-evidence/measure-turbo-zh60/`、`verify-evidence/measure-turbo-mixed10-v2/`（新規則的實際重跑）。
- 字形：同樣指定 `zh`，turbo q8 對 Meijia（台灣口音）的合成語音輸出簡體（例：「章节进度条」），tiny 對短片段輸出繁體（例：「法則二,每一段影片只講一件事。」，逗號是 whisper 原樣輸出的半形）。依 user 的決定不轉換字形；之後的章節 overlay（#14）若直接顯示逐字稿文字，要留意這點。
- 中英混合的專有名詞辨識錯誤不少（例：「GUI 的按鈕」轉成「QE的按钮」）。給 AI 判斷章節大致夠用，直接當字幕用則需要校對。
