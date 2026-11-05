#!/usr/bin/env python3
"""Prove no property name or description of edit_apply and clip_update was lost.

usage: coverage.py <tools-before.json> <tools-after.json> <edit-schemas.json>
Every property name and description (whitespace collapsed) in the before
schemas of edit_apply and clip_update must appear after: a name as a property
name, a description inside some description, anywhere in tools-after.json or
in an edit_schema result. Exits 1 and lists what is missing otherwise.
"""
import json
import sys


def words(schema):
    names, said = set(), []
    stack = [schema]
    while stack:
        value = stack.pop()
        if isinstance(value, dict):
            if isinstance(value.get("properties"), dict):
                names.update(value["properties"])
            if isinstance(value.get("description"), str):
                said.append(" ".join(value["description"].split()))
            stack.extend(value.values())
        elif isinstance(value, list):
            stack.extend(value)
    return names, said


def main(before_path, after_path, looked_up_path):
    before = {t["name"]: t for t in json.load(open(before_path))}
    after = json.load(open(after_path)) + list(json.load(open(looked_up_path)).values())
    names, said = words(after)
    haystack = "\n".join(said)
    failed = False
    for tool in ("edit_apply", "clip_update"):
        want_names, want_said = words(before[tool]["inputSchema"])
        lost_names = sorted(want_names - names)
        lost_said = sorted({d for d in want_said if d not in haystack})
        print(f"{tool}: {len(want_names)} property names, {len(set(want_said))} descriptions; "
              f"missing {len(lost_names)} names, {len(lost_said)} descriptions")
        for item in lost_names + lost_said:
            print(f"  MISSING {item!r}")
        failed |= bool(lost_names or lost_said)
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main(*sys.argv[1:4])
