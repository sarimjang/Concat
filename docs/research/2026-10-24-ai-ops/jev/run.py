"""Jev vs keyword rule on 40 hand-labelled frames. Only privacy-filtered layout leaves the machine."""
import concurrent.futures as cf
import json
import os
import sys
import urllib.request

S = "/private/tmp/claude-501/-Users-slc-javi-My-Projects-app-develop-repo-study-Concat/2f7ef1a7-8cb4-4570-991d-e31207bdd46a/scratchpad"
sys.path.insert(0, S)
sys.path.insert(0, S + "/jev")
from build import layout, rows  # noqa: E402  privacy filter + OCR rows
from detect import codex_box, line_box  # noqa: E402

TS = json.load(open(f"{S}/jev/sample_t.json"))
LINE = {10, 11, 12, 13, 14, 16, 23, 24, 28, 29}
CODEX = {19, 20, 21, 22, 25, 26, 27, 31, 32, 33, 34, 35}
HARD = {3, 4, 5, 6, 7, 8, 9}  # slide screenshots of Codex/Claude UI, Meet chat panel

LEGEND = ("screen_layout lists the on-screen text of one 1920x1080 screen-recording frame, top to bottom. "
          "Each row is 'y<percent from top>: token(x<percent from left>,<text size 小/中/大>)'. "
          "App interface words are shown verbatim. All other text was replaced on purpose for privacy: "
          "[文字]=some text, [時間]=a time of day, [頁碼]=a page counter like 46/187, [數字]=a number.")
POLICY = ("Policy: a screenshot of an app that is pictured inside a presentation slide does not count as that app "
          "being open. Only a live app window that the presenter is actually using counts.")

Q = {
    "line_chat_visible": {
        "type": "noul",
        "instructions": "Is a live LINE desktop messenger window open on screen, showing its chat list or a conversation?",
    },
    "codex_project_list_visible": {
        "type": "noul",
        "instructions": "Is the live Codex desktop app open on screen with its left sidebar listing the user's own "
                        "projects or conversation threads?",
    },
    "slide_is_main_content": {
        "type": "noul",
        "instructions": "Is the main content of the screen a presentation slide rather than an app window?",
    },
}


def ask(state):
    body = json.dumps({"model": "jev-latest", "state": state, "questions": Q}).encode()
    req = urllib.request.Request("https://api.typesafe.ai/v1/systemone", data=body, method="POST", headers={
        "Authorization": "Bearer " + os.environ["TYPESAFE_API_KEY"], "Content-Type": "application/json"})
    with urllib.request.urlopen(req, timeout=60) as r:
        return json.loads(r.read())


def job(args):
    i, t, variant = args
    state = {"legend": LEGEND, "screen_layout": layout(rows[t])}
    if variant == "B":
        state["policy"] = POLICY
    return i, variant, ask(state)


res = {}
jobs = [(i, t, v) for i, t in enumerate(TS) for v in ("A", "B")]
with cf.ThreadPoolExecutor(6) as ex:
    for i, v, r in ex.map(job, jobs):
        res[(i, v)] = r

out, model, tokens = [], None, 0
for i, t in enumerate(TS):
    rec = {"i": i, "t": t, "truth_line": i in LINE, "truth_codex": i in CODEX, "hard": i in HARD,
           "rule_line": line_box(rows[t]) is not None, "rule_codex": codex_box(rows[t]) is not None}
    for v in ("A", "B"):
        r = res[(i, v)]
        model = r.get("model", model)
        tokens += (r.get("usage") or {}).get("input_tokens", 0) or 0
        a = r["answers"]
        rec[v] = {k: round(a[k]["noul"], 3) for k in Q}
    out.append(rec)
json.dump({"model": model, "input_tokens": tokens, "rows": out}, open(f"{S}/jev/results.json", "w"), indent=1)
print("model", model, "input_tokens", tokens)
