#!/usr/bin/env python3
"""Golden-reference regression check for Concat's export output.

  golden.py capture --bin BIN --out DIR      render every scenario, keep the answers
  golden.py compare --bin BIN --golden DIR   render again with BIN, judge against DIR

Every scenario (features/golden/S*.json) is built through the isolated
headless MCP engine of concat-verify.py (same isolation, same automation.json
guard) and exported LOSSLESSLY: export_start with crf 0 makes libx264 write
qp 0 ("High 4:4:4 Predictive", yuv420p), so the decoded planes are exactly what
the compositor handed the encoder. Comparing decoded planes therefore compares
the renderer, not encoder noise.

Checks per scenario (compare):
  format   codec/profile/pix_fmt/size/rate/colour + audio params equal; encoder
           is x264 lossless (a VideoToolbox fallback would be lossy and is named)
  timing   frame count, every video pts, durations equal (ffprobe packets)
  audio    md5 of decoded PCM (f32le) equal; if not, max |sample diff|
  frames   EVERY frame: PSNR(avg of planes) >= 50 dB and max |pixel diff| <= 2
           on Y, U and V (ffmpeg psnr + blend=difference/signalstats/bbox);
           failing frames are reported with time + bbox, and the event frames
           (overlay in/out +-1, fade/key midpoints, every second) are listed
  privacy  scenarios with a pixelate clip: region = pixels where golden differs
           from the "raw" render (the same doc with the pixelate clips removed);
           the candidate must stay at least 90 % as far from raw as golden is
           there, and at most 2 % of the region may match raw (leak)
  input    the saved project doc equals golden's (WARN only: an edit-tool change,
           not a renderer change)

With --codec prores-4444 (capture records it; compare reuses it) the export is
ProRes 4444 in a .mov instead: not lossless, but intra-only and deterministic,
so the same compositor output gives the same frames. It is the way to compare
across upstream 32945bca, after which H.264 is the platform's encoder alone and
no build can write x264 qp 0.

Golden dirs can hold the user's real footage (S1): keep them in scratch.
"""

import argparse
import contextlib
import copy
import hashlib
import importlib.util
import json
import math
import os
import platform
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
SKILL = HERE.parent
REPO = SKILL.parent.parent.parent
SCENARIOS = SKILL / "features" / "golden"

_spec = importlib.util.spec_from_file_location("concat_verify", HERE / "concat-verify.py")
cv = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(cv)

PSNR_MIN = 50.0
MAXDIFF_MAX = 2
PRIVACY_KEEP = 0.9
PRIVACY_LEAK_MAX = 0.02
PRIVACY_REGION_THRESHOLD = 16  # |golden - raw| (luma of the RGB diff) that counts as "redacted"
EXPORT_WAITS = 6
CODECS = {"h264": "export.mp4", "prores-4444": "export.mov"}
CODEC = "h264"


def export_name():
    return CODECS[CODEC]


def sh(argv, **kw):
    return subprocess.run(argv, capture_output=True, text=True, **kw)


def sha256(path, limit=None):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        while chunk := f.read(1 << 20):
            h.update(chunk)
    return h.hexdigest()


# --- scenarios -> journeys ---------------------------------------------------

def load_scenarios(folder, only):
    found = sorted(Path(folder).glob("S*.json"), key=lambda p: int(re.sub(r"\D", "", p.stem) or 0))
    out = [json.loads(p.read_text()) for p in found]
    if only:
        wanted = set(only.split(","))
        out = [s for s in out if s["id"] in wanted]
    if not out:
        cv.die(f"no scenarios in {folder} (only={only})")
    return out


def slice_project(doc, index, t0, length):
    """The clips of one timeline that overlap [t0, t0+length), shifted to 0
    (the same cut as bench3/slice_bench.py)."""
    doc = copy.deepcopy(doc)
    tl = doc["timelines"][index]
    t1 = t0 + length
    clips = []
    for c in tl["clips"]:
        start, end = c["start"], c["start"] + c["duration"]
        if end <= t0 or start >= t1:
            continue
        cut = max(0.0, t0 - start)
        c["start"] = max(start, t0) - t0
        c["duration"] = min(end, t1) - max(start, t0)
        if c["kind"] in ("video", "audio"):
            c["sourceStart"] = c.get("sourceStart", 0.0) + cut * c.get("speed", 1.0)
        c["fadeIn"] = min(c.get("fadeIn", 0.0), c["duration"])
        c["fadeOut"] = min(c.get("fadeOut", 0.0), c["duration"])
        clips.append(c)
    tl["clips"] = clips
    doc["timelines"] = [tl]
    doc["activeTimelineId"] = tl["id"]
    doc["clips"] = clips
    doc["tracks"] = tl["tracks"]
    doc["video"] = tl.get("video", doc.get("video"))
    return doc


def without_effect(doc, effect):
    """The doc with every clip that carries `effect` removed (the privacy 'raw')."""
    doc = copy.deepcopy(doc)

    def keep(c):
        return not any(e.get("id") == effect for e in c.get("videoEffects") or [])

    for tl in doc.get("timelines", []):
        tl["clips"] = [c for c in tl["clips"] if keep(c)]
    if "clips" in doc:
        doc["clips"] = [c for c in doc["clips"] if keep(c)]
    return doc


