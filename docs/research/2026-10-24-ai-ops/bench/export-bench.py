#!/usr/bin/env python3
"""Export-performance benchmark for a Concat binary (bd concat-egy.1.1).

Runs isolated headless exports through the verify-concat helper
(`.claude/skills/verify-concat/scripts/concat-verify.py --bin <bin> run <journey>`),
samples the engine process with `ps` while it runs, and reports per case:
wall time of the export (export_start request -> export_wait reply that says
"done"), frames, fps, and the engine's average CPU% over that window.

Cases:
  synthetic  60 s 1920x1080 30 fps testsrc2 + 440 Hz sine (long1080.mp4, made
             with ffmpeg in the helper's fixtures dir if missing). Reproducible
             by anyone.
  realistic  a --seconds long segment (default 180 s) of a real recording,
             source in-point --in-point (default 600 s), plus one effect layer
             (concat.pixelate) over the middle half of it.

Both export 1920x1080 30 fps H.264 with the default preset (no `preset`
argument, i.e. what export_start defaults to) and default crf.

Never touches the user's running Concat: every run is a fresh
`concat --mcp headless` under a scratch HOME (see verify-concat SKILL.md).
The engine runs at `nice -n 19` (the helper's default), so numbers are only
comparable when the machine is otherwise idle; the script records the 1-min
load average before each case for that reason.

Usage:
  export-bench.py --bin PATH [--case synthetic|realistic|all] [--seconds 180]
                  [--in-point 600] [--source FILE] [--root DIR] [--out FILE]
"""

import argparse
import json
import os
import platform
import re
import subprocess
import sys
import threading
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[3]
HELPER = REPO / ".claude" / "skills" / "verify-concat" / "scripts" / "concat-verify.py"
DEFAULT_SOURCE = Path(
    "/Users/slc_javi/My Projects/app_develop/video/經理人 AI Agentic工作術 [m3EAY-FK2G4].webm"
)
DEFAULT_ROOT = os.environ.get(
    "CONCAT_VERIFY_ROOT",
    "/private/tmp/claude-501/-Users-slc-javi-My-Projects-app-develop-repo-study-Concat/"
    "2f7ef1a7-8cb4-4570-991d-e31207bdd46a/scratchpad/verify-evidence",
)
EXPORT_WAITS = 6  # export_wait caps at 600 s per call; 6 calls = up to 1 h per case


def sh(argv, **kw):
    check = kw.pop("check", False)
    return subprocess.run(argv, capture_output=True, text=True, check=check, **kw)


# --- environment facts -------------------------------------------------------


def machine_info():
    def sysctl(key):
        out = sh(["sysctl", "-n", key])
        return out.stdout.strip() if out.returncode == 0 else None

    return {
        "model": sysctl("hw.model"),
        "cpu": sysctl("machdep.cpu.brand_string"),
        "ncpu": sysctl("hw.ncpu"),
        "perflevel0_cores": sysctl("hw.perflevel0.physicalcpu"),
        "perflevel1_cores": sysctl("hw.perflevel1.physicalcpu"),
        "memsize_gb": round(int(sysctl("hw.memsize") or 0) / 2**30, 1),
        "os": platform.platform(),
    }


def head_commit():
    out = sh(["git", "-C", str(REPO), "rev-parse", "HEAD"])
    return out.stdout.strip() or None


def binary_version(binary):
    out = sh([str(binary), "--version"], timeout=30)
    return (out.stdout or out.stderr).strip()


def probe(path):
    out = sh(
        [
            "ffprobe",
            "-v",
            "error",
            "-show_entries",
            "format=duration:stream=codec_type,codec_name,width,height,r_frame_rate",
            "-of",
            "json",
            str(path),
        ],
        check=True,
    )
    data = json.loads(out.stdout)
    video = next((s for s in data["streams"] if s.get("codec_type") == "video"), {})
    audio = next((s for s in data["streams"] if s.get("codec_type") == "audio"), {})
    return {
        "duration": float(data["format"]["duration"]),
        "videoCodec": video.get("codec_name"),
        "width": video.get("width"),
        "height": video.get("height"),
        "rate": video.get("r_frame_rate"),
        "audioCodec": audio.get("codec_name"),
    }


