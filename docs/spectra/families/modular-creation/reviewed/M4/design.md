## Context

M1允許追加trusted registry descriptors/types，不允許改七node-v1；M2 text.basic是有限靜態全文文字，M3已定instance/slot/authority。現有concat-text以rustybuzz做contextual shaping，unicode-bidi/linebreak/script及ttf-parser/tiny-skia提供接縫，但輸出按look合併paths與WordRect不足以表示獨立glyph ownership。Host Titles的system/path font與容錯/rectangle reveal仍屬legacy，不能直接宣稱strict module typography。

## Goals / Non-Goals

Goal：agent以generic graph建立可再次組合的typed樣式與完整文字排版，再用通用modifier組合動畫。Non-goals：system fallback、asset generation/download、任意CSS/shader、animated metrics/paint、autofit、vertical、legacy Text改寫與M5。此稿不代表字型/多語/效能已驗證。

## Decisions

### 新typed registry與通用modifier

完整closed signatures在typography-profile-v1.md。Style是immutable compound output，不是global mutable stylesheet；whole value替換與explicit field extraction保留原override precedence。Metric/style static-required依M2 readiness規則，不把known-but-unready graph當schema壞掉。

不用固定fade-rise node。text.mapUnits對每個安全unit執行pinned bounded modifier compound；index與modulePhase是明示typed parameters，body使用既有phase.stagger/Scalar Curve/mulAdd建立transform/opacity。文字animation是一種generic組合，不是新effect menu。新profile不改M1 descriptors、M2時間/現有text.basic或M3 Project requiredFeatures，unknown registry/type fail closed。

### Contextual layout與安全單位

先segmentation/bidi/script/font itemization與contextual shaping，再有界換行及final line shaping。分開UTF8 bytes、grapheme、shaper cluster、glyph、logical/visual order；保留source maps，不重新shape每個動畫字。安全atom做相交閉包，joining scripts保守合併contextual line-run，視覺非連續群組再合併；部分atom selection拒絕。

Word用Unicode boundaries與明示line fragments，不只split空白。Unit IDs綁layout/qualified occurrence，不變成canonical可寫glyph資料。所有static/identity-motion都走相同visual glyph paint流程；logical scheduling不改paint order，unit opacity只套一次。

### 固定字型、layout與paint

只用M1已授權immutable FontRef；family/path僅label。Outline formats/axes/features/script與emoji presentation界線、fallback完整run、overflow/stroke規則依profile；unsupported不能silent substitute。Shaper和outline必用同face/axes；不同Unicode資料版本用tuple/hash揭露，不假稱已一致。

Whole style static，paint含fill/stroke；layout不因stroke暗reflow，text.paint檢expanded ink。Motion只transform/opacity，固定box/surface裁切。CPU raster的transfer/alpha須明示轉入M2 working表示一次，不能用legacy PNG存在當conformance。

### Generic authoring與M3整合

Create/connect/expose/validate/publish須能從空draft建全部nodes及modifier compound；metadata resource visitor遍歷style內全部FontRefs/defaults/reset/disconnected nodes。Read/use不等於target-audience redistribution，完整package/rights重驗；font provenance不當法律認證。

Template slots僅完整root inputs/parameters，不能指glyph/derived layout；whole style及exposedfield如targetoverlap照M3拒絕。Text edit用whole binding或local graph path-copy，range anchor加textDigest/layoutIdentity/UTF8 range；stale不猜位置。UI明示index encoding轉換，不能用UTF16/codepoint offset冒充byte/grapheme boundary。M0/M3 busy/grant/receipt/history/replay及repair保持，缺font可保存unready但exact output不成功。

### 有界準備、cache與取消

Profile限制text/glyph/units/fonts/table/outline/measurement work，M2限額亦適用；超限拒絕不truncate。Layout payload與qualified layout handle分開；cache key含全部有效static輸入/字型/algorithm versions，pixel另含paint/modifier/clock/sample/context。ACL與admission不因cachehit省略。

Noninterruptible parse/shape/raster保留permits/pins到完成；cancel先阻新work與delivery，GPU等fence，不假裝thread已停。No new scheduler/authority。

## 因果鏈

- 單字元重塑形破壞joining→先全文context再atom/modifier→identity motion等staticglyph；ffi拆開或marks漂移即反證。
- family/path與system fallback漂移→固定bytes/face/axes/closure→換原檔不改prepared output；私有font被package擴權即反證。
- hidden cascade/derived glyph write→typed complete values＋M3 anchors→reset/upgrade/slot可預期；舊range改到新文字或slot覆掉override即反證。
- rectangle slicing/提前放permit→glyph ownership與draining→不割錯ink、不超額；cancelstorm仍交付或超額即反證。

## Risks / Trade-offs

新glyph ownership、fallback與line re-shaping是主要風險；初期script/font/metric能力有限而明示。Safe units可能比使用者想像大，提供range/原因，不偷偷拆字。新增type採registry extension；若實作發現closed envelope不能容納，需先owner amendment，不改v1。任何fixture未跑都保持未驗。

## Migration Plan

M3 archive/所有介面drift與owner handoff後才apply。先profile/registry，再strict pinned fonts/layout/units、modifier/native paint，最後authoring/GUI/cache與跨package/instance驗收。Old readers unknown node/type整體拒絕；legacy Text/fonts/RevealMap不遷移。規劃review/CLI/park不構成實作授權。
