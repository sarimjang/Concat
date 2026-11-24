# M3 retime — parent synthesis

已完整讀取A(72876760-15ec-457)、B(d5aff5aa-e558-412)、C(4176ddfa-30ce-41b)。候選原文另存；本檔不給freshcritic。

- 採A的單一canonical rational placement/root clock duration、strict raw ingress/mirrors、history/pin生命週期；B/C補實際Editor postprocessing與native timeline接縫。
- 完整照M2-retime frozen wire建立module/legacy main endpoint provider與一次transport；不再採舊拒絕/off-grid方案。單純相同duration曲線改形不新增carry trigger。
- 採A/C的canonical-valid與runtime-ready分離：非渲染操作/修復可保持診斷unready，final graph/所有affected canonical仍須有效；exact輸出與module-template新Project建立必ready。兩缺資源可以同批修，不要求中間狀態ready。
- 不採C的required可由default/target fallback解決之語意；用closed required/default兩種policy。Required無default且必explicit fill；default必有有效明示值。禁止implicit captured target fallback。Slot targets與override衝突先拒絕，不破壞family override precedence。
- 初期slot可指root input/parameter或明示playbackDuration（M2 durationScale），不准任意node/clock私有欄位patch；重疊依canonical mutation target正規化後拒絕。
- 三者同意creation與open分開；採M1真正的authorityKind字串draft-workspace（不是候選的workspace/draftWorkspace同義字）。穩定workspace身份、epoch、principal、operationId與lookup-first規則不改。
- filesystem visibility與ledger不能空口宣稱跨store atomic：完整staged folder含authoritative commit record，no-replace atomic rename是單一visibility point；ledger/catalog可由該record對帳，資源與record先齊全。Open另外明示操作，creation outcome固定opened=false。
- Legacy templates三個MODIFIED範圍：save、list、instantiate只對module-bearing路徑新增分類/拒絕或專門操作，ordinary FillSlot保持；所有package/reset/default closure rights不減少。

仍是規劃，無runtime證據。舊7 findings保留歷史，等待新版freshcritic，而不是直接標closed。
