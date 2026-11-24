# keyframe-time-precision 驗證紀錄

## 狀態

- 任務 **7/7**：2.3 精度補償及 3.1 最終整合驗收均已完成。
- 最後 build 的 30fps、30000/1001fps 與單獨暫停來源 GUI 驗收、真實引擎 journey 均已完成。先前鎖定畫面與中途關閉的嘗試保留為未成功紀錄，不用重跑結果改寫歷史。
- 不 commit、push、archive；不修改真實專案。所有應用程式、引擎、Cargo 執行使用隔離 HOME。

## 範圍與版本

- Spectra scope：`touched_tracking` / `resolved`；最終 snapshot ID 見下列 scratch scope JSON。報告與追蹤紀錄更新後舊 snapshot 失效，已丟棄並重新擷取，避免循環將 snapshot ID 寫回被追蹤內容。
- Task 6 以明確的 19 個來源檔記錄範圍，包含新 `ui/primitives/timecode-field.slint`；不是將整個 dirty tree 歸給此 change。
- 工作樹有前幾項功能的既存修改；scope 的 `preexisting_dirty` 限制仍適用，路徑歸屬不等於每個 hunk 的歸屬。
- 結案 scope：`/private/tmp/concat-large-v3.fhMJFk/keyprecision-closure-scope.json`；原驗證檔案雜湊基準保留於 `keyprecision-handoff-fingerprints.json`，比對結果見 `keyprecision-closure-guards.json`。
- 最後 build SHA256：`134cecf2f41810bbc1abbb6f7a6b8f98d646e136b58c9d1bd524f230d445f0eb`。
- 最後 build `134cecf2…` 已完成本次實機驗收。較早成功版本 `d38f03d8…` 的紀錄也保留；其後只新增三個 `#[cfg(test)]` 規格案例測試。
- 本次沒有再修改功能程式碼或重新編譯。`keyprecision-closure-guards.json` 比對先前 scope 的所有檔案 SHA256，變更數為零；最新執行檔與真實應用程式目錄 mtime 均符合原紀錄。

## 已執行檢查

以下相對日誌路徑均位於 `/private/tmp/concat-large-v3.fhMJFk/`。

| 檢查 | 結果與證據 | 狀態 |
| --- | --- | --- |
| `cargo test --offline --locked --workspace -j 4 -- --test-threads=1` | 39 suites；1,898 passed、0 failed、20 ignored；`keyprecision-closeout-workspace.log`；來源／測試雜湊比對未變 | passed-prior，未宣稱本次重跑 |
| `cargo check --offline --locked --workspace -j 4` | exit 0；`keyprecision-closeout-check.log`；相關來源未變 | passed-prior |
| `cargo build --offline --locked -p concat -j 4` | exit 0；`keyprecision-closeout-build.log`；執行檔 SHA256 相同 | passed-prior |
| Cargo 退出碼 | `keyprecision-closeout-exits.log`，三項皆 0 | passed-prior |
| `spectra validate keyframe-time-precision` | valid | passed-current |
| 隔離引擎 journey | 最後 build 30 步成功，含 10000 秒、clip/effect keys、半幀替換、clear、undo/redo、save/reopen、30000/1001；`keyprecision-verify/closure-final/evidence/`、`keyprecision-closure-engine.log` | passed-current |
| 最後 build 30fps GUI | `keyprecision-gui/closure/evidence/`：前後 key、Home/End、fine nudge、scrub、ease/Undo、marker；保存文件斷言成功 | passed-current |
| 最後 build rational GUI | `keyprecision-gui/closure-ntsc/evidence/original-time-check.json` | passed-current |
| 最後 build 暫停來源 GUI | `keyprecision-gui/closure-source-solo/evidence/source-acceptance.json` 及 before/after PNG | passed-current |
| 舊的重建 GUI 嘗試 | `final/`、`final-ntsc/` 當時因 screenLocked=1 被阻擋；不是成功結果 | blocked（歷史紀錄） |

Cargo 均從 `src` 執行，保留原本 CARGO_HOME，HOME 指向 `test-home`，`nice -n 19`，離線鎖定依賴。sandbox 禁止外網；workspace 測試僅另允許 localhost／Unix socket。未以中斷命令或 dispatch 作為通過證據。

## 實機成功證據

`keyprecision-gui/reviewed/evidence/acceptance-summary.json` 已由腳本讀取 AX 結果及保存文件並斷言：

- NextKey：`01:23:20:01`、Scale `200`。
- PreviousKey：`01:23:20:00`、Scale `100`。
- 時間碼直接輸入及 3px 一幀拖曳均到達 `:01`、`200`。
- Alt-Up 十次累加一幀到 `:01`、`200`；Alt-Down 十次回 `:00`、`100`。
- 在時間碼欄位按 Home／End 不移動播放頭。
- 短暫播放再暫停，時間碼由 `:01` 前進到 `:14`。
- 新章節標記保存 `5000.033333333334` 秒；所有 clip 資料仍與原 fixture 完全相同。

較早的 `keyprecision-gui/unlocked/evidence/` 另有：無效時間碼保留原時間；ease 改 Linear、由 Edit 選單 Undo、保存後所有 clip 資料完全復原。自動注入 Cmd-Z 沒有完成 undo，未算成功；選單 Undo 才是成功證據，亦未據此宣稱鍵盤有產品缺陷。

### 最後 build 的補驗

