#!/usr/bin/env python3
"""Drive a real, isolated Concat engine over MCP stdio and keep the evidence.

Subcommands (see ../SKILL.md for when to use each):
  fixtures            make the ffmpeg test clips every journey uses
  doctor              read-only health check of an isolated headless instance
  run JOURNEY.json    run one journey (ordered tool calls) in ONE MCP session
  diff A.png B.png    pixel difference of two frames, inside/outside a box
  cleanup             stop processes this helper started; remove scratch, keep evidence

Isolation (why this never touches the user's running Concat):
  * `concat --mcp headless` opens no window, no GPU surface, no TCP port and
    never writes automation.json (only the window's Automation page does).
  * HOME / XDG_* point at <run>/home, so AppDirs resolves to a scratch
    `Library/Application Support/org.standalones.concat` (`app.concat.editor`
    for a build before 2026-10-26). A newer build moves an old-named folder
    to the new name on first start, so it must never start with the real HOME.
  * CONCAT_MCP_ROOTS=<run>/work:<run>/evidence: the engine refuses writes anywhere else.
  * CONCAT_API_ADDRESS / CONCAT_API_TOKEN / CONCAT_MCP_MODE are removed.
"""

import argparse
import base64
import json
import os
import queue
import re
import shutil
import signal
import subprocess
import sys
import threading
import time
from pathlib import Path

SKILL_DIR = Path(__file__).resolve().parent.parent
REPO = SKILL_DIR.parent.parent.parent
DEFAULT_BIN = REPO / "src" / "target" / "quick" / "concat"
DEFAULT_ROOT = Path(
    os.environ.get(
        "CONCAT_VERIFY_ROOT",
        "/private/tmp/claude-501/-Users-slc-javi-My-Projects-app-develop-repo-study-Concat/"
        "2f7ef1a7-8cb4-4570-991d-e31207bdd46a/scratchpad/verify-evidence",
    )
)
# The app's folder name: org.standalones.concat from 2026-10-26, app.concat.editor
# before. The user's window may be either build, so both listings are watched.
APP_FOLDERS = ("org.standalones.concat", "app.concat.editor")
REAL_LISTINGS = tuple(Path.home() / "Library" / "Application Support" / name / "automation.json"
                      for name in APP_FOLDERS)
STRIPPED_ENV = ("CONCAT_API_ADDRESS", "CONCAT_API_TOKEN", "CONCAT_MCP_MODE", "CONCAT_MCP_ROOTS")


def die(message):
    print(f"FAIL: {message}", file=sys.stderr)
    sys.exit(1)


def listing_mtime():
    """The mtime of the user's automation.json under each folder name (None
    where there is none). Only stat: the file is never opened."""
    mtimes = {}
    for name, listing in zip(APP_FOLDERS, REAL_LISTINGS, strict=True):
        try:
            mtimes[name] = int(listing.stat().st_mtime)
        except FileNotFoundError:
            mtimes[name] = None
    return mtimes


def scratch_app_support(home):
    """What the engine wrote under the scratch HOME, per app folder name."""
    support = home / "Library" / "Application Support"
    return {name: sorted(p.name for p in (support / name).glob("*")) for name in APP_FOLDERS
            if (support / name).exists()}


def check_bin(binary):
    binary = Path(binary).resolve()
    if not binary.is_file():
        die(f"no binary at {binary}; build it: cd \"{REPO}/src\" && nice -n 19 cargo build --profile quick -j 4 -p concat")
    if (binary.parent / "portable").exists():
        die(f"{binary.parent}/portable exists: AppDirs would ignore HOME and write there")
    if str(binary).startswith("/Applications/"):
        print(f"WARN: {binary} is the installed app, not this checkout's build", file=sys.stderr)
    return binary


def run_layout(root, run_id):
    run = Path(root) / run_id
    return {
        "RUN": run,
        "HOME": run / "home",
        "WORK": run / "work",
        "EVIDENCE": run / "evidence",
        "FIXTURES": Path(root) / "fixtures",
    }


