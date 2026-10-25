"""G7: Jev integration backlog (causal-chain format), wired into the step-0 boundaries."""
import json
import subprocess
import sys

REPO = "/Users/slc_javi/My Projects/app_develop/repo-study/Concat"
AUD = "/private/tmp/claude-501/-Users-slc-javi-My-Projects-app-develop-repo-study-Concat/2f7ef1a7-8cb4-4570-991d-e31207bdd46a/scratchpad/audit"
JEV = "/private/tmp/claude-501/-Users-slc-javi-My-Projects-app-develop-repo-study-Concat/2f7ef1a7-8cb4-4570-991d-e31207bdd46a/scratchpad/jev/REPORT.md"
SPEC = "流程：⚠ SPECTRA CHANGE REQUIRED → `/spectra-propose {n}`（owns: {o}；references: {r}）。bd 僅作索引。"
SPIKE = "流程：spike（不改產品碼；呼叫 TypeSafe API 前確認送出資料範圍）。結果寫入 notes，決定是否開 change。"


def body(chain, ev, scope, flow):
    return ("## 因果鏈\n" + "\n".join(f"{i}. {c}" for i, c in enumerate(chain, 1)) +
            "\n\n## 證據\n" + "\n".join(f"- {e}" for e in ev) +
            "\n\n## 改動範圍 / 預估 diff\n" + scope + "\n\n## " + flow)


I = []


def add(k, typ, pr, title, labels, parent, deps, desc, acc, related=()):
    I.append(dict(k=k, typ=typ, pr=pr, title=title, labels=labels, parent=parent, deps=deps, related=list(related), desc=desc, acc=acc))


add("G7", "epic", 1, "G7 Jev 整合：Concat 內建 Jev（使用者自備 API key），AI 經由 Concat 使用", ["jev", "ai-operability"], "concat-egy", [],
    "## 因果鏈（總）\n1. 使用者要求：Concat UI 可輸入 Jev API key；AI agent 透過 Concat MCP/RPC 使用 Concat 內的 key，而非 agent 環境的 key → 做成 App 才是完整功能\n"
    "2. 安全要求：key 只存在 Concat（視窗行程），MCP/RPC 呼叫端讀不到；headless 只認 CONCAT_JEV_API_KEY 環境變數\n"
    "3. 隱私要求：預設關閉、明確 opt-in；預設只送結構化/過濾後內容\n"
    "4. 價值依據：Jev 適合量大、語意模糊、答案封閉的判斷；數值/規則/狀態機/生成文字不用 Jev（J2 報告）\n\n"
    f"## 來源\n- 架構：{AUD}/J1-jev-integration.md\n- 機會：{AUD}/J2-jev-opportunities.md\n- 實驗：{JEV}\n"
    "## 邊界\n新 capability：jev-client（C1 擁有）、jev-settings（C2）、jev-mcp-tools（C3）。J1 提議的 C4 jev-screen-detect 不另立：本機 OCR 由 ocr-redaction（concat-egy.6.5）擁有，Jev 第二意見作為其選用步驟、reference jev-client。",
    "C1–C3 archive；至少一個機會 spike 證明效益並開 change")

add("D7", "decision", 1, "決策：Jev 整合 v1 範圍（高階工具 only？月預算預設？keyring 依賴 vs 0600 檔？桌面 only？）", ["jev", "decision"], "G7", [],
    body(["C1–C3 的 proposal 需要這些前提，否則設計會反覆",
          "選項（J1 建議）：v1 只暴露高階工具 + jev_status，通用 jev_ask 需進階開關；月預算預設 US$1；key 優先 OS 鑰匙圈（新增 keyring crate，授權待審）失敗退回 0600 檔；v1 桌面 only（Android/iOS SecretStore 未驗證）",
          "屬產品/安全取捨 → user 拍板"],
         [f"{AUD}/J1-jev-integration.md 未解事項"], "無程式碼", "流程：decision（user 拍板後寫入 notes，作為 C1–C3 proposal 輸入）"),
    "notes 記錄四項選擇與理由")

add("C1", "feature", 1, "jev-client：Jev HTTP 客戶端 + 祕密儲存（concat-host 內 secrets 與 jev 模組）", ["jev", "spectra-change-required", "wave:1", "change:jev-client"], "G7", ["D7"],
    body(["症狀：Concat 無任何雲端判斷能力；AI 只能用自己環境的 key 在外部呼叫",
          "直接原因：沒有 Jev 客戶端與 key 存放機制",
          "根因：repo 唯一的祕密先例是 ServerPrefs.token 明文 + write_private 0600（concat/src/prefs.rs:240-262, 392-404），無 keychain",
          "修法：concat-host 新增 secrets（OS 鑰匙圈→0600 檔退回）與 jev 模組；重用既有 ureq 2 + rustls（concat-host/src/net.rs:23-50）；逾時、429/529 retry-after、併發上限、成本累計、離線降級；base URL 覆寫僅限測試/loopback（防偷 key）",
          "解鎖：C2 設定 UI、C3 MCP 工具、所有 Jev 機會項目"],
         ["concat-host/src/net.rs:23-50", "concat-host/Cargo.toml:30-36", "concat/src/prefs.rs:240-262"],
         "~800–1,100 行（含 mock server 測試）[J1 估]",
         SPEC.format(n="jev-client", o="jev-client", r="（無）")),
    "無 key 時 Concat 行為完全不變；key 不出現在任何 log/回傳/concat.json/automation.json（測試斷言）；mock server 測 429 重試與逾時；授權審查 keyring 依賴")

