<!--
測試一律用 scratch HOME 並釘 CARGO_HOME（在 src/ 下執行）：
CARGO_HOME="$HOME/.cargo" HOME=<scratch>/test-home nice -n 19 cargo test -p <crate> -j 4
需要模型的測試：CONCAT_OCR_MODELS=<模型資料夾> 加 -- --ignored
-->

## 1. 規則、區域、合併與報告（純函式）

- [x] 1.1 依 design「區域規則：命中框四邊各自的位移，或到畫面邊」「合併：IoU 與間隔；框移動就切段，不加 key」「取樣、盲區與邊界」與「程式放哪裡」，在 `src/crates/concat-vision/src/redact.rs`（新）實作規則與區域型別、`region` 的位移與 `"frame"`、依取樣順序合併成時段（IoU、`bridge`、聯集、前後各延伸一個取樣格）。這是 spec「A match becomes a region by the rule's edges」「Matches merge into source-time spans that leave no gap」。先寫會失敗的測試。驗證：`cargo test -p concat-vision redact` 斷言 spec 的兩個 Example 表、移動框切段且兩段重疊、單格閃爍被橋接、超過 `bridge` 就分段、每個命中格都在其時段內。
  Evidence: `src/crates/concat-vision/src/redact.rs:393`（`Merger`）、`:446`（`push`）；`cargo test -p concat-vision redact` 11 passed；拿掉前後延伸時 2 個測試失敗。
- [x] 1.2 依 design「報告：每一段的證據與該人工檢查的地方」實作 `review` 的六種項目、依時間排序、1,000 筆上限與 `reviewTruncated`，以及每條規則的 `hits`／`spans`。這是 spec「The coverage report names where to look」。先寫會失敗的測試。驗證：`cargo test -p concat-vision redact` 以假的偵測結果斷言 `textRemains`（時段前後的取樣格框內有文字）、`nearMiss`、`lowScore`、`neverMatched`、`decodeFailed`，以及沒有命中時 `spans` 為空。 [after: 1.1]
  Evidence: `src/crates/concat-vision/src/redact.rs`（`ReviewKind`、`Report`、`MAX_REVIEW`）；測試 `the_report_names_where_to_look`、`the_review_stops_at_its_cap`、`nothing_matched_makes_no_span` 通過。
- [x] 1.3 依 design「沒有命中時的延續：先看留下的框，再看保持秒數」，在 `redact.rs` 實作規則的 `hold`（秒，0..600）：往後延續與往回找、`held` 與 `review` 的 `held`、超過 `hold` 仍有文字時報 `textRemains`。這是 spec「A span is kept without a match while its text stays」。先寫會失敗的測試。驗證：`cargo test -p concat-vision redact` 斷言 spec 的 Example 與「No hold」、`hold` 超出範圍被拒。 [after: 1.2]
  Evidence: `src/crates/concat-vision/src/redact.rs:23`（`MAX_HOLD`）、`:1106`（spec Example 與 No hold 的測試）；拿掉往後或往回的秒數上限各讓該測試失敗。

## 2. 辨識與關鍵字比對

- [x] 2.1 依 design「比對：以 CTC 機率做關鍵字比對」與「模型」的字典部分，在 `src/crates/concat-vision/src/ocr.rs`（新）實作字典讀取（yml 的 `character_dict`、單引號跳脫、補 blank 與空白）、關鍵字轉字集（等長寫法逐字合併、不在字典的字報錯）與子字串對齊分數。這是 spec「Keyword rules are data」。先寫會失敗的測試。驗證：`cargo test -p concat-vision --features infer ocr` 以手造的機率矩陣斷言：完全命中為 1、插字降分、夾在長句中仍命中、等長繁簡混寫命中、分數 ≤ 1；字典解析處理 `''''` 與 `'!'`。
  Evidence: `src/crates/concat-vision/src/ocr.rs:145`（`spot`）；`cargo test -p concat-vision --features infer ocr` 9 passed。
