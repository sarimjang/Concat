# asset-search 真實 Jev 驗收（concat-egy.9.13，2026-11-06）

## 標註先於執行

- `queries.json` sha256 `26ab6f78b9595e3b5737255199590d189157402e4d833deac6e994590902c14c`
- `labels.json` sha256 `945ec71e4c715a31281bcfbbc6c3be47afe0df8c89c5f5ef463518a3de5a6202`
- 兩者與 `blind.json`、`catalogue.json`、`driver.py` 在第一個請求前提交，commit `27938ff3`；之後 `git diff 27938ff3 -- labels.json queries.json` 是空的。
- `driver.py` 在 `27938ff3` 之後只改了記錄與計分：每筆搜尋後就寫檔、加上 `shownFirst`（使用者實際看到的第一個）、錯誤 key 測試可以指定查詢。標註沒有變動。

## 問題

asset-search（2026-11-02 archive）只用假 Jev 測過。spike 9.5.1 的 30/30 有兩個限制：查詢由熟悉效果庫的作者撰寫，負例只有 4 個。門檻 0.2/0.5 只用 34 個中文勝出選項校準過。這次改用真的 Jev、非作者寫的查詢與 17 個負例，走產品本身的路徑（headless Concat 的 MCP `effects_list`）。

## 設定

- 查詢：52 個，由一個全新 agent 盲寫。它沒讀任何檔案、沒執行任何指令（0 次工具呼叫），只知道 Concat 是剪輯器、效果庫有四個分頁。原文在 `blind.json`。依撰寫者自己的分類：繁中口語 18、英文 12、錯字或同義詞 7、負例 15。
- 標註：讀過 `catalogue.json` 之後才標（`driver.py catalogue`，透過 MCP 列出四個分頁共 127 個套件），規則同 spike 9.5：`kind` 是含最佳答案的分頁，`gold` 可以有多個。「畫面晃動」和「camera shake」在目錄裡沒有對應，改算負例，所以負例共 17 個。「放大縮小」與「轉常」意思不明確，標 `exclude`，不計分、另外報告。最後是 33 個正例、17 個負例。
- 送出：每輪一個新的 `concat --mcp headless`，HOME 指向 scratchpad 的 `jev-home`；key 由 `zsh -ic` 轉成 `CONCAT_JEV_API_KEY`，只放在子程序環境。每個查詢在自己的分頁呼叫一次 `effects_list {kind, query}`，共兩輪。產品會快取同一組 kind 與 query，所以第二輪換新程序，才會真的再問一次。選項順序由產品固定為目錄順序，兩輪之間的差異只來自模型本身。
- 送出的內容：查詢字串、分頁說明，以及該分頁套件的公開名稱與說明。沒有任何使用者素材。

## 結果

來源：`python3 driver.py score` → `results.json` 的 `summary.tables`。兩輪數字完全相同。

| 組別 | 正例 top-1 | 正例 top-5 | 回答 no_match / 真負例 | no_match 精確率 | no_match 召回率 |
| --- | --- | --- | --- | --- | --- |
| 全部（端到端） | 32/33 | 33/33 | 17/17 | 1.00 | 1.00 |
| 有問 Jev 的 | 31/31 | 31/31 | 17/17 | 1.00 | 1.00 |
| 繁中口語 | 16/16 | 16/16 | 1/1 | 1.00 | 1.00 |
| 英文 | 10/11 | 11/11 | 1/1 | 1.00 | 1.00 |
| 錯字或同義詞 | 6/6 | 6/6 | – | – | – |
| 負例（撰寫者分類） | – | – | 15/15 | 1.00 | 1.00 |
| ASCII 查詢 | 13/14 | 14/14 | 2/2 | 1.00 | 1.00 |

- top-1 的定義：有問 Jev 時是 Jev 的 `decision`，沒問時是回覆的第一個套件。另一種算法 `shownFirst` 取使用者實際看到的第一個，在這批資料上結果相同（32/33）。top-5 指回覆的前 5 個套件。
- 唯一失誤是 `blur`。子字串命中 4 個，達到 `FEW_MATCHES` = 3（`src/crates/concat-host/src/jev/search.rs:208`），所以不問 Jev，回 `enough_matches`。子字串結果照目錄順序排，Corona 的說明含 "spiral blur"，排在 Gaussian Blur 前面。這合乎 spec，不是 bug，原因是送出閘門加上目錄順序。`wipe` 同樣沒送 Jev，第一個是 Clock Wipe，在 gold 之內。
- 兩輪一致：48 個計分查詢的 top-1 沒有一個換人；同一 decision 的 |Δp| 中位數 0.01、最大 0.06（`summary.sameDecisionAbsDeltaP`，n = 48）。
- 模型：100 個 ranked 回答的 `model` 全是 `jev-1.14.0`。
- 狀態：104 次搜尋中 100 次 `ranked`，4 次 `fallback:enough_matches`（blur 與 wipe 各兩輪）。0 次 timeout、busy、offline。
- 分數分佈（第一輪，`results.json` 各題的 `answers[0].p`）：
  - 正例勝出選項的 p 最低是 0.36（懷舊底片感 → Super 8），其次 0.41（人聲變大聲 → Normalize Loudness）。兩題仍然排第一，因為 picks 只要求 p 高於 `no_match`。
  - 負例的 `no_match` p 最低 0.62（浮水印 logo），其次 0.75（畫面晃動），其餘都 ≥ 0.89。
