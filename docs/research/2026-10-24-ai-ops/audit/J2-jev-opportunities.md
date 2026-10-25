# Concat × Jev 適用性評估報告（J2）

範圍：只讀分析。Repo：`/Users/slc_javi/My Projects/app_develop/repo-study/Concat`（`src/crates/*`，排除 `src/patches/`）。路徑相對 `src/crates/`，除非另註。
依據：TypeSafe 官方文件（`docs.typesafe.ai/*.md`，已讀 system-one、how-to-build、use-case-map、primitives、box、images、confidence、patterns 四篇、cookbooks function_calling / semantic_find / skill_suggestion、model-jaggedness/jev-1.13、models）、`typesafe-me` SKILL §5、實驗 `scratchpad/jev/REPORT.md`、盤點 A–D、bd 35 項。
所有「效益」數字：有實測者標明來源；其餘為推估，標 [UNVERIFIED]。未呼叫任何 TypeSafe API。

---

## 0. 結論（先看這裡）

1. Jev 在 Concat 的甜蜜點是「大量、重複、語意模糊但答案空間封閉」的判斷：資源庫語意搜尋、長片逐窗分類（閒置/示範/講解）、隱私畫面偵測的第二意見、字幕/章節邊界的 Noul 檢查。這些都是現在由規則（子字串）或 agent 的 LLM 推理硬扛的地方。
2. 不該用 Jev：任何數值/時間運算（ripple、mapSourceTime、keyframe 間距、碼率/fps）、狀態機（專案鎖、輸出佇列、marker 錨定）、文字生成（章節標題、字幕內容、TTS 文稿）、效能/硬體問題（G1）。這些全部留在程式碼。
3. 前 5 名（效益÷成本）：①資源庫語意搜尋 ②長片逐窗閒置/示範分類 ③隱私畫面偵測第二意見（G6.5 增量）④字幕 ASR 誤辨檢查 ⑤章節邊界確認＋標題候選挑選。全部純文字即可；圖片/Box 沒有任何一項「必須」，且隱私上不建議。

---

## 1. Jev 能力邊界（取自官方文件，作為評分尺）