- [x] 2.2 依 design「模型：PP-OCRv5 mobile 偵測 + mobile 辨識，官方 ONNX，下載到 `<data>/ocr-models/`」「執行：偵測與辨識都用 CPU」「效能：框的辨識結果跨格重用，影格在記憶體內解碼」與「需要模型的測試以 `#[ignore]` 標記，環境變數指向模型資料夾」，實作偵測（DB 後處理）與辨識（雙線性、高 48、每批 8）、`Model::from_file_cpu`、模型表（URL、大小、sha256）、字典與模型類別數檢查、跨格重用與寬度篩選；需要模型的測試標 `#[ignore]`。這是 spec「Recognition models are fetched once and checked」的載入部分。驗證：以 ffmpeg 產生的合成影片（已知位置畫字）跑 `CONCAT_OCR_MODELS=… cargo test -p concat-vision --features infer -- --ignored ocr`，斷言偵測框包住實際文字範圍、各邊外擴 ≤ 12 px、關鍵字分數 ≥ 0.05；字典與類別數不符時報錯。 [after: 2.1]
  Evidence: `src/crates/concat-vision/src/ocr.rs:310`（`Reader`）、`:660`（ignored 模型測試）；`CONCAT_OCR_MODELS=… CONCAT_OCR_SYNTH=… -- --include-ignored` 通過：已釘選 0.999，框各邊外擴 [7.2, 5.3, 5.5, 8.7] px；搜尋聊天和訊息 0.999，[3.4, 2.0, 4.4, 4.4] px。

## 3. 影格與 job

- [x] 3.1 在 `src/crates/concat-host/src/frames.rs` 只新增 `each`：與 `take` 同一個走法，把每個取樣格的 `Frame` 交給呼叫者，不寫檔。先寫會失敗的等價測試。驗證：`cargo test -p concat-host frames` 斷言 `each` 交出的像素與 `take` 寫出的 PNG 逐位元相同、時間相同。
  Evidence: `src/crates/concat-host/src/frames.rs:379`（`each`）、`:1015`（等價測試）；先紅（E0425）後 21 個 frames 測試通過。
- [x] 3.2 依 design「介面」，在 `src/crates/concat-api/src/ocr.rs`（新）實作 `ocr.start`／`ocr.status`／`ocr.cancel`、一次一個 job、缺模型時下載（`fetching`）、`spans` 分頁、取消、拒絕訊息；`message.rs` 只新增 variant；`lib.rs` 只新增模組、路由與 capability `ocr-redaction`（`version_names_what_the_build_serves` 兩條清單各延長一項）；`contract.rs` 新增回應 schema。這是 spec「OCR job over a media item by source time」與「Recognition models are fetched once and checked」的下載部分。先寫會失敗的測試。驗證：`cargo test -p concat-api ocr` 以注入的假辨識器斷言狀態流轉、`busy`、取消、分頁、每種拒絕、專案文件與 undo 不變；sha256 不符時刪檔並 `failed`。 [after: 1.2, 2.2, 3.1]
  Evidence: `src/crates/concat-api/src/ocr.rs:292`（`impl Api`）；`cargo test -p concat-api` 110 passed；`Api::finish` 取消並等待 OCR job（`src/crates/concat-api/src/lib.rs`）。

## 4. 寫入

- [x] 4.1 依 design「寫入」的位置部分，在 `src/crates/concat-project/src/mask_rect.rs` 只新增 `media_to_frame`。先寫會失敗的測試。驗證：`cargo test -p concat-project mask_rect` 斷言往返：對無旋轉的 crop／flip／scale／offset／stretch 組合，`to_mask(output-frame, media_to_frame(r))` 等於 `to_mask(media-source, r)`；旋轉時結果是四角外接矩形；被 crop 掉的部分被夾掉、完全裁掉時回 None。
  Evidence: `src/crates/concat-project/src/mask_rect.rs:256`、`:645`（144 個無旋轉組合往返 ≤ 1e-6）。
- [x] 4.2 依 design「寫入」的時間部分，在 `src/crates/concat-project/src/source_map.rs` 只新增 `map_source_span`，只呼叫 engine。先寫會失敗的測試。驗證：`cargo test -p concat-project source_map` 斷言 spec 的「Footage cut in two」「Footage played at double speed」，曲線變速時兩端與 `timeline_time_of` 一致，Enhance 複本的 offset 與 `map_source_times` 一致。
  Evidence: `src/crates/concat-project/src/source_map.rs:187`；剪成兩段、2 倍速、曲線變速、Enhance 複本測試通過。
