"""Create the Concat AI-operability friction backlog in beads, as causal chains."""
import json, subprocess, sys

REPO = "/Users/slc_javi/My Projects/app_develop/repo-study/Concat"
AUD = "/private/tmp/claude-501/-Users-slc-javi-My-Projects-app-develop-repo-study-Concat/2f7ef1a7-8cb4-4570-991d-e31207bdd46a/scratchpad/audit"
DRY = "--dry" in sys.argv

QUICK = "流程：quick-fix（Spectra 豁免：{why}）。直接修 + 測試，不開 change。"
SPEC = "流程：⚠ SPECTRA CHANGE REQUIRED → 先 `/spectra-propose {name}`，proposal+tasks 就緒後才可寫碼；本 bd task 僅作索引，進度以 change tasks.md 為準。"


def body(chain, evidence, scope, flow, report):
    return (
        "## 因果鏈\n" + "\n".join(f"{i}. {c}" for i, c in enumerate(chain, 1)) +
        "\n\n## 證據\n" + "\n".join(f"- {e}" for e in evidence) +
        "\n\n## 改動範圍 / 預估 diff\n" + scope +
        "\n\n## " + flow +
        f"\n\n## 來源\n盤點報告：{AUD}/{report}\n情境：on-and-above 3 集 YouTube 剪輯（AI 透過 MCP/RPC 操作 Concat）"
    )


# key, type, prio, title, labels, parent, deps(blocks), related, desc, acceptance
I = []
def add(key, typ, prio, title, labels, parent, deps, desc, acc, related=()):
    I.append(dict(key=key, typ=typ, prio=prio, title=title, labels=labels, parent=parent,
                  deps=list(deps), related=list(related), desc=desc, acc=acc))

# ---------------- epics ----------------
add("E0", "epic", 1, "Concat AI 可操作性 friction 修正（總索引）", ["ai-operability"], None, [],
    "## 因果鏈（總）\n1. AI agent 用 MCP/RPC 剪 2.8h 教學錄影成 3 集 → 遇 9 類 friction\n"
    "2. friction 讓 agent 必須在外部自寫腳本（ripple 手算、遮罩換算、OCR 打碼、章節/字幕換算、輸出串接）\n"
    "3. 外部腳本 = 脆弱、不可 undo、App 不知情 → 本 epic 把能力收回 Concat 本體\n\n"
    "## 規則\n- bd 為索引；標 `spectra-change-required` 的 task 必須先 `/spectra-propose`，change 名寫在描述內\n"
    "- 標 `quick-fix` 的屬 Spectra 豁免（bug <50 行 / docs / config）\n"
    f"- 盤點報告：{AUD}/A-lock-export.md, B-edit-ops.md, C-vision-redact.md, D-markers-preview.md",
    "所有子 epic 關閉；每個 spectra change 已 archive")
add("G1", "epic", 1, "G1 輸出效能：單核編碼與軟解", ["export", "perf"], "E0", [],
    "症狀：1080p 輸出約 20 fps（0.65x 即時），Concat 行程 CPU ~115%，M5 Pro 15 核閒置。\n"
    "因果：threads=0 被當『未設定』→ x264 走 FFmpeg 預設 1 執行緒；headless 未開硬解 → VP9 純 CPU 解碼。",
    "G1 子 task 全關；同素材輸出 fps 有量測前後對照")
add("G2", "epic", 2, "G2 輸出 API 與專案占用", ["export", "api", "ownership"], "E0", [],
    "症狀：(a) 輸出要先 selectTimeline+save 改專案狀態；(b) 多集要外部腳本串接、輪詢；(c) API 占用時 App 打不開且看不到占用者。",
    "G2 子 task 全關")
add("G3", "epic", 2, "G3 編輯指令：ripple / 遮罩座標 / 時間對應", ["edit-ops", "mcp"], "E0", [],
    "症狀：改速要手算幾十個 moveClips；遮罩要手寫像素→比例公式；字幕要手算 source→timeline 時間。",
    "G3 子 task 全關")
add("G4", "epic", 3, "G4 預覽品質：預設 Half 造成『看起來模糊』", ["preview", "ux"], "E0", [],
    "症狀：使用者在編輯視窗覺得影片模糊，懷疑輸出品質；實際 preview.frame 全解析像素與原檔一致。",
    "G4 子 task 全關")
