#!/usr/bin/env python3
"""Prove edit_apply's commands and clip_update lost no field name, type, requirement or description.

usage: coverage.py <tools-before.json> <tools-after.json> <edit-schemas.json>

edit_apply, command by command: for every alternative of the before schema's
$defs.Command, the edit_schema result for the same op must hold, at each path of
property names (references into $defs followed on each side, a batch's Command
kept as a name), the same property, the before types, the same requirement and
every before description (whitespace collapsed) within a description at that
path. Another op's same-named field does not count. edit_apply's own `path` must
be unchanged. Not checked: the description of `command` itself and of
$defs.Command, which this server writes in its own words (design.md).

clip_update, as before: every property name and description of its before schema
must appear somewhere in tools-after.json or an edit_schema result.

Exits 1 and lists what is missing otherwise.
"""

import json
import sys


def collapse(text):
    return " ".join(text.split())


def said_along(schema, defs):
    out = {}

    def at(path):
        return out.setdefault(
            path, {"types": set(), "required": set(), "described": []}
        )

    def walk(node, path, through):
        if not isinstance(node, dict):
            return
        here = at(path)
        if isinstance(node.get("description"), str):
            here["described"].append(collapse(node["description"]))
        kind = node.get("type")
        here["types"].update(kind if isinstance(kind, list) else [kind] if kind else [])
        ref = node.get("$ref")
        if isinstance(ref, str):
            name = ref.removeprefix("#/$defs/")
            if name == "Command" or name in through:
                here["types"].add(f"$ref {name}")
            elif name in defs:
                walk(defs[name], path, through + [name])
        required = node.get("required") or []
        for name, child in (node.get("properties") or {}).items():
            at(f"{path}/{name}")["required"].add(name in required)
            walk(child, f"{path}/{name}", through)
        for key in ("anyOf", "oneOf", "allOf"):
            for part in node.get(key) or []:
                walk(part, path, through)
        if isinstance(node.get("items"), dict):
            walk(node["items"], f"{path}[]", through)
        if isinstance(node.get("additionalProperties"), dict):
            walk(node["additionalProperties"], f"{path}{{}}", through)

    walk(schema, "", [])
    return out


def lost(before, after):
    missing = []
    for path, was in sorted(before.items()):
        now = after.get(path)
        if now is None:
            missing.append(f"{path}: gone")
            continue
        if not was["types"] <= now["types"]:
            missing.append(
                f"{path}: types {sorted(was['types'])} now {sorted(now['types'])}"
            )
        if was["required"] != now["required"]:
            missing.append(
                f"{path}: required {sorted(was['required'])} now {sorted(now['required'])}"
            )
        everything = "\n".join(now["described"])
        missing += [
            f"{path}: description {d!r}"
            for d in was["described"]
            if d not in everything
        ]
    return missing


def op_of(variant):
    op = variant.get("properties", {}).get("op", {})
    return op.get("const") or (op.get("enum") or [None])[0]


def words(schema):
    names, said = set(), []
    stack = [schema]
    while stack:
        value = stack.pop()
        if isinstance(value, dict):
            if isinstance(value.get("properties"), dict):
                names.update(value["properties"])
            if isinstance(value.get("description"), str):
                said.append(collapse(value["description"]))
            stack.extend(value.values())
        elif isinstance(value, list):
            stack.extend(value)
    return names, said


def load(path):
    with open(path) as f:
        return json.load(f)


def main(before_path, after_path, looked_up_path):
    before = {t["name"]: t for t in load(before_path)}
    after_tools = load(after_path)
    looked_up = load(looked_up_path)
    failed = False

    whole = before["edit_apply"]["inputSchema"]
    defs = whole["$defs"]
    variants = defs["Command"].get("oneOf") or defs["Command"].get("anyOf")
    index = next(t for t in after_tools if t["name"] == "edit_apply")["inputSchema"]
    checked = {"paths": 0, "descriptions": 0}
    problems = []
    if index["properties"]["path"] != whole["properties"]["path"]:
        problems.append("edit_apply: `path` changed")
    for variant in variants:
        op = op_of(variant)
        result = looked_up.get(op)
        if result is None:
            problems.append(f"{op}: no edit_schema result")
            continue
        was = said_along(variant, defs)
        checked["paths"] += len(was)
        checked["descriptions"] += sum(len(s["described"]) for s in was.values())
        problems += [
            f"{op} {why}"
            for why in lost(was, said_along(result, result.get("$defs", {})))
        ]
    print(
        f"edit_apply: {len(variants)} ops, {checked['paths']} paths, {checked['descriptions']} descriptions "
        f"compared op by op; missing {len(problems)}"
    )
    for item in problems:
        print(f"  MISSING {item}")
    failed |= bool(problems)

    names, said = words(after_tools + list(looked_up.values()))
    haystack = "\n".join(said)
    want_names, want_said = words(before["clip_update"]["inputSchema"])
    lost_names = sorted(want_names - names)
    lost_said = sorted({d for d in want_said if d not in haystack})
    print(
        f"clip_update: {len(want_names)} property names, {len(set(want_said))} descriptions; "
        f"missing {len(lost_names)} names, {len(lost_said)} descriptions"
    )
    for item in lost_names + lost_said:
        print(f"  MISSING {item!r}")
    failed |= bool(lost_names or lost_said)
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main(*sys.argv[1:4])
