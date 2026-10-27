#!/usr/bin/env python3
"""Narrate a Concat project in one of the user's Voicebox voices.

One run speaks a text with Voicebox, puts the sound files in the project and
places them on its timeline. The steps are always these, in this order, and a
run stops at the first one that fails:

1. Voicebox answers at --voicebox (GET /health).
2. --voice names one of Voicebox's voice profiles: its full name, the part
   after "我的聲音-", or its id.
3. The model, qwen-tts-0.6B or qwen-tts-1.7B, is already downloaded. Nothing
   here ever asks Voicebox to download a model.
4. Each paragraph of the text (paragraphs are separated by blank lines) is
   spoken with POST /generate/stream, which hands back the WAV without adding
   it to Voicebox's history or playing it. Each WAV is written to the
   project's audio/ folder, where Concat's own voices go, as
   voicebox-<voice>-<time>-<n>.wav.
5. Only once every paragraph has been spoken, one MCP session to Concat
   (`concat --mcp window` by default) opens the project, adds a lane at the
   bottom unless --track names one, imports each WAV, places it after the
   one before, from --at seconds on, and saves the project.
6. Concat is left as it was found: a project this run opened is closed
   once saved, so the window can open it again, and closed unsaved when a
   step fails, so half a narration never reaches a later save. A project
   that was open before the run is saved and stays open. (Left open and
   unsaved, a project would stay held by the window's Automation server,
   which outlives this run, and the window could not open it.)
7. Always, whether the run succeeded or not: the model is unloaded from
   Voicebox, unless --keep-loaded, or unless it was already loaded before
   the run (Voicebox is left as it was found).

Speed measured on the user's M5 Pro on 2026-10-27 (Voicebox 0.5.0, bf16
models, on the GPU): 0.6B took 2.2-2.4 s per second of speech and 1.7B 2.9 s;
the first generation after Voicebox started took about 70 s more.

Prints one JSON object on stdout ("ok", the files, the clips, "error" when a
step failed) and progress on stderr. Exits 0 when every step succeeded, 1
otherwise.

usage: narrate.py --project DIR --voice NAME (--text TEXT | --text-file FILE) [options]
       narrate.py --list-voices
"""

import argparse
import collections
import contextlib
import datetime
import json
import os
import queue
import re
import signal
import struct
import subprocess
import sys
import threading
import time
import urllib.error
import urllib.request
from pathlib import Path

VOICEBOX = "http://127.0.0.1:17493"
CONCAT = "/Applications/Concat.app/Contents/MacOS/concat"
PREFIX = "我的聲音-"
SIZES = ("0.6B", "1.7B")
MANIFEST = "concat.json"


class StepError(Exception):
    """A step that did not succeed; the message says which and why."""


def log(message):
    print(message, file=sys.stderr, flush=True)


# --- text and sound ---------------------------------------------------------


def paragraphs(text):
    """The text's paragraphs, split at blank lines. A paragraph's lines are
    joined with a space between two ASCII characters and with nothing
    otherwise, so a Chinese sentence broken over two lines stays one."""
    pieces = []
    for block in re.split(r"\n\s*\n", text.replace("\r\n", "\n")):
        joined = ""
        for line in block.split("\n"):
            line = line.strip()
            if not line:
                continue
            if joined and joined[-1].isascii() and line[0].isascii():
                joined += " "
            joined += line
        if joined:
            pieces.append(joined)
    return pieces


def wav_seconds(blob):
    """How long a WAV file is, read from its header. Refuses anything else."""
    if len(blob) < 12 or blob[:4] != b"RIFF" or blob[8:12] != b"WAVE":
        raise StepError("Voicebox did not send a WAV file")
    offset, rate, channels, bits = 12, 0, 0, 0
    while offset + 8 <= len(blob):
        chunk = blob[offset : offset + 4]
        size = struct.unpack("<I", blob[offset + 4 : offset + 8])[0]
        if chunk == b"fmt " and size >= 16:
            _, channels, rate = struct.unpack("<HHI", blob[offset + 8 : offset + 16])
            bits = struct.unpack("<H", blob[offset + 22 : offset + 24])[0]
        elif chunk == b"data" and rate and channels and bits:
            data = min(size, len(blob) - offset - 8)
            return data / (rate * channels * bits / 8)
        offset += 8 + size + (size & 1)
    raise StepError("Voicebox sent a WAV file with no sound in it")


