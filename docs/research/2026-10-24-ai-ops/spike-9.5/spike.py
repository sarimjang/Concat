"""concat-egy.9.5.1: do Chinese searches find effects in Concat's English library through Jev?

    python3 spike.py check
    python3 spike.py dry-run --out DIR
    python3 spike.py run --out DIR [--cap-usd 1.0]
    python3 spike.py score --out DIR

`check` tests labels.json against the library. `dry-run` writes sample requests
to DIR and prints how many requests a run makes and roughly what they cost; it
sends nothing. `run` sends them and keeps every response under DIR/raw. `score`
reads those responses and writes results.json beside this script. DIR must be
outside the repo.

What leaves the machine: the searches in queries.json, and the library's public
ids, names, kinds, categories and descriptions from
src/crates/concat-effects/packages/*/effect.toml. The API key is read from
TYPESAFE_API_KEY when a request is sent; it is never written or printed.

The request follows TypeSafe's skill-suggestion cookbook: one Choice whose
options are the effects, each described by its own text (no lookup into the
state), plus a `no_match` option, and in the same request a Noul asking whether
anything in the library fits. A search is made in one library tab, as in the
app, where each tab searches only its own kind (studio.rs, shelves()); a second
pass searches all 127, as an agent listing every effect would. Each request is
sent twice, with the effects shuffled and then reversed, because Jev leans
toward options listed first (jev-1.13 jaggedness, item 8).
"""

import argparse
import concurrent.futures as cf
import glob
import hashlib
import json
import os
import random
import statistics
import sys
import threading
import time
import tomllib
import urllib.error
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[3]
PACKAGES = REPO / "src/crates/concat-effects/packages"
ENDPOINT = "https://api.typesafe.ai/v1/systemone"
MODEL = "jev-1.14.0"
USD_PER_INPUT_TOKEN = 0.042 / 1_000_000  # models.md: input only, output is free
KINDS = ("filter", "effect", "audio", "transition")  # studio.rs SHELF_KINDS
OFF_SHELF = {"adjust"}  # the colour panel has its own tab (studio.rs ADJUST_ID)
SCOPES = ("shelf", "all")
ORDERS = 2
CONCURRENCY = 6
GATE_TOP5 = 0.80  # concat-egy.9.1: top-5 >= 80% of the Chinese searches

CONTEXT = (
    "Concat is a video editor. Its effects library is written in English. People search "
    "it in their own words, here Traditional Chinese as written in Taiwan. A search "
    "describes the result the person wants, which is often not the effect's name."
)
TABS = {
    "filter": "Filters: colour looks for a whole clip",
    "effect": "Effects: picture effects such as blur, keying and distortion",
    "audio": "Audio: effects for a clip's sound",
    "transition": "Transitions: how one shot changes into the next",
    "all": "Every tab: filters, effects, audio and transitions",
}
NO_MATCH = "no_match"


def library():
    items = []
    for path in sorted(glob.glob(str(PACKAGES / "*/effect.toml"))):
        with open(path, "rb") as handle:
            effect = tomllib.load(handle)["effect"]
        items.append(
            {
                "id": effect["id"].removeprefix("concat."),
                "name": effect.get("name", ""),
                "kind": effect.get("kind", ""),
                "category": effect.get("category", ""),
                "description": effect.get("description", ""),
            }
        )
    return items


def pool(items, scope, kind):
    if scope == "all":
        return list(items)
    return [i for i in items if i["kind"] == kind and i["id"] not in OFF_SHELF]


def searches():
    queries = json.loads((HERE / "queries.json").read_text())["queries"]
    labels = json.loads((HERE / "labels.json").read_text())["labels"]
    out = []
    for query in queries:
        label = labels[query["id"]]
        written = query["class"]
        out.append(
            {
                "id": query["id"],
                "text": query["text"],
                "written_as": written,
                "class": label.get(
                    "class", "negative" if written == "negative" else "positive"
                ),
                "kind": label["kind"],
                "gold": label.get("gold", []),
                "also": label.get("also", []),
            }
        )
    return out