add("G5", "epic", 3, "G5 時間軸標記與 YouTube 章節", ["markers", "chapters"], "E0", [],
    "症狀：章節時間、底部進度條、章節面板全在外部計算並以大量 overlay 片段硬塞；剪接後須重算。",
    "G5 子 task 全關")
add("G6", "epic", 3, "G6 依畫面內容自動打碼", ["vision", "redaction", "privacy"], "E0", [],
    "症狀：為遮 Codex 專案列表/LINE 視窗，外部抽 5115 張幀 + OCR + IoU 合併 + 每段複製一個 pixelate 片段。",
    "G6 子 task 全關")

# ---------------- G1 export perf ----------------
add("T0", "task", 1, "建立輸出效能量測基準（fps / CPU / 同一段素材）", ["export", "perf", "quick-fix", "measurement"], "G1", [],
    body(["要修 T1/T2 必須能證明『變快了』→ 先有可重現基準",
          "選固定素材（on-and-above webm 3 分鐘段 + 1 個 pixelate mask clip），以 CLI/MCP export 量 fps、wall time、CPU%",
          "記錄 Concat 版本（concat_version）、機器、來源 codec（VP9 是否含 alpha）",
          "解鎖：T1、T2 的修後對照；T3 驗收"],
         ["現況：EP1 輸出 18–22 fps；ps 顯示 concat 行程 115.6% CPU"],
         "無程式碼改動；產出量測腳本與數字（寫入 notes）", QUICK.format(why="measurement-only，無 diff"), "A-lock-export.md"),
    "notes 中有：素材、指令、fps、wall time、CPU%、版本；可由他人重跑")
add("T1", "bug", 0, "x264 thread_count 在 threads=0 時未設定 → 單執行緒編碼", ["export", "perf", "quick-fix"], "G1", ["T0"],
    body(["症狀：輸出 ~20 fps，CPU 僅 ~1 核",
          "直接原因：export 傳 EncodeOptions{threads:0}（concat-export/src/lib.rs:1662）",
          "根因：encode.rs 只在 threads>0 時寫 thread_count（concat-media/src/encode.rs:700），0 的語意被當『不設』；而 FFmpeg AVCodecContext 預設 threads=1",
          "修法：threads==0 → 明確設 thread_count=0（FFmpeg 自動）或 available_parallelism；並啟用 frame/slice threading",
          "連帶：同檔其他 threads:0 呼叫點（encode.rs:302, 2030, 2428, 2472）一併檢查（Fix-then-Audit）",
          "解鎖：T3 驗收；長片輸出時間預估 ↓（外部 ffmpeg 對照 9→30 fps，Concat 實際幅度 [UNVERIFIED]）"],
         ["concat-media/src/encode.rs:700-702", "concat-export/src/lib.rs:1662", "ffmpeg -h full: -threads default 1"],
         "concat-media/src/encode.rs ±5–30 行 + 單元測試（thread_count 被設定）", QUICK.format(why="bug fix 預估 <50 行"), "A-lock-export.md"),
    "cargo nextest 相關 crate 全綠；新測試斷言 threads=0 時 context.thread_count != 1；T0 同素材 fps 明顯提升並記錄")
add("T2", "bug", 1, "Headless（MCP/CLI/server）輸出未啟用硬體解碼", ["export", "perf", "quick-fix"], "G1", ["T0"],
    body(["症狀：API 觸發的輸出解碼全在 CPU",
          "直接原因：set_hardware_decode(true) 只在 App 設定頁呼叫",
          "根因：全 repo 唯一呼叫點在 concat/src/panes/settings.rs:236，headless 路徑從未初始化",
          "修法：在 concat-host/concat-api 啟動時依 prefs 預設開啟硬解（與 App 一致）",
          "風險：VP9 含 alpha 會強制 libvpx 軟解；VideoToolbox 對 VP9 支援度 [UNVERIFIED]",
          "解鎖：T3"],
         ["concat/src/panes/settings.rs:236"],
         "concat-host 或 concat-api 啟動路徑 ~10–30 行", QUICK.format(why="bug fix 預估 <50 行"), "A-lock-export.md"),
    "headless export 時 log/偵錯顯示 hwaccel 啟用；T0 素材輸出不退化；測試全綠")