def count_frames(mp4):
    out = sh(
        [
            "ffprobe",
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-count_packets",
            "-show_entries",
            "stream=nb_read_packets",
            "-of",
            "csv=p=0",
            str(mp4),
        ]
    )
    try:
        return int(out.stdout.strip().split(",")[0])
    except ValueError:
        return None


def encoder_of(mp4):
    """Which encoder wrote the video: x264 leaves its settings SEI in the stream
    (with `threads=`), VideoToolbox does not; also the stream's encoder tag."""
    tag = sh(
        [
            "ffprobe",
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream_tags=encoder:stream=codec_tag_string,profile",
            "-of",
            "json",
            str(mp4),
        ]
    )
    info = {}
    try:
        stream = json.loads(tag.stdout)["streams"][0]
        info = {
            "tag": (stream.get("tags") or {}).get("encoder"),
            "profile": stream.get("profile"),
        }
    except (ValueError, KeyError, IndexError):
        pass
    with open(mp4, "rb") as handle:
        head = handle.read(64 << 20)
    at = head.find(b"x264 - core")
    if at >= 0:
        sei = head[at : at + 2000].split(b"\x00")[0].decode("latin-1")
        info["x264"] = sei[:40]
        for key in ("threads", "lookahead_threads", "sliced_threads"):
            hit = re.search(rf"\b{key}=([0-9]+)", sei)
            info[key] = int(hit.group(1)) if hit else None
    else:
        info["x264"] = None
    return info


def load_avg():
    return round(os.getloadavg()[0], 2)


# --- fixtures ----------------------------------------------------------------


def ensure_fixtures(root, binary):
    fixtures = Path(root) / "fixtures"
    if not (fixtures / "a.mp4").exists():
        subprocess.run(
            [
                sys.executable,
                str(HELPER),
                "--root",
                str(root),
                "--bin",
                str(binary),
                "fixtures",
            ],
            check=True,
        )
    long1080 = fixtures / "long1080.mp4"
    if not long1080.exists():
        # Same command as docs/research/2026-10-24-ai-ops/README.md "重現 spike 2.3".
        subprocess.run(
            [
                "nice",
                "-n",
                "19",
                "ffmpeg",
                "-v",
                "error",
                "-y",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=size=1920x1080:rate=30:duration=60",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:duration=60",
                "-c:v",
                "libx264",
                "-preset",
                "ultrafast",
                "-c:a",
                "aac",
                "-shortest",
                str(long1080),
            ],
            check=True,
        )
    return long1080


# --- journeys ----------------------------------------------------------------


def export_steps(project, frame_times=()):
    steps = [
        {"tool": "project_save", "args": {"path": project}},
        # No `preset`/`crf`: the export_start defaults (preset "medium", crf 20).
        {
            "tool": "export_start",
            "as": "job",
            "args": {
                "path": project,
                "output": "${WORK}/bench.mp4",
                "width": 1920,
                "height": 1080,
                "rateNum": 30,
                "rateDen": 1,
                "codec": "h264",
            },
        },
    ]
    for index in range(EXPORT_WAITS):
        steps.append(
            {
                "tool": "export_wait",
                "as": f"wait{index}",
                "timeout": 660,
                "progress": True,
                "args": {"job": "${steps.job.job}", "timeoutSeconds": 600},
            }
        )
    steps[-1]["expect"] = [{"path": "state", "eq": "done"}]
    steps.append(
        {
            "ffprobe": "${WORK}/bench.mp4",
            "as": "probe",
            "expect": [
                {"path": "width", "eq": 1920},
                {"path": "height", "eq": 1080},
                {"path": "codec", "eq": "h264"},
            ],
        }
    )
    # Frames of the export kept as evidence (e.g. inside / outside an effect layer).
    for t in frame_times:
        steps.append(
            {"extract": "${WORK}/bench.mp4", "time": t, "to": f"export-{t:g}s.png"}
        )
    return steps


