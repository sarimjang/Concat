## 1. 引擎的反向映射

- [x] 1.1 曲線用二分搜尋反解。
  - 開始前：
    - 依 BOUNDARIES e4 執行 `spectra drift source-time-mapping`。如果結果指向本 change 不擁有的 capability，或指向其他 change 改過的熱點檔案，先 rebase 並更新 design。
    - 用改動前的 build（目前的 main）執行 verify-concat 的 golden capture，存成 v0，給 6.2 比對。
  - 實作：`concat-core` 的 `SpeedCurve` 新增 `fraction_at_consumed(consumed) -> f64`。
    - 在 `[0, 1]` 上二分搜尋，區間寬度 < 1e-15 或不再縮小時停止，最多 64 次。
    - 輸入夾在 `[0, consumed(1)]`。
  - 驗證：`concat-core` 單元測試涵蓋以下各項，且 `cargo test -p concat-core` 通過。
    - 直線曲線 (0,1)→(1,3)：`consumed(x) = x + x²`，`fraction_at_consumed(0.75) = 0.5`。
    - 平滑曲線與多段曲線：`consumed(fraction_at_consumed(c))` 與 `c` 相差 < 1e-12。
    - 兩端：0 與 `consumed(1)`。
    - property test：
      - 曲線在測試裡用固定種子的 xorshift 產生，不新增依賴（`concat-core` 刻意不帶依賴）。
      - 至少 1000 條隨機平滑曲線，slope 在 ±200 之間，端點速度含 0.0625 與 16。
      - 每段內取樣的 `speed_at` ≥ `MIN_SPEED` − 1e-12，`consumed` 嚴格遞增。

- [x] 1.2 [after: 1.1] Source-to-timeline map is defined once in the engine。
  - 實作：`concat_core::Clip::timeline_time_of(source) -> Option<Rational>`，放在 `source_time_at` 旁邊，依「半開區間與定格（hold）」。
    - 素材區間是 `[source_start, source_start + source_duration)`。
    - `hold` 回 none。
    - 常速：用精確的 Rational 解析式。
    - 曲線：用 1.1 求出 x，`x × duration` 取整到微秒。取整後達到或超過 `duration` 時，改用小於 `duration` 的最大整數微秒。
  - 驗證：
    - 逐列對上 spec 的「inverse map」範例表，含 3.999999 → 1.999999，以及 duration 62/30 的 17.566666 → 2.066666。
    - duration 62/30、曲線 1→16：素材區間最後 50 µs 的每一點，結果都 < start + duration。
    - `hold` clip 對區間內任一素材時刻都回 none。
    - 常速 clip 的往返精確相等：`source_time_at(timeline_time_of(s)) == s`。
    - 曲線 clip（1→3 範例、1→16 直線、平滑、多段）：在素材區間內取多個點，結果都落在 `[start, start + duration)`，往返誤差 ≤ `(v + 0.5)` µs。
    - `source_time_at` 的既有測試不變，而且通過。
  - 備註（實作時補）：常速的精確解在 i64 分數放不下時（答案落在約 160 小時以後，速度又像 15.999999 這樣分子很大；測試用的是起點 300000 s、答案約 656000 s），一般的 Rational 運算會 panic。這時改為取整到微秒並留在 clip 內，往返誤差 ≤ 0.5 µs × speed，由測試 `an_answer_too_fine_for_a_fraction_is_rounded_rather_than_overflowing` 鎖住。6.3 同步 spec 時，在「Source-to-timeline map is defined once in the engine」補一句。

## 2. 專案層的映射