add("T3", "task", 1, "驗收：輸出效能修正前後對照", ["export", "perf", "verification"], "G1", ["T1", "T2"],
    body(["T1+T2 合併後，用 T0 基準重測",
          "由未參與實作的 verifier 重跑（harness C §5）",
          "結果回寫 G1；若提升 <1.5x → 回頭查 render 管線是否單執行緒（concat-render）"],
         ["T0 notes"], "無程式碼", QUICK.format(why="verification-only"), "A-lock-export.md"),
    "前後 fps/wall time 表格；輸出檔逐格抽樣與修前一致（PSNR 或目視）")

# ---------------- G2 export api & ownership ----------------
add("T4", "feature", 1, "export.run / export_start 新增 timelineId 參數", ["export", "api", "mcp", "spectra-change-required"], "G2", [],
    body(["症狀：多時間軸專案要輸出非 active 那條，必須 edit.apply selectTimeline + project.save → 輸出改動了專案狀態",
          "直接原因：export.run 參數只有 {path, output, crf, width, height}",
          "根因：session.flattened_clips() 寫死傳 None（concat-host/src/session.rs:306），但底層 flatten_timeline_in 早已支援指定 timeline",
          "修法：RPC/MCP schema 加 optional timelineId → plumbing 到 flatten_timeline_in；未給則沿用 active（相容）",
          "解鎖：T5 佇列（每個 job 綁自己的 timeline，不必改 active）；T16 章節文字輸出可按 timeline"],
         ["concat-host/src/session.rs:306", "MCP export_start 與 RPC export.status 共用 Book registry"],
         "concat-host / concat-api / concat-mcp ~50 行 + 測試",
         SPEC.format(name="export-timeline-and-queue") + "（與 T5 同一 change；功能新增不適用 bugfix 豁免）", "A-lock-export.md"),
    "export.run{timelineId:'tl6'} 輸出 tl6 且 concat.json activeTimelineId 不變；不帶參數行為不變；MCP 工具描述有寫參數")
add("T5", "feature", 2, "輸出佇列 + 完成通知（取代外部輪詢腳本）", ["export", "api", "mcp", "spectra-change-required"], "G2", ["T4"],
    body(["症狀：3 集輸出要外部 chain.py 每 60s 輪詢 export.status，再手動開下一個",
          "直接原因：exporter 一次一個 job、無 queue；完成只能 poll",
          "根因：job registry（Book）只有狀態表，沒有排程與事件出口",
          "修法：export.enqueue([{timelineId, output, ...}]) + MCP notification / export_wait 長輪詢；job 完成事件帶輸出路徑與檔案大小",
          "依賴：T4（job 需綁 timelineId，否則排隊時互相改 active）",
          "解鎖：AI 一次下多集輸出；App 可顯示佇列"],
         ["chain.py 外部腳本（scratchpad）為現行 workaround"],
         "concat-api / concat-mcp / concat-server ~200 行", SPEC.format(name="export-timeline-and-queue"), "A-lock-export.md"),
    "一次排 3 個 job 依序完成；export_wait 在完成時立即返回；取消/失敗中途不卡住後續 job（可設定）")
add("T7", "spike", 2, "驗證：送出輸出後立即 project.close{save:false}，輸出是否持續；雙份 Cutouts 快取同寫風險", ["ownership", "spike"], "G2", [],
    body(["T6 的方案取捨取決於兩個未驗證事實",
          "事實 1：export job 是否持有自己的專案快照（讀碼推論可以，未實跑）",
          "事實 2：視窗與 API 各有一份 Cutouts/Stabilizers，只共享 exporter/open_projects → 輸出中 App 重開可能同寫 mask cache",
          "解鎖：T6 選『快照輸出 + 自動釋放』或『接手按鈕』"],
         ["concat-api/src/lib.rs:169 OpenProjects::claim", "concat/src/studio.rs:8378 Refusal::Here"],
         "無產品程式碼；實驗紀錄", QUICK.format(why="spike/探索"), "A-lock-export.md"),
    "兩個事實各有實跑證據（指令+輸出）寫入 notes；明確建議 T6 方案")