def synthetic_journey(fixture):
    project = "${WORK}/BenchSynthetic"
    return {
        "name": "export-bench synthetic: 60 s 1080p30 testsrc2 + sine -> 1080p H.264 default preset",
        "steps": [
            {
                "tool": "project_create",
                "as": "created",
                "args": {
                    "location": "${WORK}",
                    "name": "BenchSynthetic",
                    "video": {
                        "width": 1920,
                        "height": 1080,
                        "rateNum": 30,
                        "rateDen": 1,
                    },
                },
            },
            {
                "tool": "media_import",
                "as": "m",
                "args": {"path": project, "file": str(fixture)},
            },
            {
                "tool": "clip_add",
                "as": "clip",
                "args": {
                    "path": project,
                    "mediaId": "${steps.m.createdId}",
                    "trackId": "${steps.created.timeline.tracks.0.id}",
                    "start": 0.0,
                },
            },
        ]
        + export_steps(project, (30.0,)),
    }


def realistic_journey(source, media_duration, seconds, in_point):
    project = "${WORK}/BenchRealistic"
    end_delta = -(media_duration - in_point - seconds)
    layer_start, layer_len = seconds * 0.25, seconds * 0.5
    return {
        "name": f"export-bench realistic: {seconds:g} s of a 1080p recording from {in_point:g} s "
        f"+ pixelate effect layer -> 1080p H.264 default preset",
        "steps": [
            {
                "tool": "project_create",
                "as": "created",
                "args": {
                    "location": "${WORK}",
                    "name": "BenchRealistic",
                    "video": {
                        "width": 1920,
                        "height": 1080,
                        "rateNum": 30,
                        "rateDen": 1,
                    },
                },
            },
            {
                "tool": "effects_list",
                "as": "fx",
                "args": {"kind": "effect"},
                "expect": [{"path": "", "contains": "concat.pixelate"}],
            },
            # The source is read in place (CONCAT_MCP_ROOTS only restricts writes).
            {
                "tool": "media_import",
                "as": "m",
                "args": {"path": project, "file": str(source)},
            },
            {
                "tool": "clip_add",
                "as": "clip",
                "args": {
                    "path": project,
                    "mediaId": "${steps.m.createdId}",
                    "trackId": "${steps.created.timeline.tracks.0.id}",
                    "start": 0.0,
                },
            },
            # Head trim = source in-point (the picture does not slide, so the clip now starts at in_point).
            {
                "tool": "clip_trim",
                "args": {
                    "path": project,
                    "clipId": "${steps.clip.createdId}",
                    "edge": "start",
                    "delta": in_point,
                },
            },
            {
                "tool": "clip_trim",
                "args": {
                    "path": project,
                    "clipId": "${steps.clip.createdId}",
                    "edge": "end",
                    "delta": end_delta,
                },
            },
            {
                "tool": "clips_move",
                "args": {
                    "path": project,
                    "moves": [
                        {
                            "clipId": "${steps.clip.createdId}",
                            "start": 0.0,
                            "trackId": "${steps.created.timeline.tracks.0.id}",
                        }
                    ],
                },
                "expect": [
                    {"path": "timeline.clips.0.start", "approx": 0.0, "tol": 0.01},
                    {
                        "path": "timeline.clips.0.duration",
                        "approx": seconds,
                        "tol": 0.05,
                    },
                ],
            },
            {
                "tool": "effect_layer_add",
                "as": "layer",
                "args": {
                    "path": project,
                    "start": layer_start,
                    "duration": layer_len,
                    "effectId": "concat.pixelate",
                    "name": "Pixelate",
                },
                "expect": [{"path": "timeline.clips.#len", "eq": 2}],
            },
        ]
        + export_steps(project, (layer_start / 2, layer_start + layer_len / 2)),
    }


# --- sampling ----------------------------------------------------------------


def cputime_seconds(text):
    """ps `time` column: [[dd-]hh:]mm:ss.cc"""
    days = 0
    if "-" in text:
        d, text = text.split("-", 1)
        days = int(d)
    parts = [float(p) for p in text.split(":")]
    secs = 0.0
    for p in parts:
        secs = secs * 60 + p
    return days * 86400 + secs