class Session:
    """One `concat --mcp headless` process, spoken to over its stdin/stdout."""

    def __init__(self, binary, lay, nice, log_path, transcript_path):
        lay["HOME"].mkdir(parents=True, exist_ok=True)
        lay["WORK"].mkdir(parents=True, exist_ok=True)
        lay["EVIDENCE"].mkdir(parents=True, exist_ok=True)
        env = {k: v for k, v in os.environ.items() if k not in STRIPPED_ENV}
        home = lay["HOME"]
        env.update(
            HOME=str(home),
            USERPROFILE=str(home),
            XDG_CONFIG_HOME=str(home / ".config"),
            XDG_DATA_HOME=str(home / ".local/share"),
            # The engine may write projects/exports under work/ and preview
            # PNGs straight into evidence/; nowhere else.
            CONCAT_MCP_ROOTS=os.pathsep.join([str(lay["WORK"]), str(lay["EVIDENCE"])]),
        )
        argv = [str(binary), "--mcp", "headless"]
        if nice:
            argv = ["nice", "-n", str(nice)] + argv
        self.log = open(log_path, "ab")
        self.transcript = open(transcript_path, "a")
        self.proc = subprocess.Popen(
            argv, env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=self.log,
            cwd=str(lay["WORK"]),
        )
        (lay["RUN"] / "server.pid").write_text(str(self.proc.pid))
        self.lines = queue.Queue()
        self.next_id = 1
        threading.Thread(target=self._pump, daemon=True).start()

    def _pump(self):
        for raw in self.proc.stdout:
            self.lines.put(raw)
        self.lines.put(None)

    def _record(self, direction, message):
        shown = json.loads(json.dumps(message))
        for block in (shown.get("result") or {}).get("content", []) if isinstance(shown.get("result"), dict) else []:
            if block.get("type") == "image":
                block["data"] = f"<{len(block.get('data', ''))} base64 chars>"
        self.transcript.write(json.dumps({"t": round(time.time(), 3), "dir": direction, "msg": shown}) + "\n")
        self.transcript.flush()

    def send(self, message):
        self._record("out", message)
        self.proc.stdin.write((json.dumps(message) + "\n").encode())
        self.proc.stdin.flush()

    def ask(self, method, params, timeout):
        rid = self.next_id
        self.next_id += 1
        self.send({"jsonrpc": "2.0", "id": rid, "method": method, "params": params})
        deadline = time.time() + timeout
        while True:
            try:
                raw = self.lines.get(timeout=max(0.1, deadline - time.time()))
            except queue.Empty:
                raise TimeoutError(f"{method}: no answer in {timeout}s") from None
            if raw is None:
                raise RuntimeError(f"{method}: the server exited (code {self.proc.poll()}); see engine.log")
            message = json.loads(raw)
            self._record("in", message)
            if message.get("id") == rid:
                return message

    def handshake(self):
        reply = self.ask("initialize", {
            "protocolVersion": "2025-06-18", "capabilities": {},
            "clientInfo": {"name": "verify-concat", "version": "1"},
        }, 60)
        self.send({"jsonrpc": "2.0", "method": "notifications/initialized"})
        return reply["result"]

    def tool(self, name, arguments, timeout=180, progress=False):
        params = {"name": name, "arguments": arguments}
        if progress:
            params["_meta"] = {"progressToken": name}
        reply = self.ask("tools/call", params, timeout)
        if "error" in reply:
            return {"isError": True, "protocolError": reply["error"]}
        return reply["result"]

    def close(self):
        try:
            self.proc.stdin.close()
        except Exception:
            pass
        try:
            self.proc.wait(timeout=20)
        except subprocess.TimeoutExpired:
            self.proc.send_signal(signal.SIGTERM)
            try:
                self.proc.wait(timeout=10)
            except subprocess.TimeoutExpired:
                self.proc.kill()
        self.log.close()
        self.transcript.close()
        return self.proc.returncode


# --- journey value substitution and expectations ---------------------------

PLACEHOLDER = re.compile(r"\$\{([^}]+)\}")