- [x] 4.3 依 design「寫入」，實作 `addRedactionLayers`（`src/crates/concat-project/src/commands/redaction.rs`（新）；`commands/mod.rs` 只新增 variant、數值檢查與分派）：新 lane、區間著色、Layer 帶效果與參數與 mask、跳過與拒絕。這是 spec「Redaction spans become masked layers through the engine's maps」「addRedactionLayers refusals」。先寫會失敗的測試。驗證：`cargo test -p concat-project redaction` 斷言每個 Layer 的 start／duration、mask 等於 `setClipMaskRect` 對同一 `output-frame` 框的結果、重疊時段在不同 lane、一次 undo 後專案 JSON 逐欄相同、空 `spans` 拒絕且 undo 歷史不變、placement 有 key 拒絕並點名 clip、隱藏 lane 跳過。 [after: 4.1, 4.2]
  Evidence: `src/crates/concat-project/src/commands/redaction.rs:46`、`:546`（一次 undo 逐欄相同）、`:570`（空 spans 拒絕且不加 undo 步驟）；`cargo test -p concat-project` 337 passed；三種破壞（忽略隱藏 lane、placement 換成 IDENTITY、全放同一 lane）各讓測試失敗。

## 5. MCP 與文件

- [x] 5.1 依 spec「MCP ocr_redaction tool」，在 `src/crates/concat-mcp/src/tools.rs` 只新增工具 `ocr_redaction`（啟動、等待、取消）、舊版視窗的兩種拒絕、`samples()` 一筆；`backend.rs` 只新增常數。`docs/MCP.md` 補一列與一段說明（規則形狀、繁簡寫法、寫入流程）。驗證：`cargo test -p concat-mcp` 全綠，含舊版視窗的測試；以 `tools/list` 精簡 JSON 量總長，記錄改動前後，必須 < 150,000。 [after: 3.2, 4.3]
  Evidence: `src/crates/concat-mcp/src/tools.rs:683`（工具說明）、`:694`、`:1818`、`:1864`；`cargo test -p concat-mcp` 68 + 7 passed；headless `tools/list` 精簡 JSON 58 個工具共 140,055 bytes，`ocr_redaction` 5,684，最大 `clip_update` 27,756。

## 6. 真機驗證與量測

- [x] 6.1 新 journey `.claude/skills/verify-concat/features/journeys/ocr-redaction.json`（合成影片：已知位置、已知時段的文字；clip 有 scale、offset、crop、flip），經 headless MCP 偵測、寫入、`preview_frame`，斷言文字區域被 pixelate、區域外像素不變、時段外不變；加進 SKILL.md 與 features/README.md 的索引。驗證：實跑 PASS；把 `addRedactionLayers` 的 placement 換算拿掉（`media_to_frame` 改傳 `Placement::IDENTITY`）後實跑 FAIL，結果記在本任務下。 [after: 5.1]
  Evidence: `.claude/skills/verify-concat/features/journeys/ocr-redaction.json`；實跑 PASS（run-id ocr-redaction）；`Placement::IDENTITY` 的變體 FAIL：`24-diff: insideMean = 0.0, want > 20`（墨跡右緣那條沒被打碼）。
- [x] 6.2 在 `docs/research/2026-11-06-ocr-redaction/` 放 GT 解析與比對腳本（唯讀讀 on-and-above 的 `concat.json`，在 scratchpad 的專案複本上跑），先跑 5–10 分鐘片段，再跑整集。報告每段 GT 被涵蓋的時間比例與面積比例、多遮量、漏遮逐一的原因；耗時、每格耗時、CPU／CoreML、限制因素；scratchpad 占用空間；把結果寫回 design 的 Open Questions。驗證：腳本輸出與報告檔。 [after: 6.1]
  Evidence: `docs/research/2026-11-06-ocr-redaction/README.md`、`gt_run.py`、`gt_compare.py`、`full-episode-excerpt.json`；結果寫回 design 的 Open Questions。
- [x] 6.3 收尾：`cargo test --workspace` 全綠（記錄 passed／failed 加總）、golden S1–S7 對 `~/concat-golden/sync-20261105` PASS、`git diff main` 三個熱點檔沒有刪除行、`spectra validate ocr-redaction` 與 `spectra analyze ocr-redaction` 無未解問題、以 git diff --shortstat main 記錄 diff 行數。 [after: 6.2]
  Evidence: `cargo test --workspace` 1670 passed、0 failed（37 組）；golden S1–S7 PASS；三個熱點檔對 main 0 刪除行；`git diff --shortstat main` 見提交說明。