class Sampler(threading.Thread):
    """Waits for <run>/server.pid, then samples that pid once a second."""

    def __init__(self, run_dir):
        super().__init__(daemon=True)
        self.run_dir = Path(run_dir)
        self.samples = []  # (t, cpu_seconds, pcpu, threads)
        self.pid = None
        self.stop = threading.Event()

    def run(self):
        pidfile = self.run_dir / "server.pid"
        while not self.stop.is_set() and self.pid is None:
            if pidfile.exists() and pidfile.read_text().strip():
                self.pid = int(pidfile.read_text().strip())
            else:
                time.sleep(0.1)
        while not self.stop.is_set() and self.pid:
            out = sh(["ps", "-o", "time=,%cpu=", "-p", str(self.pid)])
            if out.returncode != 0 or not out.stdout.strip():
                break
            cpu_text, pcpu = out.stdout.split()
            threads = sh(["ps", "-M", "-p", str(self.pid)]).stdout.count("\n") - 1
            self.samples.append(
                (time.time(), cputime_seconds(cpu_text), float(pcpu), threads)
            )
            self.stop.wait(1.0)


def cpu_at(samples, t):
    """Linear interpolation of cumulative CPU seconds at time t."""
    before = [s for s in samples if s[0] <= t]
    after = [s for s in samples if s[0] >= t]
    if not before:
        return after[0][1] if after else None
    if not after:
        return before[-1][1]
    a, b = before[-1], after[0]
    if b[0] == a[0]:
        return a[1]
    return a[1] + (b[1] - a[1]) * (t - a[0]) / (b[0] - a[0])


def export_window(transcript):
    """(t_start, t_end, frames_done, frames_total) from the MCP transcript."""
    starts, ids, t_end, frames, total = None, {}, None, None, None
    for line in Path(transcript).read_text().splitlines():
        entry = json.loads(line)
        msg = entry["msg"]
        if entry["dir"] == "out" and msg.get("method") == "tools/call":
            ids[msg["id"]] = msg["params"]["name"]
            if msg["params"]["name"] == "export_start" and starts is None:
                starts = entry["t"]
        elif (
            entry["dir"] == "in"
            and ids.get(msg.get("id")) == "export_wait"
            and t_end is None
        ):
            sc = (msg.get("result") or {}).get("structuredContent") or {}
            if sc.get("state") == "done":
                t_end = entry["t"]
                frames, total = sc.get("frame"), sc.get("total")
    return starts, t_end, frames, total


# --- one case ----------------------------------------------------------------


def run_case(name, journey, binary, root, extra):
    stamp = time.strftime("%Y%m%d-%H%M%S")
    run_id = f"bench-{name}-{stamp}"
    jdir = Path(root) / "bench-journeys"
    jdir.mkdir(parents=True, exist_ok=True)
    jpath = jdir / f"{run_id}.json"
    jpath.write_text(json.dumps(journey, indent=1, ensure_ascii=False))
    run_dir = Path(root) / run_id
    sampler = Sampler(run_dir)
    load = load_avg()
    sampler.start()
    t0 = time.time()
    proc = subprocess.run(
        [
            sys.executable,
            str(HELPER),
            "--root",
            str(root),
            "--bin",
            str(binary),
            "run",
            str(jpath),
            "--run-id",
            run_id,
        ],
        capture_output=True,
        text=True,
        check=False,
    )
    sampler.stop.set()
    sampler.join(timeout=5)
    total_wall = time.time() - t0
    evidence = run_dir / "evidence"
    passed = proc.returncode == 0
    result = {
        "name": name,
        "runId": run_id,
        "evidence": str(evidence),
        "passed": passed,
        "loadAvg1mBefore": load,
        "helperWallSeconds": round(total_wall, 1),
        **extra,
    }
    if not passed:
        result["helperTail"] = (proc.stdout + proc.stderr)[-2000:]
    t_start, t_end, frames_done, frames_total = export_window(
        evidence / "transcript.jsonl"
    )
    out_mp4 = run_dir / "work" / "bench.mp4"
    frames = count_frames(out_mp4) if out_mp4.exists() else None
    if t_start and t_end:
        wall = t_end - t_start
        c0, c1 = cpu_at(sampler.samples, t_start), cpu_at(sampler.samples, t_end)
        inside = [s for s in sampler.samples if t_start <= s[0] <= t_end]
        result.update(
            {
                "wallSeconds": round(wall, 2),
                "frames": frames or frames_done,
                "framesReportedByEngine": [frames_done, frames_total],
                "fps": round((frames or frames_done or 0) / wall, 2) if wall else None,
                "cpuPercentAvg": round(100 * (c1 - c0) / wall, 1)
                if None not in (c0, c1)
                else None,
                "cpuPercentPsMean": round(sum(s[2] for s in inside) / len(inside), 1)
                if inside
                else None,
                "cpuPercentPsMax": max((s[2] for s in inside), default=None),
                "threadsMax": max((s[3] for s in inside), default=None),
                "samples": len(inside),
            }
        )
    if out_mp4.exists():
        result["output"] = probe(out_mp4)
        result["output"]["encoder"] = encoder_of(out_mp4)
        result["outputBytes"] = out_mp4.stat().st_size
    # Remove the scratch home/work (keeps evidence/), as the helper's cleanup does.
    subprocess.run(
        [
            sys.executable,
            str(HELPER),
            "--root",
            str(root),
            "cleanup",
            "--run-id",
            run_id,
        ],
        capture_output=True,
        check=False,
    )
    return result