def export_steps(project, video):
    steps = [
        {"tool": "project_save", "args": {"path": project}},
        {"copy": f"{project}/concat.json", "to": "project.json"},
        {"tool": "export_start", "as": "job", "args": {
            "path": project, "output": "${WORK}/" + export_name(), "crf": 0, "preset": "ultrafast", "codec": CODEC,
            "width": video["width"], "height": video["height"], "rateNum": video["rateNum"], "rateDen": video["rateDen"]}},
    ]
    for i in range(EXPORT_WAITS):
        steps.append({"tool": "export_wait", "as": f"wait{i}", "timeout": 660, "progress": True,
                      "args": {"job": "${steps.job.job}", "timeoutSeconds": 600}})
    steps[-1]["expect"] = [{"path": "state", "eq": "done"}]
    return steps


def doc_journey(name, doc_path, video):
    """Open a prepared concat.json (copied into the run's evidence dir) and export it."""
    return {"name": name, "steps": [
        {"copy": str(doc_path), "to": "concat.json"},
        {"tool": "project_open", "args": {"path": "${EVIDENCE}"}},
    ] + export_steps("${EVIDENCE}", video)}


def scenario_journey(scen, scratch):
    video = scen["video"]
    if "slice" in scen:
        s = scen["slice"]
        source = Path(os.environ.get("GOLDEN_S1_SOURCE", s["source"]))
        if not source.is_file():
            raise FileNotFoundError(f"{scen['id']}: source project {source} is not there")
        doc = slice_project(json.loads(source.read_text()), s["timeline"], s["t0"], s["len"])
        doc_path = scratch / f"{scen['id']}-slice.json"
        doc_path.write_text(json.dumps(doc, ensure_ascii=False))
        return doc_journey(f"golden {scen['id']}", doc_path, video)
    return {"name": f"golden {scen['id']}: {scen['name']}",
            "steps": scen["steps"] + export_steps(scen["project"], video)}


def run_journey(binary, root, journey, run_id, scratch):
    """Run one journey through concat-verify (isolated engine); return
    (passed, evidence dir, work dir). The work dir is removed by cleanup()."""
    path = scratch / f"{run_id}.journey.json"
    path.write_text(json.dumps(journey, indent=1, ensure_ascii=False))
    ns = argparse.Namespace(bin=str(binary), journey=str(path), run_id=run_id, root=str(root),
                            nice=19, var=[], place=[], keep_going=False)
    code = 1
    log = scratch / f"{run_id}.log"
    with open(log, "w") as sink, contextlib.redirect_stdout(sink):
        try:
            cv.cmd_run(ns)
        except SystemExit as stop:
            code = stop.code
    if code != 0:
        print(log.read_text()[-3000:])
    lay = cv.run_layout(root, run_id)
    return code == 0, lay["EVIDENCE"], lay["WORK"]


def cleanup(root, run_id):
    with open(os.devnull, "w") as sink, contextlib.redirect_stdout(sink), contextlib.suppress(SystemExit):
        cv.cmd_cleanup(argparse.Namespace(root=str(root), run_id=run_id))


def render(binary, root, journey, run_id, scratch, dest):
    """Journey -> dest/<export.mp4, project.json>; raises on failure."""
    ok, evidence, work = run_journey(binary, root, journey, run_id, scratch)
    mp4 = work / export_name()
    if not ok or not mp4.exists():
        cleanup(root, run_id)
        raise RuntimeError(f"render {run_id} failed; evidence {evidence}")
    dest.mkdir(parents=True, exist_ok=True)
    shutil.move(str(mp4), dest / export_name())
    shutil.copy(evidence / "project.json", dest / "project.json")
    cleanup(root, run_id)
    return evidence


# --- measurements --------------------------------------------------------------

def probe_format(mp4):
    data = json.loads(sh(["ffprobe", "-v", "error", "-show_format", "-show_streams", "-of", "json", str(mp4)],
                         check=True).stdout)
    keys_v = ("codec_name", "profile", "pix_fmt", "width", "height", "r_frame_rate", "avg_frame_rate", "time_base",
              "color_range", "color_space", "color_transfer", "color_primaries", "field_order", "sample_aspect_ratio")
    keys_a = ("codec_name", "profile", "sample_rate", "channels", "channel_layout", "sample_fmt", "time_base")
    out = {"streams": [s["codec_type"] for s in data["streams"]]}
    for s in data["streams"]:
        keys = keys_v if s["codec_type"] == "video" else keys_a if s["codec_type"] == "audio" else ()
        out.setdefault(s["codec_type"], {k: s.get(k) for k in keys})
    out["encoder"] = x264_settings(mp4)
    if CODEC == "prores-4444" and out.get("video", {}).get("codec_name") == "prores":
        out["encoder"] = {"prores": True, "lossless": False, "deterministic": True}
    return out