## 7. 第二輪：錨點、延續與預警（整集比對的漏遮）

- [x] 7.1 依 design「錨點：同一塊私密區域的其他穩定文字，各自帶區域」，在 `redact.rs` 新增 `Anchor`（`keywords`、`minScore`、`region`、`opens`）與規則的 `anchors`，`anchors()` 攤平所有規則的錨點（`Seen.scores` 的順序），同格同規則重疊的命中合成一個，`opens: false` 只延續；`ocr.rs` 的 `Reader` 依錨點建字集；時段少了先前命中過的錨點時報 `anchorLost`。這是 spec「Anchors keep a span while its keyword is gone」。先寫會失敗的測試。驗證：`cargo test -p concat-vision redact`；只留各規則自己的關鍵字時新測試失敗。
  Evidence: `src/crates/concat-vision/src/redact.rs`（`Anchor`、`anchors`、`Merger::push` 的 cluster、`Lost`）；測試 `another_anchor_keeps_a_span_while_its_heading_is_gone`、`an_anchor_that_does_not_open_only_keeps_a_span_going`；變體「只留自己的關鍵字」兩個測試 FAILED。
- [x] 7.2 依 design「沒有命中時的延續：先看留下的框，再看保持秒數」與「預設值往保護隱私的方向」，實作 `persisted`（上次命中的框 ≥ 3 個仍在原位）、`held` 改看上次命中的區域、`hold` 預設 30 s、`textRemains` 從 `at` 跟到 `to`（≤ 600 s，前後兩側）。這是 spec「A span is kept without a match while its text stays」。先寫會失敗的測試。驗證：`cargo test -p concat-vision redact`；`PERSIST_BOXES` 999、`textRemains` 只報一格、`DEFAULT_HOLD` 0 三個變體各讓對應測試失敗。
  Evidence: `boxes_left_standing_keep_a_span_and_moving_ones_do_not`、`a_rule_holds_thirty_seconds_unless_it_says_otherwise_and_its_anchors_are_checked`；三個變體各 1–2 個 FAILED；本 change 自己的兩個舊測試改了 `textRemains` 的斷言（`at` 由緊鄰的一格改成往前跟到的最早一格，另加 `to`）。
- [x] 7.3 研究資料：以 CTC 分數在漏遮時段的影格上量候選錨點（影格只在 scratchpad），`gt_run.py` 的規則加 Codex 側欄的「新對話」「語音」錨點與分享畫面規則（「改為共用」「位使用者」開段、「搜尋聊天」只延續；最初以「停止分享」開段，整集時整個畫面被糊掉 89 分鐘，已換掉），`gt_compare.py` 把多遮拆成「沒有 GT 的時刻」與「GT 旁邊」，新增 `flags.py` 檢查上一輪每個漏遮時刻是否被 `review` 標出。先在 c2516、c2527、c2507–c2511 前後各 2 分鐘迭代。驗證：三段片段全部完整涵蓋、上一輪的漏遮時刻全部被標出。
  Evidence: 片段 5715–6171、9103–9352、2001–2379：c2507–c2512、c2516、c2527 完整涵蓋 1.0；上一輪漏遮時刻 432/432、17/17、65+13+65+117+19 全被標出（`anchorLost`、`persisted`、`held`、`textRemains`）。
- [x] 7.4 以最終版本與最終預設值重跑整集，記錄每段 GT 的涵蓋率、兩種多遮比例（與上一輪對照）、`flags.py` 的結果與耗時，寫回 README 與 design 的 Open Questions。 [after: 7.3]
  Evidence: README「Round 2」：程式 316e5c0f、規則 75ef5af2、預設 hold 30；21 段 GT 每個取樣時刻都完整涵蓋（Codex 100%、LINE 100%）；多遮 85.0%（沒有 GT 的時刻 41.1%、GT 旁邊 43.9%），上一輪 hold 30 為 65.6%（16.6%、49.0%）；`flags.py` 對上一輪 hold 0 的 53 個洞 1,398 個時刻、hold 30 的 7 個洞 728 個時刻全部被標出；扣掉睡眠每格 0.260 s。