- [x] 2.1 [after: 1.2] 反函式放在引擎的 Clip 上，專案層組出引擎 Clip 再呼叫，並做到 Mapping a media item's source time onto a timeline。
  - 新模組 `concat-project/src/source_map.rs`。
  - 實作 `engine_clip(&model::Clip) -> concat_core::Clip`：
    - 欄位以 `Rational::approximate` 換算；
    - 曲線經 `speed::curve_of`；
    - media 用 `MediaRef::new("")`。
  - 實作 `map_source_times(timeline, media_id, sources: &[f64]) -> Vec<Vec<SourceHit>>`，依「命中規則：影片與音訊，加上增強副本」：
    - 每個請求只篩選一次 clip；
    - 超過 6 120 000 s 的值直接判為沒有命中，不做轉換；
    - 每個命中帶 `hidden`；`timeline_time`、`clip_start`、`clip_end` 都取自同一個引擎 clip，`timeline_time` 一定落在 `[clip_start, clip_end)` 內；
    - 同一時間依 lane 由上往下排序：`tracks` 中位置越後面越前（`tracks` 由下往上儲存）。
  - 順手更正 `model.rs` 裡 `Timeline.tracks` 的文件註解：它寫「top to bottom」，實際是由下往上。
  - 驗證（`concat-project` 測試）：
    - 逐列對上 spec 的「hits on a timeline with clips A and B」範例表；A、B 在不同 lane。
    - 增強副本（`enhanced.original` 是查詢的素材）會命中；`SetClipEnhanced{on:false}` 之後仍命中。
    - 同一素材的圖片或文字 clip 不命中。
    - `ReplaceClipMedia` 換成倒轉副本後不命中。
    - B 的 lane 隱藏時，`hidden` 為 true。
    - 分離聲音、聲音在上一層 lane：同一時間有兩個命中，聲音 clip 在前。
    - 6 120 001 s 與 1e15 s 都沒有命中，也不 panic。
    - `engine_clip` 的 `source_time_at` 與直接寫出的值一致：
      - 常速：start 2、source_start 10、speed 2，時間 4 → 14；
      - 曲線 1→3：時間 1 → 1.5。

## 3. RPC

- [x] 3.1 [after: 2.1] timeline.mapSourceTime request and reply，依「RPC 一次換算多個時間」。
  - 實作：`concat-api` 新增 `Request::TimelineMapSourceTime { path, media_id, source_times, timeline_id }` 與 `Reply::SourceTimes`。
    - 新增 variant，符合 BOUNDARIES e5。
    - 回覆形狀與錯誤依 design 的 Implementation Contract；回覆的 `sourceTime` 是呼叫端送來的原值。
  - 驗證：`concat-api` 測試涵蓋以下各項，另加 `rpc.rs` 的 JSON 形狀測試。
    - spec 的「Two times asked at once」與「Unknown media」。
    - 未知的 `timelineId`。
    - 空陣列，以及 10001 個值。
    - 負數與 NaN，錯誤訊息含 index。NaN 直接呼叫 `dispatch`，因為 JSON 無法表示它。
    - 超過任何 clip 範圍的值（例如 7 000 000）回空的命中，不是錯誤。
    - 指定非 active 的時間軸。
    - 命中的 `hidden`。
    - 「Read only」：呼叫前後專案文件相同，`can_undo` 與 `Session::unsaved()` 都不變。

- [x] 3.2 [after: 3.1] Version advertises source time mapping（API 端），依「版本能力 `source-time`」。
  - 實作：
    - `CAPABILITIES` 加上 `"source-time"`。
    - `VersionInfo.capabilities` 的文件註解加上 `source-time`。
  - 驗證：
    - `concat-api` 的 `version_names_what_the_build_serves` 裡，兩處寫死的完整清單更新為含 `"source-time"`；仍含 `"export-queue"`，順序依 `CAPABILITIES`。
    - `cargo test -p concat-api` 通過。
    - `cargo test -p concat-server` 通過，加上 `--features grpc` 也通過。

## 4. MCP

- [x] 4.1 [after: 3.2] MCP 工具 `timeline_map_source`，以及 Version advertises source time mapping 的 MCP 端。
  - 實作：
    - 工具的參數與回覆同 RPC，標為唯讀。
    - 視窗模式下，`Backend::serves("source-time")` 為 false 時，以新的獨立訊息函式拒絕，不送出請求。
      - 錯誤碼 `Invalid`，訊息說明缺少 `source-time`，建議更新 Concat；
      - 訊息依工具調整：`captions_add` 另外建議改用時間軸秒數，`timeline_map_source` 不提；
      - `too_old` 不改。
  - 驗證：
    - `concat-mcp` 單元測試涵蓋：
      - schema 與 sample；
      - 舊版視窗拒絕：假 backend 不含 `source-time`，錯誤碼是 `Invalid`，訊息含 `source-time`、不含 `export-queue`，假 backend 沒有收到映射請求；
      - headless 正常回覆。
    - `every_tool_has_a_schema_and_a_sample_and_names_are_unique` 通過。