def main():
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("--bin", required=True, help="concat executable to benchmark")
    parser.add_argument(
        "--case", choices=["synthetic", "realistic", "all"], default="all"
    )
    parser.add_argument(
        "--seconds", type=float, default=180.0, help="realistic segment length"
    )
    parser.add_argument(
        "--in-point", type=float, default=600.0, help="realistic source in-point (s)"
    )
    parser.add_argument(
        "--source", default=str(DEFAULT_SOURCE), help="realistic source recording"
    )
    parser.add_argument(
        "--root", default=DEFAULT_ROOT, help="verify-concat scratch/evidence root"
    )
    parser.add_argument(
        "--out", help="write the JSON report here (default: <root>/bench-<stamp>.json)"
    )
    args = parser.parse_args()

    binary = Path(args.bin).resolve()
    report = {
        "binary": str(binary),
        "version": binary_version(binary),
        "headCommit": head_commit(),
        "machine": machine_info(),
        "started": time.strftime("%Y-%m-%dT%H:%M:%S%z"),
        "cases": [],
    }
    fixture = ensure_fixtures(args.root, binary)
    if args.case in ("synthetic", "all"):
        src = probe(fixture)
        report["cases"].append(
            run_case(
                "synthetic",
                synthetic_journey(fixture),
                binary,
                args.root,
                {"source": str(fixture), "sourceProbe": src},
            )
        )
        print(json.dumps(report["cases"][-1], indent=1, ensure_ascii=False), flush=True)
    if args.case in ("realistic", "all"):
        src = probe(args.source)
        journey = realistic_journey(
            args.source, src["duration"], args.seconds, args.in_point
        )
        report["cases"].append(
            run_case(
                "realistic",
                journey,
                binary,
                args.root,
                {
                    "source": args.source,
                    "sourceProbe": src,
                    "segmentSeconds": args.seconds,
                    "inPoint": args.in_point,
                },
            )
        )
        print(json.dumps(report["cases"][-1], indent=1, ensure_ascii=False), flush=True)
    out = Path(
        args.out or Path(args.root) / f"bench-{time.strftime('%Y%m%d-%H%M%S')}.json"
    )
    out.write_text(json.dumps(report, indent=1, ensure_ascii=False))
    print(f"report: {out}")
    for case in report["cases"]:
        print(
            f"{case['name']:10s} {'PASS' if case['passed'] else 'FAIL'}  wall {case.get('wallSeconds')} s  "
            f"frames {case.get('frames')}  fps {case.get('fps')}  cpu {case.get('cpuPercentAvg')} %"
        )
    sys.exit(0 if all(c["passed"] for c in report["cases"]) else 1)


if __name__ == "__main__":
    main()
