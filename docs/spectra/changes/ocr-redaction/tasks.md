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
- [x] 1.3 依 design「保持：`hold` 秒數內，關鍵字消失但區域內還有文字就延長時段」，在 `redact.rs` 實作規則的 `hold`（秒，0..600）：往後延續與往回找、`held` 與 `review` 的 `held`、超過 `hold` 仍有文字時報 `textRemains`。這是 spec「A rule can hold its span while text stays in the region」。先寫會失敗的測試。驗證：`cargo test -p concat-vision redact` 斷言 spec 的 Example 與「No hold」、`hold` 超出範圍被拒。 [after: 1.2]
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
