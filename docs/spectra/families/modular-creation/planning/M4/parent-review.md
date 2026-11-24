# M4 parent synthesis — review pending

A/B/C已完整讀取。保留contextual shaping、pinned fonts、static metrics、typed styles、M3 anchors及M2時間/資源規則。

- 採B的complete typed style replacements，拒隱藏CSS cascade；不加A的patch merge，避免另一套override authority。採C的typed field extraction供shape共用palette。
- 採C的layout→units→motion→paint分離，但不把fade/rise寫死。新增generic text.modifier與bounded text.mapUnits，body是pinned compound、用既有parameter.ref/phase.stagger/scalar.curve/mulAdd生成值；不是recipe IDs。
- 採安全atom閉包及logical/visual separation；joining scripts第一版保守合併完整contextual line-run，word/grapheme切到atom則明確refuse，不提供默默merge policy。跨line word只允許明示line fragments。
- Paint/metrics第一版static；fill+stroke，sample motion只變transform/opacity。Stroke不暗reflow，paint階段驗expanded ink/overflow。保留M2 wrap/clip/error，不採B固定clip。
- SFNT TrueType與static CFF outline；variable只在已驗glyf/gvar範圍，axes wght/wdth/opsz非default可調；color/bitmap/SVG/CFF2等明確unsupported。未測formats不假稱ready。
- 不採C新增Project requiredFeatures字串：M1 metadata已明示可追加trusted descriptors/types，M3 header保持原兩種feature；unknown graph registry/type fail closed。若實作證明registry wire不能擴充，需owner amendment，不能改v1。

M1七node schema、M2 text.basic/Time128/profile3與M3 schema/slots/history都不變。所有新fixture是規劃，不是已測。
