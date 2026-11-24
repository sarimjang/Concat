> M2-wide文件審查已通過；本稿依contract-v3與其immutable snapshot整合retained timing、62-command inventory與H1–H6，等待新的M3 freshcritic。既有實作/spike不等於此完整契約已驗收，尚不可apply。

## Why

使用者需要把一組影片、字卡與動畫當成可編輯的整體：複製後能各自修改，改速後內容仍同步，關閉專案再開啟也不遺失設定。這一階段把前一階段的求值能力接進真正的專案與時間軸，並提供能攜帶完整依賴的模板。若資源暫時不可用，文件仍應保留，讓使用者修復；但不能把缺少內容的畫面當成成功輸出。建立新專案和開啟視窗分開處理，避免重試時產生重複專案或切換使用者的視窗。

M1定義與M2完整視覺改速仍需要真正Project instance、GUI/時間軸、Undo/重開及可攜模板。沿legacy tolerant parser、duration clamp、平均速度carry或逐檔template建立會丟失canonical圖與時間語意。本修訂取代舊M3的retime拒絕/off-grid限制，依contract-v3與reviewed/M2-wide整合三個獨立候選。

## What Changes

- 新module clip/instance canonical rational placement及M2 clock closure；strict v3 byte ingress、authoritative timelines/mirror檢查，無module/retained feature的legacy-only保留v2。
- Typed lifecycle/repair/upgrade/detach、完整M0交易與history/pins，分開canonical validity與runtime readiness。
- 完整linked transport、module-as-main endpoint provider、postprocessing guard，不改ordinary timing/trigger/fallback。
- Typed retained ordinary timing跨刪main/dup/paste/codec保持，closed module-clip wire/mirrors與確定的content-span轉換。
- Feature sample extent/shared audio endpoint及versioned template layout；普通未feature計算保持，支援不足明確拒絕而非截音訊。
- Native timeline working-Picture與provenance；Auto/Half保留並標reduced outer composition，不用PNG/contain近似。
- Module-aware slots/closure/listing與draft-workspace creation authority；atomic visibility/receipt，creation固定opened=false、另行open。

## Owns

- creation-modules（instance lifecycle/persistence）
- composition-evaluation（timeline bridge）
- module-authoring（typed instance intents/GUI）
- templates（module/retained-feature specialization）
- clip-timing（限feature timing/carry/adapters）
- export-pipeline（限feature sample extent/shared endpoint）

## References

- document-authority
- project-ownership
- time-mapping
- chapter-overlays（consume既有Video/Image cap，不擴大觸發範圍）
- keyframes
- preview-rendering
- clip-mask
- effect-layers
- mcp-tool-surface

## Non-goals

修改M0 generic whitelist/M1 node-v1/M2 temporal wire、普通clip時間/Auto/FillSlot政策、module trim/split/reverse/freeze、advanced typography/executor、bake/光流/shutter blur、實作或provider授權、跨store原子承諾。

## Capabilities

### New Capabilities

None; additive successor deltas to reviewed planned capabilities.

### Modified Capabilities

- `creation-modules`: canonical instance/clock及strict persistence/lifecycle，ADDED requirements。
- `composition-evaluation`: native timeline context/preview橋接，ADDED requirements。
- `module-authoring`: specialized transactional intents/readiness/GUI，ADDED requirements。
- `templates`: layout/save/list/instantiate的feature-bearing有限MODIFIED例外及新slots/workspace commit要求。
- `clip-timing`: feature timing authority/minimum、rate/trim/split/move/linkage之有限例外，legacy-only原規則保留。
- `export-pipeline`: feature-aware Output length及checked native endpoint要求。

## Impact

影響 src/crates/concat-project/src/doc.rs、src/crates/concat-project/src/model.rs、src/crates/concat-project/src/editor.rs、src/crates/concat-project/src/commands/linked_retime.rs 與commands/properties.rs；src/crates/concat-host/src/session.rs、src/crates/concat-host/src/templates.rs；src/crates/concat-export/src/resolve.rs、src/crates/concat-export/src/flatten.rs；src/crates/concat/src/studio/edit.rs、src/crates/concat/src/studio/text.rs、src/crates/concat/src/studio/monitor.rs。API/MCP追加bounded typed descriptors，不以存在schema當功能完成。

依BOUNDARIES e9可先規劃/park；apply仍需M1/M2 archive及M0 transitive handoff、version/compatibility gates與明示授權。本稿待freshcritic，不代表runtime測試通過。
