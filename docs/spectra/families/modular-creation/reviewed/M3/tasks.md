以下皆是尚未執行的實作工作。每一步都必須以隔離資料驗證成功與失敗兩條路徑，保留實際結果，而不是以介面存在、文件通過或畫面沒有報錯作為完成證據。先建立可靠的讀寫與交易邊界，再接入改速、畫面及模板。遇到不支援的資料應明確拒絕或保留可修復狀態，不得丟棄資料、換用近似結果或放寬既有授權。整條旅程必須確認重新開啟、復原、重試與撤權之後，仍能得到相同且可解釋的結果。

## 1. 標準資料與生命週期

- [ ] 1.1 確認M0/M1/M2 archive/handoff、contract-v3與reviewed/M2-wide hashes及clip-timing/export-pipeline既有owner交接及chapter-overlay-follow-end規則消費交接、version gate及apply授權；驗證：沒有暗改temporal-wire或普通clip政策。
- [ ] 1.2 [after: 1.1] 實作「單一canonical實例與版本」的 Strict version-gated Project instances；驗證：raw duplicate keys/all ingress、authoritative timeline/mirror/active ID、0.1/0.2、unknown canonical refusal與known-unready round trip、retained old reader refusal；Closed feature records and retained lifetime、完整neutral field table/omitted defaults/mirror四欄及last-module deletion不降版。
- [ ] 1.3 [after: 1.2] 實作「Lifecycle、readiness與完整authority」的 Independent customization and explicit upgrade、Editable local detach and retained pins；驗證：duplicate/fresh IDs、三方conflict原子性、nested path-copy/不bake、live/redo/prepared/export pins及save/reopen；Deterministic content-span replacement的primitive preserve、composed discard acknowledgement與coverage失敗。
- [ ] 1.4 [after: 1.3] 實作 Transactional source-mapped instance controls 與 Canonical validity and runtime readiness are distinct；驗證：pending echo busy、stale/repeat anchors、全部affected final graph、兩缺資源原子修復/partial repair診斷、M0完整diff/receipt/cancel/revoke，不擴generic whitelist。

- [ ] 1.5 [after: 1.4] 實作feature-integration-v1 H1/H2的 Complete feature mutation routing、Retained timing mutation closure 與clip-timing有限MODIFIED契約；逐項覆蓋 Clip timing fields、Constant speed change holds source covered、Speed curve change holds source covered、Trim with optional ripple、Split keeps source continuity、Moves land in the nearest gap that holds the group、Ripple delete closes gaps per lane、Linked lanes follow the main lane。驗證：62 commands及新增variant exhaustive分類、所有間接writer（含cap_after_main_removal的canonical duration/key/remove adapter）、carry overlay→picture removal→cap/remove→Undo/reopen及Module-only不觸發／remaining Module不算picture案例、Studio dup/paste/timeline clone、locked/source immutability/failed batch/Undo、retained ordinary source/keys與unsupported derivations、不全域放寬Add*或MatchClip。

## 2. 改速、timeline與GUI

- [ ] 2.1 [after: 1.5] 實作「完整改速與postprocessing」的 Complete module retime and safe postprocessing；驗證：M2全部wire reconstruction/numeric/PTS provenance vectors、legacy與already-transported module main、same-duration-no-push、TOUCH兩側/floors、only-one transport/ripple與ordinary regression。
- [ ] 2.2 [after: 2.1] 接 Explicit module operation availability 與Editor projection/tidy/HDR guards；驗證：direct1/120、Undo/Redo/reopen clock hashes、unsupported trim/split批次不部分安裝、普通FPS/off-grid不自動unready、unsupported color明確診斷。
- [ ] 2.3 [after: 2.2] 實作「Native timeline Picture與GUI」的 Timeline working-Picture instance bridge；驗證：native lease/pins、branch-before-quantization、effective rational frame、no PNG/contain、matching Full pixels/source IDs/provenance。
- [ ] 2.4 [after: 2.3] 接 Preview quality and strict exact output 及GUI typed controls/repair/conflicts；驗證：Auto/Half政策保持、reduced outer labeling、未強制Full、unready不silent omit、provenance read auth/TTL/quota。

- [ ] 2.5 [after: 2.4] 實作H3–H6的 Output length is the timeline's own frame count 與 Checked feature evaluation and native output adapters；驗證：feature resolver實際不丟短sample、lo/hi checked bounds、零/terminal/非零origin/fractional FPS、retained Video/Audio分別adapter、AudioExtentUnsupported覆蓋Audio及unmuted有音軌Video、mute/no-audio controls；extent明確legacy_extent(unfeatured entries)＋feature owner一次計算，generated parts不漏分類；shared target sample count、Generated feature timing lineage and audio placement的Text/Shape/chapter pieces/Layer/SoundLayer/Transition producer-consumer cases、retained-media-fields-v1及feature-audio-samples-v1轉換、nonzero-origin/sub-ms first/last audible samples與source landmarks，真encoder/mux/decode endpoints與legacy-only回歸，不用函式harness代替整合。

## 3. Templates與workspace

- [ ] 3.1 [after: 2.5] 實作「Module模板與明示slots」的 Portable module closure and explicit slot policy、Staged module-aware fill and readiness；驗證：required/default無fallback、target/override重疊、fan-out、playbackDuration adapter、transitive/reset/default rights及ordinary FillSlot固定module pins。
- [ ] 3.2 [after: 3.1] 實作 Template bundle layout、Saving a template、Listing templates and slots、Instantiating a template 的有限feature例外；驗證：legacy拒絕在寫入前、missing manifest分類、module list非zero-slot-ready、legacy-only排序/slots/auto-open回歸、retained-only bundles與direct snapshot open不繞required slots。
- [ ] 3.3 [after: 3.2] 實作「Pre-Session workspace commit與獨立open」的 Workspace creation authority and atomic visibility；驗證：draft-workspace namespaced ledger-first、reserved outcomes、destination collision、private stage/authoritative record/no-replace visibility、lost reply reconcile、revoke/cancel、cleanup quota與epoch語意。
- [ ] 3.4 [after: 3.3] 實作 Creation and opening are separate operations；驗證：created/opened=false，另行ownership/ProjectLock open失敗不刪物件，creation retry不重開，內部receipt不被portable export帶出。
- [ ] 3.5 [after: 3.4] Owner跑隔離generic graph→instances→retime/GUI→upgrade/detach→Undo/reopen→bundle→新Project→獨立open→exact output旅程、schema預算與CLI gates；驗證：實際數值/畫面/權限/檔案證據，逐列交付H1–H6證據與source/engine/decoded coverage差別，記錄未驗項，不操作真專案/provider。
