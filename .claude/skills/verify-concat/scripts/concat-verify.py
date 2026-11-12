#!/usr/bin/env python3
"""Drive a real, isolated Concat engine over MCP stdio and keep the evidence.

Subcommands (see ../SKILL.md for when to use each):
  fixtures            make the ffmpeg test clips every journey uses; --whisper NAME also
                      downloads a speech model once (checked against models/manifest.toml),
                      --speech also speaks short clips with macOS `say`
  doctor              read-only health check of an isolated headless instance
  run JOURNEY.json    run one journey (ordered tool calls) in ONE MCP session; --place SRC=DEST
                      first copies a file into the run's scratch HOME; the journey's optional
                      "engine" block then checks the exit code and engine.log (see ../SKILL.md)
  window start|stop   start the real window under a scratch HOME with its API on a random
                      loopback port, wait until it is listed; `run --window` then drives it
                      with `concat --mcp window`; stop ends only the window it started
  diff A.png B.png    pixel difference of two frames, inside/outside a box
  cleanup             stop processes this helper started; remove scratch, keep evidence

Isolation (why this never touches the user's running Concat):
  * `concat --mcp headless` opens no window, no GPU surface, no TCP port and
    never writes automation.json (only the window's Automation page does).
  * HOME / XDG_* point at <run>/home, so AppDirs resolves to a scratch
    `Library/Application Support/app.concat.editor` (`org.standalones.concat`
    for a main build from 2026-10-26 to 2026-11-04). Builds move a folder of
    the other name to their own on first start, so none may start with the
    real HOME.
  * CONCAT_MCP_ROOTS=<run>/work:<run>/evidence: the engine refuses writes anywhere else.
  * CONCAT_API_ADDRESS / CONCAT_API_TOKEN / CONCAT_MCP_MODE are removed, and so is
    CONCAT_JEV_API_KEY: a run never spends the caller's Jev key.
"""

import argparse
import base64
import hashlib
import http.client
import json
import os
import queue
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import threading
import time
import tomllib
import urllib.request
from pathlib import Path

SKILL_DIR = Path(__file__).resolve().parent.parent
REPO = SKILL_DIR.parent.parent.parent
DEFAULT_BIN = REPO / "src" / "target" / "quick" / "concat"
# No built-in default: a scratch folder belongs to one session, and a path written here outlives
# it, sending the next session's runs into a folder it does not own (concat-9id).
DEFAULT_ROOT = os.environ.get("CONCAT_VERIFY_ROOT") or None


def chosen_root(root):
    """The scratch + evidence root a command uses, or a stop that says how to give one."""
    if not root:
        die("no scratch root: export CONCAT_VERIFY_ROOT=\"<your scratchpad>/verify-evidence\", "
            "or pass --root before the subcommand (concat-verify.py --root DIR run ...)")
    return root
# The app's folder name: app.concat.editor, and org.standalones.concat for main
# builds from 2026-10-26 to 2026-11-04 (upstream 3116de29 reverted it). The
# user's window may be either build, so both listings are watched.
APP_FOLDERS = ("org.standalones.concat", "app.concat.editor")
REAL_LISTINGS = tuple(Path.home() / "Library" / "Application Support" / name / "automation.json"
                      for name in APP_FOLDERS)
STRIPPED_ENV = ("CONCAT_API_ADDRESS", "CONCAT_API_TOKEN", "CONCAT_MCP_MODE", "CONCAT_MCP_ROOTS", "CONCAT_JEV_API_KEY")
MANIFEST = REPO / "models" / "manifest.toml"
# `fixtures --whisper NAME` downloads only these (manifest id `whisper-NAME`); add
# "large-v3-turbo-q8_0" to allow that one. Nothing else is ever fetched.
WHISPER_DOWNLOADABLE = ("tiny",)
# A spoken clip is LEAD seconds of silence, the sentences GAP apart, then TAIL seconds of silence.
SPEECH_LEAD, SPEECH_GAP, SPEECH_TAIL = 1.0, 0.8, 1.0
SPEECH_CLIPS = (
    {"file": "speech-zh.mp4", "voice": "Meijia", "language": "zh", "sentences": (
        "法則一：先決定要說什麼，再開始剪輯。",
        "法則二：每一段影片只講一件事。",
        "法則三：最後一定要檢查聲音。",
    )},
    {"file": "speech-en.mp4", "voice": "Samantha", "language": "en", "sentences": (
        "Rule one: decide what to say before you start editing.",
        "Rule two: keep every clip short and clear.",
        "Rule three: always check the sound at the end.",
    )},
)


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


