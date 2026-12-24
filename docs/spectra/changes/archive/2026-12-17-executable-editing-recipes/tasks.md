## 1. 宣告式剪輯候選

- [x] 1.1 在 concat-project 匯出 editing_recipes。用當前觀測重算而非接受外來報告（Bind one wait to current evidence），用建置內的型別與受限能力取代指令字串（Check the requested capability set），用有界宣告共用保留步驟（Bound declarative expansion）。依序以兩份素材與兩組能力驗等待和拒絕、再驗聚焦描述及展開界限，各切片先失敗再通過。執行 cargo test --locked --offline -p concat-project editing_recipes，逐項驗證規格範例、所有拒絕分支與無部分候選，spectra coverage executable-editing-recipes --json 零缺漏。

## 2. I1 交接

- [x] 2.1 [after: 1.1] 以實際 S0、S1、E0 輸出重播同版候選並確認限制能力時拒絕，無手補中間輸出、無時間軸修改。核對 I1 指標、獨立唯讀審查、core/project 離線全測、project fmt 與全目標 Clippy -D warnings、Spectra validate 及 coverage；未解阻擋或缺漏不得交接。
