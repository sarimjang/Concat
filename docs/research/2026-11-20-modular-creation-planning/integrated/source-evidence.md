# Source evidence index

只讀證據；不是build/runtime驗收。路徑相對repo root，符號優先於會漂移的行號。

| Source | 已核對的事實／限制 |
|---|---|
| 使用者校正後的評估HTML（brief所列路徑） | 產品目標是agent可創作模組的系統；動態/字卡模板是產物；multi-agent可選且要實際並行 |
| docs/spectra/BOUNDARIES.md §a/b/c/e/g | 現有時間/空間名詞、owner序列、新提案需登記與sync授權；先前九項waiver不涵蓋本family |
| src/crates/concat-project/src/doc.rs::DOCUMENT_VERSION, migrate, to_document | version2；超過支援version的文件在migrate整份拒絕；現有writer直接寫max version，需特別設計module-free寫回政策 |
| src/crates/concat-project/src/model.rs::ClipKind, MaskShape, TextRun | 無通用module variant；現有6種shape-mask；rich-run不是通用glyph動畫 |
| src/crates/concat-project/src/editor.rs::apply_within, drop_retired_fields | history/snapshot基礎；舊animationIn/Out/Combo/Loop會被移除 |
| src/crates/concat-project/src/commands/mod.rs::Command::Batch | staged all-or-nothing文件編輯基礎，不等於公開CAS或跨I/O transaction |
| src/crates/concat-host/src/session.rs::apply_within, undo, redo, prepare_save | private revision/saved；rename可在prepare_save改settings.name；需完整持久寫入盤點 |
| src/crates/concat/src/host.rs::on_ui, on_ui_in_project, on_ui_retained | 可重用UIevent-loop派送；stale closure丟棄與typedRPC終態不是同一契約 |
| src/crates/concat/src/panes/settings.rs::apply_server | window server建自己的Api，共享部分服務但不等於分享GUI Session |
| src/crates/concat-api/src/lib.rs::apply, session_mut, OpenProjects | API操作自己的session map，owner registry區分GUI/API |
| src/crates/concat-mcp/src/backend.rs::Window::call | window transport轉送；重連重送有既有安全限制，不應盲目重送mutation |
| docs/spectra/specs/project-ownership/spec.md | GUI持有folder時embeddedApi project.open拒絕；不得以取消鎖代替共享權威 |
| src/crates/concat-export/src/flatten.rs::flatten_timeline_in; resolve.rs; concat-render/src/plan.rs | 可重用現有轉換/渲染路徑，但一般巢狀隔離語意尚不能假設全可flatten |
| src/crates/concat-project/src/speed.rs::curve_of, preset | 已有slope曲線與平滑preset，不能當作不存在再造一套 |
| src/crates/concat-text/src/lib.rs::TitleRun, WordRect | run樣式無獨立family欄位；WordRect是reveal基礎，不是cluster animation完成品 |
| src/crates/concat-effects/packages/concat.motion-blur/effect.toml | length/angle方向性空間blur，不是shutter-time積分 |
| src/crates/concat-host/src/templates.rs; docs/spectra/specs/templates/spec.md | 舊模板snapshot/FillSlot/bundledassets行為需保存，module closure不能只假設可自動支援 |
| docs/research/2026-11-18-time-grid/REPORT.md | source-map微秒模型與export幀格輸入差異已測得，政策尚未選定 |
| docs/spectra/specs/mcp-tool-surface/spec.md | tools/list與單工具既有限額及按需schema模式 |

## 未執行／未證明

- 沒有編譯或執行本候選功能，沒有可用module runtime或多agent executor prototype。
- 抽幀不能證明參考影片背後的實作或agent並行；沒有原工程、音訊節拍驗證或pixel-perfect重製。
- 沒有量測新系統效能、成本、工具清單新增量或開發工期。
- 現行source的version gate不能替代對明確compatibility baseline binaries的實際驗收。