# What Jev leaves in the app folder: the stored key and the monthly usage files. A run that does
# not use Jev must leave neither (jev-client: a process that does not use Jev leaves no trace).
JEV_TRACES = ("secrets.json", "jev-usage")


def jev_failures(app_support, uses_jev):
    """A failure per Jev trace in the scratch home's app folders, unless the journey says
    `"usesJev": true`. `app_support` is what `scratch_app_support` lists."""
    if uses_jev:
        return []
    return [f"Jev left {name} in the scratch home's {folder}; a journey that uses Jev says \"usesJev\": true"
            for folder, names in app_support.items() for name in names if name in JEV_TRACES]


def check_bin(binary):
    binary = Path(binary).resolve()
    if not binary.is_file():
        die(f"no binary at {binary}; build it: cd \"{REPO}/src\" && nice -n 19 cargo build --profile quick -j 4 -p concat")
    if (binary.parent / "portable").exists():
        die(f"{binary.parent}/portable exists: AppDirs would ignore HOME and write there")
    if str(binary).startswith("/Applications/"):
        print(f"WARN: {binary} is the installed app, not this checkout's build", file=sys.stderr)
    return binary


def run_layout(root, run_id, window=False):
    """A run's folders. A window's API writes only under its HOME, so a window run's
    work folder is inside it."""
    run = Path(root) / run_id
    return {
        "RUN": run,
        "HOME": run / "home",
        "WORK": run / "home" / "work" if window else run / "work",
        "EVIDENCE": run / "evidence",
        "FIXTURES": Path(root) / "fixtures",
    }


def isolated_env(lay):
    """The caller's environment pointed at the run's scratch HOME, without STRIPPED_ENV."""
    for key in ("HOME", "WORK", "EVIDENCE"):
        lay[key].mkdir(parents=True, exist_ok=True)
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
    return env


# --- the window (concat-bku) ----------------------------------------------
# The window serves its API only when the Automation page says so; a scratch settings.json
# turns it on at a port the system picks, so it never meets the user's window on 7420.
WINDOW_SETTINGS = {"server": {"enabled": True, "listen": "127.0.0.1:0", "token": ""}}


def scratch_listing(home):
    """The automation.json the window under this scratch HOME wrote, or None."""
    for name in APP_FOLDERS:
        path = home / "Library" / "Application Support" / name / "automation.json"
        try:
            return json.loads(path.read_text())
        except (OSError, ValueError):
            continue
    return None


def command_of(pid):
    """The command line of a running process, or '' when there is none."""
    return subprocess.run(["ps", "-p", str(pid), "-o", "command="], capture_output=True, text=True).stdout.strip()