add("T6", "feature", 2, "專案占用：App 顯示占用者並可『接手』，或輸出用快照不占用", ["ownership", "ui", "api", "spectra-change-required"], "G2", ["T7"],
    body(["症狀：API 開著專案時，App『最近的專案』打不開，只有 toast 警示，使用者不知誰占用、何時釋放",
          "直接原因：App 在 Refusal::Here 分支丟掉 holder 資訊，只回固定文案（concat/src/studio.rs:8378）",
          "根因：兩層互斥（行程內 OpenProjects 表 concat-api/src/lib.rs:169 + 跨行程 concat.lock）是為避免整檔覆寫 concat.json，但沒有轉移/唯讀機制",
          "修法候選：(a) 顯示 holder+起始時間+『接手』（API 端 save→release）；(b) export 走快照 → 送出後即釋放；(c) 唯讀開啟",
          "注意：接手按鈕在 UI 執行緒呼叫 hub.call 會被單執行緒 Api 阻塞 → 需工作執行緒",
          "依賴：T7 實證"],
         ["concat-api/src/lib.rs:169", "concat/src/studio.rs:8378"],
         "concat / concat-api ~150–250 行", SPEC.format(name="project-ownership-handoff"), "A-lock-export.md"),
    "API 占用時 App 顯示占用者與時間；接手後 API 端收到 released 且未遺失編輯；輸出期間不再阻擋 App（若採 b）")

# ---------------- G3 edit ops ----------------
add("T8", "chore", 1, "MCP clip_speed / 文件補上已存在的 ripple 參數", ["edit-ops", "mcp", "docs", "quick-fix"], "G3", [],
    body(["症狀：AI 改速度後自己算幾十個 moveClips（speed2_tl6/tl12.json 即為產物）",
          "直接原因：AI 不知道 setClipSpeed 有 ripple",
          "根因：ripple 已於 80561bd2（2026-10-14）實作（concat-project/src/commands/properties.rs:95-123, 444-460），但 MCP 工具說明未提（concat-mcp/src/tools.rs:354-358），且未進任何 release tag",
          "修法：tools.rs 說明與 schema 暴露 ripple；README/docs 更新",
          "解鎖：T9（先讓既有能力可被發現，再談擴充）"],
         ["git tag --contains 80561bd2 → 空", "concat-mcp/src/tools.rs:354-358"],
         "concat-mcp ~15 行", QUICK.format(why="docs-only / schema 描述"), "B-edit-ops.md"),
    "MCP tools/list 中 clip_speed 顯示 ripple 參數與語意；呼叫帶 ripple:true 後同 lane 後續片段位移正確（既有測試或新增 1 個）")
add("T9", "feature", 2, "ripple 範圍擴充：rippleScope = lane | timeline（連動遮罩/疊加 lane）", ["edit-ops", "spectra-change-required"], "G3", ["T8"],
    body(["症狀：即使 ripple:true，只推同一 lane；馬賽克、徽章、進度條在其他 lane 仍錯位",
          "直接原因：make_room 只處理同 track（properties.rs:444-460）",
          "根因：ripple 模型以 lane 為單位，缺『跨 lane 同步時間點』概念（CapCut magnet 語意）",
          "修法：rippleScope 參數；timeline 模式下，所有 lane 上起點 ≥ 變更點的 clip 一起位移；跨越變更點的 clip 需定義（拆/延/略）",
          "決策點：跨越變更點的疊加 clip 怎麼處理 → 寫進 proposal design.md",
          "解鎖：變速不再需要外部重建 overlay；T16 markers 的 ripple 可共用同一套位移邏輯"],
         ["concat-project/src/commands/properties.rs:444-460 make_room", "concat-project/src/commands/clips.rs:764 close_gaps"],
         "concat-project ~60–90 行 + 測試", SPEC.format(name="timeline-wide-ripple"), "B-edit-ops.md"),
    "setClipSpeed{ripple:true, rippleScope:'timeline'} 後，其他 lane 上後續 clip 同步位移；undo 一步還原；舊呼叫行為不變")
add("T10", "bug", 2, "timeline_read 摘要缺 speedCurve 與 mask → AI 看不到現況", ["edit-ops", "mcp", "quick-fix"], "G3", [],
    body(["症狀：AI 讀時間軸看不到曲線變速與遮罩，只能直接讀 concat.json",
          "根因：timeline_read 的摘要序列化未包含 speedCurve / mask 欄位",
          "修法：摘要加入兩欄（存在時才輸出）",
          "解鎖：T11 遮罩 API 的回讀驗證；AI 自我驗收"],
         ["B-edit-ops.md 未解事項"], "concat-mcp ~20–40 行", QUICK.format(why="bug fix 預估 <50 行"), "B-edit-ops.md"),
    "對含 mask 與 speedCurve 的 clip 呼叫 timeline_read，回傳中可見兩欄；無則不出現")
