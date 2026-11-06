"""concat-egy.9.13: asset-search against the real Jev, through headless Concat's MCP.

    python3 driver.py catalogue          # effects_list per tab, no key; writes catalogue.json
    python3 driver.py check              # labels.json against catalogue.json; who reaches Jev
    python3 driver.py run --pass 1       # one fresh engine, every query once; needs CONCAT_JEV_API_KEY
    python3 driver.py invalid            # one search with a key TypeSafe must refuse
    python3 driver.py score              # passes + labels -> results.json, prints the tables

Every run starts its own `concat --mcp headless` under the scratch HOME below,
so the usage ledger, the search cache and any secrets stay there. The key is
never read by this script: `run` passes the parent's environment on to the
engine, the other commands strip CONCAT_JEV_API_KEY first. What leaves the
machine is what Concat itself sends: the query, the tab, and the public names
and descriptions of that tab's effects.
"""

import argparse
import json
import os
import queue
import subprocess
import sys
import threading
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
BIN = REPO / "src/target/quick/concat"
SCRATCH = Path(
    "/private/tmp/claude-501/-Users-slc-javi-My-Projects-app-develop-repo-study-Concat/"
    "ac3a6ced-2884-4db3-830a-c1fe55d58399/scratchpad"
)
HOME = SCRATCH / "jev-home"
RAW = SCRATCH / "jev-raw"
KINDS = ("filter", "effect", "audio", "transition")
FEW_MATCHES = 3  # concat-host/src/jev/search.rs FEW_MATCHES
MAX_CALLS = 150
MAX_USD = 2.0
THRESHOLDS = [(0.2, 0.5), (0.1, 0.5), (0.2, 0.7), (0.3, 0.8), (0.1, 0.9)]


class Engine:
    def __init__(self, env, log):
        work = SCRATCH / "jev-work"
        for d in (HOME, work, RAW):
            d.mkdir(parents=True, exist_ok=True)
        env = dict(env)
        env.update(
            HOME=str(HOME),
            XDG_CONFIG_HOME=str(HOME / ".config"),
            XDG_DATA_HOME=str(HOME / ".local/share"),
            CONCAT_MCP_ROOTS=str(work),
        )
        for k in ("CONCAT_API_ADDRESS", "CONCAT_API_TOKEN", "CONCAT_MCP_MODE"):
            env.pop(k, None)
        self.log = open(log, "ab")
        self.proc = subprocess.Popen(
            ["nice", "-n", "19", str(BIN), "--mcp", "headless"],
            env=env,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=self.log,
            cwd=str(work),
        )
        self.lines = queue.Queue()
        self.next_id = 1
        threading.Thread(target=self._pump, daemon=True).start()
        self.ask(
            "initialize",
            {
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": {"name": "jev-real-eval", "version": "1"},
            },
        )
        self.send({"jsonrpc": "2.0", "method": "notifications/initialized"})

    def _pump(self):
        for raw in self.proc.stdout:
            self.lines.put(raw)
        self.lines.put(None)

    def send(self, message):
        self.proc.stdin.write((json.dumps(message) + "\n").encode())
        self.proc.stdin.flush()

    def ask(self, method, params, timeout=60):
        rid = self.next_id
        self.next_id += 1
        self.send({"jsonrpc": "2.0", "id": rid, "method": method, "params": params})
        deadline = time.time() + timeout
        while True:
            raw = self.lines.get(timeout=max(0.1, deadline - time.time()))
            if raw is None:
                sys.exit(f"{method}: the engine exited ({self.proc.poll()})")
            message = json.loads(raw)
            if message.get("id") == rid:
                return message

    def tool(self, name, arguments):
        started = time.perf_counter()
        reply = self.ask("tools/call", {"name": name, "arguments": arguments})
        seconds = time.perf_counter() - started
        result = reply.get("result") or {
            "isError": True,
            "protocolError": reply.get("error"),
        }
        return result, seconds

    def close(self):
        self.proc.stdin.close()
        code = self.proc.wait(timeout=30)
        self.log.close()
        return code


def keyless():
    return {k: v for k, v in os.environ.items() if k != "CONCAT_JEV_API_KEY"}


def load(name):
    return json.loads((HERE / name).read_text())


def substring(query, item):
    q = query.strip().lower()
    return q in item["name"].lower() or q in item["description"].lower()


def cmd_catalogue(_):
    engine = Engine(keyless(), RAW / "catalogue-engine.log")
    out = {}
    for kind in KINDS:
        result, _ = engine.tool("effects_list", {"kind": kind})
        packages = json.loads(result["content"][0]["text"])
        out[kind] = [
            {
                "id": p["id"].removeprefix("concat."),
                "name": p["name"],
                "category": p.get("category", ""),
                "description": p.get("description", ""),
            }
            for p in packages
            if p["id"] != "concat.adjust" and not (kind == "filter" and p.get("lut"))
        ]
    print("engine exit", engine.close())
    (HERE / "catalogue.json").write_text(
        json.dumps(out, ensure_ascii=False, indent=1) + "\n"
    )
    print({k: len(v) for k, v in out.items()})


