<!--
測試一律用 scratch HOME 並釘 CARGO_HOME（在 src/ 下執行）：
CARGO_HOME="$HOME/.cargo" HOME=<scratch>/test-home nice -n 19 cargo test -p <crate> -j 4
-->

## 1. concat-project：資料模型與讀檔相容

- [x] 1.1 依 design「資料形狀：`Timeline.markers` 與 `Marker`」與「讀檔相容：`skip_serializing_if` 與只丟壞項目」實作 spec「Timeline carries markers」：`Marker`、`MarkerKind`、`Timeline.markers`、`wire::markers`，`Timeline::default`、`Project::with_video` 與 `AddTimeline` 補上空的 `markers`，`IdMint::adopt_project` 收養 marker id。先寫會失敗的測試。驗證：`cargo test -p concat-project markers` 的新測試斷言沒有 `markers` 的舊文件開啟後存回不多出 `markers` 欄位；`[有效, time 為字串, time 為負]` 只留下有效的那一項且其餘文件照常讀入；marker 的未知欄位與 timeline 的未知欄位都原樣寫回；不認得的 `kind` 讀成 `note`；開啟含 `mk9` 的文件後新 marker 的 id 不是 `mk9`。
  - 相容測試與型別同一輪寫成（型別先於測試），1.1 的五個相容測試沒有單獨觀察到失敗；`cargo test -p concat-project markers` 通過。

## 2. concat-project：編輯指令與 undo

- [x] 2.1 依 design「指令：`addMarker`、`updateMarker`、`removeMarkers`」實作 spec「Marker edits are undoable commands」：新檔 `src/crates/concat-project/src/commands/markers.rs`，`commands/mod.rs` 只新增模組宣告、三個 variant、路由與 `has_non_finite` 分支。先寫會失敗的測試。驗證：`cargo test -p concat-project markers` 的新測試斷言新增、移動、刪除各自 undo 回到前一狀態、redo 回到後一狀態；移到相同時間、未知 id、空的刪除清單都回報 not applied 且 `can_undo` 不變；`time` -3 落在 0；NaN 被拒絕；未知 `timelineId` 不新增。 [after: 1.1]
  - 修前（`markers::apply` 為只回 `Outcome::default()` 的空殼，2026-11-05）：12 個測試中 7 個 FAILED（`a marker id`）。修後全過。

## 3. concat-project：隨主軌 linkage 與改速移動

- [x] 3.1 依 design「隨主軌移動：在 `follow_main` 的守門之後加一個呼叫」實作 spec「Markers follow the main lane under linkage」：`follow_main` 只加一行呼叫，`removed_before`／`JOIN_EPSILON` 只改可見性。先寫會失敗的測試。驗證：`cargo test -p concat-project markers` 的新測試斷言主軌 0–4／4–8／8–12 s、marker 2／6／10 s，ripple 刪除中段後為 2／4／6 s 且仍有三個（6 s 的落到剪點 4 s）；主軌在 4 s 以 ripple 加 4 s clip 後 2／6 s 變 2／10 s；上方 lane 的 ripple 刪除與 linkage 關閉時的同一刪除都不動 marker；rippled trim 與 freeze 也照規則移動；`moveClips` 不動 marker；既有測試不改斷言全綠。 [after: 2.1]
  - 修前（`follow` 已寫、`follow_main` 未加呼叫）：8 個 FAILED。加呼叫後 3.1 的測試全過，只剩 3.2 的三個改速測試失敗。
- [x] 3.2 依 design「改速：範圍內的 marker 依 `Retime` 重映射」實作 spec「Markers follow a retimed main-lane clip」：`linked_retime::carry` 只加一行呼叫，`Retime` 新增 `carried_time`。先寫會失敗的測試。驗證：`cargo test -p concat-project markers` 的新測試斷言 0–4 s 的主軌 clip（下一段在 4 s）、marker 2／6 s，×2 ripple 後為 1／4 s，×0.5 後為 4／10 s；4 s（舊終點）上的 marker 加速後在 2 s、減速後在 8 s；`ripple: false` 的加速不動 marker；曲線改速後範圍內的 marker 等於 `engine_clip` 對應算出的位置（誤差 1e-5 s）。 [after: 3.1]
  - 修前（`carry` 未加呼叫）：`a_speed_up_carries…`、`a_slow_down_carries…`、`a_curve_carries…` FAILED；加呼叫後 `cargo test -p concat-project` 242 passed、0 failed。

## 4. 章節文字、RPC 與 MCP

- [x] 4.1 依 design「章節文字：`timeline.chapters`」實作 spec「Chapter text for YouTube」的格式部分（concat-project 的純函式）。先寫會失敗的測試。驗證：`cargo test -p concat-project chapters` 斷言 spec 的「Chapters in order」範例與 stamps 表逐列相符；note 不出現；同時間保留插入順序；label 中的換行壓成空格；沒有章節與第一章 `0:04` 各回對應錯誤。 [after: 2.1]
  - 修前（`chapters`／`stamp` 暫時改成固定回錯）：4 個 FAILED；還原後 `cargo test -p concat-project` 248 passed。
- [x] 4.2 依 design「章節文字：`timeline.chapters`」與「熱點檔只新增」實作 RPC `timeline.chapters`：`message.rs` 的 `Request`／`Reply` 尾端各新增一個 variant，`lib.rs` 分派。驗證：`cargo test -p concat-api chapters` 斷言回覆的 `text` 與 `chapters`、未知 `timelineId` 為 `not_found`、沒有章節為 `invalid`、呼叫前後 `can_undo` 與未存狀態不變；`rpc.rs` 的線上格式測試讀得到 `{"method":"timeline.chapters","path":"/p"}`。 [after: 4.1]
  - 測試與分派同一輪寫成，沒有單獨的失敗紀錄。`cargo test -p concat-api` 93 passed、0 failed。