def window_start(binary, lay, nice, timeout=90, poll=0.25):
    """Start the window under the run's scratch HOME and wait until it lists its API.

    Returns the listing. Raises RuntimeError when the window exits first, does not list
    itself in time, or the user's own automation.json changed meanwhile."""
    env = isolated_env(lay)
    for name in APP_FOLDERS:  # the build picks one of the two names; both say the same
        folder = lay["HOME"] / "Library" / "Application Support" / name
        folder.mkdir(parents=True, exist_ok=True)
        (folder / "settings.json").write_text(json.dumps(WINDOW_SETTINGS))
    before = listing_mtime()
    argv = [str(binary)]
    if nice:
        argv = ["nice", "-n", str(nice)] + argv
    log = open(lay["EVIDENCE"] / "window.log", "ab")
    # Its own session, so it outlives this command until `window stop`.
    proc = subprocess.Popen(argv, env=env, stdin=subprocess.DEVNULL, stdout=log, stderr=log,
                            cwd=str(lay["WORK"]), start_new_session=True)
    log.close()
    (lay["RUN"] / "window.json").write_text(json.dumps({"pid": proc.pid, "binary": str(binary)}))
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        listing = scratch_listing(lay["HOME"])
        if listing and listing.get("pid") == proc.pid:
            if listing_mtime() != before:
                raise RuntimeError(f"the real automation.json changed: {before} -> {listing_mtime()}")
            return listing
        if proc.poll() is not None:
            raise RuntimeError(f"the window exited ({proc.returncode}) before listing its API; see {lay['EVIDENCE'] / 'window.log'}")
        time.sleep(poll)
    raise RuntimeError(f"the window (pid {proc.pid}) did not list its API within {timeout}s")


def is_window(command, binary):
    """Whether a command line is the window started from `binary` (an MCP client is not)."""
    return binary in command and "--mcp" not in command


def window_alive(run):
    """The pid of the window this run started, if it still runs that binary."""
    record = run / "window.json"
    if not record.exists():
        return None
    window = json.loads(record.read_text())
    return window["pid"] if is_window(command_of(window["pid"]), window["binary"]) else None


def window_stop(run, wait=15):
    """End the window this run started - only if its pid still runs the binary it started."""
    record = run / "window.json"
    if not record.exists():
        return f"no window recorded in {run}"
    window = json.loads(record.read_text())
    pid, command = window["pid"], command_of(window["pid"])
    record.unlink()
    if not command:
        return f"window {pid} already gone"
    if not is_window(command, window["binary"]):
        return f"left {pid} alone: not ours ({command})"
    os.kill(pid, signal.SIGTERM)
    deadline = time.monotonic() + wait
    while time.monotonic() < deadline and command_of(pid):
        time.sleep(0.2)
    if command_of(pid):
        os.kill(pid, signal.SIGKILL)
        return f"killed {pid} after {wait}s"
    return f"stopped {pid}"


class Session:
    """One `concat --mcp headless` process (or `--mcp window`, speaking to a window this
    helper started), spoken to over its stdin/stdout."""

    def __init__(self, binary, lay, nice, log_path, transcript_path, mode="headless"):
        env = isolated_env(lay)
        argv = [str(binary), "--mcp", mode]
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
        elif isinstance(current, (list, tuple)):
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


ENGINE_KEYS = ("exit", "logLacks")


def engine_failures(spec, exit_code, log_text):
    """What a journey's optional top-level `engine` block finds wrong once the session is closed:
    `exit` is the exit code the engine must have ended with, `logLacks` the strings its log must
    not contain. No block (None or empty), no check. An unknown key is a failure, so a typo cannot
    switch a check off."""
    if not spec:
        return []
    failures = [f"engine: unknown key {key!r} (known: {', '.join(ENGINE_KEYS)})" for key in spec if key not in ENGINE_KEYS]
    if "exit" in spec and exit_code != spec["exit"]:
        failures.append(f"engine: exit code {exit_code!r}, want {spec['exit']!r}")
    lacks = spec.get("logLacks", [])
    for text in [lacks] if isinstance(lacks, str) else lacks:
        if text in log_text:
            failures.append(f"engine: engine.log contains {text!r}")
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
        # A list, as JSON has it, so a journey reads `bbox.0`; None when nothing differs.
        "bbox": list(changed) if (changed := delta.point(lambda v: 255 if v > 8 else 0).getbbox()) else None,
        "insideMean": round(inside / n_in, 3) if n_in else None,
        "outsideMean": round(outside / n_out, 3) if n_out else None,
    }


# --- files placed into a run; fixtures that are downloaded or spoken ----------