def slug(name):
    """A voice's name as part of a file name."""
    return (
        re.sub(r'[\\/:*?"<>|\s]+', "-", name.removeprefix(PREFIX)).strip("-") or "voice"
    )


def write_audio(folder, stem, index, blob):
    """Writes one WAV into the folder under a name not taken yet: to a .part
    file first, so a run cut short never leaves a file that looks whole."""
    folder.mkdir(exist_ok=True)
    target = folder / f"{stem}-{index:02d}.wav"
    again = 1
    while target.exists():
        again += 1
        target = folder / f"{stem}-{index:02d}-{again}.wav"
    partial = target.with_name(target.name + ".part")
    partial.write_bytes(blob)
    os.replace(partial, target)
    return target


# --- Voicebox ---------------------------------------------------------------


class Voicebox:
    """The parts of Voicebox's HTTP API this script uses."""

    def __init__(self, base):
        self.base = base.rstrip("/")

    def call(self, method, path, body=None, timeout=15):
        data = b"" if body is None and method == "POST" else None
        headers = {}
        if body is not None:
            data = json.dumps(body).encode()
            headers["Content-Type"] = "application/json"
        request = urllib.request.Request(
            self.base + path, data=data, headers=headers, method=method
        )
        try:
            with urllib.request.urlopen(request, timeout=timeout) as response:
                return response.read()
        except urllib.error.HTTPError as error:
            detail = error.read().decode("utf-8", "replace").strip()[:400]
            verb = "failed on" if error.code >= 500 else "refused"
            raise StepError(
                f"Voicebox {verb} {method} {path} (HTTP {error.code}): {detail}"
            ) from None
        except OSError as error:
            raise StepError(
                f"Voicebox did not answer {method} {path} at {self.base}: {error}"
            ) from None

    def json(self, method, path, body=None, timeout=15):
        raw = self.call(method, path, body, timeout)
        try:
            return json.loads(raw)
        except ValueError:
            raise StepError(
                f"Voicebox answered {method} {path} with something that is not JSON"
            ) from None


def check_running(voicebox):
    try:
        health = voicebox.json("GET", "/health", timeout=5)
    except StepError as error:
        raise StepError(
            f"Voicebox is not running: open Voicebox, then run this again ({error})"
        ) from None
    if health.get("status") != "healthy":
        raise StepError(
            f"Voicebox is not healthy: {json.dumps(health, ensure_ascii=False)}"
        )


def voices(voicebox):
    profiles = voicebox.json("GET", "/profiles")
    if not isinstance(profiles, list):
        raise StepError("Voicebox's list of voices is not a list")
    return profiles


def find_voice(profiles, wanted):
    for profile in profiles:
        if wanted in (profile.get("id"), profile.get("name")):
            return profile
    short = [p for p in profiles if p.get("name", "").removeprefix(PREFIX) == wanted]
    if len(short) == 1:
        return short[0]
    names = ", ".join(p.get("name", "?") for p in profiles) or "none"
    raise StepError(f"Voicebox has no voice named {wanted!r}; its voices are: {names}")


def check_model(voicebox, size):
    status = voicebox.json("GET", "/models/status")
    models = status.get("models", []) if isinstance(status, dict) else status
    name = f"qwen-tts-{size}"
    entry = next((m for m in models if m.get("model_name") == name), None)
    if entry is None:
        raise StepError(f"Voicebox does not offer the model {name}")
    if not entry.get("downloaded"):
        raise StepError(
            f"the model {name} is not downloaded in Voicebox: download it in Voicebox first "
            "(this script never downloads a model)"
        )
    return name, bool(entry.get("loaded"))


def speak(voicebox, voice_id, text, size, language, seed):
    body = {
        "profile_id": voice_id,
        "text": text,
        "language": language,
        "model_size": size,
        "engine": "qwen",
    }
    if seed is not None:
        body["seed"] = seed
    # Measured at up to 2.9 s per second of speech, and a Chinese character
    # is about a quarter of a second of it: two seconds a character leaves
    # room for a slow run.
    blob = voicebox.call("POST", "/generate/stream", body, timeout=120 + 2 * len(text))
    return blob, wav_seconds(blob)


