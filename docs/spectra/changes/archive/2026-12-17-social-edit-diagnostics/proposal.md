## Why

創作者說「看不懂」時，小字、分心、缺前情與等待需要不同處理。代理必須指出是哪一版的哪個畫面，不能把低音量或 Threads 貼文總數當成刪片理由。

## What Changes

新增唯讀教學片診斷，直接讀 S0、S1，保留時間位置、畫面證據、反例、替代方案、規則版本與不確定性。等待另經 E0 檢查保護條件；缺證據時棄答。

## Owns

- `social-diagnostics`

## References

- `editing-profiles`、`video-evidence`、`editing-rules`（等待判斷）。

## Non-goals

不選風格、不出剪輯命令、不改文件或歷史、不推斷逐秒留存或平台降權，不替代 Q1、E9、S3、S4b 或授權審查。

## Capabilities

### New Capabilities

- `social-diagnostics`: 有定位與反證的唯讀診斷。

### Modified Capabilities

無。

## Impact

在 src/crates/concat-project/src/lib.rs 匯出 src/crates/concat-project/src/social_diagnostics.rs，測試在 src/crates/concat-project/src/social_diagnostics/tests.rs。無新依賴、外部介面或格式變動。