- [x] 4.2 [after: 4.1] MCP captions_add places captions in timeline or source seconds：參數檢查與放置規則，依「captions_add 的終點留在同一個 clip」。
  - 實作兩個純函式，不需要 backend：
    - 讀參數並分出兩種時間：
      - 值為 `null` 的鍵視同不存在，包括 `mediaId`；
      - 五個鍵以外的鍵一律拒絕；
      - 每筆必須恰好一組完整的時間；
      - 其餘檢查依 spec。
    - 由命中算出每一筆的起訖：
      - 起點取第一個不在隱藏 lane 上的命中；
      - 終點留在同一個 clip，超出時截在 `clipEnd`；
      - 長度下限 0.2 s。
  - 驗證（`concat-mcp` 單元測試，以純函式加上寫好的命中資料）：
    - spec 中這條 requirement 的每個 scenario：
      - Invalid caption range
      - Captions from source times
      - A source time that was cut out
      - Unknown media item
      - Both time pairs on one entry
      - An unknown key in an entry
      - Keys left null
      - Footage also on a hidden lane
      - A sentence across a split
    - 其他拒絕情況：半組時間、缺 `mediaId`、帶了 `mediaId` 卻沒有素材時間。
    - 起點落在 clip 最後 1 µs 時，字幕長度為 0.2 s。
    - 時間軸秒數的既有測試不變。

- [x] 4.3 [after: 4.2] captions_add 接上 backend，並更新 schema 與描述。
  - 實作：
    - `run()` 先送 `timeline.mapSourceTime`；值超過 10000 個時分批送，每批最多 10000 個。全部查完、都有命中，才送出與現在相同的 `addTextClip` 批次。
    - 舊版視窗只在用到素材時間時拒絕（沿用 4.1 的訊息函式）。
    - schema：每筆的 `required` 只留 `text`，加上 `sourceStart`、`sourceEnd` 與 `additionalProperties: false`；最上層加 `mediaId`。
    - 工具描述同步更新。
  - 驗證：
    - 假 backend 測試：
      - 10001 個值分成兩次請求；
      - 有一筆沒有命中時，沒有送出編輯；
      - 舊版視窗只在用到素材時間時拒絕。
    - schema 接受素材時間的 sample；既有的 sample round-trip 測試通過。
    - `tests/e2e.rs` 新增一個 headless 流程：
      1. 以 `edit_apply` 的 `addMedia` 加入一個合成的素材描述。映射只看 id 與 clip，不解碼。
      2. 剪接並加上曲線變速。
      3. 用 `sourceStart` 上字幕。
      4. 以 `timeline_read` 確認位置。

## 5. GUI

- [x] 5.1 [after: 2.1] GUI transcription places captions through the source-to-timeline map，依「GUI 轉錄記住整個 clip」。
  - 實作：
    - `CaptionsPane` 的 `Subject` 改記引擎 `Clip`。
    - 片段位置由 `captions.rs` 裡的純函式 `caption_span(clip, a, b)` 算出。
    - 轉錄窗口長度改用引擎的 `source_duration`。
  - 驗證：`concat` 單元測試涵蓋以下各項。這也是 concat-egy.3.6 的驗收：合成曲線，誤差 < 1 幀。
    - spec 的兩個情境：
      - 常速 2（`source_start` 0、duration 5）：12 s，長 1 s；
      - 直線曲線 1→3：11.0 s，誤差 < 一格（1/30 s）；舊公式是 10.75 s。
    - 片段終點在素材區間終點或之後時，截在 clip 結尾。
    - 片段起點在區間外時，略過這一段。
    - 時長下限 0.2 s。