def unload(voicebox, model):
    try:
        voicebox.call("POST", f"/models/{model}/unload", timeout=60)
        return True
    except StepError as error:
        log(f"could not unload {model}: {error}")
        return False


# --- Concat -----------------------------------------------------------------


class Concat:
    """One `concat --mcp <mode>` process, spoken to as an MCP client over its
    stdin and stdout, as Claude Code speaks to it."""

    def __init__(self, binary, mode, env=None):
        try:
            self.proc = subprocess.Popen(
                [binary, "--mcp", mode],
                env=env,
                stdin=subprocess.PIPE,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
            )
        except OSError as error:
            raise StepError(f"could not start Concat at {binary}: {error}") from None
        self.lines = queue.Queue()
        self.errors = collections.deque(maxlen=20)
        self.next_id = 1
        threading.Thread(target=self._read_out, daemon=True).start()
        threading.Thread(target=self._read_err, daemon=True).start()

    def _read_out(self):
        for raw in self.proc.stdout:
            self.lines.put(raw)
        self.lines.put(None)

    def _read_err(self):
        for raw in self.proc.stderr:
            self.errors.append(raw.decode("utf-8", "replace").rstrip())

    def _last_words(self):
        with contextlib.suppress(subprocess.TimeoutExpired):
            self.proc.wait(timeout=2)
        return " | ".join(self.errors) or "it gave no reason"

    def _ask(self, method, params, timeout):
        rid = self.next_id
        self.next_id += 1
        message = {"jsonrpc": "2.0", "id": rid, "method": method, "params": params}
        try:
            self.proc.stdin.write((json.dumps(message) + "\n").encode())
            self.proc.stdin.flush()
        except OSError:
            raise StepError(
                f"Concat stopped before {method}: {self._last_words()}"
            ) from None
        deadline = time.monotonic() + timeout
        while True:
            try:
                raw = self.lines.get(timeout=max(0.1, deadline - time.monotonic()))
            except queue.Empty:
                raise StepError(
                    f"Concat did not answer {method} within {timeout} s"
                ) from None
            if raw is None:
                raise StepError(f"Concat stopped during {method}: {self._last_words()}")
            try:
                reply = json.loads(raw)
            except ValueError:
                continue
            if reply.get("id") == rid:
                return reply

    def start(self):
        reply = self._ask(
            "initialize",
            {
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": {"name": "concat-narration", "version": "1"},
            },
            60,
        )
        if "error" in reply:
            raise StepError(f"Concat refused the MCP handshake: {reply['error']}")
        note = {"jsonrpc": "2.0", "method": "notifications/initialized"}
        self.proc.stdin.write((json.dumps(note) + "\n").encode())
        self.proc.stdin.flush()

    def tool(self, name, arguments, timeout=120):
        """Calls one tool; its structured result, or a StepError that carries
        the reason Concat gave."""
        reply = self._ask("tools/call", {"name": name, "arguments": arguments}, timeout)
        if "error" in reply:
            error = reply["error"]
            raise StepError(
                f"Concat refused {name}: {error.get('message', error) if isinstance(error, dict) else error}"
            )
        result = reply.get("result") or {}
        text = " ".join(
            block.get("text", "")
            for block in result.get("content", [])
            if block.get("type") == "text"
        )
        if result.get("isError"):
            raise StepError(
                f"Concat refused {name}: {text.strip() or 'it gave no reason'}"
            )
        structured = result.get("structuredContent")
        if structured is None:
            try:
                structured = json.loads(text)
            except ValueError:
                structured = {}
        return structured

    def close(self):
        with contextlib.suppress(OSError):
            self.proc.stdin.close()
        try:
            self.proc.wait(timeout=20)
        except subprocess.TimeoutExpired:
            self.proc.send_signal(signal.SIGTERM)
            try:
                self.proc.wait(timeout=10)
            except subprocess.TimeoutExpired:
                self.proc.kill()
                self.proc.wait()


