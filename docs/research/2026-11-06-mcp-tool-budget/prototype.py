#!/usr/bin/env python3
"""Size each candidate reduction on a `tools/list` dump, without touching the server.

usage: prototype.py <tools-before.json>
Each candidate rewrites a copy of the dump the way the server would, and
the total is measured as measure.py does (compact JSON, UTF-8 bytes).
"""
import copy
import hashlib
import json
import sys
from collections import Counter

from measure import canon, size


def op_of(variant):
    prop = variant.get("properties", {}).get("op", {})
    return prop.get("const") or (prop.get("enum") or ["?"])[0]


def a_shared_defs(tools):
    """(a) Inside each tool, the largest subtree seen twice or more (>= 200 bytes) goes to $defs
    once and is referred to, again until none repeats."""
    out = copy.deepcopy(tools)
    for tool in out:
        schema = tool["inputSchema"]
        defs = schema.pop("$defs", {})
        while True:
            counts = Counter()

            def count(node):
                if isinstance(node, dict):
                    if size(node) >= 200 and "$ref" not in node:
                        counts[canon(node)] += 1
                    for child in node.values():
                        count(child)
                elif isinstance(node, list):
                    for child in node:
                        count(child)

            count(schema)
            count(defs)
            repeated = [k for k, n in counts.items() if n > 1]
            if not repeated:
                break
            key = max(repeated, key=len)
            name = "D" + hashlib.sha1(key.encode()).hexdigest()[:6]

            def replace(node):
                if isinstance(node, dict):
                    if canon(node) == key:
                        return {"$ref": f"#/$defs/{name}"}
                    return {k: replace(v) for k, v in node.items()}
                if isinstance(node, list):
                    return [replace(v) for v in node]
                return node

            schema = replace(schema)
            defs = {k: replace(v) for k, v in defs.items()}
            defs[name] = json.loads(key)
        if defs:
            schema["$defs"] = defs
        tool["inputSchema"] = schema
    return out


def b_index(tools):
    """(b) edit_apply lists each op with its one-sentence summary; edit_schema {op} gives the rest."""
    out = copy.deepcopy(tools)
    edit = next(t for t in out if t["name"] == "edit_apply")
    schema = edit["inputSchema"]
    variants = schema["$defs"]["Command"]["oneOf"]
    lines = "\n".join(f"{op_of(v)}: {v.get('description', '')}" for v in variants)
    command = schema["properties"]["command"]
    edit["inputSchema"] = {
        "type": "object",
        "description": schema.get("description"),
        "properties": {
            "path": schema["properties"]["path"],
            "command": {
                "type": "object",
                "description": command.get("description", "") + " Fields beside `op` are that op's: edit_schema {op} gives them.",
                "properties": {"op": {"type": "string", "enum": [op_of(v) for v in variants], "description": lines}},
                "required": ["op"],
            },
        },
        "required": schema["required"],
    }
    out.append({
        "name": "edit_schema", "title": "Look up an edit command",
        "description": "The fields of one edit command `op` (from edit_apply's list): its JSON Schema, every field with its type, range and the API's full description. Changes nothing.",
        "inputSchema": {"type": "object", "properties": {"op": {"type": "string", "enum": [op_of(v) for v in variants],
                        "description": "The edit command whose fields to give, as edit_apply's `op`."}}, "required": ["op"]},
        "annotations": {"title": "Look up an edit command", "readOnlyHint": True, "destructiveHint": False,
                        "idempotentHint": True, "openWorldHint": False},
    })
    return out


def c_clip_update_defers(tools):
    """(c) clip_update keeps its fields' names but defers their schema to edit_schema updateClip."""
    out = copy.deepcopy(tools)
    clip = next(t for t in out if t["name"] == "clip_update")
    patch = clip["inputSchema"]["properties"]["patch"]
    clip["inputSchema"]["properties"]["patch"] = {
        "type": "object", "description": patch.get("description", ""),
        "properties": {k: {} for k in patch.get("properties", {})},
    }
    return out


def report(name, tools, before):
    total = sum(size(t) for t in tools)
    biggest = max(tools, key=size)
    print(f"| {name} | {total:,} | {before - total:,} | {biggest['name']} {size(biggest):,} |")


def main(path):
    tools = json.load(open(path))
    before = sum(size(t) for t in tools)
    print("| candidate | total bytes | saved | largest tool |\n|---|---:|---:|---|")
    report("before", tools, before)
    report("(a) $defs within each tool", a_shared_defs(tools), before)
    report("(b) edit_apply index + edit_schema", b_index(tools), before)
    report("(c) clip_update defers to edit_schema, on top of (b)", c_clip_update_defers(b_index(tools)), before)
    report("(a)+(b)", a_shared_defs(b_index(tools)), before)


if __name__ == "__main__":
    main(sys.argv[1])