- [x] 5.2 [after: 2.1] GUI reads the source time under the playhead through the engine map，依「source_at_playhead 經由引擎」，並落實 Timeline-to-source map is defined once in the engine 的 GUI 部分。
  - 實作：
    - `Studio::source_at_playhead` 改用 `engine_clip` 加 `source_time_at`。
    - 夾限規則抽成 `studio.rs` 裡的純函式。
    - `Studio::freeze_at_playhead` 改用它取得凍結畫格的素材時間。
  - 驗證：
    - 純函式通過 spec 的情境：
      - 曲線 1 s → 1.5 s；
      - 結尾之後 → `source_start + source_duration`；
      - 開頭之前 → `source_start`。
    - 空白提示與穩定化校正都經由 `source_at_playhead`，由這組測試涵蓋，5.3 不再人工檢查。
    - 用 `rg` 搜尋以 `speed` 自行換算素材時間的寫法（例如 `source_start +` 搭配 `* speed`，或 `/ speed`）：
      - 範圍：`concat`、`concat-api`、`concat-mcp`、`concat-host`、`concat-project`、`concat-export`、`concat-media`、`concat-vision`。
      - 每個結果依 design Context 分類：本 change 收編的、不在範圍內的瞬間換算、素材長度。結果記在任務備註。
      - 只有清單之外的新**瞬間**換算，才停下來回報。
  - 備註（實作時補，掃描結果）：
    - 指令：`rg -n -e 'source_start\s*\+' -e '(\*|/)\s*[\w.]*\bspeed\b'`，範圍為上述 8 個 crate 的 `src/`，共 58 筆。
    - 本 change 收編的三處（`CaptionsPane` 的 `segment.start / subject.speed`、`source_at_playhead`、`freeze_at_playhead`）已不在結果中。
    - 本 change 的新程式碼，經引擎映射（6 筆）：`concat/src/panes/captions.rs` 的 `caption_span` 與其文件註解；`concat/src/studio.rs` 的 `source_held_to`。
    - 不在範圍內的瞬間換算，design Context 已列（18 筆）：
      - 拖曳 head trim 的即時回饋（concat-egy.3.12）：`concat/src/studio.rs` 的 head trim 拖曳（`start - source_start / speed`、`source_start + delta * speed`）。
      - 波形與濾鏡條（concat-egy.3.13）：`studio.rs` 的 `wave`（`source_start + from`）、`concat/src/format.rs` 的 `wave_path` 欄位窗口。
      - 轉場 handle 與定格（concat-egy.3.14）：`concat-export/src/lib.rs` 的 `head_handle`、tail handle、handle 延伸與 `last_frame_held`，共 5 筆。
      - clip-timing 的編輯規則：`concat-project/src/commands/clips.rs` 的 head trim 與 split（經 `consumed`）、`split_source`、MergeClips 的接續檢查，共 6 筆。
      - 輸出的聲音分段：`concat-export/src/lib.rs` 每段的素材起點（由 `consumed` 求出）；`concat-media/src/audio.rs` 混音以常速處理每一段。
    - 素材長度，不是瞬間換算（15 筆）：`studio.rs` 8 筆（貼上、媒體覆蓋比例、曲線編輯、改速、穩定化與遮罩分析範圍、Enhance 範圍）；`concat-host` 的 `stabilize.rs`、`media.rs`、`cutout.rs`；`concat-project/src/commands/properties.rs` 2 筆；`concat-export/src/resolve.rs`；`concat-media/src/audio.rs` 的樣本數。
    - 不是素材時間換算（19 筆）：註解 6 筆；速度、幀率或範圍檢查本身的運算 5 筆（`speed_ramp.rs`、`concat-host/src/stabilize.rs` 的平滑寬度、`concat-vision` 的 sigma、輸出的 layer 幀率、`SetClipSpeed` 的範圍檢查）；`concat-project` 的測試碼 8 筆。
    - 清單之外的新瞬間換算：無。
    - 附註：GUI 改經引擎後，`source_at_playhead` 與 `caption_span` 也會碰到引擎正向映射在極端值的溢位（concat-jy3，P4）。預覽與輸出原本就經過同一個映射，本 change 不修。

- [x] 5.3 [after: 5.1, 5.2] checkpoint human-verify：GUI 在曲線變速 clip 上的行為改變。
  - 準備：
    - 以 `HOME=<scratch>` 啟動 GUI。
    - 在一個直線曲線 1→3、對齊幀格的 clip（start 0、duration 2）上，把 playhead 停在 clip 內 1 s。
  - 檢查（都是可以觀察的數值或畫面）：
    - 自訂 `cutout-matte` 筆刷：畫一筆後存檔，專案檔中這一筆的 `at` 應為 1.5，舊版是 2.0。
    - 凍結畫格：專案快取裡新增的檔名應為 `freeze-<clip id>-1500.jpg`，舊版是 `-2000`。
    - 凍結畫格與 Enhance 的「預覽這一格」：畫面和 headless 匯出在 t = 1 的畫格相同。Enhance 需要模型；沒有模型時記為 CANNOT-VERIFY。
  - 驗證：每一項的截圖或檔案證據存在證據目錄，並由 user 確認。
  - 結果（cf3b4ae2 的 quick 建置，`HOME=<scratch>`，user 操作；證據在 session scratchpad 的 `verify-evidence/gui-53/evidence`，不進 repo）：
    - 筆刷：playhead 在 1.000 s（user 截圖的時間碼 `00:00:01:00`，預覽顯示素材 `01.500`），存檔中兩筆的 `at` 都是 1.5（舊版 2.0）。通過。
    - 凍結畫格：按 `F` 時 playhead 在 0.7333 s（第 22 格），不在 1 s。這個位置由凍結指令自己的切點獨立記錄：存檔中前半段在 0.7333 s 結束。快取檔是 `freeze-c2-1002.jpg`，與凍結指令依曲線切出的後半段素材起點 1.00222 s 一致；舊版會是 0.7333 × 2 = 1.4667 s，也就是 `freeze-c2-1467.jpg`。通過。
    - 凍結畫面：JPEG 的素材時間碼是 `00:00:01.000／30`，和 headless 匯出第 22 格（`export-frame22.png`）相同；舊版會取到 `00:00:01.467／44`（`old-code-would-freeze.png`）。通過。
    - Enhance 的「預覽這一格」：隔離環境沒有模型，CANNOT-VERIFY。它和凍結畫格讀的是同一個 `source_at_playhead`。
    - 過程中發現：輸入框有焦點時，單鍵快捷鍵會被 `typing()` 擋掉。第一次按 `F` 就是因此沒有生效，屬於既有設計，不是本 change 的問題。

