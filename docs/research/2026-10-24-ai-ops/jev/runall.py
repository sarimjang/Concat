"""Full-video Jev pass (variant B: legend + policy). Resumable; only privacy-filtered layout is sent."""
import concurrent.futures as cf
import contextlib
import io
import json
import os
import sys
import time
import urllib.error
import urllib.request

S = "/private/tmp/claude-501/-Users-slc-javi-My-Projects-app-develop-repo-study-Concat/2f7ef1a7-8cb4-4570-991d-e31207bdd46a/scratchpad"
sys.path.insert(0, S)
sys.path.insert(0, S + "/jev")
with contextlib.redirect_stdout(io.StringIO()):
    from build import layout, rows
# reuse the exact legend/policy/questions of the 40-frame run without re-running it
_ns = {}
with open(f"{S}/jev/run.py") as _f:
    _src = _f.read()
exec(_src[_src.index("LEGEND = "):_src.index("\ndef ask")], _ns)
LEGEND, POLICY, Q = _ns["LEGEND"], _ns["POLICY"], _ns["Q"]

OUT = f"{S}/jev/full.jsonl"
done = set()
if os.path.exists(OUT):
    with open(OUT) as f:
        done = {json.loads(line)["t"] for line in f}


def ask(state):
    body = json.dumps({"model": "jev-latest", "state": state, "questions": Q}).encode()
    for attempt in range(6):
        req = urllib.request.Request("https://api.typesafe.ai/v1/systemone", data=body, method="POST", headers={
            "Authorization": "Bearer " + os.environ["TYPESAFE_API_KEY"], "Content-Type": "application/json"})
        try:
            with urllib.request.urlopen(req, timeout=60) as r:
                return json.loads(r.read())
        except urllib.error.HTTPError as e:
            if e.code in (429, 500, 502, 503, 504):
                time.sleep(float(e.headers.get("retry-after") or 2 ** attempt))
                continue
            raise
        except (urllib.error.URLError, TimeoutError):
            time.sleep(2 ** attempt)
    raise RuntimeError("gave up")


def job(t):
    r = ask({"legend": LEGEND, "policy": POLICY, "screen_layout": layout(rows[t])})
    a = r["answers"]
    return {"t": t, "model": r.get("model"), "tok": (r.get("usage") or {}).get("input_tokens"),
            **{k: round(a[k]["noul"], 3) for k in Q}}


todo = [t for t in sorted(rows) if t not in done]
print("todo", len(todo), flush=True)
t0 = time.time()
with open(OUT, "a") as f, cf.ThreadPoolExecutor(8) as ex:
    for n, rec in enumerate(ex.map(job, todo), 1):
        f.write(json.dumps(rec) + "\n")
        if n % 250 == 0:
            f.flush()
            print(n, f"{time.time() - t0:.0f}s", flush=True)
print("DONE", len(todo), f"{time.time() - t0:.0f}s", flush=True)
