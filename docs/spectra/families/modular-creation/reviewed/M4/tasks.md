## 1. 規格與排版基礎

以下為尚未執行的實作工作。文件通過不代表字型、塑形、渲染或效能已驗證；不得使用系統替代字型讓測試看似成功。先確認資料與權限，再驗證完整排版及安全單位，最後接介面與跨模組流程。

- [ ] 1.1 確認M3 archive/handoff、contract-v3與M1/M2-wide/M3 hashes及apply授權；驗證：registry可追加types而不改v1/Project requiredFeatures，否則先owner amendment。
- [ ] 1.2 [after: 1.1] 實作「新typed registry與通用modifier」的 Generic typed style and font closure；驗證：profile所有closed schemas/static約束/typed field selector/complete override、resource visitor涵蓋default/reset/disconnected與unused fallback，無recipe捷徑。
- [ ] 1.3 [after: 1.2] 實作「固定字型、layout與paint」的 Strict fonts and bounded layout policy；驗證：immutable bytes/face/axes一致、font formats/features/scripts/support拒絕、target-audience rights與TOCTOU。
- [ ] 1.4 [after: 1.3] 實作「Contextual layout與安全單位」的 Contextual shaping and explicit text identity；驗證：UTF8/grapheme/bidi/script/cluster/glyph/source映射、whole context與final-line shaping，版本tuple明示；U+2028與paragraph break分流、neutral base、control-only/tab/soft-hyphen/emoji tag與semantic-component proof fixtures，candidate-line fallback先解析後量測並共用budget；mandatory break封頂所有模式、paragraph script/bidi assignments不因候選長度改變、proof-only admission bypass與probe failure負例。
- [ ] 1.5 [after: 1.4] 完成 Typed layout and generic unit modifiers 的atom閉包/word fragments/logical visual order；驗證：ffi、combining、Arabic/Indic finer-request拒絕、noncontiguous grouping、paint-bearing/advance-only/source-only三種ownership與visual tie-break、space/control/empty行為，不以rectangle切圖。

## 2. 動態與有界求值

- [ ] 2.1 [after: 1.5] 實作bounded text.mapUnits與modifier compound；驗證：既有Scalar curves/stagger可組合、range constraints、body closure白名單/expanded limits、reserved distinct injection IDs/domain-subset/empty set、兩Curve explicit phase/static keys、identity結果等static流程、unit opacity一次。
- [ ] 2.2 [after: 2.1] 實作native text.paint/clip/stroke與 Prepared typography identity and isolated rendering；驗證：Versioned layout geometry and paint sequence 的mixed hhea metrics/baseline/pitch/empty lines/advance-ink alignment/negative bearing/pivots、wrap/clip/error、glyph-local stroke/fill與join/cap/bounds、stroke paintOverflow、reflection/zero scale、transfer/alpha只轉一次及M2同context parity。
- [ ] 2.3 [after: 2.2] 實作「有界準備、cache與取消」的 Bounded typography work and draining cancellation；驗證：font/parser/measurement/outline/raster limits、resolvedLayoutDigest隨resolved face/axes/data/shaper變更而invalidate anchors、layout/pixel分cache、ACL與cancel barriers、noninterruptible permits不提前釋放。

## 3. 創作與驗收

- [ ] 3.1 [after: 2.3] 實作「Generic authoring與M3整合」的 Source-aware typed typography editing；驗證：GUI index→UTF8/grapheme、stale anchors、whole-text replacement、M3 busy/receipt/history/repair、無system-fallback文案。
- [ ] 3.2 [after: 3.1] 跑generic empty draft→style/文字/modifier→publish→package reopen→instance/upgrade/detach/template-slot旅程；驗證：兩種不同composition不用recipe IDs、override/slot conflicts與closure權限、未知registry整體拒絕。
- [ ] 3.3 [after: 3.2] Owner跑profile多語/emoji拒絕/惡意字型與文字、cold/warm/shuffled/retimed source身份及pixels、legacy Text regression與tool budgets/analyze/validate；驗證：實際結果與不可驗項分開，不把例句或backend存在當作通過，不下載或操作真專案。