- [x] 4.3 依 design「MCP 工具與摘要」實作 spec「MCP marker tools」：`tools.rs` 的 `catalogue()` 尾端新增 `marker_add`、`timeline_chapters` 與各自的測試樣本；`summary.rs` 在有 marker 時列出 `timeline.markers`；`docs/MCP.md` 的表格與新段落同步。驗證：`cargo test -p concat-mcp` 的既有 schema／樣本／工具清單大小測試涵蓋兩個新工具並通過；新測試斷言有 marker 的 view 摘要依時間列出 `{id,time,label,kind}`、沒有 marker 時沒有 `markers` 鍵；`timeline_chapters` 標為 read-only。 [after: 4.2]
  - 原本做 `marker_add`、`marker_update`、`markers_remove`、`timeline_chapters` 四個工具，既有測試 `the_tool_list_fits_an_agents_context` 失敗（總長 173,715，上限 170,000）；縮短說明後 171,659 仍超過，改為兩個工具、移動與刪除走 `edit_apply`（spec「MCP marker tools」與 design 已同步），通過。`cargo test -p concat-mcp --lib` 52 passed。

## 5. 驗證與收尾

- [x] 5.1 真機驗證（verify-concat）：新增 journey `.claude/skills/verify-concat/features/journeys/markers-chapters.json`，在 `concat --mcp headless`（scratch HOME）建三段 4 s 主軌 clip、章節 marker 0／6／10 s 與一個 note，ripple 刪除中段後斷言 marker 為 0／4／6 s、`timeline_chapters` 的 `text` 為 `0:00 …\n0:04 …\n0:06 …`，undo 後回到 0／6／10 s，存檔後 `concat.json` 含 `markers`。驗證：helper 印 `PASS`；對照組（只拿掉 `follow_main` 的掛點重建）同一 journey 印 `FAIL`；兩者的 evidence 路徑記在本任務下。 [after: 3.2, 4.3]
  - `doctor`：`DOCTOR OK`。本分支：`PASS …/verify-evidence/markers-head3/evidence`（重建後；首跑 `markers-head` 的 FAIL 是 journey 的錯誤路徑 `error.message`，改為 `result.error.message` 後 `markers-head2` PASS）。
  - 對照組（只刪掉 `follow_main` 裡的 `super::markers::follow` 一行重建）：`FAIL …/verify-evidence/markers-nohook/evidence`，`clips_remove` 後 marker 仍在 6.0／5.0／10.0，期望 4.0／4.0／6.0。之後 `git checkout` 還原並重建。
  - evidence 根目錄：`/private/tmp/claude-501/-Users-slc-javi-My-Projects-app-develop-repo-study-Concat/ac3a6ced-2884-4db3-830a-c1fe55d58399/scratchpad/verify-evidence`。
- [x] 5.2 主 spec Known Gaps（依 linked-retime 3.2 的前例，在 apply 時直接改 Known Gaps）：`docs/spectra/specs/templates/spec.md` 移除 concat-egy.5.2／5.1 的條目，保留 5.3 尺規條目；timeline-markers 的已知限制（R1：舊版剪接不移動 marker）寫在本 change 的 delta spec。驗證：內容複查，`spectra validate --specs` 通過。 [after: 4.3]
  - 移除 templates Known Gaps 的 concat-egy.5.2／5.1 條目，5.3 條目保留；R1 寫在 timeline-markers delta 的 Known Gaps。`spectra validate --specs`：templates valid。
- [x] 5.3 熱點檔與行號：`git diff main -- src/crates/concat-mcp/src/tools.rs src/crates/concat-project/src/commands/mod.rs src/crates/concat-api/src/message.rs` 沒有 `-` 行（e5）；為本 change 的 delta spec 補上實作後的 Evidence；以 `python3 docs/spectra/tools/refcheck.py` 檢查 BOUNDARIES 與主 spec 的引用，偏移只記錄、不改 BOUNDARIES（rule 7，archive 時處理）。驗證：指令輸出記在本任務下。 [after: 5.1]
  - `git diff main -- <三個熱點檔> | grep '^-' | grep -v '^---' | wc -l` → 0。
  - `refcheck.py . main docs/spectra/BOUNDARIES.md docs/spectra/specs/*/spec.md` → `same 23, differ 0`。
  - `reanchor.py main HEAD`（未加 `--write`）：182 個引用移動；3 個指向的程式改過，都是 clip-timing 主 spec／linked-retime 歸檔 delta 對 `clips.rs` 的 `JOIN_EPSILON`（:814）與 `removed_before`（:842-864），只改了 `pub(super)` 可見性。依 rule 7 留給 archive。
- [x] 5.4 收尾：`cargo test --workspace`（scratch HOME、`-j 4`）全部通過，passed／failed 數字記在本任務下；`spectra validate timeline-markers-chapters` 通過；實際 diff 行數（`git diff --shortstat main`）記在本任務下。 [after: 5.1, 5.2, 5.3]
  - `cargo test --workspace`（scratch HOME、`CARGO_HOME="$HOME/.cargo"`、`nice -n 19`、`-j 4`，2026-11-05）：各 `test result` 加總 1471 passed、0 failed、10 ignored，exit 0。
  - `spectra validate timeline-markers-chapters`：valid。
  - `git diff --shortstat main`（本紀錄前）：19 files changed, 1784 insertions(+), 3 deletions(-)。