def check():
    items = library()
    by_id = {i["id"]: i for i in items}
    problems = []
    for s in searches():
        shelf = {i["id"] for i in pool(items, "shelf", s["kind"])}
        if s["kind"] not in KINDS:
            problems.append(f"{s['id']}: kind {s['kind']!r}")
        if s["class"] == "positive" and not s["gold"]:
            problems.append(f"{s['id']}: a positive with no gold")
        if s["class"] != "positive" and (s["gold"] or s["also"]):
            problems.append(f"{s['id']}: a {s['class']} with answers")
        for effect in s["gold"]:
            if effect not in shelf:
                problems.append(
                    f"{s['id']}: gold {effect} is not on the {s['kind']} tab"
                )
        for effect in s["also"]:
            if effect not in by_id:
                problems.append(f"{s['id']}: also {effect} is not in the library")
            elif effect in shelf:
                problems.append(f"{s['id']}: also {effect} is on the search's own tab")
    classes = {}
    for s in searches():
        classes[s["class"]] = classes.get(s["class"], 0) + 1
    tabs = {kind: len(pool(items, "shelf", kind)) for kind in KINDS}
    print(f"library: {len(items)} effects; tabs: {tabs}; searches: {classes}")
    for problem in problems:
        print("PROBLEM", problem)
    return not problems


def orders(items, key):
    """A shuffle fixed by `key`, then its reverse."""
    seed = int(hashlib.sha256(key.encode()).hexdigest(), 16) % 2**32
    shuffled = list(items)
    random.Random(seed).shuffle(shuffled)
    return [shuffled, shuffled[::-1]]


def describe(item, scope):
    where = (
        item["category"] if scope == "shelf" else f"{item['kind']}, {item['category']}"
    )
    return f"{item['name']} ({where}): {item['description']}"


def request(search, items, scope):
    criteria = {i["id"]: describe(i, scope) for i in items}
    criteria[NO_MATCH] = "None of these effects gives the result the search asks for."
    return {
        "model": MODEL,
        "state": {
            "context": CONTEXT,
            "library_tab": TABS[scope if scope == "all" else search["kind"]],
            "search": search["text"],
            "catalogue": [describe(i, scope) for i in items],
        },
        "questions": {
            "best": {
                "type": "choice",
                "instructions": "Which effect gives the result that `search` asks for?",
                "criteria": criteria,
            },
            "exists": {
                "type": "noul",
                "instructions": "Does any effect in `catalogue` give the result that `search` asks for?",
                "criteria": {
                    "true": "At least one effect in `catalogue` gives the result `search` asks for.",
                    "false": "No effect in `catalogue` gives the result `search` asks for.",
                },
            },
        },
    }


def plan():
    items = library()
    jobs = []
    for s in searches():
        for scope in SCOPES:
            candidates = pool(items, scope, s["kind"])
            for index, ordered in enumerate(orders(candidates, f"{s['id']}/{scope}")):
                jobs.append(
                    {
                        "name": f"{scope}-{s['id']}-o{index}",
                        "search": s["id"],
                        "scope": scope,
                        "order": index,
                        "body": request(s, ordered, scope),
                    }
                )
    return jobs


def estimated_tokens(body):
    # About 3.5 characters a token for English JSON; the Chinese search runs nearer one a
    # character. Rounded up on purpose: this only bounds the spend before anything is sent.
    return int(len(json.dumps(body, ensure_ascii=False)) / 3.0)


def dry_run(out):
    jobs = plan()
    out.mkdir(parents=True, exist_ok=True)
    for scope in SCOPES:
        sample = next(j for j in jobs if j["scope"] == scope)
        path = out / f"sample-{scope}.json"
        path.write_text(json.dumps(sample["body"], ensure_ascii=False, indent=1))
        print(f"sample {scope} request: {path} ({sample['name']})")
    totals = {}
    for job in jobs:
        count, tokens = totals.get(job["scope"], (0, 0))
        totals[job["scope"]] = (count + 1, tokens + estimated_tokens(job["body"]))
    for scope, (count, tokens) in totals.items():
        print(f"{scope}: {count} requests, about {tokens:,} input tokens")
    total = sum(tokens for _, tokens in totals.values())
    usd = total * USD_PER_INPUT_TOKEN
    print(
        f"total: {len(jobs)} requests, about {total:,} input tokens, about US${usd:.4f}"
    )


def send(body):
    key = os.environ.get("TYPESAFE_API_KEY")
    if not key:
        raise SystemExit("TYPESAFE_API_KEY is not set")
    data = json.dumps(body, ensure_ascii=False).encode()
    headers = {"Authorization": "Bearer " + key, "Content-Type": "application/json"}
    for attempt in range(4):
        started = time.monotonic()
        req = urllib.request.Request(
            ENDPOINT, data=data, method="POST", headers=headers
        )
        try:
            with urllib.request.urlopen(req, timeout=60) as response:
                return json.loads(response.read()), time.monotonic() - started
        except urllib.error.HTTPError as error:
            if error.code in (429, 529) and attempt < 3:
                time.sleep(float(error.headers.get("retry-after") or 2**attempt))
                continue
            detail = error.read().decode(errors="replace")[:500]
            raise RuntimeError(f"HTTP {error.code}: {detail}") from None
    raise RuntimeError("still rate-limited after 4 attempts")


