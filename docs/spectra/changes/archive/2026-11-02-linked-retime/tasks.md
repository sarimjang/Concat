<!--
測試一律用 scratch HOME 並釘 CARGO_HOME（在 src/ 下執行）：
CARGO_HOME="$HOME/.cargo" HOME=<scratch>/test-home nice -n 19 cargo test -p <crate> -j 4
-->

## 1. concat-project：範圍內 clip 跟著畫面重映射

- [x] 1.1 先寫會失敗的行為測試，重現 concat-egy.3.16：主軌 4 s clip（下一段在 4 s）、字幕 0.5–1.5、2.5–3.5、4.5–5 s，`setClipSpeed { speed: 2, ripple: true }` 後斷言字幕在 0.25–0.75、1.25–1.75、2.5–3.0 s 且三條都在（spec「Linked lanes follow the main lane」的 Example concat-egy.3.16）。驗證：`cargo test -p concat-project a_speed_up_carries_the_captions_over_the_footage` 在改動前失敗（第二條字幕被刪），輸出記在本任務下。
  - 修前（只有測試、`make_room` 未改，2026-11-02）：`a_speed_up_carries_the_captions_over_the_footage ... FAILED`，`carried with its words: c4 spans 0.5..1.5, expected 0.25..0.75`。第二條字幕被刪由 3.1 的對照組實測（修前的程式只剩 c4、c6）。
  - 修後：`a_speed_up_carries_the_captions_over_the_footage ... ok`。
- [x] 1.2 依 design「資料形狀：舊→新時間對應 `Retime`」、「選取判準：完全落在舊範圍內的其他 lane clip」、「觸發條件與上游 linkage 相同」、「順序：加速先重映射再交給上游，減速先交給上游再重映射」與「程式位置」，實作 spec「Lane follows a retimed clip (make_room)」與「Linked lanes follow the main lane」的重映射：新檔 `src/crates/concat-project/src/commands/linked_retime.rs`（`Retime`、`carry`），`make_room` 改收改動前的快照，`commands/mod.rs` 只新增模組宣告，`follow_main` 不改。驗證：1.1 的測試轉綠；新測試斷言減速 ×0.5 時 0.5–1.5 → 1–3、3.5–4 → 7–8、之後的 clip 順移 4 s；剛好結束在變更點的字幕加速後結束在新 end；跨越變更點的字幕不動；linkage 關閉、非主軌改速、`ripple: false` 加速時其他 lane 的 `start` 與 `duration` 都不變；既有測試不改斷言全綠。 [after: 1.1]
  - 更正本任務的「跨越變更點的字幕不動」：上游規則是起點在被移除範圍之前的不動（1–5 s 留在 1 s）、起點在範圍內的落到剪點（3–5 s 落到 2 s）；測試 `a_clip_across_the_edit_keeps_the_upstream_rule` 兩者都斷言，與改動前相同。
  - 順序的反證：把減速的重映射移到 `follow_main` 之前，`a_slow_down_stretches_what_lies_over_the_clip` 失敗（3.5–4 被移兩次）。
- [x] 1.3 依 design「fade 與最小長度」與「keyframe：`at` 仍是 clip 長度的比例」：重映射的 clip 的 fade 依長度比例縮放並以新長度夾限，長度不低於 `MIN_CLIP_DURATION`；常速時 key 不變，曲線時 key 依對應換算（`keys`、`video_effects[].keys`）。驗證：`cargo test -p concat-project` 新測試斷言 fade 0.2 s 的字幕減速後 fade 0.4 s、加速 ×16 時 0.05 s 的字幕長度為 1/60 s、常速改速後 key 的 `at` 與改動前相同、曲線改速後 key 落在引擎對應算出的比例（誤差 1e-4 內）。 [after: 1.2]
  - `a_curve_carries_through_the_engine_map` 另斷言 Layer 的 `video_effects[].keys` 與字幕的 key 換到同一比例。
- [x] 1.4 依 design「各種 clip 的處理」：`Layer`、`SoundLayer`、`Shape`、`Image` 只重映射起訖；`Video`／`Audio` 另把 `speed` 與自己的曲線乘上倍率，倍率超出 0.0625–16 時改走上游規則。驗證：`cargo test -p concat-project` 新測試斷言四種非素材 clip 都被重映射、拆出的聲音加速 ×2 後在 0–2 s 且 `speed` 2、`duration * speed` 不變；已經 16 倍速的另一 lane 影片不被重映射，位置與改動前相同。 [after: 1.2]
- [x] 1.5 依 design「資料形狀：舊→新時間對應 `Retime`」的曲線分支、「隱藏的 lane 不影響」與「一步 undo」：曲線改速（`setClipSpeedCurve`）時範圍內 clip 的起訖等於引擎對應；隱藏的主軌或字幕 lane 照樣重映射；改速加重映射一步 undo 全部還原。驗證：`cargo test -p concat-project` 新測試斷言曲線改速後字幕起訖與 `engine_clip` 的 `source_time_at`／`timeline_time_of` 算出的值相差在 1e-5 s 內；隱藏 lane 的字幕位置與可見時相同；一次 `undo` 後主軌 clip 與三條字幕的 `start`、`duration` 與改速前相同。 [after: 1.2]
- [x] 1.6 依 design「fade 與最小長度」：被 `MIN_CLIP_DURATION` 撐大而終點越過 `new_end` 的重映射 clip，起點前移使終點等於 `new_end`。驗證：`cargo test -p concat-project floored` 兩個新測試在改動前失敗（4−1/60–4 s 的字幕加速 ×16 後在 0.24896–0.26563 s；3.95–4 s 的字幕與 Layer 在 0.24688–0.26354 s），改動後兩者都在 0.23333–0.25 s；既有測試不改斷言全綠，`clips.rs` 與 94cbae17 相同。 [after: 1.3]