def was_open(concat, path):
    """Whether Concat held the project open before this run. timeline_read
    tells: it refuses a project that is not open."""
    try:
        concat.tool("timeline_read", {"path": path})
    except StepError as error:
        if "is not open" in str(error):
            return False
        raise
    return True


def place(concat, project, files, args, report):
    """Opens the project, adds each file to the bin and lays the clips one
    after another on --track (a new lane at the bottom when absent), writing
    each id into the report as it is made.

    Concat is left as it was found. A project this run opened is saved and
    closed, so the window can open it again, or closed unsaved when a step
    fails, so half a narration never reaches a later save. A project open
    before the run is saved and stays open."""
    path = str(project)
    state = report["concat"] = {
        "wasOpen": was_open(concat, path),
        "saved": False,
        "closed": False,
    }
    concat.tool("project_open", {"path": path})
    try:
        place_clips(concat, path, files, args, report)
    except StepError:
        if not state["wasOpen"]:
            with contextlib.suppress(StepError):
                concat.tool("project_close", {"path": path, "save": False})
                state["closed"] = True
        raise
    concat.tool("project_save", {"path": path})
    state["saved"] = True
    if not state["wasOpen"]:
        concat.tool("project_close", {"path": path, "save": False})
        state["closed"] = True


def place_clips(concat, path, files, args, report):
    track = args.track
    report["trackCreated"] = track is None
    if track is None:
        track = concat.tool("track_add", {"path": path, "bottom": True}).get(
            "createdId"
        )
        if not track:
            raise StepError("Concat added a lane but did not say its id")
    report["track"] = track
    start = args.at
    for file in files:
        media = concat.tool("media_import", {"path": path, "file": str(file)}).get(
            "createdId"
        )
        if not media:
            raise StepError(f"Concat did not add {file.name} to the project's bin")
        summary = concat.tool(
            "clip_add",
            {"path": path, "mediaId": media, "trackId": track, "start": start},
        )
        clip_id = summary.get("createdId")
        clip = next(
            (
                c
                for c in (summary.get("timeline") or {}).get("clips", [])
                if c.get("id") == clip_id
            ),
            None,
        )
        if clip is None:
            raise StepError(f"Concat did not place {file.name} on the timeline")
        report["clips"].append(
            {
                "file": file.name,
                "mediaId": media,
                "clipId": clip_id,
                "start": clip["start"],
                "duration": clip["duration"],
            }
        )
        start = clip["start"] + clip["duration"] + args.gap


# --- the run ----------------------------------------------------------------


def run(args):
    report = {
        "ok": False,
        "project": args.project,
        "voice": None,
        "model": args.model,
        "language": args.language,
        "files": [],
        "track": None,
        "trackCreated": None,
        "clips": [],
        "concat": None,
    }
    voicebox = Voicebox(args.voicebox)
    model = None
    try:
        if args.text is not None:
            text = args.text
        else:
            try:
                text = Path(args.text_file).read_text(encoding="utf-8")
            except (OSError, UnicodeDecodeError) as error:
                raise StepError(f"could not read {args.text_file}: {error}") from None
        pieces = paragraphs(text)
        if not pieces:
            raise StepError("there is no text to speak")
        project = Path(args.project).expanduser().resolve()
        report["project"] = str(project)
        if not (project / MANIFEST).is_file():
            raise StepError(
                f"{project} is not a Concat project folder: it has no {MANIFEST}"
            )

        check_running(voicebox)
        voice = find_voice(voices(voicebox), args.voice)
        report["voice"] = voice.get("name")
        name, loaded_before = check_model(voicebox, args.model)
        report["modelWasLoaded"] = loaded_before
        if not loaded_before:
            model = name  # loaded by this run from here on, so unloaded at the end

        stem = f"voicebox-{slug(voice.get('name', 'voice'))}-{datetime.datetime.now():%Y%m%d-%H%M%S}"
        files = []
        for index, piece in enumerate(pieces, 1):
            log(f"speaking paragraph {index}/{len(pieces)} ({len(piece)} characters)")
            began = time.monotonic()
            blob, seconds = speak(
                voicebox, voice["id"], piece, args.model, args.language, args.seed
            )
            took = time.monotonic() - began
            file = write_audio(project / "audio", stem, index, blob)
            files.append(file)
            report["files"].append(
                {
                    "file": str(file),
                    "seconds": round(seconds, 3),
                    "generationSeconds": round(took, 1),
                    "text": piece[:60],
                }
            )
            log(f"  {seconds:.1f} s of speech in {took:.1f} s: {file.name}")

        if not args.audio_only:
            concat = Concat(args.concat_bin, args.mcp_mode)
            try:
                concat.start()
                place(concat, project, files, args, report)
            finally:
                concat.close()
        report["ok"] = True
    except StepError as error:
        report["error"] = str(error)
    finally:
        if model and not args.keep_loaded:
            report["unloaded"] = unload(voicebox, model)
    return report


