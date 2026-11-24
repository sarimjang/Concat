## Context

D-13（`1 + 2A + 3`）已由使用者拍板，且 `#16 jev-settings` 已完成歸檔，[docs/spectra/BOUNDARIES.md](docs/spectra/BOUNDARIES.md) 已於 `#35 jev-band-rules` 與 D-13 登記完成，本變更沿用 2026-11-15 上游同步豁免。

目前 `src/crates/concat-host/src/jev/search.rs` 的 `Ranking::judgement` 呼叫單一共用函式 `rule(agrees, ascii)`，只傳入「勝出選項（或 `no_match`）是否同意規則」，無法區分「整批候選沒有任何子字串命中」與「同批其他候選確實含有子字串」兩種完全不同的證據狀態：
- 在 9.13 非作者實測（`docs/research/2026-11-06-jev-real-eval/results.json`，n=52 筆盲測查詢）中，送往 Jev 的 14 筆 ASCII 查詢有 8 筆（已量測）屬於 0 筆子字串命中（如 `crossfade`、`crossfaid`、`reduce background noise`），卻全部被歸類為 `No`；只有 1 筆（`reverb` 子字串命中 `stadium`，Jev 選 `hall`）具備他項候選的詞彙反證。
- 在 spike 9.5 原始資料（`docs/research/2026-10-24-ai-ops/spike-9.5/results.json`）中，雖然單一分頁正例的 Noul `exists` 最低為 `0.64`（0/60 次低於 0.5，已量測），但在全目錄 127 套件下正例有 `9/60` 次低於 `0.5`（最低 `0.13`，已量測），負例也曾出現 `0.50`；加上 BOUNDARIES `#35` 明定禁止將 `exists` 作為勝出候選或獨立規則證據，因此維持同次請求的 `exists` 不參與分流判決。

唯一的呼叫端是 `src/crates/concat-api/src/search.rs` 的 `build_search_reply`，UI 效果庫（`shelf_search`）與 MCP `effects_list` 的排序只使用 `Ranking::picks()`，不讀取 `jevBand`。介面邊界固定在 `concat-host::jev::search`，僅有一個直接消費者，因此保持純函式邊界而不再多切模組或 trait。

## Goals / Non-Goals

**Goals（範圍內 / In Scope）:**
- 以語意明確的 `candidate_rule(winner_matches, other_matches)` 與 `no_match_rule(any_matches, ascii)` 取代 `rule(agrees, ascii)`。
- 修正 `Ranking::judgement`：區分勝出者命中、他項命中、0 命中（含非 ASCII 0 命中）與空白查詢。
- 確保既有與新增單元／API loopback 測試驗證 D-13（`1 + 2A + 3`）全部情境，包含同次 `exists` 分數變化對 `jevBand` 零影響。

**Non-Goals（範圍外 / Out of Scope）:**
- 不修改 `src/crates/concat-host/src/jev/band.rs` 內的 `BandThresholds`、`JevBand::auto/review/reject` 公式或 `0.2 / 0.5` 門檻。
- 不修改 `request()` 送給 TypeSafe 的欄位順序、`jev-1.14.0` 模型、`exists` Noul 題目本身或 `picks()` 排序。
- 不實作非 ASCII 同義詞表或第二訊號規則（待真正獨立訊號再另開規格）；不發真實 API 請求做 `reject` 門檻校準。

## Decisions

### 分離 candidate_rule 與 no_match_rule 規則

在 `src/crates/concat-host/src/jev/search.rs` 移除過寬的 `rule(agrees, ascii)`，改為兩個明確簽章與總全匹配（exhaustive match）：
- `pub fn candidate_rule(winner_matches: bool, other_matches: bool) -> RuleVerdict`：
  - `(true, _) => RuleVerdict::Yes`：勝出候選名稱或說明包含查詢子字串（無論是否 ASCII，字面存在皆屬客觀支持）。
  - `(false, true) => RuleVerdict::No`：勝出候選不含查詢子字串，但同批其他候選含有，構成詞彙反證（低信心 `p <= 0.2` 時經 `BandThresholds` 進入 `reject`）。
  - `(false, false) => RuleVerdict::Unsure`：同批候選均無子字串命中，代表詞彙比對無法辨識同義詞／錯字／外語描述，不得作為反證。
- `pub fn no_match_rule(any_matches: bool, ascii: bool) -> RuleVerdict`：
  - `(true, _) => RuleVerdict::No`：任一候選明明含有查詢子字串，Jev 卻判 `no_match`，構成詞彙反證。
  - `(false, true) => RuleVerdict::Yes`：純 ASCII 查詢在目錄 0 命中且 Jev 也答 `no_match`，兩者一致（`p >= 0.5` 進 `auto`）。
  - `(false, false) => RuleVerdict::Unsure`：含非 ASCII 字元在 0 命中時，子字串規則看不懂該查詢，誠實維持 `Unsure`。

考量與替代方案：曾評估保留 `rule(agrees, ascii)` 並加一個布林參數（例如 `rule(winner_or_none_agrees, other_matches, ascii)`），但 `agrees` 在候選勝出與 `no_match` 的語意相反，三布林組合會讓互斥／無效狀態難以閱讀；拆成兩個雙參數純函式可讓每個分支一目了然且無死狀態。