def resolve_place(home, dest):
    """The absolute path that DEST (relative) names under `home`. ValueError if DEST is absolute,
    is `home` itself, or resolves outside it (a `..`, or a symlinked parent). Both sides are
    resolved, so macOS's /tmp -> /private/tmp cannot make a valid DEST look like an escape."""
    if os.path.isabs(dest):
        raise ValueError(f"DEST {dest!r} is an absolute path; give one relative to the run's home")
    base = Path(home).resolve()
    target = (base / dest).resolve()
    if target == base:
        raise ValueError(f"DEST {dest!r} is the home itself; name a file under it")
    if not target.is_relative_to(base):
        raise ValueError(f"DEST {dest!r} resolves to {target}, outside the run's home {base}")
    return target


def plan_places(specs, home):
    """Check every `--place SRC=DEST` before anything is written: [(SRC path, DEST, target path)]."""
    plan = []
    for spec in specs:
        src, _, dest = spec.partition("=")
        if not src or not dest:
            raise ValueError(f"--place {spec!r}: expected SRC=DEST")
        if not Path(src).is_file():
            raise ValueError(f"--place {spec!r}: SRC {src!r} is not an existing file")
        try:
            target = resolve_place(home, dest)
        except ValueError as error:
            raise ValueError(f"--place {spec!r}: {error}") from None
        if target.is_dir():
            raise ValueError(f"--place {spec!r}: DEST {dest!r} is an existing directory; name the file")
        plan.append((Path(src).resolve(), dest, target))
    return plan


def place_files(plan):
    """Copy each planned file into place (a real copy, never a link); the records for summary.json."""
    placed = []
    for src, dest, target in plan:
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(src, target)
        placed.append({"src": str(src), "dest": dest, "bytes": target.stat().st_size})
    return placed


def verify_file(path, size, sha256):
    """ValueError unless `path` is exactly `size` bytes with this SHA-256."""
    actual = Path(path).stat().st_size
    if actual != size:
        raise ValueError(f"{path} is {actual} bytes, want {size}")
    with open(path, "rb") as handle:
        digest = hashlib.file_digest(handle, "sha256").hexdigest()
    if digest != sha256.lower():
        raise ValueError(f"{path} has sha256 {digest}, want {sha256}")


def manifest_model(model_id, manifest=MANIFEST):
    """The `[[model]]` entry with this id in models/manifest.toml, the one place its file name,
    size, SHA-256 and upstream URL are kept. Like the engine, refuse an entry with no digest."""
    with open(manifest, "rb") as handle:
        models = tomllib.load(handle).get("model", [])
    for model in models:
        if model.get("id") == model_id:
            missing = [key for key in ("file", "bytes", "sha256", "upstream") if not model.get(key)]
            if missing:
                raise ValueError(f"{manifest}: model {model_id!r} has no {', '.join(missing)}")
            if Path(model["file"]).name != model["file"]:
                raise ValueError(f"{manifest}: model {model_id!r} file {model['file']!r} is not a bare file name")
            return model
    raise ValueError(f"{manifest}: no model with id {model_id!r}")


def download(url, part, limit):
    """Stream the https `url` into `part`; give up on a body longer than `limit` bytes."""
    if not url.startswith("https://"):
        raise ValueError(f"{url} is not an https URL")
    written = 0
    with urllib.request.urlopen(url, timeout=60) as reply, open(part, "wb") as out:
        while chunk := reply.read(1 << 20):
            written += len(chunk)
            if written > limit:
                raise ValueError(f"{url} sent more than the expected {limit} bytes")
            out.write(chunk)