- Band（兩輪合計 n = 96，不含 exclude）：auto 10（vintage、chroma key、vignette、camera shake、auto beat sync，各兩輪），review 86，reject 0。
- 不計分的兩題：放大縮小 → Zoom Blur 0.64；轉常 → Dissolve 0.55。兩輪相同。

### 統計上能說到哪裡

- 31/31 的單側 95% 下界約 90.8%（1 − 0.05^(1/31)），17/17 負例約 83.8%。要把下界推到 95%，大約需要連續 59 題都對。
- 端到端唯一的失誤出在送出閘門，不是 Jev 答錯。Jev 在這批資料裡沒有答錯任何一題。

## 門檻分析

前提：band 只有在 ASCII 查詢上才可能不是 `review`。`rule()`（`src/crates/concat-host/src/jev/search.rs:396`）對非 ASCII 查詢一律回 `Unsure`。這批資料每輪有 14 個 ASCII 查詢送到 Jev。0.2/0.5 當初用 34 個中文勝出選項校準，那些題目的 band 根本不會是 auto 或 reject，等於什麼都沒校到。

來源：`results.json` 的 `summary.thresholds`，用兩輪 ranked 的 (p, rule verdict) 共 96 筆重新判 band。

| rejectAtMost / autoAtLeast | auto 對 | auto 錯 | review 對 | review 錯 | reject |
| --- | --- | --- | --- | --- | --- |
| 0.2 / 0.5（現行） | 10 | 0 | 86 | 0 | 0 |
| 0.1 / 0.5 | 10 | 0 | 86 | 0 | 0 |
| 0.2 / 0.7 | 10 | 0 | 86 | 0 | 0 |
| 0.3 / 0.8 | 10 | 0 | 86 | 0 | 0 |
| 0.1 / 0.9 | 9 | 0 | 87 | 0 | 0 |

- 這張表分不出好壞，因為 96 筆裡沒有任何錯誤的勝出選項。唯一的變化是 camera shake 的 `no_match` 0.89（第一輪）在 0.9 門檻下掉出 auto。
- reject 從沒出現過。它要同時滿足「規則說 No」和「p ≤ 門檻」。這批 ASCII 回答裡規則說 No 的 9 個，p 都在 0.52 以上（最接近的是 reverb → Hall 0.52/0.55），而且全對。
- 決定 band 的是規則，不是 p。每輪 14 個 ASCII 回答中有 9 個落在 review，原因是 Jev 的勝出選項不含查詢字串，規則就判 No，但 Jev 每次都對。例如：crossfade → Dissolve 0.99、pitch shift → Pitch 1.0、crossfaid → Dissolve 0.92、vingette → Vignette 1.0。

建議：

1. 門檻維持 0.2/0.5。沒有證據支持調整，reject 和出貨時一樣仍未驗證。
2. 要讓 band 帶有資訊，該改的是規則（交指揮官決定，這次不改程式）：
   - 子字串命中 0 個時判 `Unsure` 而不是 `No`。子字串找不到，不能當作反對 Jev 的證據。
   - 把請求裡已經在問的 Noul `exists` 當第二個訊號，讓非 ASCII 查詢不再必定是 review。
3. 要校準 reject，需要錯誤的勝出選項，這批一個都沒有。下一輪請刻意收集「目錄裡有近似效果、但不是使用者要的」英文查詢。

## 延遲與成本

來源：`summary.latency`、`summary.usage`。