def lookup(data, path):
    """Dotted path; `#len`; `name[key=value]` picks a list item; numbers index lists."""
    current = data
    for part in path.split("."):
        if part == "":
            continue
        match = re.fullmatch(r"([^\[]*)\[([^=\]]+)=([^\]]*)\]", part)
        if match:
            name, key, want = match.groups()
            if name:
                current = current[name]
            found = [item for item in current if str(item.get(key)) == want]
            if not found:
                raise KeyError(f"no item with {key}={want} in {path}")
            current = found[0]
        elif part == "#len":
            current = len(current)
        elif isinstance(current, list):
            current = current[int(part)]
        else:
            current = current[part]
    return current


def substitute(value, scope):
    if isinstance(value, str):
        whole = PLACEHOLDER.fullmatch(value)
        if whole:
            return resolve(whole.group(1), scope)
        return PLACEHOLDER.sub(lambda m: str(resolve(m.group(1), scope)), value)
    if isinstance(value, list):
        return [substitute(item, scope) for item in value]
    if isinstance(value, dict):
        return {key: substitute(item, scope) for key, item in value.items()}
    return value


def resolve(expression, scope):
    head, _, rest = expression.partition(".")
    if head in scope["vars"]:
        return scope["vars"][head] if not rest else lookup(scope["vars"][head], rest)
    if head == "steps":
        name, _, rest = rest.partition(".")
        return lookup(scope["steps"][name], rest)
    raise KeyError(f"unknown placeholder ${{{expression}}}")


def check(expectations, data, scope):
    failures = []
    for expect in expectations or []:
        expect = substitute(expect, scope)
        try:
            actual = lookup(data, expect["path"])
        except (KeyError, IndexError, TypeError, ValueError) as error:
            failures.append(f"{expect['path']}: missing ({error})")
            continue
        if "eq" in expect and actual != expect["eq"]:
            failures.append(f"{expect['path']} = {actual!r}, want {expect['eq']!r}")
        if "approx" in expect and abs(float(actual) - float(expect["approx"])) > float(expect.get("tol", 0.02)):
            failures.append(f"{expect['path']} = {actual!r}, want ≈{expect['approx']}")
        if "gt" in expect and not float(actual) > float(expect["gt"]):
            failures.append(f"{expect['path']} = {actual!r}, want > {expect['gt']}")
        if "lt" in expect and not float(actual) < float(expect["lt"]):
            failures.append(f"{expect['path']} = {actual!r}, want < {expect['lt']}")
        if "contains" in expect and str(expect["contains"]) not in json.dumps(actual, ensure_ascii=False):
            failures.append(f"{expect['path']} does not contain {expect['contains']!r}")
    return failures


# --- evidence primitives ----------------------------------------------------

def ffprobe(path):
    out = subprocess.run(
        ["ffprobe", "-v", "error", "-show_format", "-show_streams", "-of", "json", str(path)],
        capture_output=True, text=True, check=True,
    ).stdout
    data = json.loads(out)
    video = next((s for s in data["streams"] if s["codec_type"] == "video"), {})
    return {
        "duration": float(data["format"]["duration"]),
        "size": int(data["format"]["size"]),
        "width": video.get("width"), "height": video.get("height"),
        "codec": video.get("codec_name"),
        "streams": [s["codec_type"] for s in data["streams"]],
    }


def extract_frame(mp4, seconds, png):
    subprocess.run(
        ["nice", "-n", "19", "ffmpeg", "-v", "error", "-y", "-ss", str(seconds), "-i", str(mp4),
         "-frames:v", "1", str(png)], check=True,
    )
    return {"file": str(png), "bytes": Path(png).stat().st_size}