### 非 ASCII 0 命中與 exists 第二訊號邊界

`Ranking::judgement` 與 `Ranking` 結構保持不讀取 Noul `exists` 分數：
- `Ranking::judgement` 對 `key.query.trim()` 求值：若裁剪後為空字串，不論 `decision` 與候選內容均回 `RuleVerdict::Unsure`（避免空字串匹配全部候選而誤判 `Yes` 或 `No`）。
- 非空查詢在「Jev 勝出候選（`ranked.first()` 且 `*p > self.no_match`）」路徑單次走訪 `candidates`，分別記錄 `winner_matches` 與 `other_matches`；在 `no_match` 路徑檢查 `candidates.iter().any(...)` 並使用裁剪後查詢的 `query.is_ascii()`。
- 隨後仍統一交給不變的 `thresholds().judge(decision, p, verdict)`（`rejectAtMost = 0.2`、`autoAtLeast = 0.5`）。
- 為避免未來誤觸 BOUNDARIES `#35`，規範與測試明確斷言同一份 `JevReply` 中即使 `"exists"` Noul 值為 `0.99`、`0.01` 或完全缺席，只要 Choice 機率相同，勝出候選與 `no_match` 的 `jevBand` 都必須完全一致。

考量與替代方案：已在 D-13 討論比較「僅於單頁 `no_match` 使用 `exists` 自洽檢查（2B）」與「本機多語詞表（2C）」，因 `exists` 屬同次模型輸出非獨立訊號、9.13 非作者樣本缺 `exists` 紀錄無法校準，且多語詞表屬過度設計，最終採 2A 誠實保留 `Unsure`。

### 測試與規格範例校對

既有單元測試 `the_judgement_is_banded_against_the_substring_rule` 先前以 `"mosaic"` 搭配 `vignette: 0.15` 期待 `"reject"`，但內建 `Effect` 分頁完全沒有 `"mosaic"` 字串（0 命中）；依新契約 `"mosaic"` 屬於 0 命中，應預期 `"review"`。因此將測試拆明 0 命中（`"mosaic"`、`"crossfade"`、`"crossfaid"` → `review`）與實際他項命中反證案例（`"pixel"` 擊中 `concat.pixelate` 卻選 `vignette` `0.15` → `reject`；`Audio` 分頁 `"reverb"` 擊中 `concat.stadium` 卻選 `hall` `0.15` → `reject`、`0.52` → `review`），不硬造假目錄資料。

## Implementation Contract

- **介面與簽章**：`src/crates/concat-host/src/jev/search.rs` 公開 `candidate_rule(winner_matches: bool, other_matches: bool) -> RuleVerdict` 與 `no_match_rule(any_matches: bool, ascii: bool) -> RuleVerdict`（補齊完整 rustdoc 避免 `-W missing-docs` 警告），移除原 `rule(agrees: bool, ascii: bool)`；`Ranking::judgement(&self, key: &SearchKey, candidates: &[Candidate]) -> JevJudgement<String>` 簽章不變，由 `concat-api::search::build_search_reply` 直接呼叫。
- **不變量與順序約束**：空白或全空白 trimmed query 一律得 `RuleVerdict::Unsure`；`winner_matches` 與 `other_matches` 計算使用既有 `substring(query, &c.name, &c.description)` 與 `query.trim().is_ascii()`；Noul `exists` 必須留在 `request()` 送線封包但不得影響 `Ranking::judgement` 回傳；`BandThresholds::new(0.2, 0.5)` 與 `JevJudgement` JSON 欄位名稱不變。
- **範圍界線**：In scope 僅 `src/crates/concat-host/src/jev/search.rs` 與 `src/crates/concat-api/src/search.rs`（端到端測試）及 `asset-search` delta spec。Out of scope 為 `band.rs`、GUI `shelf_search`、MCP tool schema、`request()` prompt 與任何對外真實網路呼叫。
- **驗收準則**：`asset-search` delta spec 全部 Scenario 與 `Separated lexical rule outcomes` 範例表逐筆通過單元與 loopback 端到端測試並具 `// spectra-scenario:` 標註（`0 missing`）；`concat-host`、`concat-api --features concat-api/schema`、`concat-mcp` 與 `concat --lib` 離線全數通過且無新增編譯警告。

## Risks / Trade-offs

- 移除 `pub fn rule(agrees: bool, ascii: bool)` 可能影響外部測試或 crate 直接呼叫 → 實作前已透過全域搜尋確認整個 workspace 唯一呼叫端僅在 `src/crates/concat-host/src/jev/search.rs` 本身及其模組測試。
- 9.13 非作者樣本中仍缺乏「錯誤勝出選項」英文查詢 → 目前 `no_match_rule` 與 `candidate_rule` 的低信心 `reject` 分支（`<= 0.2`）由確定性單元測試與假伺服器 loopback 測試驗證機制正確；實際精確率／閾值優化留待未來另行授權樣本集合時進行，不在本變更宣稱統計校準效果。