def expectations():
    queries = load("queries.json")["queries"]
    labels = load("labels.json")["labels"]
    catalogue = load("catalogue.json")
    rows = []
    for q in queries:
        label = labels[q["id"]]
        tab = catalogue[label["kind"]]
        ids = {item["id"] for item in tab}
        bad = [g for g in label["gold"] if g not in ids]
        matches = [item["id"] for item in tab if substring(q["text"], item)]
        asked = (not q["text"].strip().isascii()) or len(matches) < FEW_MATCHES
        rows.append({**q, **label, "bad": bad, "substring": matches, "asksJev": asked})
    return rows


def cmd_check(_):
    rows = expectations()
    problems = [r for r in rows if r["bad"]]
    for r in rows:
        print(
            f"{r['id']:4} {r['class']:8} {r['kind']:10} jev={'y' if r['asksJev'] else 'n'} "
            f"sub={len(r['substring']):2} gold={','.join(r['gold']) or '-'}  {r['text']}"
        )
    negatives = sum(1 for r in rows if not r["gold"] and not r.get("exclude"))
    print(
        f"{len(rows)} queries, {negatives} negatives, {sum(r['asksJev'] for r in rows)} reach Jev"
    )
    if problems:
        sys.exit(
            f"gold ids missing from their tab: {[(r['id'], r['bad']) for r in problems]}"
        )


def status(engine):
    result, _ = engine.tool("jev_status", {})
    return result.get("structuredContent", result)


def search(engine, kind, text):
    result, seconds = engine.tool("effects_list", {"kind": kind, "query": text})
    data = result.get("structuredContent")
    if data is None:
        data = json.loads(result["content"][0]["text"])
    return {
        "isError": bool(result.get("isError")),
        "seconds": round(seconds, 4),
        "jev": data.get("jev"),
        "packages": [p["id"].removeprefix("concat.") for p in data.get("packages", [])],
    }


def spent_calls():
    total = 0
    for path in RAW.glob("pass-*.json"):
        total += sum(1 for r in json.loads(path.read_text())["searches"] if sent(r))
    return total


def sent(record):
    jev = record.get("jev") or {}
    return jev.get("state") == "ranked" or jev.get("reason") in (
        "timeout",
        "offline",
        "malformed",
    )


def cmd_run(args):
    rows = expectations()
    already = spent_calls()
    planned = sum(r["asksJev"] for r in rows)
    if already + planned > MAX_CALLS:
        sys.exit(f"{already} calls made, {planned} more would pass {MAX_CALLS}")
    path = RAW / f"pass-{args.pass_}.json"
    engine = Engine(os.environ, RAW / f"pass-{args.pass_}-engine.log")
    out = {"pass": args.pass_, "statusBefore": status(engine), "searches": []}
    if out["statusBefore"].get("state") != "enabled":
        engine.close()
        sys.exit(f"Jev is not enabled: {out['statusBefore'].get('reason')}")
    try:
        for r in rows:
            record = {"id": r["id"], "kind": r["kind"], "query": r["text"]}
            record.update(search(engine, r["kind"], r["text"]))
            out["searches"].append(record)
            path.write_text(json.dumps(out, ensure_ascii=False, indent=1) + "\n")
            print(
                f"{r['id']} {record['seconds']:.3f}s {json.dumps(record['jev'], ensure_ascii=False)}"
            )
            if (status(engine).get("usage") or {}).get("usd", 0) > MAX_USD:
                print(f"usage passed US${MAX_USD}; stopping")
                break
        out["statusAfter"] = status(engine)
    finally:
        out["engineExit"] = engine.close()
        path.write_text(json.dumps(out, ensure_ascii=False, indent=1) + "\n")
    print(
        "usage after:",
        json.dumps(out.get("statusAfter", {}).get("usage")),
        "exit",
        out["engineExit"],
    )


def cmd_invalid(args):
    env = keyless()
    env["CONCAT_JEV_API_KEY"] = "invalid"
    engine = Engine(env, RAW / "invalid-engine.log")
    before = status(engine)
    found = search(engine, args.kind, args.query)
    after = status(engine)
    code = engine.close()
    log = (RAW / "invalid-engine.log").read_text(errors="replace").splitlines()
    out = {
        "statusBefore": before,
        "search": found,
        "statusAfter": after,
        "engineExit": code,
        "engineLogJev": [
            line for line in log if "jev" in line.lower() or "typesafe" in line.lower()
        ],
    }
    (RAW / f"invalid-{args.kind}.json").write_text(
        json.dumps(out, ensure_ascii=False, indent=1) + "\n"
    )
    print(json.dumps(out, ensure_ascii=False, indent=1))