def ensure_whisper(name, folder, fetch=download, manifest=MANIFEST):
    """Make `folder/<file>` the manifest's whisper-NAME model. A file whose size and SHA-256 already
    match is kept; otherwise it is fetched to `.part`, checked, and only then renamed into place
    (a bad `.part` is deleted and the call fails)."""
    if name not in WHISPER_DOWNLOADABLE:
        raise ValueError(f"whisper {name!r} is not downloadable here (allowed: {', '.join(WHISPER_DOWNLOADABLE)})")
    model = manifest_model(f"whisper-{name}", manifest)
    target = Path(folder) / model["file"]
    if target.exists():
        try:
            verify_file(target, model["bytes"], model["sha256"])
        except ValueError as error:
            print(f"replacing {target}: {error}")
        else:
            print(f"kept {target} (size and sha256 match the manifest; nothing downloaded)")
            return target
    part = target.with_name(target.name + ".part")
    target.parent.mkdir(parents=True, exist_ok=True)
    print(f"downloading {model['upstream']} -> {part}")
    try:
        fetch(model["upstream"], part, model["bytes"])
        verify_file(part, model["bytes"], model["sha256"])
    except BaseException:
        part.unlink(missing_ok=True)
        raise
    os.replace(part, target)
    print(f"made {target} ({model['bytes']} bytes, sha256 {model['sha256']})")
    return target


def speech_layout(texts, lengths):
    """Where each sentence sits in a clip, and how long the clip is: ([{text, start, end}], total)."""
    sentences, cursor = [], SPEECH_LEAD
    for text, length in zip(texts, lengths, strict=True):
        sentences.append({"text": text, "start": round(cursor, 3), "end": round(cursor + length, 3)})
        cursor += length + SPEECH_GAP
    return sentences, cursor - SPEECH_GAP + SPEECH_TAIL


def make_speech_clip(clip, folder, scratch):
    """Speak each sentence with `say`, join them with the fixed silences under a 320x180 @ 30 fps
    picture, and return the clip's speech.json record. Sentence lengths are measured with ffprobe."""
    wavs = []
    for index, text in enumerate(clip["sentences"], 1):
        spoken, wav = scratch / f"{clip['language']}{index}.aiff", scratch / f"{clip['language']}{index}.wav"
        said = subprocess.run(["say", "-v", clip["voice"], "-o", str(spoken), "--", text], check=False, capture_output=True, text=True)
        if said.returncode:
            die(f"say -v {clip['voice']} failed: {said.stderr.strip() or said.returncode}")
        subprocess.run(["nice", "-n", "19", "ffmpeg", "-v", "error", "-y", "-i", str(spoken),
                        "-ar", "48000", "-ac", "1", "-c:a", "pcm_s16le", str(wav)], check=True)
        wavs.append(wav)
    sentences, total = speech_layout(clip["sentences"], [ffprobe(wav)["duration"] for wav in wavs])
    unify = "aformat=sample_rates=48000:sample_fmts=fltp:channel_layouts=mono"
    chains = [f"anullsrc=r=48000:cl=mono,atrim=duration={SPEECH_LEAD},{unify}[s0]"]
    for index in range(len(wavs)):
        pause = SPEECH_TAIL if index == len(wavs) - 1 else SPEECH_GAP
        chains.append(f"[{index + 1}:a]{unify}[v{index}]")  # input 0 is the picture
        chains.append(f"anullsrc=r=48000:cl=mono,atrim=duration={pause},{unify}[s{index + 1}]")
    order = "[s0]" + "".join(f"[v{i}][s{i + 1}]" for i in range(len(wavs)))
    chains.append(f"{order}concat=n={2 * len(wavs) + 1}:v=0:a=1[a]")
    target = folder / clip["file"]
    argv = ["nice", "-n", "19", "ffmpeg", "-v", "error", "-y",
            "-f", "lavfi", "-i", f"testsrc2=size=320x180:rate=30:duration={total:.3f}"]
    for wav in wavs:
        argv += ["-i", str(wav)]
    argv += ["-filter_complex", ";".join(chains), "-map", "0:v", "-map", "[a]",
             "-c:v", "libx264", "-preset", "ultrafast", "-pix_fmt", "yuv420p", "-c:a", "aac", str(target)]
    subprocess.run(argv, check=True)
    probe = ffprobe(target)
    if "audio" not in probe["streams"]:
        die(f"{target} has no audio stream")
    return {"file": clip["file"], "voice": clip["voice"], "language": clip["language"],
            "duration": round(probe["duration"], 3), "sentences": sentences}