- 送 Jev 的搜尋（n = 96）：中位數 0.224 秒、p90 0.265 秒、最大 0.518 秒。最大值是第一輪第一題 q01，推測是建立連線的成本（未驗證）。
- 沒送 Jev 的搜尋（n = 4）：中位數 0.3 毫秒，這是本機 MCP 加引擎的底線。所以 0.22 秒幾乎全是網路往返加模型時間。
- 測量條件：台灣本機網路、`nice -n 19`、逐一送出，在 driver 端量 `tools/call` 前後。遠低於產品的 1 秒 deadline 與約 3 秒的放棄時間，100 次 0 timeout。網路較差時的表現沒有測。
- 成本：兩輪 230,882 input tokens，jev_status 估計 US$0.0097，平均每次約 2,309 tokens、US$0.0001。濾鏡分頁有 56 個候選，最貴。預算 1 USD 用不到 1%。

## 錯誤的 key

`CONCAT_JEV_API_KEY=invalid`，`python3 driver.py invalid` 跑兩次，原始輸出在 `results.json` 的 `summary.invalidKey`：

- `effects_list {"kind":"effect","query":"打馬賽克"}` → `{"isError": false, "jev": {"reason": "unauthorized", "state": "fallback"}, "packages": []}`。中文查詢，子字串本來就找不到東西。
- `effects_list {"kind":"filter","query":"vintage"}` → `{"isError": false, "jev": {"reason": "unauthorized", "state": "fallback"}, "packages": ["vintage"]}`。退回子字串結果。
- 兩次呼叫都沒有失敗，`reason` 寫得清楚。前後 `jev_status` 都是 `"state": "enabled"`。工具說明寫明它不測連線，所以這是設計，但也代表錯誤的 key 要等到第一次搜尋才會被發現。引擎 log 沒有任何關於 unauthorized 的訊息。

## GUI（CANNOT-VERIFY）

防抖與「結果到達後重新排序」只在視窗的效果庫分頁，headless 測不到。請 user 自己測：

1. 在設定頁填入 TypeSafe key，打開「效果」分頁。
2. 在搜尋框連續打「打馬賽克」後停住。預期：打字時清單只照子字串變動，停約 0.4 秒後 Pixelate 跳到第一位，不會每按一個鍵就閃一次。
3. 刪掉，改打「blur」。預期：不問 Jev，第一個是 Corona（目錄順序），Gaussian Blur 在後面。這是上面記錄的已知行為。
4. 在設定頁清掉 key，回效果分頁搜「打馬賽克」。預期：清單空白，不卡頓，也不跳錯誤視窗。

## 限制

- 樣本小：31 個送 Jev 的正例、17 個負例。全對的成績只能說明錯誤率大概低於 10%。
- 標註者偏差：查詢是盲寫的，但標註是讀過目錄後做的，gold 也偏寬鬆（每題 1–10 個）。不過多數題的 top-1 本來就是最精確的那個答案，例如綠幕去背 → Chroma Key 1.0、畫面慢慢變黑 → Fade to Black 1.0、聲音變機器人 → Robot 1.0。
- 有 5 個中文查詢和 spike 9.5 重疊（黑白、畫面晃動、故障風、背景模糊、日系清新），這部分算是重現。
- 盲寫的負例偏容易，多半是 AI 功能或剪輯操作，`no_match` p 大多 ≥ 0.9。最接近邊界的是浮水印 logo 0.62。
- MCP 只回傳勝出選項的 p，看不到正例的 `no_match` p，所以 picks 的邊界（p > no_match）沒辦法分析。
- 產品的 CONTEXT（`src/crates/concat-host/src/jev/search.rs:89`）對英文查詢也說「這是台灣繁體中文」。英文查詢只要送到 Jev 就 10/10 正確，這次沒看到影響。
- 只測 `jev-1.14.0`，也只測分頁內搜尋，沒測不指定 kind 的全目錄搜尋。
- 目錄裡沒有用 LUT 做的濾鏡（`rg -l lut src/crates/concat-effects/packages/*/effect.toml` 為 0），所以 `catalogue.json` 的 56 個濾鏡就是 Jev 看到的候選。

## 後續

- 短英文查詢只要子字串命中 ≥ 3 個就不問 Jev，結果照目錄順序排，第一個可能不是最相關的（blur → Corona）。
- 錯誤的 key 要到搜尋時才發現：`jev_status` 不顯示，log 也沒記錄。
- band 的規則，見門檻分析的建議 2。

## 檔案

- `blind.json`：盲寫 agent 的原始輸出。`queries.json` 是它加上 id 的版本。
- `labels.json`：分頁、gold、exclude。
- `catalogue.json`：透過 MCP 列出的四個分頁、127 個套件。
- `driver.py`：子命令 `catalogue`、`check`、`run --pass N`、`invalid`、`score`。
- `results.json`：每題兩輪的回答、band、分數與總表。不含 key，也不含原始請求。
- 原始的每輪記錄與引擎 log 在 scratchpad 的 `jev-raw/`，不進 repo。
