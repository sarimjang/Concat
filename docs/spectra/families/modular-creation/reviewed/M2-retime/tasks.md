## 1. 純求值契約

- [ ] 1.1 確認M1 archive/實際介面drift與apply授權，固定M1 node-v1、profile與有限limits；驗證：contract-v2、A-20261121及M0/M1公開契約無未登記漂移，不宣稱已提供M3/M4/M5。
- [ ] 1.2 [after: 1.1] 實作「保留結構的IR與registry」並滿足 Executable typed composition IR；驗證：runtime_nested_ir/source-map tests涵蓋Tile→Pair→第三層、不同bindings/occurrence及unsupported拒絕；依runtime-profile-v2.md逐node驗signatures及 Versioned temporal compatibility、Scalar值域、Curve重複key/目的key ease與Repeat body/index/order；驗證CompositionItem/新composite.list、不隱式改M1 items、跨target拒絕；新timedCall/video-v2須經generic atomic authoring→publish→package reopen，不只直接建IR，disconnected nodes仍驗。
- [ ] 1.3 [after: 1.2] 實作「同一取樣context與strict資源」的 Shared explicit sample context；驗證：runtime_time_profile包含canonical rational conversion/membership、off-grid不round、half-open end、Stagger/visibility、module engine adapter與native PTS selector；24→30/slow/VFR正例與ambiguous PTS/coverage負例；explicit streamId/nonzero origin/B-frame/terminal evidence互相矛盾及無透明backend fallback fixtures。
- [ ] 1.4 [after: 1.3] 實作「完整視覺模組改速與選幀」的 Coverage-preserving visual module clocks；驗證：8→4、curve midpoint2.75、nested order/inverse、durationScale、source-covered span、strict normalization、Checked temporal precision and media conversion、數值/endpoint與finite bounds，不改M1七schemas；temporal-wire-v1的RN/checked arithmetic/interval replay/inverse error、large-origin tiny-span/近鄰knots/deep map/PTS-sensitive/near-start與0.9999996 terminal/constant-flat-curve vectors；nested start1/3、just-before-start/end、exact-end witness/input-accommodation與inactive不被提升的fixtures；non-power coverage reassociation hex。
- [ ] 1.5 [after: 1.4] 固定 Complete linked transport handoff、Reconstructible temporal records 的closed map DAG與M3 API；驗證：continuous coverage-before-inverse、main/carried floors、TOUCH兩側、rounded envelope、已transported nonlinear module-as-main、same-duration-no-push、no-double-warp及既有membership；序列化goldens含0.1/0.2、重複carry/save/reopen與flags重算；effective/raw window反向rounding兩側extension正例、改span/偽window/錯策略負例，不能以原子拒絕取代支援module retime。

## 2. 渲染與資源

- [ ] 2.1 [after: 1.5] 實作 Immutable resources and non-aliasing caches 的固定font/image/video leaf adapters；驗證：runtime_resources涵蓋face/variation/missing/TOCTOU/無fallback與授權先於accessor；text.basic positive box與wrap/clip/error的長行/多行超高負例。
- [ ] 2.2 [after: 2.1] 實作「Isolated Picture、幾何與色彩」並滿足 Isolated affine and color-correct Pictures；驗證：GPU group-alpha .5 oracle、透明邊緣、no-fit/clip/shear/reflection/零scale及不重複resolve；exact root/output extent須相等、Color(.5)約128與unknown metadata拒絕/明示binding。
- [ ] 2.3 [after: 2.2] 實作有限shape-mask與motion-blur wrapper及Curve/Repeat/VisibilityWindow實作；驗證：child treatment不讀parent backdrop、單位/範圍符合固定descriptor、未知effect與cutout分析拒絕。
- [ ] 2.4 [after: 2.3] 實作「Prepared jobs、cache與資源admission」並滿足 Bounded visual work and draining cancellation；驗證：runtime_admission/cancel_barriers含map/PTS scan/discarded decode/GOP/reorder/slow-motion checked limits、decoder/GPU未完成不釋放、pins與cache eviction不越界；staging/committed/expired未刪bytes持續計帳，cleanup failure/backlog拒新；小DAG重複refs的大inverse work、cancelled/reordered seeks、pinned frame被eviction、explicit decoder thread caps、fallback/reopen work仍計原budget。
- [ ] 2.5 [after: 2.4] 完成 Immutable resources and non-aliasing caches 的全context cache identity與scope partition；驗證：runtime_cache交換相同definition不同call/binding/seed/clock/PTS/context順序及cold/warm/shuffled不串圖，同video格不誤用composition pixels，撤權命中不得交付。

## 3. 對外影格與獨立驗收

- [ ] 3.1 [after: 2.5] 實作「真正的standalone artifact介面」並滿足 Authorized standalone visual artifacts；驗證：同IR preview/exact PNG sequence、manifest/ACL/artifact identity/預留outcome共同commit-record與cancel/revoke排序、掉reply對帳及失敗注入，missing-source/device-loss/cancel不回部分成功；manifest provenance summary/index與sample+occurrence詳情查詢，preview/sequence同context等價、detail quota不足不commit、TTL/revoke同樣阻讀。
- [ ] 3.2 [after: 3.1] 接M0/M1 auth/receipt/control/delivery與 Thin runtime discovery and sanitized diagnostics；驗證：真transport saturated-data cancel、TTL後matching retry不重render、工具預算不變、無私有path回覆。
- [ ] 3.3 [after: 3.2] 接共同export-adapter與legacy regression，不寫Project instances；驗證：same-effective-context pre-encoding parity、適用舊goldens與無module路徑保持，CPU reference只覆蓋其實際能力。
- [ ] 3.4 [after: 3.3] Owner執行隔離generic nested composition、alpha/geometry/time/resource失敗矩陣與相關tests/analyze/validate；驗證：實際pixels而非僅plan，記錄backend容差與不可驗項，提供M3固定context/artifact接縫；generic publish/package→render旅程含Repeat/timedCall、拒舊implicit defaults、migration新digest與transitive/default資源權限；不操作真實專案/provider。