add("C2", "feature", 2, "jev-settings：設定頁輸入 Jev API key（遮罩、測試連線、模型版本、用量/預算）", ["jev", "ui", "spectra-change-required", "wave:2", "change:jev-settings"], "G7", ["C1"],
    body(["使用者需在 UI 內設定 key 與開關（預設關閉、opt-in）",
          "現成元件：Field { secret } 與眼睛鈕（concat/ui/dialogs/settings.slint:1380-1392、concat/ui/primitives/modal.slint:768）",
          "修法：設定頁新增 Jev 區塊：key（遮罩）、測試連線、顯示 model（如 jev-1.14.0）、本月用量與預算、『允許 AI 透過 Concat 使用 Jev』開關、送出資料範圍說明；i18n 依 TRANSLATING.md",
          "依賴：C1"],
         ["concat/ui/dialogs/settings.slint:1380-1392"], "~400–600 行 [J1 估]",
         SPEC.format(n="jev-settings", o="jev-settings", r="jev-client")),
    "輸入/清除 key、測試連線成功/失敗訊息；關閉開關時 MCP 工具回報 disabled；verify-concat 新增『回傳不含 key』斷言")

add("C3", "feature", 2, "jev-mcp-tools：AI 經 Concat 使用 Jev（jev_status + 高階工具；通用 jev_ask 需進階開關）", ["jev", "mcp", "spectra-change-required", "wave:2", "change:jev-mcp-tools"], "G7", ["C1"],
    body(["使用者要求 AI 使用 Concat 內的 key → key 不可經 MCP 回傳",
          "結構保證：視窗模式 MCP 只是轉接器，Api 在視窗行程（concat-mcp/src/backend.rs:128-221）→ key 不離開視窗行程；headless Api 在 agent 行程 → 只認 CONCAT_JEV_API_KEY",
          "風險：Api 單執行緒（concat-server/src/hub.rs:6-9）→ 同步 Jev 呼叫會卡住；先短逾時，必要時改 job 模式",
          "修法：jev_status（是否啟用、模型、用量；不含 key）；高階工具由各機會 change 提供（如 effects_find）；jev_ask（任意 state）= 資料外送通道 → 獨立開關、稽核紀錄、預算上限",
          "依賴：C1；與 C2 可平行"],
         ["concat-mcp/src/backend.rs:128-221", "concat-server/src/hub.rs:6-9"], "~600–900 行 [J1 估]",
         SPEC.format(n="jev-mcp-tools", o="jev-mcp-tools", r="jev-client")),
    "jev_status 回傳不含 key；未啟用時工具回 disabled；jev_ask 關閉時拒絕；稽核紀錄寫入本機；Api 不因 Jev 逾時卡死其他請求")

add("O1", "spike", 2, "Jev 機會 #1：資源庫語意搜尋（中文查詢 → 英文效果目錄）與 MCP effects_find", ["jev", "spike", "asset-search"], "G7", [],
    body(["症狀：效果搜尋是英文子字串比對（concat/src/studio.rs:1271），效果名稱無中文 → 中文查不到；AI 也只能 effects_list 全列後自行推理",
          "Jev 設計：每個候選效果一題 Noul『這個效果符合查詢嗎』或 Choice over 候選 + no_match；候選由程式碼先篩（BM25/類別），Jev 只做語意排序（rerank cookbook 模式）",
          "spike：抽 30 個中文查詢 × 102 張效果卡（concat/cards），人工標正解，量 top-1/top-5；成功門檻 top-5 ≥ 80%",
          "風險：中文查詢 vs 英文目錄的表現未測（J2 核心風險）",
          "成功 → 開 change asset-search（owns asset-search；references jev-client, jev-mcp-tools）"],
         ["concat/src/studio.rs:1271", f"{AUD}/J2-jev-opportunities.md 前 5 名 #1"], "spike：腳本 + 標註；無產品碼", SPIKE),
    "notes 記錄 top-1/top-5、成本、延遲與是否開 change")