add("T11", "feature", 2, "setClipMaskRect：遮罩接受像素矩形與明確座標空間", ["edit-ops", "mask", "mcp", "spectra-change-required"], "G3", ["T10"],
    body(["症狀：AI 手寫 x=((x0+x1)/2-960)/1920 … w=(x1-x0)/1080 換算",
          "直接原因：ClipMask 單位混用：中心偏移以寬/高為單位、寬高以短邊為單位（concat-project/src/model.rs:882-906）",
          "根因：座標相對『clip 畫面本身』而非輸出 frame（concat-core/src/mask.rs:168-217、concat-render/src/plan.rs:342-352）→ 來源未填滿畫面時，手算公式會錯",
          "修法：命令層新增 setClipMaskRect{rect:{x0,y0,x1,y1}, space:'frame'|'source', unit:'px'|'fraction'}，內部換算成既有 ClipMask（不改檔案格式）",
          "解鎖：T19 抽幀 API（偵測框可直接寫回）；G6 打碼流程"],
         ["concat-project/src/model.rs:882-906", "concat-core/src/mask.rs:168-217", "concat-mcp/src/tools.rs:730-751"],
         "concat-project commands + concat-mcp ~150–220 行", SPEC.format(name="mask-pixel-rect"), "B-edit-ops.md"),
    "像素矩形在 fit/fill/縮放後的 clip 上渲染位置與預期 ±1px（preview_frame 驗證）；舊 mask 欄位讀寫不變")
add("T12", "feature", 2, "timeline.mapSourceTime 與 captions_add 支援素材時間", ["edit-ops", "captions", "mcp", "spectra-change-required"], "G3", [],
    body(["症狀：剪接/變速後 SRT 要 AI 自行用 out=start+(src-sourceStart)/speed 換算",
          "直接原因：只有 timeline→source 單向（concat-core/src/timeline.rs:306 source_time_at）",
          "根因：字幕是無綁定的普通 Text clip，與素材時間無關聯；轉錄/SRT 匯入只在 GUI，API/MCP 無轉錄",
          "修法：唯讀 timeline.mapSourceTime(mediaId, t) → [timelineTime…]（可能多次出現/被剪掉）；captions_add 接受 {sourceTime} 由引擎映射",
          "解鎖：T13（GUI 轉錄改用同一映射修正曲線變速誤差）；T16 章節由素材時間生成"],
         ["concat-core/src/timeline.rs:306", "rg transcri concat-api concat-mcp concat-server → 無"],
         "concat-core / concat-api / concat-mcp ~200–300 行", SPEC.format(name="source-time-mapping"), "B-edit-ops.md"),
    "對被剪接+變速的素材，mapSourceTime 回傳與手算一致；被剪掉的時間回傳空；captions_add{sourceTime} 位置正確")
add("T13", "bug", 3, "GUI 轉錄字幕在曲線變速時以平均速度換算 → 位置漂移", ["captions", "quick-fix"], "G3", ["T12"],
    body(["症狀：speedCurve clip 上的自動字幕越往後越偏",
          "根因：concat/src/panes/captions.rs:204-217 用 clip.start + seg.start/speed，曲線只取平均",
          "修法：改呼叫 T12 的映射函式",
          "依賴：T12（共用映射，避免兩套數學）"],
         ["concat/src/panes/captions.rs:204-217"], "concat ~10–30 行", QUICK.format(why="bug fix 預估 <50 行（在 T12 之後）"), "B-edit-ops.md"),
    "曲線變速 clip 轉錄後，字幕起點與語音誤差 <1 幀（測試用合成曲線）")

# ---------------- G4 preview ----------------
add("T14", "decision", 2, "決策：預覽預設品質 Half → Full？（效能 vs 清晰）", ["preview", "decision", "quick-fix"], "G4", [],
    body(["症狀：使用者以為輸出會模糊",
          "根因：MonitorPane::quality_of 預設 unwrap_or(1)=Half（concat/src/panes/monitor.rs:205-210），1080p 預覽實為 960x540 再 image-fit 放大（preview-pane.slint:1045-1052）；測試 monitor.rs:335-345 鎖定此行為",
          "選項：(a) 預設改 Full（1 行 + 改測試）；(b) 維持 Half，交 T15 做 Auto + 標示；(c) 依機器效能決定",
          "屬產品取捨 → 由 user 拍板（CLAUDE.md §6）",
          "解鎖：T15 的預設值"],
         ["concat/src/panes/monitor.rs:205-210", "concat/ui/workspace/preview-pane.slint:1045-1052"],
         "若選 (a)：~1 行 + 測試調整", QUICK.format(why="config/預設值調整"), "D-markers-preview.md"),
    "決策記錄在 notes（選項+理由）；若選 (a)，monitor.rs 測試同步更新並全綠")
