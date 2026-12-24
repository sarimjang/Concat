# Threads 成效欄位、限制與驗證矩陣（P0 / concat-31r.26）

2026-12-18｜Concat 社群剪輯 family｜Social lane
狀態：**文件彙整，未實測**。本輪未連網、未操作任何帳號、未讀私人素材。所有欄位皆為「文件列出」或「文件未列出」；沒有任何一項是「帳號實測成功」。

## 來源

- 主樹 `docs/spectra/families/social-editing/threads-first.md:30-32`（P0 驗收）、`:77-79`（共同資料契約）、`:83-85`（官方文件查核）、`:34-36`（P8）、`:42-44`（P1）、`:54`（P4）、`:58`（P6）
- 主樹 `docs/spectra/specs/release-identities/spec.md:16,42`
- AK-Threads-booster `scripts/fetch_threads.py:12,51,73,103,114,142,158,255`；`scripts/update_snapshots.py:17,62`
- 官方來源（由主樹文件整理，未重新連網）：Threads「retrieve posts」、「retrieve and manage replies」、「insights reference」、「changelog 2024-10-28」、「insights」（`threads-first.md:83-85`）

## 一、官方可用欄位（文件列出）

| 範圍 | 欄位 | 來源 |
| --- | --- | --- |
| 貼文清單 | `id`, `text`, `timestamp`, `media_type`, `permalink`, `is_reply`（另有 `shortcode`） | `fetch_threads.py:73` |
| 貼文 insights | `views`, `likes`, `replies`, `reposts`, `quotes`, `shares` | `threads-first.md:84-85`；AK 只請求前五項 `fetch_threads.py:114` |
| 回覆 | `id`, `text`, `timestamp`, `username`（`/replies` 頂層、`/conversation` 深入） | `fetch_threads.py:142`、`threads-first.md:83` |
| 帳號 insights | `follower_demographics`（至少 100 位粉絲；單次 `breakdown` 只能是 `country`、`city`、`age` 或 `gender` 之一） | `threads-first.md:85` |

`shares` 是 2024-10-28 才加入的欄位（`threads-first.md:85`）。AK 腳本沒有請求 `shares`，但快照寫入時預填 `"shares": metrics.get("shares", 0)`（`fetch_threads.py:255`）。

## 二、不可得欄位（文件未列出）

- 平均觀看時間、完播、逐秒留存、重播率、收藏（`threads-first.md:84`）。
- 回覆的按讚數：程式註解明寫 basic API 不可得（`fetch_threads.py:158`）。
- 逐片觀眾人口統計：`follower_demographics` 是帳號層，不是單片觀眾（`threads-first.md:85`）。

## 三、每欄位能否作成效證據

| 欄位 | 能否 | 理由 |
| --- | --- | --- |
| `views` | 僅弱證據 | 是播放或顯示，不是獨立人數或有效觀看；官方標「開發中」（`threads-first.md:79`） |
| `likes`, `replies`, `reposts`, `quotes` | 可，有限 | 平台可數動作；但為 `lifetime` 累計，沒有分母（`:79`） |
| `shares` | 可，有限 | 官方標「開發中」，且不等於私訊次數（`:79`） |
| `follower_demographics` | 不可作單片成效 | 只有帳號層彙總，且粉絲不足 100 時無值（`:85`） |
| AK 預填 `shares: 0`／沿用舊值 | 不可 | 不是當下觀測；真零與缺值必須分開（`:78`、`fetch_threads.py:255`） |

## 四、驗證矩陣（欄位 × 來源 × 可信度 × 失敗方式）

| 欄位 | 來源 | 可信度 | 失敗方式 |
| --- | --- | --- | --- |
| `views` | Graph API 貼文 insights | 低 | 缺欄；空陣列；把帳號 `views` 當貼文曝光；當成觀看秒數 |
| `shares` | Graph API（2024-10-28 起） | 中 | 權限不足；欄位不存在；AK 預填零；把私訊當分享 |
| `likes`/`replies`/`reposts`/`quotes` | Graph API | 中 | 部分成功；`lifetime` 誤作 24h/72h/7d 窗口；重讀覆寫舊時點 |
| 回覆文字 | `/replies`、`/conversation` | 中 | 只抓頂層；分頁截斷；以抓到筆數代替平台回覆數 |
| `follower_demographics` | 帳號 insights | 低 | 粉絲 <100；一次多個 breakdown；誤作觀眾資料 |
| AK tracker 快照 | 本機 `threads_daily_tracker.json` | 依 `captured_at` 與來源 | 舊值沿用；預填零；匯入兩次；缺 `captured_at` |

可信度是相對等級，不是實測分數。

## 五、需真實帳號才能驗證

- 六項 insights 的實際值、真零、缺欄與空陣列。
- 權限拒絕、部分同意、到期、撤銷、切換帳號（`threads-first.md:44`）。
- 分頁重複游標、限流（AK 註解寫 250 calls/user/hour，`fetch_threads.py:51` 以 0.5 秒間隔因應）。
- `shares` 是否對本帳號可用。
- `follower_demographics` 的 100 粉絲門檻與 breakdown。
- 24h/72h/7d 快照是否落在容許範圍（`update_snapshots.py:62`）。

## 六、隱私與授權限制

- 只在本機處理經同意的欄位；匯入前預覽帳號、內容種類、用途與保留範圍；**憑證不得寫入專案、模板、工具回應、追蹤檔或日誌**（`threads-first.md:36`）。
- 撤銷授權要停止後續請求，且與刪除歷史分開；刪除須讓指定帳號的原始、快取、衍生資料一併失效，不波及另一帳號或本機成品；傳給外部模型另取同意（`:36`）。
- 最小權限：`threads_basic`、`threads_manage_insights`、`threads_read_replies`；不索取發布或管理留言權限（`:44`）。AK 腳本文件字樣要求 `threads_content_publish`（`fetch_threads.py:12`），**不可照抄**。
- `metricObservation` 必須可追溯帳號、貼文或帳號層級、指標、單位、來源版本、發布與實際抓取時間；有效值（含零）、未知、不可用、不支援要分開（`threads-first.md:77`）。
- 貼文身份不得靠檔名、時間或摘要單獨配對；平台、帳號範圍、貼文 ID 與發布時間另記（`release-identities/spec.md:16,42`）。

## 七、風險與未解問題

1. 缺值被寫成 0，之後所有平均都失真（`:78`）。
2. `lifetime` 累計被回推成任意歷史窗口（`:79`）。
3. 帳號層與貼文層指標混用（`:85`）。
4. Threads 的文字經驗被移用到其他平台（`README.md` 的 S0 增補）。
5. 指標定義或可用性改版，沒有版本欄可對照（本輪未查 changelog 全文）。
6. 未實測：以上全部數值與權限行為；需 P1 授權後由 P3/P4/P6 回報（`threads-first.md:32`）。