- `closure/`：30fps Next/Previous、Home/End、十次 Alt-Up/Down、3px scrub 均核對時間碼與 Scale。ease 改 Linear 的保存文件、選單 Undo 後完整 clip 資料復原、精確 marker 時間都有 JSON 斷言。
- `closure-ntsc/`：30000/1001fps NextKey 顯示 `01:23:15:01`、Scale `200`；焦點進出時間碼後，marker 保存 `5000.033366666667`，等於原始 key.at × duration，未被時間碼文字反向量化。
- `closure-source-solo/`：AX 自動斷言來源仍為 `Source · a.mp4`，輸入與 scrub 分別為 `00:00:01:01`、`00:00:01:02`。像素比較自動確認時間碼以外的預覽內容改變，素材卡片進度線改變欄位為 845–846，符合約 32/120 進度。
- 人工閱讀上述來源截圖可見影片燒錄幀號 0→32、秒數 0.000→1.067，以及暫停時的播放三角形；這些是截圖觀察，**不是自動 OCR 或腳本斷言**。
- 早先 `closure-source/` 視窗在 typed seek 前收到 `File > Close Window` 而結束，原因未知，不歸因於 crash 或其他程序停止；該次未算通過。單獨重跑先遇到一次啟動尚未登記的 executable guard，確認程序已就緒後才操作並成功。

所有擁有的測試視窗均已關閉；本次 PID 80497、81510、87638 已停止，81524 已正常退出。

## 規格對照

七條 requirement、十六個 scenario、一個四列 FPS example；以下分開列出實作與測試，測試執行由上述 workspace 結果支撐。

| Requirement／案例 | 實作位置 | 測試／例值證據 |
| --- | --- | --- |
| 半幀容差：長片、inclusive、nearest/tie、invalid | `concat-project/src/model.rs` 的 `KeyTolerance` 與 contextual key methods | `frame_matrix` 的 24/30/60/30000÷1001、10000 秒；`nearest_ties_and_nonfinite_queries` 的 0.25/0.75；`invalid_context_is_exact_and_short_context_caps` |
| setClipKey：maskWidth 9→4、at 1.4→1 | `commands/properties.rs` | `precision_preserves_documented_key_guard_examples`；一幀／半幀命令矩陣及非有限拒絕測試 |
| clearClipKey：10 秒 30fps、0.51 與 0.5 不匹配 | `commands/properties.rs` | 上述 guard examples；`command_precision_clear_only_nearest_dense_key` |
| Effect keys：兩個效果、entry 5 no-op；clip/effect 同規則 | `model.rs`、`commands/properties.rs` | guard examples；`command_precision_one_frame_keys_survive_at_all_timeline_rates`、inclusive half-frame tests |
| rewindow/split/freeze/merge/speed | `model.rs`、`commands/{properties,clips,chapter_overlay}.rs` | `command_precision_trim_split_freeze_use_old_duration_for_edges`、chapter cap／merge tests；`precision_preserves_documented_split_and_speed_examples` 明確檢查兩段 opacity endpoints、10 秒 speed 2→5 秒、at 0.5→2.5 秒 |
| 文件整理／密集 current 與 legacy keys | `doc.rs`、`editor.rs` | `documented_key_past_end_is_dropped_on_read` 的 at 1.2；current save/reopen、legacy mask position/value/ease tests |
| GUI：f64 身份、exact-first diff、原子拒絕 | `studio.rs`、`studio/keyframes.rs`、key/ruler Slint callbacks | handle collision/stale-context tests、`keyprecision_gui_replay_*`、staged editor isolation tests |
| GUI：導航／預覽／時間碼的 5000 秒補償 | `studio/monitor.rs`、`panes/monitor.rs`、`format.rs`、`timecode-field.slint` | 原先行為失敗 `keyprecision-playhead-red.log`；production helper 的 navigation→preview→value/timecode test；實際 `FrameSpec` builder time bits test；NDF parser/formatter tests；上述實機證據 |

來源時鐘／hover 優先序由 `preview_clocks_stay_precise_and_pointer_hover_remains_a_drawing_input` 測試；完整 publication 接線經獨立審查，且本次單獨來源 GUI 已觀察到預覽與卡片進度同步。Rational FPS 同時具備單元、真實引擎與本次原生 GUI 證據。未聲稱窮舉所有來源格式、作業系統或快捷鍵組合。

## 獨立審查

Reviewer `622e45d8-7950-4b0` 對精度補償相關函式／元件進行唯讀檢查，發現三個 P2，均已修正並重新檢查：

1. Alt fine nudge 每次重新 round 原點，無法累加：新增 dedicated nudge path。新測試先失敗（`keyprecision-nudge-red.log`），再通過；實機雙向十次累加亦通過。
2. Home／End 可能冒泡成播放頭快捷鍵：恢復 NumberField 相同的 caret guards，實機確認。
3. 暫停來源只有 lanes publication，卡片 time/progress 過期：五個新 callback 改用 `on_window!`，經 `publish_chrome → publish_source`；獨立靜態複查確認。

複查未找到這些修正的新具體 blocker。此審查不是對所有混合 dirty hunks 的無限制 clean review；後續來源 GUI 證據是主執行緒實際操作所得，並非 reviewer 宣稱執行。

較早 Advisor 因模型／配額問題失敗，紀錄保留。本次 Advisor 可用，先要求補來源實機確認；補驗後認為可以結案，並要求明確區分自動像素／AX檢查、人工截圖觀察，以及沿用的 1,898 項測試結果。這不是額外的完整程式碼獨立審查。

## 結論

在上述明確範圍內，七條 requirement、十六個 scenario 與四列 FPS example 均有對照證據；task 3.1 已完成，沒有待解的功能 blocker。保留 dirty-hunk 歸屬與平台／格式未窮舉限制。Beads `concat-egy.6.3` 已關閉；結案 scope 與 snapshot check 保存於上述 scratch 目錄，`git diff --check` 通過。不自動 archive、commit 或 push。