add("T15", "feature", 3, "預覽 Auto 品質：播放降級、暫停升全解析、HiDPI 感知、畫面標示", ["preview", "ux", "spectra-change-required"], "G4", ["T14"],
    body(["症狀：暫停檢查細節時仍是半解析",
          "根因：frame_size 只看輸出尺寸×tier（monitor.rs:212-224, 234-251），不看窗格像素與 Retina scale factor；無暫停後 refine 機制（rg refine|settle|sharp 無結果）",
          "修法：Auto tier = min(輸出, 窗格物理像素)；播放中依 tier，暫停後 N ms 重算全解析；角落顯示目前 tier",
          "注意：FrameSpec 呼叫點 studio.rs:2960-2985, 7743 需全掃"],
         ["concat/src/panes/monitor.rs:212-251"], "concat crate ~170–220 行", SPEC.format(name="preview-auto-quality"), "D-markers-preview.md"),
    "暫停 300ms 後 preview 為全解析（以像素比對驗證）；播放 fps 不低於修前；Retina 上 1:1 顯示")

# ---------------- G5 markers ----------------
add("D1", "decision", 2, "決策：marker 錨定方式（絕對時間 vs 綁 clip）與 ripple 行為", ["markers", "decision"], "G5", [],
    body(["T16 的資料模型取決於此",
          "選項：(a) timeline 絕對時間，ripple 時依 T9 規則位移；(b) 錨定 clip+offset，隨 clip 移動；(c) 兩者皆可（marker.anchor 欄位）",
          "考量：YouTube 章節需穩定、剪接後自動跟隨；多 lane 時跟哪條",
          "屬架構取捨 → user 拍板"],
         ["D-markers-preview.md 未解事項"], "無程式碼", QUICK.format(why="decision-only"), "D-markers-preview.md"),
    "決策與理由寫入 notes，並作為 T16 proposal 的輸入")
add("T16", "feature", 2, "Timeline markers[] 資料模型 + MCP + 輸出 YouTube 章節文字", ["markers", "chapters", "mcp", "spectra-change-required"], "G5", ["D1"],
    body(["症狀：章節時間由外部 chap.py 從 editmap 重算，每次剪接都要重跑",
          "根因：Timeline 無 markers（concat-project/src/model.rs:2392-2430）；rg marker|chapter|bookmark 只命中字幕 cue 與 keyframe",
          "修法：Timeline.markers[{id,time|anchor,label,kind:'chapter'|'note'}]（經 extra round-trip 相容舊檔）；commands add/move/remove（可 undo）；掛進 close_gaps（commands/clips.rs:764）與 T9 ripple；MCP markers_*；export 時產生 'H:MM:SS 標題' 文字檔",
          "依賴：D1；相關：T4（按 timeline 輸出）、T9（ripple 共用）",
          "解鎖：T17 UI、T18 進度條生成器"],
         ["concat-project/src/model.rs:2392-2430", "concat-project/src/commands/clips.rs:764", "commands/timelines.rs:42 AddTimeline struct literal 需同步"],
         "concat-project / concat-mcp / concat-export ~500 行", SPEC.format(name="timeline-markers-chapters"), "D-markers-preview.md"),
    "新增/移動/刪除 marker 可 undo；剪接後 chapter marker 跟隨；輸出產生章節檔且第一行為 0:00；舊 concat.json 可開、存回不丟資料")
add("T17", "feature", 3, "時間軸 UI 顯示/編輯 marker 旗標", ["markers", "ui", "spectra-change-required"], "G5", ["T16"],
    body(["T16 有資料後，使用者需在時間軸看到並拖動",
          "修法：Slint 時間軸尺規層畫旗標、拖曳、雙擊改名、M 鍵新增",
          "風險：舊版 App 編輯新檔時 marker 不會位移"],
         ["D-markers-preview.md"], "concat UI ~250 行", SPEC.format(name="timeline-markers-chapters") + "（同 change 的第二階段）", "D-markers-preview.md"),
    "UI 新增/拖動/刪除 marker 與 MCP 讀到的一致")