## 2. MCP 與文件

- [x] 2.1 依 design「MCP `clip_speed` 說明」實作 spec「MCP clip_speed forwards to setClipSpeed」：`src/crates/concat-mcp/src/tools.rs` 只在 `clip_speed` 的說明字串尾端加一句 linkage（不改名稱、位置、分派，e5）；`docs/MCP.md` 改速段落同步。驗證：`cargo test -p concat-mcp` 新測試斷言 `clip_speed` 說明含 `linkage`，既有 schema 與 sample 測試通過。

## 3. 驗證與收尾

- [x] 3.1 真機驗證（verify-concat）：新增 journey `.claude/skills/verify-concat/features/journeys/linked-retime.json`，在 `concat --mcp headless`（scratch HOME）重現 3.16：兩段 4 s 主軌 clip、三條字幕，`clip_speed ×2, ripple:true` 後讀時間軸，斷言字幕在 0.25–0.75、1.25–1.75、2.5–3.0 s，字幕數仍是 3。驗證：helper 印 `PASS`，evidence 留在 scratchpad。 [after: 1.2, 2.1]
  - `doctor`：`DOCTOR OK`，`headCommit` 59ca6100、`binaryOlderThanHead` false（`src/target/quick/concat` 由本分支重建）。
  - 本分支：`PASS .../verify/linked-retime-head/evidence`（重建後再跑 `linked-retime-head2` 也是 PASS）。`clip_speed` 後 c4 0.25–0.75、c5 1.25–1.75、c6 2.5–3.0，clip 數仍是 5；undo 回到 c5 2.5、第二段主軌 4.0。
  - 對照組（只把 `properties.rs` 換回 94cbae17 重建）：`FAIL .../verify/linked-retime-base/evidence`；`clip_speed` 後只剩 c4 0.5–1.5、c6 2.5–3.0，c5 被刪，與 concat-egy.3.16 的實測相同。
- [x] 3.2 主 spec Known Gaps（依 source-time-mapping 6.3 的前例，在 apply 時直接改主 spec）：`docs/spectra/specs/clip-timing/spec.md` 移除 concat-egy.3.2 與 3.16 的刪除條目；3.16 的 agent 可見性條目縮小為「`timeline_read` 摘要不回報 `linkage`」；新增本 change 的已知限制（`ripple: false` 加速與平均不變的曲線改形不重映射、曲線下 `Video`／`Audio` 只得平均倍率、與跨越變更點的 clip 可能重疊）。驗證：內容複查，`spectra validate --specs` 通過。 [after: 1.5, 2.1]
  - Known Gaps 改為兩條：3.16 的 `timeline_read` 不回報 `linkage`（含 ripple delete 回覆不說刪了什麼）；linked-retime 的三個限制。`spectra validate --specs` 全部 valid。
- [x] 3.3 行號：在共用檔案中間加程式會讓主 spec 與 BOUNDARIES 的引用偏移；用 `python3 docs/spectra/tools/reanchor.py 94cbae17 HEAD --write` 更新，並為本 change 的 delta spec 補上實作後的 Evidence 行。驗證：`python3 docs/spectra/tools/refcheck.py . 94cbae17 docs/spectra/BOUNDARIES.md docs/spectra/specs/*/spec.md` 回報 differ 0。 [after: 1.5, 2.1]
  - `reanchor.py 94cbae17 HEAD --write`：48 個引用移動，5 個指向的程式改過：clip-timing 主 spec 的 `properties.rs:166`、`:371`、`:492`（本 change 的 `make_room` 與呼叫點，主 spec 在 archive 時由 delta 取代），delta spec 的 `:492`（已改寫為實作後的位置），以及 templates spec 的 `concat-mcp/src/tools.rs:442-448`（範圍內 `clip_speed` 說明改了；這個引用在改動前就指向 `clip_transform`／`clip_speed`，與「Instantiating a template」無關，屬既有的失準，未處理）。
  - `refcheck.py . 94cbae17 docs/spectra/BOUNDARIES.md docs/spectra/specs/*/spec.md`：`same 23, differ 0`。
- [x] 3.4 收尾：`cargo test --workspace`（scratch HOME、`-j 4`）全部通過；對 concat-project、concat-mcp 跑 `cargo clippy --all-targets`，警告數不多於改動前；`spectra validate linked-retime` 通過；實際 diff 行數（`git diff --shortstat 94cbae17`）記在本任務下。 [after: 3.1, 3.2, 3.3]
  - 測試紀錄（2026-11-02，scratch HOME、`CARGO_HOME="$HOME/.cargo"`、`nice -n 19`、`-j 4`，程式與 59ca6100 相同）：`cargo test --workspace` 1,434 passed、0 failed、10 ignored；改動前（94cbae17）1,418 passed、0 failed、10 ignored，多出的 16 個是 concat-project 15 個與 concat-mcp 1 個新測試。
  - clippy 紀錄：`cargo clippy -p <crate> --all-targets --message-format short`，concat-project 改動前後都是 concat-core 的 3 個警告（本 crate 0 個），concat-mcp 改動前後 `warning:` 行數都是 25，去掉行號後清單逐行相同。
  - 實際 diff（`git diff --shortstat 94cbae17`，本紀錄前）：20 個檔案 +989／−33（加上本任務紀錄後 +992）；Rust 4 個檔案 +611／−7（`linked_retime.rs` 570 行，其中第 129 行起的測試 442 行），其餘是文件與 journey。在 600–1,100 的估計內。
