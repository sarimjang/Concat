# 歸檔紀錄與來源歸屬限制

2026-11-18 使用者明確同意歸檔。

- core archive 僅執行一次：`spectra archive keyframe-time-precision --json`。
- 回傳 archived_id：`2026-11-18-keyframe-time-precision`；套用 `keyframes` 一次，新增 1、修改 6、移除 0、更名 0；cleanup_warnings 為空，無未完成任務。
- CLI 沒有套用 delta 中的 requirement 標題更名；目前保留 `KEY_EPSILON identifies the same key` 作為標題，但本文已是半幀契約，不再描述固定 0.002 的實作。未另行重跑或重播 delta。
- CLI 產生的七個 `@trace` code 清單錯含其他未提交工作的檔案與新研究報告，不能當成此 change 的歸屬證據。已移除這七段生成註解，沒有改動 core 套用後的 requirement／scenario／example 本文；以 `implementation-scope.json` 的明確 touched tracking 與其 dirty-baseline 限制為依據。
- 原始自動生成版本保留於 `/private/tmp/concat-large-v3.fhMJFk/keyframe-archive-generated-original.md`，供工具問題排查。
- 同步修正主 spec 的 Purpose 及兩條過時 Known Gaps，移除「長片仍須間隔20秒」的已解問題；hold/step 仍未實作且不屬本案。
- BOUNDARIES 的 keyframes 引用與半幀現況已更新。未透過 JSONL import 修改 Beads，未 commit／push。

實作驗證仍以本目錄 `verification.md` 為準；此文件只記錄歸檔交易及生成 metadata 修正，不代表新增執行過任何測試。