add("T18", "feature", 3, "依章節自動生成進度條與章節面板 overlay", ["markers", "templates", "spectra-change-required"], "G5", ["T16"],
    body(["症狀：overlay.py 外部生成大量 title 片段做進度條/章節面板",
          "根因：範本系統只有媒體槽位替換（concat-host/src/templates.rs:1-60, commands/mod.rs:289 FillSlot），無法參數化生成",
          "修法：generator 讀 chapter markers → 產生 overlay（進度條用 mask 寬度關鍵影格或新 KeyProperty）",
          "未知：KeyProperty 無 stretchX，靠 mask 寬度 keyframe 可行性 [UNVERIFIED]；長片 KEY_EPSILON 限制見 T21"],
         ["concat-host/src/templates.rs:1-60", "concat-project/src/commands/mod.rs:289"],
         "~250 行", SPEC.format(name="chapter-overlay-generator"), "D-markers-preview.md", ),
    "對 3 個 chapter marker 的時間軸一鍵生成進度條+面板；剪接後重新生成結果正確", related=["T21"])

# ---------------- G6 vision redaction ----------------
add("T19", "feature", 2, "P0：media.frames 抽幀 API（給 AI 做偵測）", ["vision", "api", "mcp", "spectra-change-required"], "G6", ["T11"],
    body(["症狀：AI 用外部 ffmpeg 抽 5115 張 1080p 幀（每 2s）才能做 OCR",
          "根因：API/MCP 只有 preview_frame（單張合成圖），無『來源素材批次抽幀』",
          "修法：media.frames{mediaId, every|times[], size, format} → 檔案路徑清單；偵測結果可直接以 T11 像素矩形寫回",
          "依賴：T11（偵測框 → 遮罩的一致座標）",
          "解鎖：T23 內建 OCR 的資料入口；外部偵測工具也能用"],
         ["C-vision-redact.md P0"], "concat-media / concat-api / concat-mcp ~250–400 行（含 T11 整合）", SPEC.format(name="media-frames-api"), "C-vision-redact.md"),
    "抽 100 張指定時間幀與 ffmpeg 對照像素一致；大檔不阻塞 API（背景 job）")
add("T20", "feature", 2, "效果層（Treatment）支援遮罩：只在區域內套 pixelate/blur", ["vision", "effects", "spectra-change-required"], "G6", [],
    body(["症狀：每個打碼時段都要複製一份 muted 影片 clip + mask + pixelate，數十段難管理",
          "直接原因：Layer 解析只取 effects 與 strength，不讀 clip.mask（concat-export/src/resolve.rs:299-312）",
          "根因：Treatment（resolve.rs:215）與 PlannedTreatment（concat-render/src/plan.rs:717）沒有 mask 欄位",
          "修法：Treatment 加 mask，GPU/CPU 兩條路徑都在效果後以 mask 混合（plan.rs:21 註解需驗證一致）",
          "解鎖：T23 一個調整層涵蓋整條時間軸"],
         ["concat-export/src/resolve.rs:215, 299-312", "concat-render/src/plan.rs:717"],
         "concat-export / concat-render ~300–500 行 [估]", SPEC.format(name="region-redaction"), "C-vision-redact.md"),
    "effect layer + 矩形 mask 輸出：mask 內 pixelate、mask 外像素與原圖一致（GPU/CPU 皆驗）")
add("T21", "feature", 3, "KEY_EPSILON 改為秒制（長片關鍵影格最小間距 ~20s 問題）", ["keyframes", "spectra-change-required"], "G6", [],
    body(["症狀：2.8h 片段的 keyframe 最小間距約 20 秒 → 遮罩無法跟隨視窗，只能切段",
          "根因：KEY_EPSILON=0.002 為『片段長度比例』（concat-project/src/model.rs:1276）",
          "修法：改以秒（或幀）為單位；需專案檔語意遷移策略（舊檔 keyframe 位置不變）",
          "解鎖：T24 追蹤產生密集 keyframe；T18 進度條動畫"],
         ["concat-project/src/model.rs:1276"], "concat-project + 遷移 ~100–200 行 [估]", SPEC.format(name="keyframe-time-precision"), "C-vision-redact.md"),
    "10,000 秒片段可放間距 1 幀的 keyframe；舊專案開啟後 keyframe 時間點不變（遷移測試）")