## 6. 文件、驗證與收尾

- [x] 6.1 [after: 4.3] 文件。
  - `docs/MCP.md` 說明 `timeline_map_source`，以及 `captions_add` 的素材時間模式：
    - 命中的排序與 `hidden` 的意思；
    - 起點取第一個不在隱藏 lane 上的命中；
    - 終點留在同一個 clip，長度至少 0.2 s；
    - 沒有命中時整批拒絕；
    - 每筆只能帶五個鍵，值為 `null` 的鍵視同沒給；
    - 遇到舊版視窗時的行為。
  - MCP server 說明（`concat-mcp/src/protocol.rs` 的 INSTRUCTIONS）註明：`timeline_map_source` 與 `captions_add` 的 `sourceStart`／`sourceEnd` 是素材秒數。
  - 驗證：
    - 內容審閱。
    - 文件中的參數名稱與 `tools.rs` 的 schema 一致。
    - `cargo test -p concat-mcp` 通過。

- [x] 6.2 [after: 4.3, 5.1, 5.2] verify-concat 新 journey `source-time-captions.json`。
  - journey 的步驟：
    1. 剪接一段素材，並加上曲線變速。
    2. 用 `timeline_map_source` 查同一段素材兩次出現的位置。
    3. 用 `captions_add` 的 `sourceStart` 上字幕。
    4. 以 `timeline_read` 斷言字幕的 `start`。
  - 對照組：用改動前的建置跑同一個 journey，預期失敗。
  - golden：與 1.1 擷取的 v0 比對 7/7 逐位元相同（輸出算法不變）。逐位元相同的判定是每個情境的 `identicalFrames` 等於總格數，而且音訊 md5 相同。
  - 驗證：journey PASS 的證據目錄、對照組 FAIL、golden 報告。
  - 結果（cf3b4ae2 的 quick 建置；證據在 session scratchpad，不進 repo）：
    - journey PASS（`verify-evidence/stm-journey-head`）：14 步全過。素材 1 s 命中兩處（1.0 s、7.0 s）；2.75 s 在曲線上命中 2.5 s（平均速度算法是 2.375 s）與 8.75 s；5 s 沒有命中。字幕「up to the cut」落在 1.5 s、長 0.5 s，終點停在剪點 2.0 s；「on the ramp」落在 2.2 s、長 0.3 s。兩張 `preview_frame` 都畫出了字幕。
    - 對照組 FAIL（`verify-evidence/stm-journey-v0`，改動前的 `concat-v0`）：第 1 步沒有 `source-time`、第 8 步 `Unknown tool: timeline_map_source`、第 9 步 `unknown field mediaId`、第 10 與 14 步沒有字幕。第 2–7 步兩版都通過，所以差異只來自本功能。
    - golden（`golden/compare-stm-head-cf3b4ae2/report.json`，對 `golden/stm-v0`）：7/7 逐位元相同，每個情境 `identicalFrames` 等於 `compared`（S1 900 格，其餘各 180 格），`maxDiff` 0，音訊 md5 相同。

