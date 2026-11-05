#!/usr/bin/env python3
"""Dump `tools/list` from a headless `concat --mcp headless` under a scratch HOME.

usage: dump_tools.py <concat binary> <out.json> [<edit-schemas.json>]
With a third path, also calls edit_schema for every op edit_apply lists and
writes {op: result} there.
"""
import json
import os
import subprocess
import sys
import tempfile

STRIPPED = ("CONCAT_API_ADDRESS", "CONCAT_API_TOKEN", "CONCAT_MCP_MODE", "CONCAT_MCP_ROOTS", "CONCAT_JEV_API_KEY")


def main(binary: str, out: str, schemas_out: str | None = None) -> None:
    with tempfile.TemporaryDirectory() as home:
        env = {k: v for k, v in os.environ.items() if k not in STRIPPED}
        env.update(HOME=home, XDG_CONFIG_HOME=f"{home}/.config", XDG_DATA_HOME=f"{home}/.local/share",
                   CONCAT_MCP_ROOTS=home)
        proc = subprocess.Popen(["nice", "-n", "19", binary, "--mcp", "headless"], env=env, text=True,
                                stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)

        def ask(i, method, params):
            proc.stdin.write(json.dumps({"jsonrpc": "2.0", "id": i, "method": method, "params": params}) + "\n")
            proc.stdin.flush()
            while True:
                reply = json.loads(proc.stdout.readline())
                if reply.get("id") == i:
                    return reply

        ask(1, "initialize", {"protocolVersion": "2025-06-18", "capabilities": {},
                              "clientInfo": {"name": "dump_tools", "version": "0"}})
        proc.stdin.write(json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized"}) + "\n")
        tools = ask(2, "tools/list", {})["result"]["tools"]
        looked_up = {}
        if schemas_out:
            edit = next(t for t in tools if t["name"] == "edit_apply")
            for i, op in enumerate(edit["inputSchema"]["properties"]["command"]["properties"]["op"]["enum"]):
                reply = ask(10 + i, "tools/call", {"name": "edit_schema", "arguments": {"op": op}})["result"]
                assert not reply.get("isError"), (op, reply)
                looked_up[op] = reply["structuredContent"]
        proc.stdin.close()
        proc.wait(timeout=20)
    with open(out, "w") as f:
        json.dump(tools, f, ensure_ascii=False, indent=1)
    print(f"{len(tools)} tools -> {out}")
    if schemas_out:
        with open(schemas_out, "w") as f:
            json.dump(looked_up, f, ensure_ascii=False, indent=1)
        print(f"{len(looked_up)} edit_schema results -> {schemas_out}")


if __name__ == "__main__":
    main(*sys.argv[1:4])