add("T22", "bug", 2, "Region 遮罩的空遮罩語意：無偵測時應『不打碼』而非整張", ["vision", "spectra-change-required"], "G6", [],
    body(["症狀（預期）：若重用 cutout 快取做打碼，沒偵測到目標的時刻整張圖會被打碼",
          "根因：concat-vision/src/store.rs:220 空遮罩回 None → 匯出（concat-export/src/lib.rs:1796）用原 frame；對去背正確、對打碼相反",
          "修法：新增 Subject::Region，其空遮罩語意 = 透明（不作用）",
          "解鎖：T23"],
         ["concat-vision/src/store.rs:220", "concat-export/src/lib.rs:1796", "concat/src/studio.rs:10944 is_blank"],
         "concat-vision ~50–100 行", SPEC.format(name="region-redaction"), "C-vision-redact.md"),
    "Region 空遮罩時輸出等於原圖；cutout 行為不變（既有測試全綠）")
add("T23", "feature", 2, "P1：內建 OCR / 區域偵測 → 自動產生打碼時段", ["vision", "ocr", "privacy", "spectra-change-required"], "G6", ["T19", "T20", "T22"],
    body(["症狀：OCR + 關鍵字錨定 + IoU 合併 全在外部（ocrbox.py / detect.py / merge_spans.py）",
          "根因：concat-vision 無 OCR/文字偵測（rg ocr|VNRecognize|paddle 無實作命中）",
          "修法：PaddleOCR ONNX（Apache-2.0）走既有 ort（concat-vision/Cargo.toml:60，CoreML/DirectML/NNAPI）；規則 = 關鍵字錨點 → 區域框 → 時段合併 → 寫成 Region 遮罩 + 單一效果層；產出覆蓋率報告（漏偵測=洩漏）",
          "依賴：T19 抽幀、T20 效果層 mask、T22 空遮罩語意",
          "風險：ONNX 算子在 CoreML/NNAPI 支援度 [UNVERIFIED]；必須純本機（隱私）",
          "解鎖：T24"],
         ["concat-vision/Cargo.toml:60", "外部腳本：scratchpad/ocrbox.py, detect.py, merge_spans.py"],
         "新模組 ~1,800–2,400 行（不含 UI）", SPEC.format(name="ocr-region-redaction"), "C-vision-redact.md"),
    "對 on-and-above 素材，以關鍵字『搜尋聊天/已釘選』自動產生的時段覆蓋外部腳本結果 ≥ 同等（無漏遮）；全程離線")
add("T24", "feature", 3, "P2：遮罩追蹤 → 關鍵影格（視窗移動時遮罩跟隨）", ["vision", "tracking", "spectra-change-required"], "G6", ["T23", "T21"],
    body(["症狀：固定矩形遮罩遇視窗移動須切很多段，或用聯集大框遮過頭",
          "根因：無物件追蹤；唯一追蹤基元是 stabilize 的 Shi-Tomasi + Lucas-Kanade（concat-vision/src/stabilize/track.rs:222, 309）",
          "修法：以偵測框初始化 → LK 追蹤 → 輸出 mask keyframe（需 T21 秒制精度）",
          "依賴：T23（初始框）、T21（keyframe 密度）"],
         ["concat-vision/src/stabilize/track.rs:222, 309"], "~1,000–1,500 行", SPEC.format(name="mask-tracking"), "C-vision-redact.md"),
    "視窗拖動測試片：遮罩每幀覆蓋目標 ≥ 98%；keyframe 數量可控（簡化）")

# ---------------- create ----------------
ids = {}
def bd(*args):
    if DRY:
        print("bd", *args[:3]); return "DRY-" + str(len(ids))
    r = subprocess.run(["bd", *args], cwd=REPO, capture_output=True, text=True)
    if r.returncode:
        sys.exit(f"FAILED: bd {' '.join(args[:4])}\n{r.stderr}")
    return r.stdout.strip()

for it in I:
    args = ["create", it["title"], "-t", it["typ"], "-p", str(it["prio"]), "-d", it["desc"],
            "--acceptance", it["acc"], "-l", ",".join(it["labels"]), "--silent"]
    if it["parent"]:
        args += ["--parent", ids[it["parent"]]]
    ids[it["key"]] = bd(*args).splitlines()[-1]
    print(it["key"], ids[it["key"]], it["title"], flush=True)

for it in I:
    for d in it["deps"]:
        bd("dep", "add", ids[it["key"]], ids[d])
    for r in it["related"]:
        bd("dep", "add", ids[it["key"]], ids[r], "-t", "related")

json.dump(ids, open(AUD + "/bd-ids.json", "w"), indent=1)
print("DONE", len(ids))