def make_speech(folder, force):
    """speech-zh.mp4, speech-en.mp4 and speech.json are one set: made together, kept together.
    speech.json is written last, so its presence means the whole set is there."""
    names = [clip["file"] for clip in SPEECH_CLIPS] + ["speech.json"]
    if not force and all((folder / name).exists() for name in names):
        for name in names:
            print(f"kept {folder / name}")
        return
    (folder / "speech.json").unlink(missing_ok=True)
    records = []
    with tempfile.TemporaryDirectory(dir=folder, prefix=".speech-") as scratch:
        for clip in SPEECH_CLIPS:
            records.append(make_speech_clip(clip, folder, Path(scratch)))
            print(f"made {folder / clip['file']}")
    (folder / "speech.json").write_text(json.dumps(records, indent=2, ensure_ascii=False) + "\n")
    print(f"made {folder / 'speech.json'}")


def load_speech(folder):
    """The parsed speech.json of a fixtures folder, which journeys read as `${SPEECH...}`; None
    when `fixtures --speech` has not made it."""
    path = Path(folder) / "speech.json"
    return json.loads(path.read_text()) if path.is_file() else None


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
    try:
        for name in args.whisper or []:
            ensure_whisper(name, folder / "models")
    except (ValueError, OSError, http.client.HTTPException) as error:
        die(f"--whisper: {error}")
    if args.speech:
        make_speech(folder, args.force)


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
    lay = run_layout(args.root, run_id, window=args.window)
    try:
        plan = plan_places(args.place or [], lay["HOME"])  # checked before anything is created
    except ValueError as error:
        die(str(error))
    evidence = lay["EVIDENCE"]
    evidence.mkdir(parents=True, exist_ok=True)
    if not (lay["FIXTURES"] / "a.mp4").exists():
        die(f"no fixtures in {lay['FIXTURES']}; run: {__file__} --root {args.root} fixtures")
    shutil.copy(args.journey, evidence / "journey.json")
    variables = {key: str(value) for key, value in lay.items()}
    try:
        speech = load_speech(lay["FIXTURES"])
    except (OSError, ValueError) as error:
        die(f"{lay['FIXTURES'] / 'speech.json'}: {error}")
    if speech is not None:
        variables["SPEECH"] = speech  # the parsed list, not text: ${SPEECH.[language=en].sentences.1.start}
    for pair in args.var or []:
        key, _, value = pair.partition("=")
        variables[key] = value
    scope = {"vars": variables, "steps": {}}
    try:
        placed = place_files(plan)
    except OSError as error:
        die(f"--place: {error}")
    for item in placed:
        print(f"placed {item['src']} -> home/{item['dest']} ({item['bytes']} bytes)")
    before = listing_mtime()
    log_path = evidence / "engine.log"
    log_start = log_path.stat().st_size if log_path.exists() else 0  # a reused --run-id appends to its log
    if args.window and window_alive(lay["RUN"]) is None:
        die(f"no window of run {run_id} is running; start one: {__file__} --root {args.root} window start --run-id {run_id}")
    session = Session(binary, lay, args.nice, log_path, evidence / "transcript.jsonl",
                      "window" if args.window else "headless")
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
    engine = journey.get("engine")
    log_text = log_path.read_bytes()[log_start:].decode(errors="replace") if engine else ""
    failures += engine_failures(engine, code, log_text)
    after = listing_mtime()
    if before != after:
        failures.append(f"the real automation.json changed: {before} -> {after}")
    app_support = scratch_app_support(lay["HOME"])
    failures += jev_failures(app_support, journey.get("usesJev") is True)
    summary = {"run": run_id, "journey": journey.get("name"), "exit": code,
               "realAutomationJsonMtime": [before, after], "failures": failures,
               "placed": placed, "scratchHomeAppSupport": app_support}
    (evidence / "summary.json").write_text(json.dumps(summary, indent=2))
    print(json.dumps(summary, indent=2))
    print(("PASS " if not failures else "FAIL ") + str(evidence))
    sys.exit(0 if not failures else 1)


