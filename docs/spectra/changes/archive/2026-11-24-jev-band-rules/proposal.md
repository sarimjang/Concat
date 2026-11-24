## Why

現行 `asset-search` 以單一 `rule(agrees, ascii)` 判斷效果搜尋勝出者是否獲詞彙規則支持，無法區分「同批候選 0 筆子字串命中」與「其他候選確實有子字串命中」；導致 9.13 真實 Jev 實測（docs/research/2026-11-06-jev-real-eval/results.json）中 14 筆 ASCII 查詢有 8 筆 0 命中查詢（如 `crossfade`、`crossfaid`）被判為反對（`No`），低信心同義詞或錯字可能因此遭誤判為 `reject`。依 D-13（1 + 2A + 3）拍板結果，本變更分離候選勝出與無符合兩條詞彙規則，並明訂非 ASCII 0 命中與 `exists` 訊號邊界，且 `#16 jev-settings` 已歸檔完成，可正式執行 `#35 jev-band-rules`。

## What Changes

- 在 `concat-host` 的 `jev::search` 模組以分離的 `candidate_rule`（`winner_matches`、`other_matches`）與 `no_match_rule`（`any_matches`、`ascii`）取代原有共用 `rule(agrees, ascii)`。
- 更新 `Ranking::judgement`：區分勝出候選字面命中（`Yes`）、同批他項候選字面命中（`No`）、0 命中（`Unsure`；而 `no_match` 勝出且 0 命中時，ASCII 判 `Yes`、非 ASCII 判 `Unsure`）以及空白或全空白查詢（一律 `Unsure`）。
- 明文規範同一 Jev 請求中附帶的 Noul `exists` 回應不作為勝出候選或 `no_match` 的獨立規則證據。

## Owns

- `asset-search`：僅限 BOUNDARIES §b 表 ④（`catalogue.list takes a query` 內的詞彙規則證據與非 ASCII 第二訊號邊界）。

## References

- `jev-client`：沿用既有請求形狀（包含送出 `exists` Noul）與固定模型 `jev-1.14.0`。
- `jev-mcp-tools`：沿用共用 `{decision, jevConfidence, jevBand}` 回傳型別、`BandThresholds`、`RuleVerdict` 與 `rejectAtMost` 0.2 / `autoAtLeast` 0.5 門檻。

## Non-goals

- 修改共用 `BandThresholds` 公式、`JevBand` 判定邏輯或調整 `0.2 / 0.5` 門檻。
- 變更固定模型 `jev-1.14.0` 或改變 Jev API 請求欄位／`exists` 題目本身。
- 把同次呼叫的 Noul `exists` 當作勝出候選或 `no_match` 的獨立規則證據。
- 建立離線多語詞表／同義詞字典、變更 `picks` 排序邏輯或 GUI 效果庫介面。
- 對外呼叫真實 TypeSafe API 收集「錯誤勝出」英文樣本或校準 `reject`（後續校準另需授權）。
- 新增或更動公開 MCP 工具介面與工具清單描述。

## Capabilities

### Modified Capabilities

- `asset-search`: 分離 `catalogue.list` 查詢判斷的勝出候選詞彙規則與 `no_match` 規則，並明訂 0 命中、他項命中與 `exists` 訊號邊界。

## Impact

預計變更 src/crates/concat-host/src/jev/search.rs 與 src/crates/concat-api/src/search.rs（僅新增整合斷言測試，不變更產品 API 序列化形狀）。共用型別與公式所在的 src/crates/concat-host/src/jev/band.rs 維持不變；無新增外部套件、IPC 指令或 MCP 工具，沿用 `concat-e0w` 所屬之 2026-11-15 上游同步豁免。