def frame_diff(a, b, box):
    from PIL import Image, ImageChops

    first = Image.open(a).convert("RGB")
    second = Image.open(b).convert("RGB")
    if first.size != second.size:
        second = second.resize(first.size)
    delta = ImageChops.difference(first, second).convert("L")
    width, height = delta.size
    pixels = delta.load()
    if box:
        x0, y0 = int(box[0] * width), int(box[1] * height)
        x1, y1 = int((box[0] + box[2]) * width), int((box[1] + box[3]) * height)
    else:
        x0 = y0 = x1 = y1 = 0
    inside = outside = 0
    n_in = n_out = 0
    for y in range(height):
        for x in range(width):
            value = pixels[x, y]
            if x0 <= x < x1 and y0 <= y < y1:
                inside += value
                n_in += 1
            else:
                outside += value
                n_out += 1
    return {
        "size": [width, height],
        "bbox": delta.point(lambda v: 255 if v > 8 else 0).getbbox(),
        "insideMean": round(inside / n_in, 3) if n_in else None,
        "outsideMean": round(outside / n_out, 3) if n_out else None,
    }


# --- subcommands ------------------------------------------------------------

def cmd_fixtures(args):
    folder = Path(args.root) / "fixtures"
    folder.mkdir(parents=True, exist_ok=True)
    specs = {
        "a.mp4": ("testsrc2=size=320x180:rate=30", 4, 440),
        "b.mp4": ("smptebars=size=320x180:rate=30", 3, 660),
    }
    for name, (source, seconds, tone) in specs.items():
        target = folder / name
        if target.exists() and not args.force:
            print(f"kept {target}")
            continue
        subprocess.run(
            ["nice", "-n", "19", "ffmpeg", "-v", "error", "-y",
             "-f", "lavfi", "-i", f"{source}:duration={seconds}",
             "-f", "lavfi", "-i", f"sine=frequency={tone}:duration={seconds}",
             "-c:v", "libx264", "-preset", "ultrafast", "-pix_fmt", "yuv420p",
             "-c:a", "aac", "-shortest", str(target)], check=True,
        )
        print(f"made {target}")
    print(json.dumps({name: ffprobe(folder / name) for name in specs}))


def cmd_doctor(args):
    binary = check_bin(args.bin)
    before = listing_mtime()
    version = subprocess.run([str(binary), "--version"], capture_output=True, text=True).stdout.strip()
    cargo = re.search(r'^version\s*=\s*"([^"]+)"', (REPO / "src" / "Cargo.toml").read_text(), re.M).group(1)
    lay = run_layout(args.root, "doctor-" + time.strftime("%Y%m%d-%H%M%S"))
    lay["EVIDENCE"].mkdir(parents=True, exist_ok=True)
    session = Session(binary, lay, args.nice, lay["EVIDENCE"] / "engine.log", lay["EVIDENCE"] / "transcript.jsonl")
    report = {"binary": str(binary), "versionFlag": version, "workspaceVersion": cargo, "pid": session.proc.pid}
    head = subprocess.run(["git", "-C", str(REPO), "log", "-1", "--format=%ct %h"], capture_output=True, text=True).stdout.split()
    if head:
        report["headCommit"] = head[1]
        report["binaryOlderThanHead"] = binary.stat().st_mtime < int(head[0])
        if report["binaryOlderThanHead"]:
            # 0.2.8 is stamped on many builds; an old binary can lack features the checkout has.
            print("WARN: the binary predates HEAD; rebuild before trusting a result", file=sys.stderr)
    problems = []
    try:
        session.handshake()
        info = session.tool("concat_version", {}, 60).get("structuredContent", {})
        report["concat_version"] = info
        listeners = subprocess.run(
            ["lsof", "-a", "-p", str(session.proc.pid), "-iTCP", "-sTCP:LISTEN", "-nP"],
            capture_output=True, text=True,
        ).stdout.strip()
        report["tcpListeners"] = listeners or "none"
        refused = session.tool("project_create", {"location": str(lay["RUN"]), "name": "outside-roots"}, 60)
        report["writeOutsideRootsRefused"] = bool(refused.get("isError"))
        mcp = info.get("mcp", {})
        config_dir = info.get("dirs", {}).get("config", "")
        if not str(Path(config_dir).resolve()).startswith(str(lay["HOME"].resolve())):
            problems.append(f"app config dir {config_dir!r} is not under the scratch HOME")
        if mcp.get("mode") != "headless":
            problems.append(f"mcp.mode is {mcp.get('mode')!r}, not 'headless'")
        allowed = sorted(str(lay[k].resolve()) for k in ("WORK", "EVIDENCE"))
        if sorted(str(Path(p).resolve()) for p in mcp.get("writesUnder", [])) != allowed:
            problems.append(f"writesUnder {mcp.get('writesUnder')} is not {allowed}")
        if f"concat {cargo}" != version:
            problems.append(f"binary says {version!r}, workspace is {cargo}")
        if listeners:
            problems.append("the headless process is listening on TCP")
        if not report["writeOutsideRootsRefused"]:
            problems.append("a project_create outside CONCAT_MCP_ROOTS was accepted")
    finally:
        report["exit"] = session.close()
    after = listing_mtime()
    report["realAutomationJsonMtime"] = [before, after]
    if before != after:
        problems.append("the real automation.json changed during doctor")
    report["problems"] = problems
    (lay["EVIDENCE"] / "doctor.json").write_text(json.dumps(report, indent=2))
    print(json.dumps(report, indent=2))
    print("DOCTOR OK" if not problems else "DOCTOR FAILED", lay["EVIDENCE"] / "doctor.json")
    sys.exit(0 if not problems else 1)