- [x] 7.5 收尾：`cargo test --workspace`、golden S1–S7、journey `ocr-redaction.json`、`spectra validate`／`analyze` 無 finding、`tools/list` 總長、每個新 commit 的受影響 crate `cargo test --no-run`。 [after: 7.4]
  Evidence: `cargo test --workspace` 1674 passed、0 failed（37 組）；golden S1–S7 PASS；journey `ocr-redaction.json` PASS（run-id ocr-redaction-r3）；`spectra validate` 通過、`spectra analyze` 0 finding；`tools/list` 142,607 B（58 個工具）；316e5c0f 之後每個 commit 的 `src` 樹相同於 316e5c0f 或只改 `concat-mcp` 測試，`cargo test --no-run -p concat-vision -p concat-api -p concat-mcp` 通過；三個熱點檔對 main 0 刪除行。

## 8. 第三輪：依使用者的逐圖判斷收斂

- [x] 8.1 計分工具：`docs/research/2026-11-06-ocr-redaction/verdicts.py` 讀 `user-verdicts-20261110.txt` 與任一個結果，逐行判定「不行」「該遮但框太大」，並做 GT 檢查（同 `gt_compare.py`、矩形運算）；`verdict-targets.json` 存審查列（規則、時段、紅框）與 49 張「該遮」影格上手標的 `must`／`allow` 框（只有座標）。驗證：以第二輪結果跑出基準，多數不及格。
  Evidence: 4be3d364；第二輪結果（r3）「不行」0/105、「該遮」0/49、GT 整框未遮 0；第一輪 0/105、0/49、279。
- [x] 8.2 重播：`src/crates/concat-api/tests/ocr_replay.rs`（`#[ignore]`）把一次整集 OCR 的每格框與錨點分數錄下，之後以任意規則重新合併，不再讀影格。驗證：第二輪的程式與規則重播 0–3,490 s，時段與第二輪整集結果逐一相同。
  Evidence: 50e8b0f0；整集錄製 20,462 格 4,901.6 s（辨識 417,684、沿用 1,413,488，與第二輪相同）；HEAD 程式＋第二輪規則重播 0–3,490 s 的時段與 r3 相同。
- [x] 8.3 依 design「第三輪」修改 `redact.rs`：時段不再往回延；`persist`；`fit`（`pad`、`rowsAt`、`gap`）；`regions: "intersect"` 與時段跟著區域切段；預設 `hold` 0、`persist` 0、`bridge` 4。先寫會失敗的測試。驗證：`cargo test -p concat-vision redact`，每個新行為的變體各讓對應測試失敗。 [after: 8.2]
  Evidence: 7da04adc、0486c5a2、514cc6ea、0c671245；`cargo test -p concat-vision redact` 20 passed；把 persist 上限、fit、跟著區域切段、inside 各自停用時，對應測試失敗（各 1 個）。`concat-api` 的 `a_job_runs_to_the_end_and_changes_no_project` 改為 hold 0 的結果（0–1.5 s、無 held），本 change 自己的測試。
- [x] 8.4 規則（`gt_run.py`）：Codex 側欄以頂部選單、標題與頁尾為錨點、取交集、`fit` 只取清單的列；LINE 不變；Meet 只遮人像方格列；拿掉分享畫面規則。在重播上迭代到逐圖判斷與 GT 私密部分都過關。 [after: 8.3]
  Evidence: 5d8c40e7、514cc6ea、5bec7a57；整集重播「不行」93／105、「該遮」45／49；不用 `fit` 時 34／49。
- [x] 8.5 GT 的私密部分：在影格上核對每段 GT 何時、哪裡真的有私密內容（`gt-private.json`），把手做框的提早、延後與超出視窗的部分分開列。 [after: 8.4]
  Evidence: `gt-private.json`（5bec7a57；21 段、8,357 個取樣時刻，342 個沒有私密內容）；核對找出 Meet 的另外兩種版面、子母畫面與分享選擇框，規則因此新增 `inside` 與三條 Meet 規則。