| 面向 | 事實（來源） | 對 Concat 的意義 |
| --- | --- | --- |
| 輸出 | 只回 Choice/Score/Noul 機率＋confidence（Choice/Score 才有 confidence；Noul 直接給機率），不生成文字（system-one.md） | 標題、字幕、說明文字一律不用 Jev；只能「從候選中挑」 |
| 速度/價格 | 單次約 0.5 s；jev 系列 US$0.042/Mtok input、output 免費（models.md）；實驗 80 次請求 108k token ≈ US$0.0045、6 併發 6.6 s（REPORT.md） | 逐窗掃 5000 筆可行：約 US$0.3、約 7 分鐘（REPORT.md 估算） |
| Context | 每請求 64k、每問題 32k（models.md）；state 無關內容會降準（jev-1.13 jaggedness §5） | 長逐字稿要切窗；先用程式碼過濾 |
| 弱點 | 不擅長計數、數值、日期/時間比較、多層間接、生成；Choice 偏向第一個選項；會被 state 中的對抗/誘導文字影響（jev-1.13.md） | 時間軸運算、座標、速度倍率全留程式碼；使用者影片內文字視為不可信輸入 |
| 圖片/Box | dreamer-ready（實驗功能），需 header `TypeSafe-Danger-Zone-Images: true`，不建議生產（images.md、box.md） | 打碼/偵測用圖片＝隱私＋不穩，雙重不建議 |
| 設計守則 | 逃生選項、事實與敘述分離、缺政策導致低信心（加一句政策 Codex FP 4→2，REPORT.md §政策消融）、Noul 優先於 Choice、行動價值門檻、`current_intent`、重複呼叫一致性＋遲滯（typesafe-me §5.1–5.9） | 所有設計列都套用；破壞性動作（打碼漏判）走程式碼閘門，Jev 只是證據 |
| 模式 | fan-out（一請求多問題）、confidence 路由、composite scoring、intent routing（patterns/*.md） | 逐窗分類用 fan-out；打碼用 confidence 三段路由（自動/標記人審/不動作） |

另有兩個結構性約束（非 Jev 文件，來自 repo）：

- Concat 是 AGPL、本機優先，模型皆本機（`concat-vision/Cargo.toml`、`concat-speech/Cargo.toml`）；Jev 為雲端，必須「選用、預設關、離線時回退規則」。
- 現有 MCP 沒有轉錄（`rg transcri concat-api concat-mcp concat-server` 無命中，見 bd concat-egy.3.5），轉錄只在 GUI（`concat/src/panes/captions.rs:100`）。需要逐字稿的 Jev 用法在 API 補上之前，只能由 agent 端提供文字。

---

## 2. 既有使用者功能盤點（file:line）

| # | 功能 | 位置 | 備註 |
| --- | --- | --- | --- |
| U1 | 效果/濾鏡/轉場/音訊效果庫：127 個套件（filter 57、audio 25、effect 23、transition 22；約 30 個分類） | `concat-effects/packages/*/effect.toml`；載入 `concat-effects/src/catalogue.rs:716`；別名 `manifest.rs:168`、`catalogue.rs:541` | 名稱、描述僅英文，不在 `concat/locales/*.json`（zh-TW 查無 Golden/Vaporwave） |
| U2 | 庫的搜尋：`name`/`description` 小寫子字串比對；有查詢時跨所有書架 | `concat/src/studio.rs:1237`、`:1267-1271`；`library_query` `:9592`；UI `concat/ui/workspace/media-pane.slint:1360`、`:2677-2736` | 無同義詞、無語意、無多語；全文 17.5 KB（名稱/描述/分類/別名欄位）≈ 5k token |
| U3 | 效果預覽卡 | `concat/cards/*.jpg`（102 張） | 視覺資產，非搜尋資料 |
| U4 | 字幕：轉錄（whisper.cpp）、腳本斷句、SRT 匯入 | `concat-speech/src/transcribe.rs:258`（Segment 只有 start/end/text，無信心值）、`:270`、`:292`；`concat/src/panes/captions.rs:100`、`:787`（script_captions）、`:831`（wrap_caption）；`concat-project/src/srt.rs` | Whisper 無逐句信心，Jev 可補一個語意層訊號 |
| U5 | 語音：TTS（Kokoro/Pocket/Chatterbox）、聲音複製、旁白錄音 | `concat-speech/src/tts.rs:57`、`:332`；`concat/src/panes/speech.rs:68`；`concat-host/src/voices.rs:46`；`concat/src/panes/voiceover.rs:1` | 生成類，不用 Jev |
| U6 | 語音增強/降噪（FFmpeg 鏈） | `concat-effects/packages/concat.enhance-voice/effect.toml:3`、`concat.denoise/effect.toml:3` | 參數化 DSP，不用 Jev |
| U7 | 影片放大 Real-ESRGAN | `concat-host/src/enhance.rs:4`；`concat-vision/src/enhance.rs:63` | 純影像運算 |
| U8 | 去背（人物/物件/自動）、智慧筆刷 | `concat-host/src/cutout.rs:239`；`concat-project/src/model.rs:457`（Subject）、`:470-478`；`concat-host/src/brush.rs:41`；`concat-vision/src/segment.rs:46`、`brush.rs:47` | 逐像素遮罩，不用 Jev |
| U9 | 穩定化（Shi-Tomasi＋LK 光流） | `concat-host/src/stabilize.rs:144`；`concat-vision/src/stabilize/track.rs:462` | 數值幾何 |
| U10 | 專案範本（槽位替換） | `concat-host/src/templates.rs:168`（list）、`:272`（instantiate）；MCP `template_list` `concat-mcp/src/tools.rs:414`、`template_instantiate` `:422` | 槽位對媒體的配對是潛在語意題 |
| U11 | 標題/文字預設（32 組）、字型搜尋 | `concat/text-presets/*`；`concat/src/presets.rs:168`、`:271`；`concat-text/src/lib.rs:63`；字型搜尋子字串 `concat/src/studio.rs:9374-9379`；`concat-host/src/titles.rs:38` | 同 U2：預設名稱搜尋可語意化 |
| U12 | 關鍵影格/緩動 | `concat-project/src/model.rs:1198`（4 種 ease）；`concat/ui/workspace/keyframes-pane.slint`；MCP `keyframe_set` `tools.rs:375` | 數值 |
| U13 | 變速曲線與預設（montage/hero/bullet…） | `concat-project/src/speed.rs:49`；`concat/src/speed_ramp.rs:1`；MCP `clip_speed` `tools.rs:354` | 預設挑選可語意化，曲線本身是數值 |
| U14 | 調色（色輪、曲線） | `concat/src/grading.rs:21`；`concat/ui/inspector/grading.slint` | 數值 |
| U15 | 輸出設定（編碼器、10-bit、HDR、碼率） | `concat/src/panes/export.rs:70`、`:445` 一帶（ExportSpec）；`concat-export/src/lib.rs:428`；MCP `export_start` `tools.rs:429` | 規則/數值 |
| U16 | 專案清單搜尋與排序 | `concat/src/panes/start.rs:588`；`concat/ui/start.slint:1182` | 子字串；專案名稱可能含私人資訊 |
| U17 | 鍵盤對應表（無命令面板） | `concat/src/keymap.rs:1`；`rg command.?palette` 在 .rs/.slint 無命中 | 沒有「命令/搜尋面板」；若新增，是函式呼叫對映題（cookbooks/function_calling） |
| U18 | 音效/音樂庫（遠端 manifest、分類） | `concat-host/src/sounds.rs:1`；`concat/src/panes/sounds.rs:97`、`:421`；`docs/AUDIO_LIBRARY.md` | 檔名如 `whoosh-air-short.ogg`，manifest 內是否有描述/標籤 [UNVERIFIED]（遠端，未讀） |
| U19 | 批次音量、波形峰值 | `concat/src/batch_volume.rs:1`；`concat-host/src/media.rs:270` | 數值 |
| U20 | 重新連結/整合素材 | `concat/src/panes/relink.rs:36`；`concat-host/src/consolidate.rs` | 檔案比對，規則 |
| U21 | 26 語系 UI | `concat/locales/*.json`（各 913 行） | 內容為 UI 字串，不含效果名稱 |
| U22 | MCP 工具集：43 個工具（專案/媒體/剪輯/效果/字幕/輸出/預覽） | `concat-mcp/src/tools.rs:169`（concat_version）至 `:461`（preview_frame）；`effects_list` `:406`；`captions_add` `:366`；`clip_mask` `:321`；`timeline_read` `:217` | agent 的唯一入口；`effects_list` 回整份目錄供 LLM 自選 |

---

## 3. 逐項適配評估

圖例：★★★ 強烈建議／★★ 可行但有前提／★ 邊際／不適合。程式碼負責一切運算、閾值、副作用；Jev 只回機率。「送出資料」欄標隱私風險等級：無／低／中／高。

### 3A. 既有功能

| ID | 項目 | 目前做法 | Jev 設計 | 留在程式碼 | 送出資料與隱私 | 預期效益 | 適合度 | 理由 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| A1 | 效果/濾鏡/轉場/音效庫搜尋（U1、U2） | 規則：英文子字串 `studio.rs:1271`；中文/同義詞（「復古底片感」「柔一點」）查不到 | 單次請求：state＝`{query, candidates:[{id,name,category,description,aliases}]}`；一個 Choice（options＝候選 id，仿 semantic_find 的 line-id 排名）＋一個 Noul「目錄中有符合此需求者」當逃生（無答案時顯示「找不到」，而非硬排第一）。名次取前 N，以機率相對差顯示 | 目錄載入、kind/分類過濾、排序呈現、套用效果（`apply-effect`）、快取（目錄雜湊＋query）、Jev 失敗/離線回退子字串 | 使用者輸入的查詢字串＋公開目錄文字（約 5k token）；隱私：低（查詢可能含專案語境，僅送查詢本身） | 更準（跨語言/同義詞）；更快（單次 0.5 s、約 US$0.0002/次，推估自 17.5KB≈5k token×$0.042/M）；摩擦↓。命中率提升量 [UNVERIFIED]，需 §5 實驗 | ★★★ | 純語意匹配、答案空間封閉（127 個 id）、零隱私、錯了成本≈0（使用者看清單選）。Choice 順序偏誤要打亂候選順序重跑一致性（jaggedness #8） |
| A2 | MCP `effects_list` 給 agent 的挑選（U22） | LLM：agent 讀整份目錄自己挑，耗 agent context | 同 A1，做成 `effects_find{query,kind?}`，回 top-K＋confidence；agent 仍可用 `effects_list` 全量 | 工具 schema、kind 過濾、K、效果參數驗證 | 同 A1 | 更省（少讀整份目錄進 agent context；量 [UNVERIFIED]，先量 `effects_list` 回應大小）；更少摩擦 | ★★★ | 與 A1 共用同一實作，邊際成本近 0 |
| A3 | 文字預設/範本/變速預設挑選（U10、U11、U13） | 人工瀏覽；字型子字串 | 同 A1 套用於 32 組文字預設、範本清單、變速預設 id；範本槽位配對（媒體→槽位）另見 B5 | 預設套用、參數 | 低：僅預設名稱/描述；範本若用「專案名稱」配對則屬中 | 更快（找預設）；量 [UNVERIFIED] | ★★ | 候選集小（32／十數個），人工瀏覽尚可；價值次於 A1，但共用基建 |
| A4 | 音效庫搜尋（U18） | 分類瀏覽；遠端 manifest | 同 A1；state＝檔名＋manifest 欄位；若 manifest 無描述，僅靠檔名（`whoosh-air-short`）仍可語意匹配，但上限受限 | 下載、sha256 驗證（`docs/AUDIO_LIBRARY.md`） | 低 | 更快；manifest 欄位 [UNVERIFIED] | ★★ | 與 A1 同機制；資料品質決定上限，需先讀 manifest |
| A5 | 字幕品質檢查（U4） | 無；agent 的 LLM 逐句檢 | 對每句字幕一個 Noul「此句含疑似語音誤辨的詞（給定主題與術語表）」＋ Noul「此句斷句不完整」；state 分欄：`facts{text,duration_s,chars_per_s}`（數值由程式碼算）、`glossary`、`current_intent{video_topic}`，敘述不混入事實 | 字數/秒數/行長計算、換行（`captions.rs:831`）、套用修正、閾值＋重複呼叫一致性 | 字幕全文（影片內容）；隱私：中（含講話內容），需使用者同意 | 更準：Whisper 無信心值（`transcribe.rs:258`），Jev 提供語意訊號；成本：5000 句≈ 5000×約 1k token≈US$0.2 [UNVERIFIED，推自 REPORT 每請求 1.35k token]；準確度未知 | ★★ | 同音錯字需上下文與術語表（缺政策→低信心，§5.3）；只當「旗標待查」，不自動改字（生成/修正屬 LLM/人） |
| A6 | 字幕修正文字本身 | LLM／人工 | — | — | — | — | 不適合 | 生成類（jev-1.13 #9）；Jev 只能挑候選 |
| A7 | 語音增強/降噪/DSP 參數（U6） | 規則：固定 ffmpeg 鏈 | 不用 | 全部 | — | — | 不適合 | 數值信號處理 |
| A8 | 去背、筆刷、放大、穩定化（U7–U9） | 本機 ONNX/光流 | 不用 | 全部 | 若送圖才可用，見 §6 | — | 不適合 | 逐像素/幾何運算，Jev 不輸出遮罩；Box 為實驗功能且需外送影格 |
| A9 | 調色、關鍵影格、緩動、速度曲線數值（U12、U14） | 數值 | 不用 | 全部 | — | — | 不適合 | 數值精度是 Jev 弱項（jev-1.13 #2），也不需要判斷 |
| A10 | 輸出預設選擇（U15）：依平台/用途挑碼率、解析度 | 人工填表 | 可選：Choice「這份輸出的目的」（YouTube/社群直式/存檔/檔案過大要小）→ 程式碼查表給參數 | 查表、碼率計算、硬體偵測 | 低：僅使用者描述 | 更少摩擦；本質是 4–6 個選項的 UI 預設，不需雲端模型 | ★ | 有固定 UI 預設就夠；僅在「自然語言描述需求」時才有意義 |
| A11 | 自然語言命令面板（U17，目前不存在） | 無 | 仿 function_calling cookbook：Choice 選動作（`keymap.rs` 的動作表）＋各參數為封閉集 Noul/Choice；數字（「加速 2 倍」）由 regex 抽取，不交給 Jev | 動作執行、參數驗證、undo、低信心時回問 | 使用者指令文字；低 | 更少摩擦（新功能，非改善既有）；準確度 [UNVERIFIED] | ★★ | 動作集封閉、適合；但等於新功能（需 spectra change），且 agent 已能用 MCP 完成相同事，價值在「不開 agent 的終端使用者」 |
| A12 | 專案清單搜尋（U16） | 子字串 | 不建議 | — | 專案名稱可能含客戶/私人名稱，外送為「中」風險 | 邊際 | 不適合 | 專案數少、名稱本身就是關鍵字，外送隱私成本大於效益 |
| A13 | 素材重新連結（U20） | 檔名/路徑規則 | 不用 | — | — | — | 不適合 | 檔案系統比對、確定性規則 |

### 3B. 規劃中功能（bd G1–G6）

| ID | 項目（bd） | 目前做法 | Jev 設計 | 留在程式碼 | 送出資料與隱私 | 預期效益 | 適合度 | 理由 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| B1 | G1 輸出效能（egy.1.1–1.4：x264 thread_count、硬體解碼、基準） | 程式缺陷＋量測 | 不用 | 全部 | — | — | 不適合 | 純工程缺陷（`thread_count` 未設定等），無語意判斷 |
| B2 | G2 輸出 API/佇列/專案鎖（egy.2.1–2.5） | 狀態機＋檔案鎖（`concat-api/src/lib.rs:169`、`concat/src/studio.rs:8378`） | 不用 | 全部 | — | — | 不適合 | 狀態機、競態、鎖語意必須確定性；錯一次＝資料損毀 |
| B3 | G3 編輯指令：ripple、遮罩像素座標、mapSourceTime（egy.3.1–3.7） | 程式碼；agent 手算 | 不用 | 全部 | — | — | 不適合 | 時間/座標運算＝Jev 明列弱項（數值、日期/時間比較，jev-1.13 #2、#3）；`resolve_moves` 不照座標放（盤點 B）更需確定性 |
| B4 | G4 預覽品質（egy.4.1–4.2：預設 Half→Full、Auto 降級） | 規則（播放中降級、暫停升級） | 不用 | 全部 | — | — | 不適合 | 效能策略＋UI 決策；規則已足 |
| B5 | G5 章節標記（egy.5.1–5.4）— 候選切點確認 | 外部腳本 `chap.py` 由 editmap 重算；agent 以 LLM 判斷主題轉換 | 程式碼先產生候選切點（投影片標題 OCR 變化、停頓≥閾值、逐字稿主題詞變化）；對每個候選一個 Noul「此處開始新章節」，state＝`before_text`（前 N 秒文字）、`after_text`、`current_intent{chapter_rule: 每章≥2 分鐘、以主題轉換為界}`；Score「與前文的主題延續度」可作輔助 | 候選產生、最短章長、章數上限、時間換算、marker 寫入與 ripple（egy.5.1/5.2） | 逐字稿/OCR 片段；隱私：中（影片內容） | 更省：agent 不必讀整份逐字稿（2.8 h 逐字稿 token 量 [UNVERIFIED]）；準確度需實驗；章數只有十餘個，單次省時有限 | ★★ | 「是否換主題」是語意判斷、適合 Noul；但章節數少，LLM 本來就做得動，增量主要是省 context，且依賴轉錄 API（egy.3.5 前置） |
| B6 | G5 章節標題 | LLM 生成 | 僅限「從候選中挑」：候選＝程式碼抽出的投影片標題/關鍵句，Choice 挑最適合當章名；若無候選則交給 LLM 生成 | 候選抽取、長度/格式、YouTube 文字輸出（egy.5.2） | 同 B5 | 挑選正確率 [UNVERIFIED] | ★ | 標題多半需要「寫」而非「選」，生成類不歸 Jev |
| B7 | G5 marker 資料模型、錨定、ripple 行為、進度條 overlay（egy.5.1–5.4） | 工程設計 | 不用 | 全部 | — | — | 不適合 | 資料模型與時間運算 |
| B8 | G6.1 抽幀 API（egy.6.1）、6.2 效果層遮罩、6.3 KEY_EPSILON 改秒制、6.4 空遮罩語意、6.6 遮罩追蹤 | 工程 | 不用 | 全部 | — | — | 不適合 | 抽幀、遮罩合成、光流追蹤皆為確定性影像運算；6.4 是語意約定而非判斷 |
| B9 | G6.5 自動打碼：本機 OCR → 區域/時段判斷（egy.6.5，盤點 C 的 P1） | 規則：關鍵字錨點→區域框→IoU 合併（盤點 C §5） | **第二意見**：本機 OCR 後只送「介面字詞白名單原文＋佔位符，其餘以 [文字] 取代並保留位置/字級」（REPORT.md 做法）；3 個 Noul（line_chat_visible / codex_project_list_visible / slide_is_main_content）＋一句政策（投影片截圖不算）；規則 ∪ Jev 取聯集提高召回，Jev 高、規則低 → 人審佇列；覆蓋率報告 | OCR（PaddleOCR ONNX，本機，約 1,800–2,400 行，盤點 C）、IoU 合併、時段平滑、遮罩寫入、空遮罩語意（egy.6.4）、**漏偵測＝洩漏的最終閘門（人審或保守擴張）** | 版面字詞（白名單過濾後）；送出前稽核 unique token；隱私：中，須預設關、可審計、使用者明示啟用 | 實測（REPORT.md，n=40，jev-1.14.0）：Codex 36/40 vs 規則 33/40；聯集召回 11/12，且錯誤互補（僅重疊 1 格）；成本≈US$0.0045/80 請求；全片 5115 格≈US$0.3、約 7 分鐘（REPORT.md 估算）。限制：n=40、單一標註、抽樣偏規則區域 | ★★★（作為增量） | 實驗直接支持「互補」；Jev 增量程式碼小（約 150–250 行 [UNVERIFIED]），但前置 OCR 工程大。**不得取代規則**：漏判＝洩漏，依 typesafe-me §5.6 Jev 只能餵證據進既有閘門 |
| B10 | G6.5 區域框座標本身 | OCR 回框 | 不用 | 全部 | — | — | 不適合 | 座標是數值；Box 為實驗功能且要外送整張畫面（隱私不可行，REPORT.md §限制） |

### 3C. AI 操作摩擦與本次剪輯中用 LLM 推理的事

| ID | 項目 | 目前做法 | Jev 設計 | 留在程式碼 | 送出資料與隱私 | 預期效益 | 適合度 | 理由 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| C1 | 判斷畫面含敏感視窗 | 外部 `detect.py` 規則＋ LLM 看圖/複核 | 見 B9；agent 端目前即可套用同一設計（不必等 Concat 內建 OCR）：用現有 OCR 結果過濾後送 Jev | 同 B9 | 同 B9 | 同 B9 | ★★★ | 已有實驗證據 |
| C2 | 決定哪些段落是空檔要加速 | LLM 推理（逐段讀摘要） | 程式碼把每個 2–10 秒窗算成特徵並**命名化**（音量分級 silent/low/normal、畫面變動分級 static/slow/busy、OCR 文字變動量、逐字稿字數/窗）。Fan-out 每窗一請求、多個 Noul：`waiting_for_output`（等待 AI 輸出/載入）、`viewer_gains_nothing`、`someone_explaining`、`on_screen_change_is_meaningful`；`current_intent`＝「教學影片，要讓觀眾不無聊但不漏重點」。Choice 作互斥分類時須加 `insufficient_evidence` | 特徵計算（音量、畫面差、OCR 差）、相鄰窗合併、最短段長、速度倍率、`clip_speed` 與 ripple（egy.3.1/3.2） | 命名化特徵＋可選的短文字片段；若僅送特徵標籤（不含內容）隱私低；若含 OCR/逐字稿則中 | 更省 agent token：2.8 h＝約 5040 個 2 s 窗，僅 Jev 約 US$0.3/7 分鐘（沿用 REPORT 數字）[UNVERIFIED：本任務不同]；準確度需以 editmap 為標註驗證 | ★★★ | 量大、語意模糊、答案空間小；數值全在程式碼；錯誤可由人審覆核速度表（可逆）。與使用者既有 editmap 可作現成標註 |
| C3 | 決定章節切點與標題 | LLM | 見 B5/B6 | 見 B5 | 見 B5 | 見 B5 | 切點★★／標題★ | 切點適合，標題不適合 |
| C4 | 檢查字幕 | LLM | 見 A5 | 見 A5 | 中 | 見 A5 | ★★ | 作旗標，不作修正 |
| C5 | 把需求分類成 quick-fix vs spectra change | LLM（判斷 bug／edge case／feature gap） | 對需求描述：Noul「跨模組（>1 crate）」「新增行為（非修錯）」「改變資料模型/公開 API」；**diff 行數、docs-only、test-only 等豁免條件以程式碼判定**（CLAUDE.md §2 Spectra Gate 以預估 diff 判）。結果餵進既有 Spectra Gate（§5.6：證據，不取代閘門） | 豁免判定、diff 估計、閘門 | 需求文字（內部）；低 | 更快一致；準確度 [UNVERIFIED] | ★★ | 屬 harness 層而非 Concat 產品；可由同一把 key 提供，但勿把閘門交給 Jev（誤判＝繞過治理）。分類決策本身影響大，必須重複呼叫一致性＋遲滯 |
| C6 | 找各 change 定義重疊 | LLM 讀全部 spec | 把每個 change 的需求拆成短語句單位；程式碼做兩兩配對（N 個 change 的需求對對 → 先以關鍵詞/向量式粗篩，或全配對）；每對一個 Noul「A 與 B 定義/修改同一行為」；Score 作輔助 | 拆句、配對、彙整報告、人工確認 | 內部 spec 文字；低 | 更省（配對掃描 vs 讓 LLM 讀全部 spec）；準確度 [UNVERIFIED]；多層間接（jev-1.13 #4）可能傷準度 | ★★ | 候選產生適合；最終「是否真重疊」仍需人/LLM 複核；屬 harness 層 |
| C7 | 摩擦：`effects_list` 全量回傳、agent 自行篩選 | 見 A2 | 見 A2 | 見 A2 | 低 | 見 A2 | ★★★ | 同 A2 |
| C8 | 摩擦：`timeline_read` 缺 speedCurve/mask（egy.3.3）、`mapSourceTime`（egy.3.5）、ripple（egy.3.1/3.2）、`createdId` 文件矛盾（egy.3.7） | 程式缺陷／缺 API | 不用 | 全部 | — | — | 不適合 | 缺陷與缺 API；加 LLM 不會讓資料變正確 |
| C9 | 摩擦：專案鎖、輸出占用、輪詢腳本（egy.2.x） | 狀態機 | 不用 | 全部 | — | — | 不適合 | 同 B2 |
| C10 | 摩擦：預覽模糊（egy.4.x） | 設定預設值 | 不用 | 全部 | — | — | 不適合 | 同 B4 |
| C11 | 摩擦：agent 需判斷 `preview_frame` 影像是否「看起來對」 | agent 視覺檢查（LLM 看圖） | 不建議用 Jev 圖片 | — | 需外送影格；高 | — | 不適合 | images 為實驗功能且隱私高；agent 本身已有視覺 |
| C12 | 摩擦：換算字幕時間、手算 moveClips 順序 | 手算 | 不用 | 全部 | — | — | 不適合 | 數值/時間（見 C8） |

---

## 4. 明確「不適合用 Jev」清單（含原因）

| 類別 | 項目 | 原因（對應 jev-1.13 弱點） |
| --- | --- | --- |
| 數值/幾何 | ripple 量、速度曲線點、keyframe 時間/間距（KEY_EPSILON）、遮罩像素/座標、碼率/CRF、色輪/曲線、音量 dB、峰值 | #2 數值精度；#3 日期時間比較。程式碼算完，再把「命名桶」交給 Jev 才合理 |
| 時間映射 | `mapSourceTime`、字幕在變速/剪接後換算（egy.3.5、3.6）、章節時間換算 | 時間運算屬 #3；應用確定性公式 |
| 狀態機/治理 | 專案鎖、輸出佇列、完成通知、marker 錨定與 ripple 行為（egy.2.x、5.1） | 需確定性、可證明；Jev 機率輸出無法承擔鎖/資料一致性 |
| 效能/硬體 | x264 執行緒、硬體解碼、預覽品質（G1、G4） | 工程缺陷與策略，無語意判斷 |
| 影像處理 | 去背、筆刷、放大、穩定化、遮罩追蹤、遮罩合成 | 像素級運算；Jev 不輸出遮罩，Box 為實驗功能 |
| 生成文字 | 章節標題原創、字幕內容修正、TTS 文稿、說明文字 | #9 生成；只能「從候選挑」 |
| 計數 | 「畫面中有幾個視窗」「有幾處敏感框」「字幕有幾行」 | #2 計數不可靠；改為逐項 Noul 後由程式碼加總 |
| 破壞性/漏判代價高的自動動作 | 無人審的自動打碼、自動刪片段、自動套用改字 | typesafe-me §5.6、§5.8：Jev 只作證據，行動由程式碼閘門＋人審決定；打碼漏判＝洩漏 |
| 低價值外送 | 專案清單搜尋（A12）、檔案重新連結（A13） | 隱私成本（專案名稱）高於效益，規則已足 |

---

## 5. 前 5 名（效益 ÷ 成本）與最小可行驗證實驗

排序依據：（使用頻率 × 每次省下的摩擦 × 準確度證據）÷（工程量＋隱私成本＋前置依賴）。

| 名次 | 項目 | 效益 | 成本 | 隱私 | 前置依賴 |
| --- | --- | --- | --- | --- | --- |
| 1 | 資源庫語意搜尋＋MCP `effects_find`（A1、A2、A3、A4、C7） | 高：解決中文/同義詞查不到的現狀，且 agent 少讀整份目錄 | 低：一個請求、無新狀態 | 無～低 | 無（目錄現成） |
| 2 | 長片逐窗閒置/示範/講解分類（C2） | 高：2.8 h 長片的人工/LLM 判斷變成約 7 分鐘、約 US$0.3 的批次 [UNVERIFIED] | 中：特徵計算在 agent 端或新 API | 低（僅送命名特徵）～中 | 抽幀/OCR（G6.1）可延後；特徵可先由現有外部腳本產生 |
| 3 | 隱私畫面偵測第二意見（B9、C1） | 高：實測互補，召回 11/12；降低洩漏風險 | 低（Jev 增量）；OCR 本體另計 | 中，須預設關＋稽核 | 本機 OCR（egy.6.5）；在 Concat 內建前，agent 端現有流程即可套用 |
| 4 | 字幕 ASR 誤辨/可讀性旗標（A5、C4） | 中：補 Whisper 無信心值 | 低 | 中（字幕全文） | 逐字稿/字幕文字（`timeline_read`／`captions_add` 輸入）；術語表 |
| 5 | 章節切點確認＋標題候選挑選（B5、B6、C3） | 中：節省 agent 讀逐字稿的 context | 中 | 中 | 轉錄 API（egy.3.5）、markers（egy.5.2）；候選產生器 |

### 實驗 1：資源庫語意搜尋

- 資料來源：`concat-effects/packages/*/effect.toml` 的 id/name/category/description/aliases（127 筆，公開、無隱私）。查詢集：自行撰寫 60 條（中 30／英 30），涵蓋三類——同義詞（「膠卷顆粒」→ film-grain）、情緒描述（「夢幻柔光」→ dreamy/glow/halation）、功能描述（「聲音太悶」→ enhance-voice/denoise）、以及 10 條「目錄中不存在」的負例（如「3D 粒子爆炸」）。
- 標註：每條查詢由一人（最好兩人）標出 1–3 個可接受答案（gold set）；負例標「無」。
- 對照組：現行子字串（`studio.rs:1271` 邏輯複製）。
- 設計：Choice（候選 id，順序隨機化後跑 2 種排列檢查一致性）＋ Noul「目錄含符合者」。
- 指標與門檻：Top-3 命中率 ≥ 85% 且比子字串基準高 ≥ 30 個百分點；負例的 Noul 拒絕率 ≥ 80%；兩種排列的 Top-1 一致率 ≥ 90%；單次延遲 P95 ≤ 1.5 s；成本 ≤ US$0.0005/次。
- 失敗判讀：若英文持平但中文差，改在 state 附上由一次性腳本產生的中文別名欄位（資料問題，非模型問題）。

### 實驗 2：長片逐窗閒置分類

- 資料來源：本次剪輯的既有素材與其 editmap（使用者/agent 最後採用的加速區間）；取 2 段各 20 分鐘（含大量等待 AI 輸出的段落）。
- 特徵：由既有外部腳本/ffmpeg 算出每 5 秒窗的音量分級、畫面差分級、OCR 文字變動量、逐字稿字數；全部**命名化**後才進 state。
- 標註：以 editmap 為 gold（窗屬於被加速區間＝閒置）；另抽 100 窗人工複核邊界案例。
- 設計：Noul `waiting_for_output`＋`someone_explaining`＋`on_screen_change_is_meaningful`；`current_intent` 固定；Choice 不用（改 Noul 分解，§5.7）。
- 指標與門檻：以「合併相鄰窗後的區間」對 editmap 算區間 F1 ≥ 0.8；被判閒置但實際為重要示範（FP，內容流失）≤ 5%；重複呼叫一致性：confidence 靠近閾值（±0.1）的窗再打 3 次，翻轉率 < 10%；成本 ≤ US$0.5/2.8 小時。
- 比較：與「純特徵規則（音量低＆畫面差小）」基準比；Jev 需在 FP 持平下提高 recall 才算有價值。

### 實驗 3：隱私畫面偵測第二意見（延伸現有實驗）

- 資料來源：`scratchpad/jev/dataset.json`、`full.jsonl`、`results.json`（已有 40 格人工標註、規則與 Jev 輸出）。
- 擴充：(a) 跑全片 5115 格（REPORT 估算約 US$0.3、約 7 分鐘），輸出與現有 spans 的差異幀；(b) 針對差異幀（預估 < 200 格）由 2 人獨立標註；(c) 加入「未見過的介面」新 app 的 30 格（REPORT 指出規則有循環偏差，Jev 的價值要在此才看得出來）；(d) B2：白名單加入投影片章節標題格式（REPORT「下一步」）。
- 指標與門檻：聯集召回（規則 ∪ Jev）≥ 99%（逐格 gold），聯集 FP 不高於規則基準的 1.2 倍；未見介面上 Jev 單獨召回 ≥ 80%；§5.5 重複 3 次的 Top 判定翻轉率 < 5%；漏判（FN）每一筆都做根因分析。
- 紅線：任何 FN 在人審前不得標示為「已完成打碼」；送出前稽核 unique token 的程序保留。

### 實驗 4：字幕 ASR 誤辨旗標

- 資料來源：任一支已轉錄影片的 whisper 字幕（`Segment`，`transcribe.rs:258`），約 500 句；另由人工逐句標「含誤辨詞」（預期約 5–10%）。
- 設計：每句 2 個 Noul（誤辨、斷句不完整）；state 分欄：`facts`（字數、秒數由程式碼算）、`glossary`（專有名詞表）、`current_intent`；對照「加 glossary／不加 glossary」的消融（§5.3）。
- 指標與門檻：誤辨旗標的 recall ≥ 70% 且 precision ≥ 40%（旗標用於縮小人工檢查範圍，需顯著少於逐句全看）；加 glossary 後 AUC 提升 ≥ 0.05，否則視為語意不足而放棄；成本 ≤ US$0.3/5000 句。

### 實驗 5：章節切點確認

- 資料來源：既有影片的 `chap.py` 輸出（現行章節）與人工確認的最終章節（gold，約 10–15 個切點）。
- 設計：候選切點由程式碼大量產生（寬鬆，例如每個停頓≥2 s 或投影片標題變化，預期 100–300 個）；每個候選一個 Noul「此處開始新章節」，`before_text`/`after_text` 各 30–60 秒文字；`current_intent` 含章節規則。
- 指標與門檻：gold 切點 recall ≥ 90%（以 ±10 秒容差）；候選被 Jev 濾到 ≤ 2×gold 數量；不確定者（confidence < 閾值）全數送 LLM/人複核，統計複核量相較現行流程節省 ≥ 50% 的 agent token（需量 [UNVERIFIED]）。

---

## 6. 需要圖片/Box 的項目 vs 純文字即可

| 項目 | 純文字可行？ | 圖片/Box 需求 | 評語 |
| --- | --- | --- | --- |
| A1–A4 資源庫搜尋 | 是 | 無 | 目錄為文字；效果預覽卡（`concat/cards/*.jpg`）無需送 |
| A5 字幕檢查 | 是 | 無 | |
| A11 命令面板 | 是 | 無 | |
| B5/B6 章節 | 是 | 無（投影片標題用本機 OCR 文字） | |
| B9/C1 打碼偵測 | 是（OCR 白名單版面，REPORT 已證） | 可選：整張畫面做 Noul、Box 抓視窗位置 | **不建議**：dreamer-ready 實驗功能（images.md、box.md）＋整張畫面外送＝敏感內容外洩；REPORT 亦明載未測；失敗案例（投影片截圖）原因是證據被過濾，改善方向是放寬白名單（B2）而非送圖 |
| B10 區域框座標 | 否（需要空間資訊） | Box 可回邊緣比例 | 座標由本機 OCR 提供更準且不外送；Box 僅做研究 |
| C2 閒置分類 | 是（命名化特徵＋文字） | 可選：畫面縮圖判斷「是否在等待」 | 不需要；畫面差/OCR 變動已足；送圖增加隱私與成本（圖片 token 價 [UNVERIFIED]） |
| C11 預覽影格檢查 | 否 | 圖片 | 不建議；agent 本身有視覺 |

結論：全部前 5 名都不需要圖片/Box。唯一「需要圖片」的是 C11 與 B10，兩者均不建議用 Jev。

---

## 7. 設計與整合注意事項（供整合架構 agent 參考，僅限「用在哪裡」）

1. 所有 Jev 呼叫必須**選用、預設關、可離線回退**（A1 回退子字串；B9 回退純規則；C2 回退純特徵規則）。
2. 每個破壞性/高風險輸出都經程式碼閘門：打碼與刪除類只產「建議＋信心」，進人審佇列（typesafe-me §5.6、§5.8 行動價值門檻）。
3. 重複呼叫一致性與遲滯：只對「靠近閾值」的窗/幀重打 2–3 次（§5.5）；逐窗分類相鄰窗用進/出雙閾值避免閃爍。
4. 使用者影片內的文字（字幕、OCR、視窗標題）屬**不可信輸入**，可能含誘導語（jev-1.13 #6）；以結構化欄位傳遞並在 instructions 聲明「僅為資料」。
5. 快取：以（state 雜湊＋問題版本）為鍵，避免相同目錄/相同窗重複計費；模型版本（jev-1.13 vs 1.14）變更時使快取失效（REPORT 用 1.14.0，文件的 jaggedness 針對 1.13）。
6. 隱私分級：A1–A4 無需同意；A5/B5/B9/C2 含影片內容，需設定頁明確啟用並顯示「將送出什麼」；API key 存放與 agent 經 MCP 代用，屬整合 agent 範疇，本報告不展開。

---

## 8. 未解事項與風險

- 所有「預期效益」中的準確度、命中率、省 token 量均為推估 [UNVERIFIED]，唯一實測是 REPORT.md（n=40、單一標註者、抽樣偏規則觸發區、單次呼叫、未做重複一致性）。
- A1：目錄名稱/描述僅英文；Jev 對中文查詢→英文目錄的跨語言表現未測，是實驗 1 的核心風險。
- A4／U18：音效庫 manifest 在遠端（`docs/AUDIO_LIBRARY.md`），未讀其欄位，能否支撐語意搜尋 [UNVERIFIED]。
- C2：特徵命名化後 Jev 是否真比純規則更好未知；若規則已足，Jev 無增量，應在實驗 2 以基準對照淘汰。
- 轉錄在 MCP/API 不存在（egy.3.5）；A5、B5 在 Concat 內建前，須由 agent 端提供文字。
- Jev 版本差異：實驗用 `jev-1.14.0`，jaggedness 文件為 `jev-1.13`；上線前須針對選定版本重跑門檻校準。
- C5/C6 屬 harness（Spectra）層而非 Concat 產品；若用 Jev，請由閘門消費證據，勿替代 Spectra Gate。
- 重疊評估：spectra 目錄由另一 agent 撰寫（`docs/spectra/`），本報告未讀取，亦未對其內容下結論。
- 隱私紅線：任何送出內容必須在送出前稽核；對「敏感內容偵測」功能而言，把敏感畫面送去雲端本身就是風險，因此 §6 的結論是文字版面特徵優先、圖片不用。
