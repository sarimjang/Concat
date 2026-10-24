"""Build the 40-frame Jev experiment set: labels, keyword-rule baseline, privacy-filtered layout."""
import json
import re
import sys

S = "/private/tmp/claude-501/-Users-slc-javi-My-Projects-app-develop-repo-study-Concat/2f7ef1a7-8cb4-4570-991d-e31207bdd46a/scratchpad"
sys.path.insert(0, S)
from detect import codex_box, line_box  # noqa: E402  (module-level code only reads box.jsonl)

rows = {}
for line in open(f"{S}/box.jsonl"):
    r = json.loads(line)
    rows[r["t"]] = r["b"]
spans = json.load(open(f"{S}/spans.json"))
exclude = json.load(open(f"{S}/exclude.json"))


def inside(t, kind, margin=4):
    return any(s["kind"] == kind and s["s0"] + margin <= t <= s1 - margin
               for s in spans for s1 in [s["s1"]])


def near_edge(t):
    return any(abs(t - s["s0"]) < 6 or abs(t - s["s1"]) < 6 for s in spans)


ts = sorted(rows)
rule = {t: (line_box(rows[t]) is not None, codex_box(rows[t]) is not None) for t in ts}


def pick(cands, n):
    if len(cands) <= n:
        return cands
    step = len(cands) / n
    return [cands[int(i * step)] for i in range(n)]


line_pos = [t for t in ts if inside(t, "line")]
codex_pos = [t for t in ts if inside(t, "codex")]
# hard negatives: rule fired but final (human-verified) spans say no
fp = [t for t in ts if (rule[t][0] or rule[t][1]) and not inside(t, "line", 0) and not inside(t, "codex", 0)]
excl = [t for t in ts if any(a <= t <= b for _, a, b in exclude)]
neg = [t for t in ts if not near_edge(t) and not inside(t, "line", 0) and not inside(t, "codex", 0)
       and not (rule[t][0] or rule[t][1])]

sample = []
for t in pick(line_pos, 10):
    sample.append((t, "line"))
for t in pick(codex_pos, 10):
    sample.append((t, "codex"))
hard = sorted(set(excl) | set(fp))
for t in pick(hard, 8):
    sample.append((t, "hard_neg"))
for t in pick(neg, 12):
    sample.append((t, "neg"))

# ---- privacy filter: UI chrome verbatim, everything else reduced to a category ----
UI = [
    # LINE
    r"搜尋(聊|聯|聆|授)?天(和訊息)?", r"授尋聊天和訊息", r"K[ce][eo]p\s*筆記?", r"傳送至", r"^已讀", r"^LINE$", r"好友", r"常見問題",
    r"儲存", r"另存新檔", r"分享", r"顯示更多", r"聊天", r"主頁",
    # Codex desktop
    r"^Codex", r"新對話", r"Pull Reques", r"已排程", r"外掛程式", r"更多", r"已釘選", r"專案", r"語音", r"代我核准",
    r"沒有對話", r"選擇專", r"想讓我們打造什麼", r"啟用快速", r"現已啟用", r"用量", r"正在思考",
    # macOS / Chrome / Meet / slide viewer
    r"^Chrome", r"^ChatGPT", r"檔案", r"編輯", r"顯示方式", r"檢視", r"瀏覽記錄", r"書籤", r"設定檔", r"視窗", r"說明",
    r"問問 Gemini", r"停止分享", r"這個分頁正與", r"正在分享", r"SOURCE PAGE", r"EMBA AGENTIC", r"新分頁",
]
UI_RE = [re.compile(p) for p in UI]
TIME_RE = re.compile(r"(上午|下午)\s*\d|^\d{1,2}[:：]\d{2}$")
PAGE_RE = re.compile(r"^\d{2,3}/\d{2,3}$")
NUM_RE = re.compile(r"^[\s\d()（）.,:/-]+$")


def token(text):
    t = text.strip()
    for rx in UI_RE:
        m = rx.search(t)
        if m:
            return m.group(0)
    if TIME_RE.search(t):
        return "[時間]"
    if PAGE_RE.match(t):
        return "[頁碼]"
    if NUM_RE.match(t):
        return "[數字]"
    return "[文字]"


def layout(bs, w=1920, h=1080):
    """Rows of tokens top-to-bottom; x/y as percent of the frame; text height as size class."""
    rows_out = []
    for grp in _groups(sorted(bs, key=lambda b: (b[3], b[2]))):
        y = sum((b[3] + b[5]) / 2 for b in grp) / len(grp)
        toks = []
        for b in sorted(grp, key=lambda b: b[2]):
            th = b[5] - b[3]
            size = "小" if th < 16 else ("中" if th < 28 else "大")
            toks.append(f"{token(b[0])}(x{round(b[2] / w * 100)}%,{size})")
        rows_out.append(f"y{round(y / h * 100)}%: " + "  ".join(toks))
    return rows_out


def _groups(items):
    gs, cur, cy = [], [], None
    for b in items:
        y = (b[3] + b[5]) / 2
        if cy is not None and abs(y - cy) > 9:
            gs.append(cur)
            cur = []
        cy = y if not cur else cy
        cur.append(b)
    if cur:
        gs.append(cur)
    return gs


data = []
for t, label in sample:
    data.append({
        "t": t, "label": label,
        "truth_line": label == "line" or (label == "hard_neg" and False),
        "truth_codex": label == "codex",
        "rule_line": rule[t][0], "rule_codex": rule[t][1],
        "layout": layout(rows[t]),
    })
json.dump(data, open(f"{S}/jev/dataset.json", "w"), ensure_ascii=False, indent=1)
print(len(data), {k: sum(1 for d in data if d["label"] == k) for k in ("line", "codex", "hard_neg", "neg")})
print("hard_neg t:", [d["t"] for d in data if d["label"] == "hard_neg"])