def exact_enough(encoder):
    return bool(encoder.get("lossless") or encoder.get("deterministic"))


def x264_settings(mp4):
    with open(mp4, "rb") as f:
        head = f.read(8 << 20)
    at = head.find(b"x264 - core")
    if at < 0:
        return {"x264": False}
    sei = head[at:at + 4000].split(b"\x00")[0].decode("latin-1")
    qp = re.search(r"\bqp=(\d+)", sei)
    crf = re.search(r"\bcrf=([0-9.]+)", sei)
    return {"x264": True, "lossless": bool(qp and qp.group(1) == "0") or bool(crf and float(crf.group(1)) == 0.0),
            "rc": (qp and f"qp={qp.group(1)}") or (crf and f"crf={crf.group(1)}")}


def probe_timing(mp4):
    def packets(stream):
        out = sh(["ffprobe", "-v", "error", "-select_streams", stream, "-show_entries",
                  "packet=pts,duration", "-of", "csv=p=0", str(mp4)], check=True).stdout
        rows = [r.split(",") for r in out.split() if r]
        return sorted(int(r[0]) for r in rows if r[0] not in ("", "N/A")), sum(int(r[1]) for r in rows if len(r) > 1 and r[1].isdigit())

    vpts, vdur = packets("v:0")
    fmt = json.loads(sh(["ffprobe", "-v", "error", "-show_entries", "format=duration:stream=codec_type,duration,time_base",
                         "-of", "json", str(mp4)], check=True).stdout)
    return {"frames": len(vpts), "videoPts": vpts, "videoPacketDuration": vdur,
            "formatDuration": fmt["format"].get("duration"),
            "streamDurations": {s["codec_type"]: s.get("duration") for s in fmt["streams"]},
            "videoTimeBase": next(s.get("time_base") for s in fmt["streams"] if s["codec_type"] == "video")}