def run(out, cap_usd):
    jobs = plan()
    estimate = sum(estimated_tokens(j["body"]) for j in jobs) * USD_PER_INPUT_TOKEN
    if estimate > cap_usd:
        raise SystemExit(f"estimated US${estimate:.4f} is over the cap of US${cap_usd}")
    raw = out / "raw"
    raw.mkdir(parents=True, exist_ok=True)
    spent = {"tokens": 0}
    lock = threading.Lock()
    stop = threading.Event()

    def one(job):
        if stop.is_set():
            return job["name"], "skipped: cap reached"
        response, seconds = send(job["body"])
        tokens = (response.get("usage") or {}).get("input_tokens") or 0
        with lock:
            spent["tokens"] += tokens
            if spent["tokens"] * USD_PER_INPUT_TOKEN > cap_usd:
                stop.set()
        record = {k: job[k] for k in ("name", "search", "scope", "order")}
        record.update(seconds=round(seconds, 3), response=response)
        (raw / f"{job['name']}.json").write_text(json.dumps(record, ensure_ascii=False))
        return job["name"], "ok"

    # One request alone first, so a malformed body stops the run before the rest go.
    print(*one(jobs[0]))
    with cf.ThreadPoolExecutor(CONCURRENCY) as executor:
        for name, status in executor.map(one, jobs[1:]):
            if status != "ok":
                print(name, status)
    usd = spent["tokens"] * USD_PER_INPUT_TOKEN
    print(f"sent {len(jobs)}; {spent['tokens']:,} input tokens, US${usd:.4f}")


def rank_of(probabilities, gold):
    """The best gold's rank among the effects, counting ties against it; None if no gold."""
    effects = {k: v for k, v in probabilities.items() if k != NO_MATCH}
    ranks = [
        sum(1 for v in effects.values() if v >= effects[g])
        for g in gold
        if g in effects
    ]
    return min(ranks) if ranks else None


def top(probabilities, n):
    effects = sorted(
        ((v, k) for k, v in probabilities.items() if k != NO_MATCH), reverse=True
    )
    return [k for _, k in effects[:n]]


def judge(records, gold):
    per_order = []
    for r in records:
        answers = r["response"]["answers"]
        p = answers["best"]["probabilities"]
        best_effect = max(v for k, v in p.items() if k != NO_MATCH)
        per_order.append(
            {
                "top1": top(p, 1)[0],
                "rank": rank_of(p, gold),
                "no_match": p.get(NO_MATCH, 0.0),
                "no_match_first": p.get(NO_MATCH, 0.0) > best_effect,
                "exists": answers["exists"]["noul"],
                "confidence": answers["best"].get("confidence"),
            }
        )
    mean = {}
    for r in records:
        for k, v in r["response"]["answers"]["best"]["probabilities"].items():
            mean[k] = mean.get(k, 0.0) + v / len(records)
    return {
        "top5": [[k, round(mean[k], 4)] for k in top(mean, 5)],
        "rank": rank_of(mean, gold),
        "orders": per_order,
        "exists": round(statistics.mean(o["exists"] for o in per_order), 4),
        "no_match": round(statistics.mean(o["no_match"] for o in per_order), 4),
        "same_top1": len({o["top1"] for o in per_order}) == 1,
    }


def rate(hits, total):
    return f"{hits}/{total} ({hits / total:.0%})" if total else "0/0"


def within(rank, n):
    return rank is not None and rank <= n


