#!/usr/bin/env python3
"""Stands in for `concat --mcp <mode>` in the tests.

Answers the MCP calls narrate.py makes, in the shapes Concat answers them, and
writes every tools/call to the JSON-lines file FAKE_CONCAT_LOG names.
FAKE_CONCAT_REFUSE names one tool to refuse, as Concat refuses a project the
window has on screen. FAKE_CONCAT_OPEN=1 starts with the project already
open, as when another caller opened it first.
"""

import json
import os
import struct
import sys
from pathlib import Path

LOG = Path(os.environ["FAKE_CONCAT_LOG"])
REFUSE = os.environ.get("FAKE_CONCAT_REFUSE", "")


def wav_seconds(path):
    """The length of a WAV the tests made: a 44-byte header, then the sound."""
    blob = Path(path).read_bytes()
    channels, rate = struct.unpack("<HI", blob[22:28])
    bits = struct.unpack("<H", blob[34:36])[0]
    size = struct.unpack("<I", blob[40:44])[0]
    return size / (rate * channels * bits / 8)


def answer(rid, result):
    print(json.dumps({"jsonrpc": "2.0", "id": rid, "result": result}), flush=True)


def refuse(rid, why):
    answer(rid, {"content": [{"type": "text", "text": why}], "isError": True})


def main():
    is_open = os.environ.get("FAKE_CONCAT_OPEN") == "1"
    tracks, media, clips = ["t1"], {}, []
    for line in sys.stdin:
        message = json.loads(line)
        if "id" not in message:
            continue
        rid = message["id"]
        if message["method"] == "initialize":
            answer(
                rid,
                {
                    "protocolVersion": "2025-06-18",
                    "capabilities": {"tools": {}},
                    "serverInfo": {"name": "fake-concat", "version": "0"},
                },
            )
            continue
        name = message["params"]["name"]
        arguments = message["params"]["arguments"]
        with LOG.open("a", encoding="utf-8") as log:
            log.write(
                json.dumps({"tool": name, "arguments": arguments}, ensure_ascii=False)
                + "\n"
            )
        if name == REFUSE:
            refuse(rid, f"{name} refused by the fake")
            continue
        if name == "project_open":
            is_open = True
        elif not is_open:
            refuse(rid, f"{arguments.get('path')} is not open - open it first")
            continue
        timeline = {"tracks": tracks, "clips": clips}
        structured = {"timeline": timeline}
        if name == "track_add":
            # Concat keeps lanes bottom first: a bottom lane goes in front.
            track = f"t{len(tracks) + 1}"
            tracks.insert(0 if arguments.get("bottom") else len(tracks), track)
            structured["createdId"] = track
        elif name == "media_import":
            media[f"m{len(media) + 1}"] = wav_seconds(arguments["file"])
            structured["createdId"] = f"m{len(media)}"
        elif name == "clip_add":
            clips.append(
                {
                    "id": f"c{len(clips) + 1}",
                    "track": arguments["trackId"],
                    "start": arguments["start"],
                    "duration": media[arguments["mediaId"]],
                    "media": arguments["mediaId"],
                }
            )
            structured["createdId"] = clips[-1]["id"]
        elif name == "project_close":
            is_open = False
        answer(
            rid,
            {
                "content": [{"type": "text", "text": json.dumps(structured)}],
                "structuredContent": structured,
            },
        )


if __name__ == "__main__":
    main()
