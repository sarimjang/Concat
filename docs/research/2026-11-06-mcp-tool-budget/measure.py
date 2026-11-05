#!/usr/bin/env python3
"""Measure a `tools/list` dump: per-tool size, edit_apply's $defs, repeated subtrees.

usage: measure.py <tools.json> [--subtrees N]
Size is what schema.rs's budget test counts: compact JSON, UTF-8 bytes.
Tokens are an estimate (bytes / 3.5); no tokenizer is available here.
"""
import hashlib
import json
import sys
from collections import defaultdict


def size(value) -> int:
    return len(json.dumps(value, separators=(",", ":"), ensure_ascii=False).encode())


def canon(value) -> str:
    return json.dumps(value, separators=(",", ":"), ensure_ascii=False, sort_keys=True)


def walk(value, where, out):
    if isinstance(value, dict):
        if len(value) > 1:
            out.append((value, where))
        for key, child in value.items():
            walk(child, f"{where}/{key}", out)
    elif isinstance(value, list):
        for i, child in enumerate(value):
            walk(child, f"{where}/{i}", out)


def main(path: str, top: int) -> None:
    tools = json.load(open(path))
    total = sum(size(t) for t in tools)
    print(f"## Per tool\n\n{len(tools)} tools, total {total:,} bytes, ~{total / 3.5:,.0f} tokens (est.)\n")
    print("| tool | bytes | ~tokens |\n|---|---:|---:|")
    for t in sorted(tools, key=size, reverse=True):
        print(f"| {t['name']} | {size(t):,} | {size(t) / 3.5:,.0f} |")

    edit = next((t for t in tools if t["name"] == "edit_apply"), None)
    if edit:
        defs = edit["inputSchema"].get("$defs", {})
        print(f"\n## edit_apply\n\ninputSchema {size(edit['inputSchema']):,}; $defs {size(defs):,} in {len(defs)} types\n")
        print("| $def | bytes |\n|---|---:|")
        for name, body in sorted(defs.items(), key=lambda kv: size(kv[1]), reverse=True)[:25]:
            print(f"| {name} | {size(body):,} |")
        command = defs.get("Command", {})
        variants = command.get("oneOf") or command.get("anyOf") or []
        print(f"\nCommand has {len(variants)} ops. Largest:\n\n| op | bytes |\n|---|---:|")
        def op(v):
            p = v.get("properties", {}).get("op", {})
            return p.get("const") or (p.get("enum") or ["?"])[0]
        for v in sorted(variants, key=size, reverse=True)[:12]:
            print(f"| {op(v)} | {size(v):,} |")

    seen = defaultdict(list)
    for t in tools:
        nodes = []
        walk(t["inputSchema"], t["name"], nodes)
        for node, where in nodes:
            seen[hashlib.sha1(canon(node).encode()).hexdigest()].append((where, size(node)))
    print("\n## Repeated subtrees across all tools (canonical JSON hash)\n")
    rows = sorted(((len(w), w[0][1], w) for w in seen.values() if len(w) > 1 and w[0][1] >= 400),
                  key=lambda r: (r[0] - 1) * r[1], reverse=True)
    print("| copies | bytes each | excess | first two places |\n|---:|---:|---:|---|")
    for copies, each, where in rows[:top]:
        print(f"| {copies} | {each:,} | {(copies - 1) * each:,} | `{where[0][0]}`, `{where[1][0]}` |")


if __name__ == "__main__":
    args = sys.argv[1:]
    n = int(args[args.index("--subtrees") + 1]) if "--subtrees" in args else 25
    main(args[0], n)