def cmd_run(args):
    binary = check_bin(args.bin)
    journey = json.loads(Path(args.journey).read_text())
    run_id = args.run_id or f"{Path(args.journey).stem}-{time.strftime('%Y%m%d-%H%M%S')}"
    lay = run_layout(args.root, run_id)
    evidence = lay["EVIDENCE"]
    evidence.mkdir(parents=True, exist_ok=True)
    if not (lay["FIXTURES"] / "a.mp4").exists():
        die(f"no fixtures in {lay['FIXTURES']}; run: {__file__} fixtures --root {args.root}")
    shutil.copy(args.journey, evidence / "journey.json")
    variables = {key: str(value) for key, value in lay.items()}
    for pair in args.var or []:
        key, _, value = pair.partition("=")
        variables[key] = value
    scope = {"vars": variables, "steps": {}}
    before = listing_mtime()
    session = Session(binary, lay, args.nice, evidence / "engine.log", evidence / "transcript.jsonl")
    print(f"run {run_id}: pid {session.proc.pid}, evidence {evidence}")
    failures = []
    try:
        scope["steps"]["handshake"] = session.handshake()
        for index, step in enumerate(journey["steps"], 1):
            label = f"{index:02d}-" + (step.get("tool") or next(k for k in ("copy", "ffprobe", "extract", "diff", "image") if k in step))
            if "tool" in step:
                arguments = substitute(step.get("args", {}), scope)
                result = session.tool(step["tool"], arguments, step.get("timeout", 180), step.get("progress", False))
                for block in result.get("content", []):
                    if block.get("type") == "image":
                        (evidence / f"{label}.png").write_bytes(base64.b64decode(block["data"]))
                data = result.get("structuredContent", result)
                if result.get("isError") and not step.get("allowError"):
                    message = f"tool error {json.dumps(result.get('content') or result, ensure_ascii=False)[:400]}"
                    failures.append(f"{label}: {message}")
                    print(f"  {label}: {message}")
                if step.get("allowError"):
                    data = {"isError": bool(result.get("isError")), "result": data}
                record = {"step": step, "arguments": arguments, "result": data}
            elif "copy" in step:
                source = Path(substitute(step["copy"], scope))
                target = evidence / step["to"]
                shutil.copy(source, target)
                data = {"file": str(target), "bytes": target.stat().st_size, "text": target.read_text(errors="replace") if target.suffix == ".json" else None}
                if data["text"] is not None:
                    data["json"] = json.loads(data["text"])
                record = {"step": step, "result": {k: v for k, v in data.items() if k != "text"}}
            elif "ffprobe" in step:
                data = ffprobe(substitute(step["ffprobe"], scope))
                record = {"step": step, "result": data}
            elif "extract" in step:
                data = extract_frame(substitute(step["extract"], scope), step["time"], evidence / step["to"])
                record = {"step": step, "result": data}
            elif "image" in step:
                from PIL import Image

                with Image.open(substitute(step["image"], scope)) as picture:
                    data = {"size": list(picture.size), "mode": picture.mode}
                record = {"step": step, "result": data}
            else:
                a, b = (Path(substitute(p, scope)) for p in step["diff"])
                data = frame_diff(a, b, step.get("box"))
                record = {"step": step, "result": data}
            if "as" in step:
                scope["steps"][step["as"]] = data
            problems = check(step.get("expect"), data, scope)
            record["expectFailures"] = problems
            (evidence / f"{label}.json").write_text(json.dumps(record, indent=2, ensure_ascii=False))
            print(f"  {label}: {'ok' if not problems else 'EXPECT FAILED ' + '; '.join(problems)}")
            failures += [f"{label}: {p}" for p in problems]
            if failures and not args.keep_going:
                break
    except Exception as error:  # a crash is a failed run, with the evidence kept
        failures.append(f"{type(error).__name__}: {error}")
    finally:
        code = session.close()
    after = listing_mtime()
    if before != after:
        failures.append(f"the real automation.json changed: {before} -> {after}")
    summary = {"run": run_id, "journey": journey.get("name"), "exit": code,
               "realAutomationJsonMtime": [before, after], "failures": failures,
               "scratchHomeAppSupport": scratch_app_support(lay["HOME"])}
    (evidence / "summary.json").write_text(json.dumps(summary, indent=2))
    print(json.dumps(summary, indent=2))
    print(("PASS " if not failures else "FAIL ") + str(evidence))
    sys.exit(0 if not failures else 1)