- [x] 8.6 以最終程式與預設值重跑整集（背景、輪詢、扣掉睡眠），`verdicts.py` 與 `gt_compare.py` 對照第一、二輪。 [after: 8.5]
  Evidence: 10:09–11:30 整集 4,837.4 s、0.236 s／格、pmset 無睡眠；「不行」93／105、「該遮」45／49、GT 私密部分未遮 2（c2515 4,293.0–4,293.5 s）、GT 整框未遮 7,959、有遮罩 4,218.5 s（無 GT 151 s）、GT 外面積時間 12.0%；第一輪 0／105、0／49、279、8,291.5 s、4,115 s、90.5%，第二輪 0／105、0／49、0、7,664 s、3,487.5 s、89.3%。
- [x] 8.7 審查頁 `~/Desktop/Concat/ocr-review-20261110/`：`review.py` 產生逐圖判斷按鈕與上次判斷時刻的重看；原審查資料夾不動；原專案 mtime 不變。 [after: 8.6]
  Evidence: `~/Desktop/Concat/ocr-review-20261110/review.html`（9 列、上次判斷的 109 個時刻重看、254 張圖、15.1 MB）與 `project/`；`on-and-above` 與其 `concat.json` 的 mtime 1793078599／1792832461 前後相同。
- [x] 8.8 收尾：`cargo test --workspace`、golden S1–S7、journey `ocr-redaction.json`、`spectra validate`／`analyze`、`tools/list` 總長、每個新 commit 的 `cargo test --no-run`；design、spec、MCP.md、README 更新。 [after: 8.7]
  Evidence: `cargo test --workspace` 1,679 passed、0 failed（e3d4e1fa）；golden S1–S7 PASS；journey `ocr-redaction.json` PASS；`spectra validate` valid、`analyze` 0 findings；`tools/list` 145,572 bytes；50e8b0f0、7da04adc、0486c5a2、5d8c40e7、514cc6ea、0c671245、e3d4e1fa 各自 `cargo test --no-run -p concat-vision -p concat-api -p concat-mcp` 通過。

## 9. 第四輪：Finder 與 Meet 重排版收尾

- [x] 9.1 新增規則欄位 `leadBelow`：首次命中分數低於門檻時保留前一個取樣格，清楚命中時從該格開始。`line-search: 0.5` 讓 5,203.5 s 不再遮 Finder，並保留兩個 LINE 淡入。先寫行為測試。
  Evidence: feac8552；`cargo test -p concat-vision redact` 21 passed；`cargo test --no-run -p concat-vision -p concat-api -p concat-mcp` 通過。
- [x] 9.2 規則新增 `meet-relayout`，補 4,293.0–4,293.5 s；片頭依使用者決定不遮，`meet-pip` 以 `leadBelow: 0.5` 從 34.0 s 開始。受影響時段前後切片的私密未遮皆為 0。
  Evidence: 真實 OCR 切片 4,170–4,420、5,080–5,325、0–40、2,100–2,160、5,180–5,230；`meet-relayout` 只在 4,293.0 s 命中。
- [x] 9.3 最終整集與私密 GT 計分：20,462 格，私密部分未遮為 0；保留 Codex 頁尾右側 48 px，因 32 px 變體在真實切片造成 221 個私密取樣格露出。
  Evidence: 整集 4,341.1 s、0.2122 s／格，無睡眠；「不行」93/105、「該遮」45/49、無 GT 遮罩 150.5 s、GT 外面積時間 11.9%。
- [x] 9.4 產生第四輪審查頁；使用者指出 8 個 Codex 邊界取樣格不該遮，新增對稱的 `trailBelow`，並讓 `leadBelow`／`trailBelow` 只裁孤立邊界，不裁同規則相鄰框之間的重疊。只含 8 個修正時刻的精簡審查頁全數「可以」。
  Evidence: `~/Desktop/Concat/ocr-review-20261111-fixes/`（8 個時刻、16 張前後圖）；真實 OCR 五個切片私密未遮 0。
- [x] 9.5 fresh verifier 驗收；多輪獨立驗收逐一關閉熱點刪除、模型 SHA、半開端點、failed-job、短 span、GT 與 hold／persist 狀態問題。最後針對性 verifier 依 spec 確認 continuous hold／persist 為一段，空白後為兩段且無 `bridged`，整體 PASS。
  Evidence: workspace 1,682 passed／0 failed；golden S1–S7 PASS；OCR journey PASS；五段 fresh OCR 私密未遮 0；tools/list 146,657 bytes；三熱點檔 0 刪除行；Spectra validate／analyze clean。
