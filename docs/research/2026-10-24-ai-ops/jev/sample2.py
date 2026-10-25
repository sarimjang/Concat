import json, sys
S = sys.argv[1]; sys.path.insert(0, S)
from detect import codex_box, line_box
rows = {}
for l in open(f"{S}/box.jsonl"):
    r = json.loads(l); rows[r["t"]] = r["b"]
ts = sorted(rows)
excl = json.load(open(f"{S}/exclude.json"))
rl = [t for t in ts if line_box(rows[t])]
rc = [t for t in ts if codex_box(rows[t])]
rx = [t for t in ts if (line_box(rows[t]) or codex_box(rows[t])) and any(a-10 <= t <= b+10 for _, a, b in excl)]
spans = json.load(open(f"{S}/spans.json"))
ins = lambda t: any(s["s0"] <= t <= s["s1"] for s in spans)
miss = [t for t in ts if ins(t) and not (line_box(rows[t]) or codex_box(rows[t]))]   # inside spans, rule silent
none = [t for t in ts if not ins(t) and not (line_box(rows[t]) or codex_box(rows[t]))]
def pick(c, n): return [c[int(i*len(c)/n)] for i in range(n)] if len(c) > n else c
s = sorted(set(pick(rl,10)+pick([t for t in rc if t not in rx],10)+pick(rx,5)+pick(miss,6)+pick(none,9)))
print(len(s), "rl",len(rl),"rc",len(rc),"rx",len(rx),"miss",len(miss))
json.dump(s, open(f"{S}/jev/sample_t.json","w"))