def list_voices(args):
    voicebox = Voicebox(args.voicebox)
    try:
        check_running(voicebox)
        return {
            "ok": True,
            "voices": [
                {
                    "name": p.get("name"),
                    "id": p.get("id"),
                    "language": p.get("language"),
                }
                for p in voices(voicebox)
            ],
        }
    except StepError as error:
        return {"ok": False, "error": str(error)}


def parse(argv):
    parser = argparse.ArgumentParser(
        description="Narrate a Concat project in one of the user's Voicebox voices.",
        epilog="The steps every run takes are listed at the top of this file.",
    )
    parser.add_argument(
        "--project", help="the Concat project folder (it holds concat.json)"
    )
    parser.add_argument(
        "--voice", help='a Voicebox voice: "平穩說明", "我的聲音-平穩說明" or its id'
    )
    text = parser.add_mutually_exclusive_group()
    text.add_argument("--text", help="what to say; a blank line starts a new clip")
    text.add_argument("--text-file", help="a UTF-8 file with what to say")
    parser.add_argument(
        "--list-voices", action="store_true", help="list Voicebox's voices and stop"
    )
    parser.add_argument(
        "--model", choices=SIZES, default="0.6B", help="Qwen TTS size (default 0.6B)"
    )
    parser.add_argument(
        "--language", default="zh", help="the text's language (default zh)"
    )
    parser.add_argument(
        "--seed", type=int, help="fix the seed to get the same take again"
    )
    parser.add_argument(
        "--at",
        type=float,
        default=0.0,
        help="timeline seconds the first clip starts at (default 0)",
    )
    parser.add_argument(
        "--gap",
        type=float,
        default=0.0,
        help="seconds between one clip and the next (default 0)",
    )
    parser.add_argument(
        "--track",
        help="lane id to place the clips on (default: a new lane at the bottom)",
    )
    parser.add_argument(
        "--audio-only",
        action="store_true",
        help="write the WAVs into audio/ and leave Concat alone",
    )
    parser.add_argument(
        "--keep-loaded", action="store_true", help="leave the model loaded in Voicebox"
    )
    parser.add_argument(
        "--voicebox", default=VOICEBOX, help=f"Voicebox's address (default {VOICEBOX})"
    )
    parser.add_argument(
        "--concat-bin", default=CONCAT, help=f"the concat program (default {CONCAT})"
    )
    parser.add_argument(
        "--mcp-mode",
        choices=("window", "headless"),
        default="window",
        help="window: the open Concat window (default); headless: an engine of its own",
    )
    args = parser.parse_args(argv)
    if not args.list_voices:
        missing = [
            flag
            for flag, value in (("--project", args.project), ("--voice", args.voice))
            if not value
        ]
        if args.text is None and args.text_file is None:
            missing.append("--text or --text-file")
        if missing:
            parser.error("missing " + ", ".join(missing))
        if args.at < 0 or args.gap < 0:
            parser.error("--at and --gap cannot be negative")
    return args


def main(argv=None):
    args = parse(argv)
    report = list_voices(args) if args.list_voices else run(args)
    print(json.dumps(report, ensure_ascii=False, indent=2))
    if not report["ok"]:
        log(f"FAILED: {report['error']}")
    return 0 if report["ok"] else 1


if __name__ == "__main__":
    sys.exit(main())
