# Find LINE windows and Codex project lists per frame, then group into spans -> mosaics.json
import json, re, sys
S = sys.path[0]
rows = {}
for l in open(f"{S}/box.jsonl"):
    r = json.loads(l); rows[r["t"]] = r["b"]
STEP = 2.0
def has(b, pat): return re.search(pat, b[0])
def line_box(bs):
    srch = [b for b in bs if has(b, r"搜尋(聊|聯|聆)?天|搜尋聊天和|天和訊息")]
    keep = [b for b in bs if has(b, r"K[ce][eo]p\s*筆|傳送至K")]
    read = [b for b in bs if has(b, r"^已(讀|I|l)\s*\d")]
    menu = [b for b in bs if b[0].strip() == "LINE" and b[3] < 90]
    score = len(srch) * 2 + (1 if keep else 0) + (1 if read else 0) + (1 if menu else 0)
    if score < 2: return None
    if srch:
        s = srch[0]; x0, y0 = s[2] - 30, s[3] - 85
    else:
        anchor = (keep or read)[0]; x0, y0 = anchor[2] - 450, 85
    x1, y1 = x0 + 1010, y0 + 880
    for b in keep + read: x1 = max(x1, b[4] + 40)
    return [max(0, x0 - 10), max(0, y0 - 10), min(1920, x1 + 10), min(1080, y1 + 10)]
def codex_box(bs):
    pin = [b for b in bs if has(b, r"^已釘選")]
    foot = [b for b in bs if has(b, r"Javier\s*Chang")]
    voice = [b for b in bs if has(b, r"語音")]
    nav = [b for b in bs if has(b, r"Pull Request|外掛程式|新對話|已排程")]
    foot = [f for f in foot if any(abs(v[3] - f[3]) < 15 and 0 < v[2] - f[4] < 200 for v in voice)]
    if not (pin or foot or len(nav) >= 2): return None
    if pin: colx = pin[0][2]
    elif nav: colx = min(b[2] for b in nav)
    else: colx = foot[0][2] - 15
    top = pin[0][3] - 8 if pin else (max(b[5] for b in nav) + 30 if nav else None)
    bot = foot[0][3] - 4 if foot else None
    col = [b for b in bs if abs(b[2] - colx) <= 14 and (top is None or b[3] >= top) and (bot is None or b[5] <= bot + 2)
           and not has(b, r"Codex|新對話|Pull Request|已排程|外掛程式|更多")]
    if not col and top is None: return None
    ys = [b[3] for b in col] + ([top] if top else []); ye = [b[5] for b in col] + ([bot] if bot else [])
    y0 = min(ys); y1 = bot if bot else (max(ye) if ye else y0 + 450)
    x1 = max([b[4] for b in col] + [colx + 235])
    if y1 - y0 < 25: return None
    return [colx - 14, y0 - 4, min(1920, x1 + 12), y1 + 2]
dets = {"line": [], "codex": []}
for t in sorted(rows):
    bs = rows[t]
    for k, f in (("line", line_box), ("codex", codex_box)):
        b = f(bs)
        if b: dets[k].append((t, b))
def iou(a, b):
    ix = max(0, min(a[2], b[2]) - max(a[0], b[0])); iy = max(0, min(a[3], b[3]) - max(a[1], b[1]))
    i = ix * iy; u = (a[2]-a[0])*(a[3]-a[1]) + (b[2]-b[0])*(b[3]-b[1]) - i
    return i / u if u else 0
spans = []
for k, L in dets.items():
    groups = []
    for t, b in L:
        g = groups[-1] if groups else None
        if g and t - g["t1"] <= 3 * STEP + 0.1 and iou(g["box"], b) > 0.6:
            g["t1"] = t; g["box"] = [min(g["box"][0], b[0]), min(g["box"][1], b[1]), max(g["box"][2], b[2]), max(g["box"][3], b[3])]; g["n"] += 1
        else: groups.append({"kind": k, "t0": t, "t1": t, "box": list(b), "n": 1})
    for g in groups:
        spans.append({"kind": k, "s0": g["t0"] - STEP, "s1": g["t1"] + STEP, "box": g["box"], "n": g["n"]})
# same-kind neighbours: split the overlap at the midpoint
spans.sort(key=lambda s: (s["kind"], s["s0"]))
for a, b in zip(spans, spans[1:]):
    if a["kind"] == b["kind"] and a["s1"] > b["s0"]:
        m = (a["s1"] + b["s0"]) / 2 if a["s1"] - b["s0"] < 2 * STEP + 0.1 else (a["t1"] if "t1" in a else a["s1"])
        a["s1"] = b["s0"] = m
if __name__ == "__main__":
    for k in dets: print(k, "frames", len(dets[k]), "spans", sum(1 for s in spans if s["kind"] == k))
    for s in spans: print(s["kind"], round(s["s0"]), round(s["s1"]), s["box"], s["n"])
    json.dump(spans, open(f"{S}/spans.json", "w"))
