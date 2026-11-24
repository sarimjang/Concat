## 1. 主機端規則分離與單元測試

- [x] 1.1 實作「分離 candidate_rule 與 no_match_rule 規則」與「非 ASCII 0 命中與 exists 第二訊號邊界」，更新 `src/crates/concat-host/src/jev/search.rs` 中 `Ranking::judgement`（處理 `catalogue.list takes a query` 定義的裁剪空白查詢、勝出候選字面命中、同批他項候選命中反證、0 命中 `Unsure`、`no_match` ASCII/非 ASCII 分支，以及忽視同次 `exists` 回應），補齊公開函式 rustdoc，並完成「測試與規格範例校對」單元測試（涵蓋 `Separated lexical rule outcomes` 全部範例案例與 `exists` 不變性斷言，加註 `// spectra-scenario:`）；驗證：`cargo test --offline -p concat-host` 全數通過且 `-W missing-docs` 無新增警告。

## 2. API 端到端契約與追蹤驗證

- [x] 2.1 [after: 1.1] 驗證 `src/crates/concat-api/src/search.rs` 的 `build_search_reply` 與 `catalogue.list takes a query` 契約一致，新增假伺服器 loopback 端到端測試覆蓋 ASCII 0 命中低信心（回傳 `review` 而非 `reject`）、ASCII 他項命中低信心反證（回傳 `reject`）及非 ASCII 勝出／`no_match` 不受 `exists` 影響（維持 `review`），補齊 `// spectra-scenario:` 標註；驗證：`cargo test --offline -p concat-api --features concat-api/schema` 全數通過。

## 3. 全量回歸與規格驗證收斂

- [x] 3.1 [after: 2.1] 在隔離暫存家目錄完成 `concat-host`、`concat-api --features concat-api/schema`、`concat-mcp` 與 `concat --lib` 離線回歸確認（不呼叫真實 TypeSafe API，不動共用 `BandThresholds` 與 `0.2 / 0.5` 門檻），核對 `spectra coverage jev-band-rules --json` 達成 `0 missing`、`0 excluded`、`unmatched: []`，並通過 `spectra analyze jev-band-rules --json`、`spectra validate jev-band-rules`、`spectra-verify` 與 `spectra-review` 報告與 `--preview --json` 檢查後交由使用者決定是否歸檔。
