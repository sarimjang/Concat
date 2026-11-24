# Rational window representability probe

三份候選把已測的f64 envelope改成checked rational，需額外證據，不能視為前次spike已覆蓋。

直接複製且hash核對目前concat-core/src/time.rs，以Rust執行其Rational::checked_new。Probe使用checked i128 cross-products後交給實際core約分/窄化；未呼叫會panic的Add。最終runner編譯及tests都在隔離HOME/TMPDIR，無Cargo/外部依賴或產品修改。

## 實測

- 21個shortest-decimal duration窗口，14個checked end回None；21個原始exact frame-rational控制全可表示。
- Dec(1/120)本身可表示，但加10秒placement後無法縮回i64 numerator/denominator。
- Dec(1/60)加20秒也回None。
- Dec(8/3)加7200秒回None；原始8/3控制可表示。
- 共15 tests passed（兩個probe tests加time.rs的13個unit tests）。Green表示characterization成立，不是設計通過。

## 限制與下一步

這是對M2規劃中Dec(f64)＋i64持久欄位／narrowed end規則的可執行反例，不是已實作Module的product bug。Rust std shortest decimal作輸入，未執行尚不存在的完整M2 codec；列出的decimal literals與規劃一致。

目前只測加總；尚不能推論所有最終persisted placement/duration都需較寬wire。下一個有界檢查需區分「只衍生end超界」與「clamp後最終欄位也超界」，先調查wide checked intermediates與保留已知exact rational來源。不得把Dec(f64)猜回原始frame fraction，也不以未經決策的nanosecond rounding改掉半開區間membership。

證據：probe.rs、原time.rs、test.log、source hash。Scratch及重跑：`bash /private/tmp/concat-rational-window.T95jyh/run.sh`。