def score(out):
    items = library()
    records, models, tokens, seconds = {}, set(), 0, []
    for path in sorted((out / "raw").glob("*.json")):
        record = json.loads(path.read_text())
        records.setdefault((record["search"], record["scope"]), []).append(record)
        models.add(record["response"].get("model"))
        tokens += (record["response"].get("usage") or {}).get("input_tokens") or 0
        seconds.append(record["seconds"])
    rows = []
    for s in searches():
        row = {
            k: s[k]
            for k in ("id", "text", "class", "written_as", "kind", "gold", "also")
        }
        query = s["text"].strip().lower()
        row["substring"] = [
            i["id"]
            for i in pool(items, "shelf", s["kind"])
            if query in i["name"].lower() or query in i["description"].lower()
        ]
        for scope in SCOPES:
            got = sorted(records.get((s["id"], scope), []), key=lambda r: r["order"])
            gold = s["gold"] + (s["also"] if scope == "all" else [])
            row[scope] = judge(got, gold) if len(got) == ORDERS else None
        rows.append(row)

    summary = {}
    for scope in SCOPES:
        done = [r for r in rows if r[scope]]
        pos = [r for r in done if r["class"] == "positive"]
        neg = [r for r in done if r["class"] == "negative"]
        one_call = [o["rank"] for r in pos for o in r[scope]["orders"]]
        by_class = {}
        for written in ("synonym", "mood", "function", "negative"):
            group = [r for r in pos if r["written_as"] == written]
            if group:
                hits = sum(within(r[scope]["rank"], 5) for r in group)
                by_class[written] = rate(hits, len(group))
        summary[scope] = {
            "positives": len(pos),
            "one_call_top1": rate(sum(within(k, 1) for k in one_call), len(one_call)),
            "one_call_top5": rate(sum(within(k, 5) for k in one_call), len(one_call)),
            "two_orders_top1": rate(
                sum(within(r[scope]["rank"], 1) for r in pos), len(pos)
            ),
            "two_orders_top5": rate(
                sum(within(r[scope]["rank"], 5) for r in pos), len(pos)
            ),
            "positives_noul_says_none": rate(
                sum(r[scope]["exists"] < 0.5 for r in pos), len(pos)
            ),
            "negatives_noul_says_none": rate(
                sum(r[scope]["exists"] < 0.5 for r in neg), len(neg)
            ),
            "negatives_no_match_first": rate(
                sum(all(o["no_match_first"] for o in r[scope]["orders"]) for r in neg),
                len(neg),
            ),
            "same_top1_both_orders": rate(
                sum(r[scope]["same_top1"] for r in done), len(done)
            ),
            "two_orders_top5_by_written_class": by_class,
        }
    pos = [r for r in rows if r["class"] == "positive"]
    summary["substring_baseline_top5"] = rate(
        sum(bool(set(r["gold"]) & set(r["substring"][:5])) for r in pos), len(pos)
    )
    summary["models"] = sorted(m for m in models if m)
    summary["requests"] = len(seconds)
    summary["input_tokens"] = tokens
    summary["usd"] = round(tokens * USD_PER_INPUT_TOKEN, 5)
    if seconds:
        ordered = sorted(seconds)
        summary["latency_s"] = {
            "p50": round(statistics.median(ordered), 3),
            "p95": round(ordered[max(0, round(len(ordered) * 0.95) - 1)], 3),
            "max": round(ordered[-1], 3),
        }
    shelf_pos = [r for r in pos if r["shelf"]]
    if shelf_pos:
        one = [o["rank"] for r in shelf_pos for o in r["shelf"]["orders"]]
        one_rate = sum(within(k, 5) for k in one) / len(one)
        two_rate = sum(within(r["shelf"]["rank"], 5) for r in shelf_pos) / len(
            shelf_pos
        )
        summary["gate"] = {
            "rule": "tab search, top-5 >= 80% of the positives (concat-egy.9.1)",
            "one_call": round(one_rate, 3),
            "two_orders": round(two_rate, 3),
            "passed_one_call": one_rate >= GATE_TOP5,
            "passed_two_orders": two_rate >= GATE_TOP5,
        }
    result = {"summary": summary, "rows": rows}
    (HERE / "results.json").write_text(
        json.dumps(result, ensure_ascii=False, indent=1) + "\n"
    )
    print(json.dumps(summary, ensure_ascii=False, indent=1))


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("command", choices=("check", "dry-run", "run", "score"))
    parser.add_argument(
        "--out", type=Path, help="scratch folder for requests and responses"
    )
    parser.add_argument(
        "--cap-usd", type=float, default=1.0, help="stop past this spend"
    )
    args = parser.parse_args()
    if args.command == "check":
        sys.exit(0 if check() else 1)
    if args.out is None:
        parser.error("--out is required")
    if args.out.resolve().is_relative_to(REPO):
        parser.error(
            "--out must be outside the repo: requests and responses stay in scratch"
        )
    if args.command == "dry-run":
        dry_run(args.out)
    elif args.command == "run":
        if not check():
            sys.exit(1)
        run(args.out, args.cap_usd)
    else:
        score(args.out)


if __name__ == "__main__":
    main()
