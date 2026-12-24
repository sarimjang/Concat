# 模組化創作：六階段規劃索引

**6/6 已完成文件審查、CLI驗證並 park。這不是實作完成。**

| 階段 | Change | 最終閱讀快照 | 未執行實作項目 |
|---|---|---|---:|
| M0 共同文件權威 | shared-document-authority | [reviewed/M0](reviewed/M0/) | 13 |
| M1 可組合模組核心 | creation-module-kernel | [reviewed/M1](reviewed/M1/) | 12 |
| M2 視覺求值／完整改速 | composition-visual-runtime | [reviewed/M2-wide](reviewed/M2-wide/) | 15 |
| M3 實例／時間軸／模板 | module-instance-lifecycle | [reviewed/M3](reviewed/M3/) | 15 |
| M4 文字／樣式組合 | creation-typography-style | [reviewed/M4](reviewed/M4/) | 11 |
| M5 可選多agent執行 | optional-agent-execution | [reviewed/M5](reviewed/M5/) | 13 |

合計 **79 項實作工作全未勾選**。各階段三份候選、parent整合、critic與修訂/gates位於planning/；hash manifests位於reviewed/。

## 後續驗收登記

2026-12-15：[社群剪輯家族](../social-editing/README.md) 的 [A1–A8 驗收增補](amendments/A-social-editing-acceptance.md) 對應 M1–M4 各兩項原任務。恢復相關 change 時一併核對；未改寫 reviewed 快照、CLI 暫存內容或上列進度。

2026-12-17：[創作語言的下游消費者](../social-editing/creative-language.md#工作包) MC1 等待 A4（M2 完整交接）；實例重開、動態文字另等 A6、A8。沿用原有節點、求值、權限及樣式責任，不修改 contract-v3、暫存內容、79 項任務或 A1–A8 的依賴。

## 閱讀與授權

- 現行共用基準：[contract-v3.md](contract-v3.md)；owner/例外以[BOUNDARIES](../../BOUNDARIES.md)為準。
- M2應讀M2-wide；M2與M2-retime是保留的歷史快照，不能當最新時間契約。
- M0/M1舊contract引用為歷史來源；本次後繼未改其身份、權限或七種node-v1語意。
- 規劃順序M0→M1→M2→M3→M4→M5。M5 apply不必等待M4，但須M0/M3及transitive handoff；共享hotspots仍序列化。
- Apply需另行授權、drift、前置archive與owner交接；沒有commit/push/provider/egress授權。

## 證據邊界

- [原始最小spike](../../../research/2026-11-21-short-main-spike/)：現有carry/tidy/extent接縫。
- [候選spike](../../../research/2026-11-21-short-main-candidate-spike/)：scratch scoped carry/保存/專門duplicate及lattice；不等於Studio/export接線。
- [數值probe](../../../research/2026-11-21-rational-window-probe/)：i64限制與bounded envelope/Fraction對照；不是新Time128 codec/比較器驗收。
- 新codec/core、產生式render entries、字型塑形、音訊/encoder/mux、worker安全與live AI效能仍未驗。Spikes量到的微秒差不是通用容差。
- M5 cross-principal preview sharing預設unavailable；需M2-owned接口交接。實際provider/資料外送/費用驗收另核可，無已證明speedup。

最終核對：[final-verification.json](final-verification.json)；可機器讀取狀態：[workflow-state.json](workflow-state.json)。原Jev維持10/12，其他未完成工作沒有被本輪結案。
