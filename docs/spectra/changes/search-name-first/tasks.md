## 1. 子字串結果的順序

- [ ] 1.1 先寫測試（應失敗）：concat-api 的搜尋測試 `name_matches_come_before_description_matches`，以 `catalogue.list {query:"blur"}`（不送 Jev）斷言名稱含 blur 的全部排在只有說明含 blur 的前面、Gaussian Blur 在 Corona 前，且各段維持目錄順序。驗證：實作前失敗。
- [ ] 1.2 實作 requirement「Jev is asked only when the substring search cannot answer」的排序：`search::substring` 旁加命中種類（名稱／說明），`reply` 的兩處子字串篩選改為依命中種類穩定排序。驗證：1.1 通過，`cargo test -p concat-api -p concat-host` 全過。 [after: 1.1]

## 2. 收尾

- [ ] 2.1 workspace 測試全過；規格 Evidence 指向排序程式。驗證：`cargo test --workspace` 0 failed，`spectra validate search-name-first`。 [after: 1.2]
