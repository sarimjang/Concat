## Why

真實 Jev 驗收（docs/research/2026-11-06-jev-real-eval/REPORT.md）：`blur` 的子字串命中有 7 個，不送 Jev，結果照目錄順序排，Corona 排在 Gaussian Blur 前面，因為 Corona 的說明含 blur。名稱就叫 Blur 的效果反而不在最前（concat-pw5）。

## What Changes

- 子字串結果改為兩段：先列名稱含查詢字的，再列只有說明含查詢字的；每一段內維持目錄順序。
- 不送 Jev（命中夠多）、Jev 不可用時的 fallback，以及 Jev 回答後接在 picks 後面的子字串結果，都用這個順序（`catalogue.list`／`effects_list` 的回覆都經過同一個 `reply`）。
- 是否送 Jev 的判定不變。

## Non-Goals

- 命中 ≥3 時改送 Jev 重排（多花 Jev 費用；先用免費的排序解決）。
- GUI 效果架的排列（效果架依分類條排，搜尋只決定顯示與否）。
- Jev picks 的排序。

## Owns

- `asset-search`：只限 requirement「Jev is asked only when the substring search cannot answer」（BOUNDARIES b 表 ②）。

## References

- `jev-client`。

## Capabilities

### New Capabilities

（無）

### Modified Capabilities

- `asset-search`：「Jev is asked only when the substring search cannot answer」定義子字串結果的順序。

## Impact

- 程式：src/crates/concat-host/src/jev/search.rs（排序用的命中種類）、src/crates/concat-api/src/search.rs（`reply`）。
- 規格：docs/spectra/specs/asset-search/spec.md。
- API：只改結果順序，欄位不變。