add("O2", "spike", 2, "Jev 機會 #2：長片逐窗分類（閒置/等待/示範/講解）供智慧變速", ["jev", "spike", "smart-speed"], "G7", [],
    body(["背景：本次剪輯曾以 VAD + 推理決定加速段，後改全片原速（交給 YouTube）——功能對其他使用者仍有價值",
          "Jev 設計：程式碼先算數值特徵並轉成命名桶（靜音比例、畫面變化量、游標活動）→ Jev Noul『這段在等待/無實質內容』；數值不交給 Jev（jaggedness）",
          "spike：on-and-above 抽 60 個 10 秒窗，人工標，量 F1；成功門檻 F1 ≥ 0.8",
          "成功 → 開 change smart-speed（references clip-timing 的 ripple、jev-client）"],
         [f"{AUD}/J2-jev-opportunities.md #2", "scratchpad/vad.json, gaps.tsv（本次剪輯資料）"], "spike", SPIKE),
    "notes 記錄 F1、門檻、成本")

add("O3", "spike", 2, "Jev 機會 #3：打碼偵測第二意見 B3（補 Finder/投影片證據；校準鍵序效應）", ["jev", "spike", "redaction", "privacy"], "G7", [],
    body(["已做：40 幀 Jev-B 36/40 vs 規則 33/40（Codex），聯集召回 11/12；全片（5,115 幀）Jev 無新增真陽性、只增誤判",
          "根因：隱私過濾把 Finder 檔案列表與聊天列表變成相同版面（[文字]+[時間]），投影片標題也被遮掉 → 證據不足，不是推理不足",
          "新發現：state 鍵序（policy 在前/後）系統性偏移機率 0.2–0.4 → 門檻需依版型校準",
          "B3：白名單加 Finder 介面字與投影片章節格式；加本機『前景 app』結構化欄位；重跑 40 幀 + 全片差異幀；成功門檻：全片 Jev-only 誤判 ≤ 5 段且 40 幀不退步",
          "成功 → 併入 ocr-redaction（concat-egy.6.5）為選用步驟（references jev-client），不另立 capability"],
         [JEV], "spike", SPIKE),
    "notes 記錄 B3 結果與是否併入 6.5", related=["concat-egy.6.5"])

add("O4", "spike", 3, "Jev 機會 #4：字幕 ASR 誤辨旗標（Whisper Segment 無信心值）", ["jev", "spike", "captions"], "G7", [],
    body(["症狀：自動字幕錯字需人工逐句看；whisper-rs Segment 沒有信心值",
          "Jev 設計：每句 Noul『這句在上下文中很可能是誤辨』，state 含前後句與專有名詞表（facts 與敘述分離）",
          "限制：轉錄在 API/MCP 不存在 → 需先有 transcription API（目前無 bd id）或由 agent 提供文字",
          "spike：EP1 字幕抽 100 句人工標錯字，量 precision@旗標"],
         [f"{AUD}/J2-jev-opportunities.md #4"], "spike", SPIKE),
    "notes 記錄 precision/recall 與是否需要 transcription API task", related=["concat-egy.3.5"])

add("O5", "spike", 3, "Jev 機會 #5：章節切點確認 + 標題候選挑選（標題生成不歸 Jev）", ["jev", "spike", "chapters"], "G7", [],
    body(["背景：本次章節由 LLM 讀逐字稿決定",
          "Jev 設計：候選切點（句界）Noul『此處開始新主題』；給大綱時 Choice（屬於哪一章，含 no_match）；標題候選由 LLM/人產生，Jev 只挑",
          "依賴：markers 資料模型（concat-egy.5.2）才有落點；spike 可先在外部做",
          "spike：用 3 集既有章節當正解，量切點 F1（±10 s）"],
         [f"{AUD}/J2-jev-opportunities.md #5"], "spike", SPIKE),
    "notes 記錄切點 F1 與是否開 change", related=["concat-egy.5.2"])

ids = {}


def bd(*a):
    r = subprocess.run(["bd", *a], cwd=REPO, capture_output=True, text=True)
    if r.returncode:
        sys.exit(f"FAILED bd {' '.join(a[:4])}\n{r.stderr}")
    return r.stdout.strip()


for it in I:
    parent = ids.get(it["parent"], it["parent"])
    ids[it["k"]] = bd("create", it["title"], "-t", it["typ"], "-p", str(it["pr"]), "-d", it["desc"], "--acceptance", it["acc"],
                      "-l", ",".join(it["labels"]), "--parent", parent, "--silent").splitlines()[-1]
    print(it["k"], ids[it["k"]], it["title"][:50])
for it in I:
    for d in it["deps"]:
        bd("dep", "add", ids[it["k"]], ids[d])
    for r in it["related"]:
        bd("dep", "add", ids[it["k"]], r, "-t", "related")
# OCR redaction optionally consumes the Jev client
bd("dep", "add", "concat-egy.6.5", ids["C1"], "-t", "related")
with open(f"{AUD}/bd-ids-g7.json", "w") as f:
    json.dump(ids, f, indent=1)