- [x] 6.3 [after: 5.3, 6.1, 6.2] spec 同步收尾。
  - 為 delta requirement 補上實作後位置的 Evidence 行。
  - archive 前，把 time-mapping 的 Purpose 改為現況描述，包含 `timeline.mapSourceTime` 與 `captions_add` 的素材時間。
  - Known Gaps：
    - 移除 concat-egy.3.5、3.6 的條目；
    - 加入 concat-egy.3.11（字幕跨剪點、相接容差）、3.12（拖曳回饋）、3.13（波形與濾鏡條）、3.14（轉場定格的曲線）。
  - BOUNDARIES 的修改屬 checkpoint human-verify：先列出差異，由 user 核准後才寫入。要改的有：
    - 本 change 的狀態；
    - a2.1 的「唯一已知的繞道」，改為 design Context 的完整清單與處理結果；
    - 「`sourceTime → timelineTime` 現在不存在」，改為現況；
    - DD-4 的 `captions_add{sourceTime}`，註明落實為 `{sourceStart, sourceEnd}` 加上 `mediaId`，以及可見優先。
  - 驗證：
    - `spectra validate source-time-mapping` 通過；
    - `spectra validate --specs` 通過；
    - `spectra analyze source-time-mapping` 沒有 Critical。
  - 結果：
    - delta spec 的八條 requirement 都補上 Evidence 行。MODIFIED 那條也帶上原本 renderer 的引用，archive 整段替換時不會遺失。
    - 「Source-to-timeline map is defined once in the engine」補上 1.2 備註說的那一句：常速的精確解放不下時，取整到微秒並留在 clip 內。1.2 備註的門檻同時更正為「答案約 160 小時以後」，與程式註解及測試數字一致。
    - 主 spec：Purpose 改為現況描述；Known Gaps 移除 3.5、3.6，加入 3.11–3.14，各附程式位置。
    - BOUNDARIES：user 核准草稿後，寫入 a2.1 兩點、DD-4 與變更紀錄。b 表、c 表等 archive 時再改。
    - `spectra validate source-time-mapping` valid；`spectra validate --specs` 12/12 valid；`spectra analyze` 五個面向都是 0 筆。
    - `spectra archive --preview`（只預覽）：time-mapping 新增 7、修改 1、移除 3，沒有衝突與警告。
  - 驗收後補：fresh-context verifier 8 條中 7 條 PASS。
    - 唯一 FAIL 是情境「Freezing a curved clip」沒有自動測試，`freeze_at_playhead` 只靠共用 helper 的測試與 5.3 的人工檢查。
      - 修法：把「凍結取素材哪一秒、快取檔叫什麼」抽成純函式 `freeze_still`（`concat/src/studio.rs`）。
      - 新測試 `freezing_holds_the_frame_the_engine_maps_the_playhead_to` 斷言兩件事：
        - 1 s → 素材 1.5 s、`freeze-r-1500.jpg`；
        - 5.3 實際看到的第 22 格 → `freeze-c2-1002.jpg`。
    - 文件說得太滿：`docs/MCP.md` 與 `Request::TimelineMapSourceTime` 的註解寫「與輸出畫格同一套算術」。
      - 實際上，輸出會把 clip 的起點、長度、入點各自取整到幀格（`concat-export/src/resolve.rs:290-316`），映射則用微秒時間；曲線依長度攤開，長度一取整整條曲線都會位移。所以不在幀格上的 clip，兩邊會不同。
      - 已改措辭：上述兩處，以及 `source_held_to`、`engine_clip` 的註解和 delta spec 的 Migration。
      - 建立 concat-egy.3.15（決策），列入主 spec 的 Known Gaps。行為不變。
    - `docs/MCP.md`：「`mediaId` 不在素材庫」和「`sourceStart` 沒有播出」分開寫，前者的錯誤只指名 id。
    - 「Read only」測試原本只比 `can_undo`，改後多一步：映射後 undo 一次，文件必須改變。若映射多留了一筆 undo 紀錄，undo 會撤掉那筆，文件就不會變。
    - `studio.rs` 少了 5 行：R1、R7 的 Evidence 行號已更新，R7 加上 `freeze_still`。
    - 驗證：
      - `cargo test -p concat --lib`：173 passed。
      - `-p concat-api -p concat-project -p concat-mcp`：56、172、37 與 e2e 5 全過。
      - `cargo clippy -p concat -p concat-api -p concat-project -p concat-mcp --all-targets`：本分支改過的檔案 0 warning；另外 18 筆都在沒動過的檔案。
      - 三個 crate 的 `cargo fmt --check` 乾淨。
      - `spectra validate`（change 與 12 個 spec）valid；`spectra analyze` 0 筆。
    - `concat-server` 的 fmt 差異來自 main 上的 `f8ac8662`，不屬於本 change，另外提交。