def audio_pcm(mp4, out_raw=None):
    """md5 + sample count of the first audio stream decoded to f32le."""
    proc = subprocess.run(["nice", "-n", "19", "ffmpeg", "-v", "error", "-i", str(mp4), "-map", "0:a:0",
                           "-f", "f32le", "-acodec", "pcm_f32le", "-"], capture_output=True)
    if proc.returncode != 0:
        return {"present": False, "error": proc.stderr.decode()[-300:]}
    pcm = proc.stdout
    if out_raw:
        Path(out_raw).write_bytes(pcm)
    return {"present": True, "md5": hashlib.md5(pcm).hexdigest(), "floats": len(pcm) // 4}


def pcm_max_diff(a_path, b_bytes):
    import array
    a, b = array.array("f"), array.array("f")
    a.frombytes(Path(a_path).read_bytes())
    b.frombytes(b_bytes)
    n = min(len(a), len(b))
    worst = max((abs(a[i] - b[i]) for i in range(n)), default=0.0)
    return {"maxAbsDiff": worst, "lengths": [len(a), len(b)]}


def frame_metrics(test, golden, workdir):
    """Per-frame PSNR and max |diff| per plane + luma bbox of the diff (>2), decoded planes."""
    psnr_log = workdir / "psnr.log"
    stat_log = workdir / "diffstats.log"
    for p in (psnr_log, stat_log):
        p.unlink(missing_ok=True)
    graph = (f"[0:v]split=2[a0][a1];[1:v]split=2[b0][b1];"
             f"[a0][b0]psnr=stats_file='{psnr_log}'[p];"
             f"[a1][b1]blend=all_mode=difference,signalstats,bbox=min_val={MAXDIFF_MAX + 1},"
             f"metadata=mode=print:file='{stat_log}'[d]")
    proc = sh(["nice", "-n", "19", "ffmpeg", "-v", "error", "-nostdin", "-i", str(test), "-i", str(golden),
               "-filter_complex", graph, "-map", "[p]", "-f", "null", "-", "-map", "[d]", "-f", "null", "-"])
    if proc.returncode != 0:
        raise RuntimeError("ffmpeg compare failed: " + proc.stderr[-800:])
    frames = {}
    for line in psnr_log.read_text().splitlines():
        kv = dict(item.split(":", 1) for item in line.split() if ":" in item)
        n = int(kv["n"]) - 1
        frames[n] = {"psnr": float(kv["psnr_avg"]) if kv["psnr_avg"] != "inf" else math.inf,
                     "mse": float(kv["mse_avg"])}
    current = None
    for line in stat_log.read_text().splitlines():
        if line.startswith("frame:"):
            current = int(line.split()[0].split(":")[1])
            frames.setdefault(current, {})
            continue
        key, _, value = line.partition("=")
        if current is None:
            continue
        short = key.split(".")[-1]
        if key.startswith("lavfi.signalstats.") and short in ("YMAX", "UMAX", "VMAX"):
            frames[current][short] = int(float(value))
        elif key.startswith("lavfi.bbox.") and short in ("x1", "y1", "x2", "y2"):
            frames[current].setdefault("bbox", {})[short] = int(value)
    out = []
    for n in sorted(frames):
        f = frames[n]
        maxdiff = max(f.get("YMAX", 0), f.get("UMAX", 0), f.get("VMAX", 0))
        ok = f.get("psnr", 0) >= PSNR_MIN and maxdiff <= MAXDIFF_MAX
        b = f.get("bbox")
        out.append({"n": n, "psnr": f.get("psnr"), "maxDiff": maxdiff,
                    "planesMax": [f.get("YMAX"), f.get("UMAX"), f.get("VMAX")],
                    "bbox": [b["x1"], b["y1"], b["x2"], b["y2"]] if b else None, "ok": ok})
    return out


def extract_frames(mp4, indices, folder, prefix):
    """Decode the given frame indices to RGB PNGs: folder/<prefix>-NNNNN.png."""
    folder.mkdir(parents=True, exist_ok=True)
    indices = sorted(set(indices))
    if not indices:
        return {}
    tmp = folder / f".{prefix}-tmp"
    shutil.rmtree(tmp, ignore_errors=True)
    tmp.mkdir()
    expr = "+".join(f"eq(n\\,{n})" for n in indices)
    sh(["nice", "-n", "19", "ffmpeg", "-v", "error", "-nostdin", "-i", str(mp4), "-vf", f"select='{expr}'",
        "-fps_mode", "passthrough", str(tmp / "%05d.png")], check=True)
    made = sorted(tmp.glob("*.png"))
    if len(made) != len(indices):
        raise RuntimeError(f"{mp4}: asked for {len(indices)} frames, decoded {len(made)}")
    out = {}
    for n, png in zip(indices, made):
        target = folder / f"{prefix}-{n:05d}.png"
        png.replace(target)
        out[n] = target
    shutil.rmtree(tmp, ignore_errors=True)
    return out


def diff_image(a, b, out=None):
    from PIL import Image, ImageChops
    first, second = Image.open(a).convert("RGB"), Image.open(b).convert("RGB")
    delta = ImageChops.difference(first, second)
    mask = delta.convert("L").point(lambda v: 255 if v > MAXDIFF_MAX else 0)
    if out:
        delta.point(lambda v: min(255, v * 16)).save(out)
    return mask.getbbox()


# --- event frames --------------------------------------------------------------

def event_frames(doc, video, total):
    """Frames worth looking at: each clip's first/last frame +-1, fade and
    key midpoints, every second. Returns {frame: [reasons]}."""
    fps = video["rateNum"] / video["rateDen"]
    events = {}

    def add(t, why, exact=False):
        n = math.ceil(t * fps - 1e-6) if not exact else int(round(t * fps))
        if 0 <= n < total:
            events.setdefault(n, []).append(why)

    tl = next((t for t in doc.get("timelines", []) if t.get("id") == doc.get("activeTimelineId")), None) or doc["timelines"][0]
    for c in tl["clips"]:
        s, e, cid = c["start"], c["start"] + c["duration"], c["id"]
        label = f"{c['kind']} {cid}"
        first, end = math.ceil(s * fps - 1e-6), math.ceil(e * fps - 1e-6)
        for n, why in ((first - 1, "before in"), (first, "in"), (end - 1, "last"), (end, "after out")):
            if 0 <= n < total:
                events.setdefault(n, []).append(f"{label} {why}")
        if c.get("fadeIn"):
            add(s + c["fadeIn"] / 2, f"{label} fade-in mid")
        if c.get("fadeOut"):
            add(e - c["fadeOut"] / 2, f"{label} fade-out mid")
        keys = {}
        for k in c.get("keys") or []:
            keys.setdefault(k["property"], []).append(k["at"])
        for prop, ats in keys.items():
            ats = sorted(ats)
            for a, b in zip(ats, ats[1:]):
                add(s + (a + b) / 2 * c["duration"], f"{label} {prop} key mid")
        tr = c.get("transitionIn")
        if tr:
            add(s + tr.get("duration", 0) / 2, f"{label} transition mid")
    for sec in range(int(total / fps) + 1):
        add(sec, f"t={sec}s", exact=True)
    return {n: events[n] for n in sorted(events)}


# --- privacy ---------------------------------------------------------------------

def pixelate_windows(doc, effect, video, total):
    fps = video["rateNum"] / video["rateDen"]
    tl = next((t for t in doc.get("timelines", []) if t.get("id") == doc.get("activeTimelineId")), None) or doc["timelines"][0]
    frames = set()
    for c in tl["clips"]:
        if any(e.get("id") == effect for e in c.get("videoEffects") or []):
            a, b = math.ceil(c["start"] * fps), math.ceil((c["start"] + c["duration"]) * fps) - 1
            step = max(1, int(fps / 2))
            frames.update(n for n in range(a, b + 1, step) if 0 <= n < total)
            if 0 <= b < total:
                frames.add(b)
    return sorted(frames)


def privacy_measure(golden_png, raw_png, test_png):
    from PIL import Image, ImageChops, ImageStat
    g, r = Image.open(golden_png).convert("RGB"), Image.open(raw_png).convert("RGB")
    t = Image.open(test_png).convert("RGB") if test_png else g
    dg = ImageChops.difference(g, r).convert("L")
    region = dg.point(lambda v: 255 if v > PRIVACY_REGION_THRESHOLD else 0)
    pixels = ImageStat.Stat(region).sum[0] / 255
    if pixels == 0:
        return {"regionPixels": 0}
    dt = ImageChops.difference(t, r).convert("L")
    leak = ImageChops.multiply(dt.point(lambda v: 255 if v <= 2 else 0), region)
    return {"regionPixels": int(pixels), "bbox": region.getbbox(),
            "goldenDist": round(ImageStat.Stat(dg, region).mean[0], 3),
            "testDist": round(ImageStat.Stat(dt, region).mean[0], 3),
            "leakFraction": round(ImageStat.Stat(leak).sum[0] / 255 / pixels, 5)}


# --- capture -------------------------------------------------------------------

def machine():
    def sysctl(k):
        out = sh(["sysctl", "-n", k])
        return out.stdout.strip() if out.returncode == 0 else None
    return {"model": sysctl("hw.model"), "cpu": sysctl("machdep.cpu.brand_string"), "os": platform.platform(),
            "ffmpeg": sh(["ffmpeg", "-version"]).stdout.splitlines()[0]}


def ensure_fixtures(root, binary):
    fixtures = Path(root) / "fixtures"
    if not (fixtures / "a.mp4").exists():
        cv.cmd_fixtures(argparse.Namespace(root=str(root), force=False))
    long1080 = fixtures / "long1080.mp4"
    if not long1080.exists():
        # The same command as docs/research/2026-10-24-ai-ops/bench/export-bench.py.
        subprocess.run(["nice", "-n", "19", "ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i",
                        "testsrc2=size=1920x1080:rate=30:duration=60", "-f", "lavfi", "-i",
                        "sine=frequency=440:duration=60", "-c:v", "libx264", "-preset", "ultrafast",
                        "-c:a", "aac", "-shortest", str(long1080)], check=True)
    return fixture_digests(fixtures)


def fixture_digests(fixtures):
    """The golden's inputs by name and hash: every .mp4 of the fixtures folder but the speech
    clips `fixtures --speech` makes, which no golden case reads, so making them for a journey
    does not stop `compare`."""
    speech = {clip["file"] for clip in cv.SPEECH_CLIPS}
    return {p.name: sha256(p) for p in sorted(Path(fixtures).glob("*.mp4")) if p.name not in speech}


def run_header(binary, root):
    head = sh(["git", "-C", str(REPO), "log", "-1", "--format=%H"]).stdout.strip()
    return {"binary": str(binary), "binarySha256": sha256(binary),
            "version": sh([str(binary), "--version"]).stdout.strip(), "headCommit": head,
            "machine": machine(), "when": time.strftime("%Y-%m-%dT%H:%M:%S%z"), "root": str(root)}


def measure(mp4, folder):
    fmt = probe_format(mp4)
    timing = probe_timing(mp4)
    audio = audio_pcm(mp4, folder / "audio.f32le")
    return fmt, timing, audio


def cmd_capture(args):
    binary = cv.check_bin(args.bin)
    out = Path(args.out).resolve()
    if str(out).startswith(str(REPO)):
        cv.die("golden output holds user footage (S1): put it in scratch, not the repo")
    out.mkdir(parents=True, exist_ok=True)
    root = Path(args.root)
    scratch = out / ".scratch"
    scratch.mkdir(exist_ok=True)
    manifest = {"kind": "concat-golden", "codec": CODEC, "thresholds": {"psnrMin": PSNR_MIN, "maxDiff": MAXDIFF_MAX,
                "privacyKeep": PRIVACY_KEEP, "privacyLeakMax": PRIVACY_LEAK_MAX},
                **run_header(binary, root), "fixtures": ensure_fixtures(root, binary), "scenarios": {}}
    previous = out / "manifest.json"
    if args.only and previous.exists():
        # A partial capture adds to the golden made by the same binary.
        old = json.loads(previous.read_text())
        if (old["binarySha256"] != manifest["binarySha256"] or old["fixtures"] != manifest["fixtures"]
                or old.get("codec", "h264") != CODEC):
            cv.die("--only into a golden captured with another binary or other fixtures: use a new --out")
        manifest["scenarios"] = old["scenarios"]
    stamp = time.strftime("%H%M%S")
    for scen in load_scenarios(args.scenarios, args.only):
        sid = scen["id"]
        folder = out / sid
        shutil.rmtree(folder, ignore_errors=True)
        folder.mkdir(parents=True)
        (folder / "scenario.json").write_text(json.dumps(scen, indent=1, ensure_ascii=False))
        print(f"== capture {sid}: {scen['name']}", flush=True)
        t0 = time.time()
        render(binary, root, scenario_journey(scen, scratch), f"golden-cap-{sid}-{stamp}", scratch, folder)
        mp4 = folder / export_name()
        fmt, timing, audio = measure(mp4, folder)
        if not exact_enough(fmt["encoder"]):
            cv.die(f"{sid}: export is not x264 lossless ({fmt['encoder']}); golden would carry encoder noise")
        doc = json.loads((folder / "project.json").read_text())
        events = event_frames(doc, scen["video"], timing["frames"])
        pngs = extract_frames(mp4, list(events), folder / "frames", "golden")
        entry = {"format": fmt, "timing": {k: v for k, v in timing.items() if k != "videoPts"},
                 "audio": audio, "events": {str(n): why for n, why in events.items()},
                 "renderSeconds": round(time.time() - t0, 1), "exportBytes": mp4.stat().st_size}
        (folder / "timing.json").write_text(json.dumps(timing))
        if scen.get("privacy"):
            effect = scen["privacy"]["effect"]
            raw_doc = folder / "raw-project.json"
            raw_doc.write_text(json.dumps(without_effect(doc, effect), ensure_ascii=False))
            raw_dir = folder / "raw"
            render(binary, root, doc_journey(f"golden {sid} raw (no {effect})", raw_doc, scen["video"]),
                   f"golden-raw-{sid}-{stamp}", scratch, raw_dir)
            frames = pixelate_windows(doc, effect, scen["video"], timing["frames"])
            g = extract_frames(mp4, frames, folder / "privacy", "golden")
            r = extract_frames(raw_dir / export_name(), frames, folder / "privacy", "raw")
            rows = {n: privacy_measure(g[n], r[n], None) for n in frames if n in g and n in r}
            empty = [n for n, row in rows.items() if not row["regionPixels"]]
            if empty:
                cv.die(f"{sid}: golden shows no redaction against raw at frames {empty[:10]}: the mosaic is missing")
            entry["privacy"] = {"effect": effect, "frames": {str(n): row for n, row in rows.items()}}
        manifest["scenarios"][sid] = entry
        print(f"   {sid}: {timing['frames']} frames, {len(events)} event frames ({len(pngs)} PNG), "
              f"{entry['renderSeconds']} s", flush=True)
        (out / "manifest.json").write_text(json.dumps(manifest, indent=1, ensure_ascii=False))
    shutil.rmtree(scratch, ignore_errors=True)
    print(f"GOLDEN {out}")


# --- compare -------------------------------------------------------------------

def compare_scenario(binary, root, scen, golden_dir, out_dir, scratch, stamp):
    sid = scen["id"]
    gold = json.loads((golden_dir / "manifest.json").read_text())["scenarios"].get(sid)
    gfolder = golden_dir / sid
    result = {"id": sid, "name": scen["name"], "checks": {}, "warnings": []}
    if gold is None:
        result["checks"]["golden"] = {"pass": False, "why": "no golden for this scenario"}
        return result
    folder = out_dir / sid
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    t0 = time.time()
    evidence = render(binary, root, scenario_journey(scen, scratch), f"golden-cmp-{sid}-{stamp}", scratch, folder)
    result["renderSeconds"] = round(time.time() - t0, 1)
    mp4 = folder / export_name()
    fmt, timing, audio = measure(mp4, folder)

    # input sanity (WARN only)
    gdoc = json.loads((gfolder / "project.json").read_text())
    tdoc = json.loads((folder / "project.json").read_text())
    for d in (gdoc, tdoc):
        for tl in d.get("timelines", []):
            tl.pop("name", None)
    same_input = json.dumps(_strip_runs(gdoc), sort_keys=True) == json.dumps(_strip_runs(tdoc), sort_keys=True)
    if not same_input:
        result["warnings"].append("saved project doc differs from golden's (edit tools changed, not the renderer)")

    # format
    gfmt = gold["format"]
    fmt_diff = {k: [gfmt.get(k), fmt.get(k)] for k in ("streams", "video", "audio") if gfmt.get(k) != fmt.get(k)}
    lossless = exact_enough(fmt["encoder"])
    result["checks"]["format"] = {"pass": not fmt_diff and bool(lossless), "diff": fmt_diff,
                                  "encoder": fmt["encoder"],
                                  **({} if lossless else {"why": f"candidate export is not exact for {CODEC}: frame checks would see encoder noise"})}

    # timing
    gtim = json.loads((gfolder / "timing.json").read_text())
    tdiff = {}
    for k in ("frames", "videoPacketDuration", "formatDuration", "streamDurations", "videoTimeBase"):
        if gtim.get(k) != timing.get(k):
            tdiff[k] = [gtim.get(k), timing.get(k)]
    if gtim["videoPts"] != timing["videoPts"]:
        firsts = [i for i, (a, b) in enumerate(zip(gtim["videoPts"], timing["videoPts"])) if a != b][:5]
        tdiff["videoPts"] = {"firstMismatchIndex": firsts, "counts": [len(gtim["videoPts"]), len(timing["videoPts"])]}
    result["checks"]["timing"] = {"pass": not tdiff, "diff": tdiff, "frames": timing["frames"]}

    # audio
    gaud = gold["audio"]
    apass = gaud.get("present") == audio.get("present") and gaud.get("md5") == audio.get("md5")
    acheck = {"pass": apass, "golden": gaud, "candidate": audio}
    if not apass and audio.get("present") and (gfolder / "audio.f32le").exists():
        acheck.update(pcm_max_diff(gfolder / "audio.f32le", (folder / "audio.f32le").read_bytes()))
    result["checks"]["audio"] = acheck

    # frames
    fps = scen["video"]["rateNum"] / scen["video"]["rateDen"]
    metrics = frame_metrics(mp4, gfolder / export_name(), folder)
    bad = [m for m in metrics if not m["ok"]]
    events = {int(n): why for n, why in gold["events"].items()}
    by_n = {m["n"]: m for m in metrics}
    event_rows = [{"n": n, "t": round(n / fps, 4), "why": why, "ok": by_n.get(n, {}).get("ok", False),
                   "psnr": _num(by_n.get(n, {}).get("psnr")), "maxDiff": by_n.get(n, {}).get("maxDiff")}
                  for n, why in events.items()]
    shown = sorted({m["n"] for m in bad if m["n"] in events} | {m["n"] for m in bad[:12]})
    details = []
    if shown:
        tp = extract_frames(mp4, shown, folder / "fail", "candidate")
        for n in shown:
            gp = gfolder / "frames" / f"golden-{n:05d}.png"
            if not gp.exists():
                gp = extract_frames(gfolder / export_name(), [n], folder / "fail", "golden").get(n)
            rgb_bbox = diff_image(gp, tp[n], folder / "fail" / f"diff-{n:05d}.png") if gp and n in tp else None
            m = by_n[n]
            details.append({"n": n, "t": round(n / fps, 4), "psnr": _num(m["psnr"]), "maxDiff": m["maxDiff"],
                            "planesMax": m["planesMax"], "lumaBbox": m["bbox"], "rgbBbox": rgb_bbox,
                            "events": events.get(n, []), "diffPng": str(folder / "fail" / f"diff-{n:05d}.png")})
    result["checks"]["frames"] = {
        "pass": not bad and len(metrics) == gold["timing"]["frames"],
        "compared": len(metrics), "failing": len(bad),
        "failingTimes": [round(m["n"] / fps, 4) for m in bad][:60],
        "minPsnr": _num(min((m["psnr"] for m in metrics), default=None)),
        "maxDiff": max((m["maxDiff"] for m in metrics), default=None),
        "identicalFrames": sum(1 for m in metrics if m["maxDiff"] == 0),
        "unionBbox": _union([m["bbox"] for m in bad if m["bbox"]]),
        "details": details, "events": event_rows}

    # privacy
    if gold.get("privacy"):
        rows = {}
        frames = [int(n) for n in gold["privacy"]["frames"]]
        tp = extract_frames(mp4, frames, folder / "privacy", "candidate")
        for n in frames:
            g = gfolder / "privacy" / f"golden-{n:05d}.png"
            r = gfolder / "privacy" / f"raw-{n:05d}.png"
            if n not in tp:
                rows[n] = {"pass": False, "why": "frame missing in candidate"}
                continue
            row = privacy_measure(g, r, tp[n])
            row["pass"] = (row["regionPixels"] > 0 and row["testDist"] >= PRIVACY_KEEP * row["goldenDist"]
                           and row["leakFraction"] <= PRIVACY_LEAK_MAX)
            row["t"] = round(n / fps, 4)
            rows[n] = row
        worst = min(rows.values(), key=lambda r: r.get("testDist", 0) / max(r.get("goldenDist", 1e-9), 1e-9))
        result["checks"]["privacy"] = {"pass": all(r["pass"] for r in rows.values()), "frames": len(rows),
                                       "failing": [{"n": n, **r} for n, r in rows.items() if not r["pass"]][:20],
                                       "worst": worst}
    result["evidence"] = str(evidence)
    result["pass"] = all(c["pass"] for c in result["checks"].values())
    return result


def _strip_runs(doc):
    text = json.dumps(doc, ensure_ascii=False)
    text = re.sub(r"/[^\"]*/(golden-(cap|cmp|raw)-[^/\"]+)/(work|evidence)", "<RUN>", text)
    return json.loads(text)


def _num(v):
    if v is None:
        return None
    return "inf" if v == math.inf else round(v, 3)


def _union(boxes):
    if not boxes:
        return None
    return [min(b[0] for b in boxes), min(b[1] for b in boxes), max(b[2] for b in boxes), max(b[3] for b in boxes)]


def summary_lines(report):
    lines = [f"golden compare: {'PASS' if report['pass'] else 'FAIL'}  candidate {report['binary']}",
             f"  golden {report['golden']} (captured with {report['goldenBinary']})"]
    for r in report["scenarios"]:
        lines.append(f"{r['id']} {'PASS' if r.get('pass') else 'FAIL'}  {r['name']}")
        for name, c in r["checks"].items():
            extra = ""
            if name == "frames":
                extra = (f"{c['compared']} frames, {c['failing']} failing, min PSNR {c['minPsnr']}, "
                         f"max diff {c['maxDiff']}, identical {c['identicalFrames']}")
                if c["failing"]:
                    extra += f"; at t={c['failingTimes'][:8]} bbox {c['unionBbox']}"
                    for d in c["details"][:6]:
                        extra += f"\n      t={d['t']} psnr {d['psnr']} maxDiff {d['maxDiff']} rgbBbox {d['rgbBbox']} {d['events'][:3]}"
            elif name == "timing":
                extra = f"{c['frames']} frames" + (f"; diff {json.dumps(c['diff'])[:300]}" if c["diff"] else "")
            elif name == "audio":
                extra = f"md5 {c['candidate'].get('md5')}" + ("" if c["pass"] else f" vs {c['golden'].get('md5')} maxAbsDiff {c.get('maxAbsDiff')}")
            elif name == "format":
                extra = (f"encoder {c['encoder'].get('rc')}" + (f"; diff {json.dumps(c['diff'])[:300]}" if c["diff"] else "")
                         + (f"; {c['why']}" if c.get("why") else ""))
            elif name == "privacy":
                w = c["worst"]
                extra = (f"{c['frames']} frames; worst t={w.get('t')} candidate dist {w.get('testDist')} vs golden "
                         f"{w.get('goldenDist')}, leak {w.get('leakFraction')}, region bbox {w.get('bbox')}")
            else:
                extra = c.get("why", "")
            lines.append(f"  {name:8s} {'PASS' if c['pass'] else 'FAIL'}  {extra}")
        for w in r.get("warnings", []):
            lines.append(f"  WARN     {w}")
    return lines


def cmd_compare(args):
    binary = cv.check_bin(args.bin)
    golden = Path(args.golden).resolve()
    manifest = json.loads((golden / "manifest.json").read_text())
    global CODEC
    CODEC = manifest.get("codec", "h264")
    root = Path(args.root)
    stamp = time.strftime("%Y%m%d-%H%M%S")
    out = Path(args.out).resolve() if args.out else golden.parent / f"compare-{golden.name}-{stamp}"
    out.mkdir(parents=True, exist_ok=True)
    scratch = out / ".scratch"
    scratch.mkdir(exist_ok=True)
    fixtures = ensure_fixtures(root, binary)
    report = {**run_header(binary, root), "golden": str(golden), "goldenBinary": manifest["binary"],
              "goldenBinarySha256": manifest["binarySha256"], "scenarioDir": str(Path(args.scenarios).resolve()),
              "scenarios": []}
    if fixtures != manifest["fixtures"]:
        cv.die(f"fixtures differ from the golden's ({fixtures} vs {manifest['fixtures']}): recapture golden")
    for scen in load_scenarios(args.scenarios, args.only):
        print(f"== compare {scen['id']}: {scen['name']}", flush=True)
        try:
            r = compare_scenario(binary, root, scen, golden, out, scratch, stamp)
        except Exception as error:  # a crash is a failed scenario, not a dead report
            r = {"id": scen["id"], "name": scen["name"], "pass": False,
                 "checks": {"run": {"pass": False, "why": f"{type(error).__name__}: {error}"}}}
        report["scenarios"].append(r)
        print("\n".join(summary_lines({**report, "pass": r.get("pass")})[2:]), flush=True)
        if not args.keep_video and r.get("pass"):
            (out / scen["id"] / export_name()).unlink(missing_ok=True)
    report["pass"] = all(r.get("pass") for r in report["scenarios"])
    (out / "report.json").write_text(json.dumps(report, indent=1, ensure_ascii=False))
    text = "\n".join(summary_lines(report))
    (out / "summary.txt").write_text(text + "\n")
    shutil.rmtree(scratch, ignore_errors=True)
    print("\n" + text)
    print(("PASS " if report["pass"] else "FAIL ") + str(out / "report.json"))
    sys.exit(0 if report["pass"] else 1)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--root", default=cv.DEFAULT_ROOT,
                        help="concat-verify scratch root (fixtures, runs; env CONCAT_VERIFY_ROOT); before the subcommand")
    sub = parser.add_subparsers(dest="command", required=True)
    cap = sub.add_parser("capture")
    cap.add_argument("--bin", required=True)
    cap.add_argument("--out", required=True)
    cap.add_argument("--codec", choices=sorted(CODECS), default="h264",
                     help="h264 = x264 qp 0 (builds before 32945bca); prores-4444 = deterministic, any build")
    cmp_ = sub.add_parser("compare")
    cmp_.add_argument("--bin", required=True)
    cmp_.add_argument("--golden", required=True)
    cmp_.add_argument("--out", help="report dir (default: <golden>/../compare-<name>-<stamp>)")
    cmp_.add_argument("--keep-video", action="store_true", help="keep the candidate export even when it passes")
    for p in (cap, cmp_):
        p.add_argument("--scenarios", default=str(SCENARIOS), help="scenario dir (default: features/golden)")
        p.add_argument("--only", help="comma list of scenario ids, e.g. S2,S3")
    args = parser.parse_args()
    args.root = cv.chosen_root(args.root)
    global CODEC
    CODEC = getattr(args, "codec", None) or CODEC
    {"capture": cmd_capture, "compare": cmd_compare}[args.command](args)


if __name__ == "__main__":
    main()