def cmd_diff(args):
    box = [float(v) for v in args.box.split(",")] if args.box else None
    print(json.dumps(frame_diff(args.a, args.b, box), indent=2))


def cmd_window(args):
    if args.action == "stop":
        if not args.run_id:
            die("window stop needs --run-id")
        print(window_stop(Path(args.root) / args.run_id))
        return
    binary = check_bin(args.bin)
    run_id = args.run_id or f"window-{time.strftime('%Y%m%d-%H%M%S')}"
    lay = run_layout(args.root, run_id, window=True)
    try:
        listing = window_start(binary, lay, args.nice)
    except RuntimeError as error:
        print(window_stop(lay["RUN"]), file=sys.stderr)
        die(str(error))
    print(json.dumps({"run": run_id, "pid": listing["pid"], "address": listing.get("address")}))
    print(f"drive it: {__file__} --root {args.root} run JOURNEY.json --window --run-id {run_id}")
    print(f"end it:   {__file__} --root {args.root} window stop --run-id {run_id}")


def cmd_cleanup(args):
    root = Path(args.root)
    runs = [root / args.run_id] if args.run_id else [p for p in root.glob("*") if (p / "server.pid").exists() or (p / "home").exists() or (p / "window.json").exists()]
    for run in runs:
        if (run / "window.json").exists():
            print(window_stop(run))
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
    parser.add_argument("--root", default=DEFAULT_ROOT,
                        help="scratch + evidence root (env CONCAT_VERIFY_ROOT); goes before the subcommand")
    parser.add_argument("--bin", default=str(DEFAULT_BIN), help="concat executable (default: this checkout's quick build)")
    parser.add_argument("--nice", type=int, default=19, help="niceness for the engine process (0 to disable)")
    sub = parser.add_subparsers(dest="command", required=True)
    fixtures = sub.add_parser("fixtures")
    fixtures.add_argument("--force", action="store_true",
                          help="make a clip again even if present (a --whisper file whose sha256 matches is still kept)")
    fixtures.add_argument("--whisper", action="append", choices=WHISPER_DOWNLOADABLE, metavar="NAME",
                          help="also download this whisper model to fixtures/models, checked against models/manifest.toml "
                               f"(one of: {', '.join(WHISPER_DOWNLOADABLE)})")
    fixtures.add_argument("--speech", action="store_true",
                          help="also make speech-zh.mp4, speech-en.mp4 and speech.json with macOS `say` (all three or none)")
    sub.add_parser("doctor")
    run = sub.add_parser("run")
    run.add_argument("journey")
    run.add_argument("--run-id")
    run.add_argument("--var", action="append", help="KEY=VALUE, usable as ${KEY} in the journey")
    run.add_argument("--place", action="append", metavar="SRC=DEST",
                     help="copy the file SRC to DEST (relative to <run>/home) before the engine starts; repeatable")
    run.add_argument("--keep-going", action="store_true")
    run.add_argument("--window", action="store_true",
                     help="drive the window `window start --run-id` (same id) started, with --mcp window")
    window = sub.add_parser("window")
    window.add_argument("action", choices=("start", "stop"))
    window.add_argument("--run-id")
    diff = sub.add_parser("diff")
    diff.add_argument("a")
    diff.add_argument("b")
    diff.add_argument("--box", help="x,y,w,h as fractions of the frame")
    cleanup = sub.add_parser("cleanup")
    cleanup.add_argument("--run-id")
    args = parser.parse_args()
    if args.command != "diff":
        args.root = chosen_root(args.root)
    {"fixtures": cmd_fixtures, "doctor": cmd_doctor, "run": cmd_run, "diff": cmd_diff, "cleanup": cmd_cleanup,
     "window": cmd_window}[args.command](args)


if __name__ == "__main__":
    main()