def cmd_diff(args):
    box = [float(v) for v in args.box.split(",")] if args.box else None
    print(json.dumps(frame_diff(args.a, args.b, box), indent=2))


def cmd_cleanup(args):
    root = Path(args.root)
    runs = [root / args.run_id] if args.run_id else [p for p in root.glob("*") if (p / "server.pid").exists() or (p / "home").exists()]
    for run in runs:
        pidfile = run / "server.pid"
        if pidfile.exists():
            pid = int(pidfile.read_text())
            command = subprocess.run(["ps", "-p", str(pid), "-o", "command="], capture_output=True, text=True).stdout.strip()
            if command and "--mcp headless" in command:
                os.kill(pid, signal.SIGTERM)
                print(f"stopped {pid} ({command})")
            elif command:
                print(f"left {pid} alone: not ours ({command})")
            pidfile.unlink()
        for scratch in ("home", "work"):
            if (run / scratch).exists():
                shutil.rmtree(run / scratch)
                print(f"removed {run / scratch}")
        if (run / "evidence").exists():
            print(f"kept {run / 'evidence'}")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--root", default=str(DEFAULT_ROOT), help="scratch + evidence root (env CONCAT_VERIFY_ROOT)")
    parser.add_argument("--bin", default=str(DEFAULT_BIN), help="concat executable (default: this checkout's quick build)")
    parser.add_argument("--nice", type=int, default=19, help="niceness for the engine process (0 to disable)")
    sub = parser.add_subparsers(dest="command", required=True)
    fixtures = sub.add_parser("fixtures")
    fixtures.add_argument("--force", action="store_true")
    sub.add_parser("doctor")
    run = sub.add_parser("run")
    run.add_argument("journey")
    run.add_argument("--run-id")
    run.add_argument("--var", action="append", help="KEY=VALUE, usable as ${KEY} in the journey")
    run.add_argument("--keep-going", action="store_true")
    diff = sub.add_parser("diff")
    diff.add_argument("a")
    diff.add_argument("b")
    diff.add_argument("--box", help="x,y,w,h as fractions of the frame")
    cleanup = sub.add_parser("cleanup")
    cleanup.add_argument("--run-id")
    args = parser.parse_args()
    {"fixtures": cmd_fixtures, "doctor": cmd_doctor, "run": cmd_run, "diff": cmd_diff, "cleanup": cmd_cleanup}[args.command](args)


if __name__ == "__main__":
    main()