def rule(agrees, ascii_):
    if agrees and ascii_:
        return "yes"
    if not ascii_:
        return "unsure"
    return "no"


def band(p, verdict, reject_at_most, auto_at_least):
    if verdict == "yes" and p >= auto_at_least:
        return "auto"
    if verdict == "no" and p <= reject_at_most:
        return "reject"
    return "review"


def pct(n, d):
    return f"{n}/{d} ({100 * n / d:.0f}%)" if d else "0/0"


def quantile(values, q):
    values = sorted(values)
    if not values:
        return None
    k = (len(values) - 1) * q
    lo, hi = int(k), min(int(k) + 1, len(values) - 1)
    return values[lo] + (values[hi] - values[lo]) * (k - lo)


def cmd_score(_):
    rows = {r["id"]: r for r in expectations()}
    catalogue = load("catalogue.json")
    passes = sorted(RAW.glob("pass-*.json"))
    runs = [json.loads(p.read_text()) for p in passes]
    per_query = []
    for r in rows.values():
        tab = {item["id"]: item for item in catalogue[r["kind"]]}
        answers = []
        for run in runs:
            rec = next((s for s in run["searches"] if s["id"] == r["id"]), None)
            if rec is None:
                continue
            jev = rec["jev"] or {}
            ranked = jev.get("state") == "ranked"
            judgement = jev.get("judgement") or {}
            subs = set(r["substring"])
            decision = (
                judgement.get("decision", "").removeprefix("concat.")
                if ranked
                else None
            )
            shown = rec["packages"][0] if rec["packages"] else "no_match"
            top1 = "no_match" if ranked and decision == "no_match" else shown
            ascii_ = r["text"].strip().isascii()
            if ranked and decision and decision != "no_match":
                verdict = rule(substring(r["text"], tab[decision]), ascii_)
            elif ranked:
                verdict = rule(not subs, ascii_)
            else:
                verdict = None
            answers.append(
                {
                    "pass": run["pass"],
                    "seconds": rec["seconds"],
                    "state": jev.get("state"),
                    "reason": jev.get("reason"),
                    "model": jev.get("model"),
                    "decision": decision,
                    "p": judgement.get("jevConfidence"),
                    "band": judgement.get("jevBand"),
                    "verdict": verdict,
                    "top1": top1,
                    "shownFirst": shown,
                    "first5": rec["packages"][:5],
                    "packages": rec["packages"],
                }
            )
        gold = set(r["gold"])
        for a in answers:
            if gold:
                a["top1Hit"] = a["top1"] in gold
                a["top5Hit"] = bool(gold & set(a["first5"]))
                a["shownFirstHit"] = a["shownFirst"] in gold
            else:
                a["top1Hit"] = a["top1"] == "no_match" or not a["packages"]
                a["top5Hit"] = None
                a["shownFirstHit"] = not a["packages"]
            a["saysNoMatch"] = not a["packages"] or a["top1"] == "no_match"
        per_query.append(
            {
                "id": r["id"],
                "query": r["text"],
                "class": r["class"],
                "kind": r["kind"],
                "gold": r["gold"],
                "substring": r["substring"],
                "asksJev": r["asksJev"],
                "exclude": r.get("exclude", False),
                "answers": answers,
            }
        )

    def group(name, pred):
        items = [q for q in per_query if pred(q) and not q["exclude"]]
        lines = []
        for run in runs:
            ans = [
                (q, next(a for a in q["answers"] if a["pass"] == run["pass"]))
                for q in items
                if any(a["pass"] == run["pass"] for a in q["answers"])
            ]
            pos = [(q, a) for q, a in ans if q["gold"]]
            neg = [(q, a) for q, a in ans if not q["gold"]]
            top1 = sum(a["top1Hit"] for _, a in pos)
            top5 = sum(a["top5Hit"] for _, a in pos)
            said = [(q, a) for q, a in ans if a["saysNoMatch"]]
            tp = sum(1 for q, _ in said if not q["gold"])
            lines.append(
                {
                    "group": name,
                    "pass": run["pass"],
                    "n": len(ans),
                    "positives": len(pos),
                    "negatives": len(neg),
                    "top1": top1,
                    "shownFirst": sum(a["shownFirstHit"] for _, a in pos),
                    "top5": top5,
                    "noMatchSaid": len(said),
                    "noMatchTrue": tp,
                    "noMatchPrecision": tp / len(said) if said else None,
                    "noMatchRecall": tp / len(neg) if neg else None,
                }
            )
        return lines

    groups = [
        ("all", lambda q: True),
        ("zh", lambda q: q["class"] == "zh"),
        ("en", lambda q: q["class"] == "en"),
        ("typo", lambda q: q["class"] == "typo"),
        ("negative", lambda q: q["class"] == "negative"),
        ("ascii", lambda q: q["query"].strip().isascii()),
        ("non-ascii", lambda q: not q["query"].strip().isascii()),
        ("reached Jev", lambda q: q["asksJev"]),
    ]
    tables = [line for name, pred in groups for line in group(name, pred)]

    ranked = [
        (q, a)
        for q in per_query
        if not q["exclude"]
        for a in q["answers"]
        if a["state"] == "ranked"
    ]
    latency = {
        "ranked": [a["seconds"] for _, a in ranked],
        "notAsked": [
            a["seconds"]
            for q in per_query
            for a in q["answers"]
            if a["reason"] == "enough_matches"
        ],
    }
    latency_summary = {
        k: {
            "n": len(v),
            "median": quantile(v, 0.5),
            "p90": quantile(v, 0.9),
            "max": max(v) if v else None,
        }
        for k, v in latency.items()
    }

    threshold_rows = []
    for lo, hi in THRESHOLDS:
        counts = {}
        for _, a in ranked:
            b = band(a["p"], a["verdict"], lo, hi)
            correct = a["top1Hit"]
            key = (b, "right" if correct else "wrong")
            counts[key] = counts.get(key, 0) + 1
        threshold_rows.append(
            {
                "rejectAtMost": lo,
                "autoAtLeast": hi,
                **{f"{b}_{c}": n for (b, c), n in sorted(counts.items())},
            }
        )

    reasons = {}
    for q in per_query:
        for a in q["answers"]:
            key = a["state"] if a["state"] == "ranked" else f"fallback:{a['reason']}"
            reasons[key] = reasons.get(key, 0) + 1

    flips = []
    for q in (q for q in per_query if not q["exclude"]):
        r = [a for a in q["answers"] if a["state"] == "ranked"]
        if len(r) >= 2 and len({a["top1"] for a in r}) > 1:
            flips.append(
                {"id": q["id"], "query": q["query"], "top1": [a["top1"] for a in r]}
            )
    jitter = []
    for q in (q for q in per_query if not q["exclude"]):
        r = [a for a in q["answers"] if a["state"] == "ranked"]
        if len(r) >= 2 and len({a["decision"] for a in r}) == 1:
            jitter.append(abs(r[0]["p"] - r[1]["p"]))

    usage = [
        {
            "pass": run["pass"],
            "before": run["statusBefore"].get("usage"),
            "after": run["statusAfter"].get("usage"),
        }
        for run in runs
    ]
    summary = {
        "tables": tables,
        "latency": latency_summary,
        "thresholds": threshold_rows,
        "states": reasons,
        "top1FlipsAcrossPasses": flips,
        "sameDecisionAbsDeltaP": {
            "n": len(jitter),
            "median": quantile(jitter, 0.5),
            "max": max(jitter) if jitter else None,
        },
        "usage": usage,
    }
    summary["invalidKey"] = [
        json.loads(p.read_text()) for p in sorted(RAW.glob("invalid-*.json"))
    ]
    out = {
        "note": "Generated by driver.py score from jev-raw/pass-*.json and labels.json. "
        "`first5` is the reply's first five packages; `p` is jevConfidence of `decision`.",
        "summary": summary,
        "queries": per_query,
    }
    (HERE / "results.json").write_text(
        json.dumps(out, ensure_ascii=False, indent=1) + "\n"
    )
    for line in tables:
        print(
            f"{line['group']:12} pass{line['pass']} n={line['n']:2} "
            f"top1 {pct(line['top1'], line['positives'])} shown1 {pct(line['shownFirst'], line['positives'])} top5 {pct(line['top5'], line['positives'])} "
            f"no_match said={line['noMatchSaid']} true={line['noMatchTrue']} of neg={line['negatives']}"
        )
    print(
        json.dumps(
            {k: v for k, v in summary.items() if k not in ("tables", "invalidKey")},
            ensure_ascii=False,
            indent=1,
        )
    )


def main():
    parser = argparse.ArgumentParser()
    sub = parser.add_subparsers(dest="cmd", required=True)
    sub.add_parser("catalogue")
    sub.add_parser("check")
    run = sub.add_parser("run")
    run.add_argument("--pass", dest="pass_", type=int, required=True)
    invalid = sub.add_parser("invalid")
    invalid.add_argument("--kind", default="effect")
    invalid.add_argument("--query", default="打馬賽克")
    sub.add_parser("score")
    args = parser.parse_args()
    {
        "catalogue": cmd_catalogue,
        "check": cmd_check,
        "run": cmd_run,
        "invalid": cmd_invalid,
        "score": cmd_score,
    }[args.cmd](args)


if __name__ == "__main__":
    main()
