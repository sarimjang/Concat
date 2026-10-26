# 2026-10-24 AI 操作 Concat：盤點、實驗與 spike

來源情境：AI agent（Claude）透過 Concat 的 MCP / JSON-RPC，把 2.8 小時的教學錄影剪成 3 集 YouTube 影片。bd 總索引為 `concat-egy`。本目錄保存 bd task 引用的研究資料，原本放在 session 暫存資料夾，搬到這裡以免遺失。

## 內容

| 路徑 | 內容 | 對應 bd |
| --- | --- | --- |
| `audit/A-lock-export.md` | 專案占用、輸出 API、輸出效能盤點 | G1、G2（concat-egy.1、.2） |
| `audit/B-edit-ops.md` | ripple、遮罩座標、時間對應盤點 | G3（concat-egy.3） |
| `audit/C-vision-redact.md` | 自動打碼（OCR、效果層遮罩、追蹤）盤點 | G6（concat-egy.6） |
| `audit/D-markers-preview.md` | 章節標記、預覽品質盤點 | G4、G5（concat-egy.4、.5） |
| `audit/J1-jev-integration.md` | Jev 內建整合架構（key 儲存、MCP、隱私） | G7（concat-egy.9） |
| `audit/J2-jev-opportunities.md` | Jev 適用性評估（既有功能、規劃功能、摩擦） | G7 |
| `audit/bd-plan.json`、`apply_plan.py` | 步驟 0 的 bd 更新計畫與套用腳本（已套用） | 全部 |
| `audit/mkbd.py`、`mkbd_g7.py`、`bd-ids*.json` | 建立 bd task 的腳本與代號對照（T0–T24、G7） | 全部 |
| `jev/REPORT.md` | Jev 實驗報告（40 幀、全片、鍵序效應、分流估算） | concat-egy.9.7 |
| `jev/*.py` | 實驗程式：隱私過濾（`build.py`）、40 幀（`run.py`）、全片（`runall.py`）、規則基準（`detect.py`） | concat-egy.9.7 |
| `jev/results.json`、`full.jsonl`、`full2.jsonl` | Jev 回傳的機率（只有時間點與數值，沒有畫面文字） | concat-egy.9.7 |
| `spike-2.3/*.json` | verify-concat journey：輸出途中關閉並重開專案 | concat-egy.2.3 |
| `spike-9.5/REPORT.md` | 中文搜尋效果庫的 Jev spike（J2 實驗 1 的縮小版）：分頁內前 5 名 30/30、子字串搜尋 0/30、US$0.034，過門檻 | concat-egy.9.5.1 |
| `spike-9.5/queries.json`、`labels.json`、`spike.py`、`results.json` | 查詢（標註前提交）、正解（送出前提交）、腳本（`check`／`dry-run`／`run`／`score`）、逐題結果；原始回應不收錄 | concat-egy.9.5.1 |

## 刻意不收錄（隱私）

- `box.jsonl`：全片 OCR 原文，含 LINE 對話與內部專案名稱。
- `f2/`：全片影格。
- `dataset.json`：40 幀的過濾後版面。

因此 `jev/*.py` 無法在本目錄直接重跑，需要先用 `ocrbox.py` 的流程對自己的素材重新產生 `box.jsonl`。

## 重現 spike 2.3

`spike-2.3/close-mid-render.json` 需要 60 秒 1080p 測試素材：

```bash
nice -n 19 ffmpeg -f lavfi -i testsrc2=size=1920x1080:rate=30:duration=60 \
  -f lavfi -i sine=frequency=440:duration=60 -c:v libx264 -preset ultrafast -c:a aac -shortest \
  "$CONCAT_VERIFY_ROOT/fixtures/long1080.mp4"
.claude/skills/verify-concat/scripts/concat-verify.py run docs/research/2026-10-24-ai-ops/spike-2.3/close-mid-render.json
```

## 上游同步後的勘誤（2026-10-24，origin/main 971ad1d9）

本目錄的報告保留寫作當時（基準 e47a1051）的原文。以下結論在同步上游後已經過時，以本節為準：

- **J1 §net**：`concat-host/src/net.rs` 現在有兩個 agent。`agent()`（:22-32）信任隨附加上系統的根憑證；`strict_agent()`（:34-47）只信任隨附根憑證，音效清單與更新 manifest 已改用它（上游 41ca63a4）。Jev 改用 `strict_agent()`，見 BOUNDARIES D-9。
- **J2 A5（字幕可能聽錯）**：「Whisper 沒有信心值」不正確。whisper-rs 0.16 有 `no_speech_probability` 與 `token_probability`，只是 Concat 的 `Segment`（concat-speech/src/transcribe.rs:334-343）在 :619-631 把它們丟掉了。應先做離線的聲學篩選（concat-egy.9.10），Jev 只處理語意層。`transcribe.rs:258` 的引用改為 :334。
- **J2 A1/A2（效果庫搜尋）**：比對對象是 manifest 的英文 name/description，效果名稱沒有在地化，所以中文查詢在現況下必然找不到（concat/src/studio.rs:1311）。Jev 必須以非同步方式嵌入（BOUNDARIES b 表的「非同步規則」）。
- **A（輸出）**：x264 單執行緒的假設不成立，見 `bench/BASELINE.md` 與 concat-egy.1.2。
