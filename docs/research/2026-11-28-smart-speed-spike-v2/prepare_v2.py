#!/usr/bin/env python3
"""concat-egy.9.6 spike v2, offline stage: audio-stratified sampling on a long recording
containing genuine long pauses / idle stretches.

Source video (read-only): /Users/slc_javi/My Projects/app_develop/video/教學影片-0416-AI-Agent工作術.webm
Outputs in docs/research/2026-11-28-smart-speed-spike-v2/:
  windows-audio.json   all 10 s windows with audio/pause metrics & buckets
  sample-meta.json     60 sampled windows + hidden stratum metadata
  label-sheet.csv      blind 60-window CSV ready for export_review.py
  summary.json         distributions, Otsu threshold, and strata counts
"""

import csv
import json
import random
import statistics
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
DEFAULT_VIDEO = Path("/Users/slc_javi/My Projects/app_develop/video/教學影片-0416-AI-Agent工作術.webm")

WINDOW = 10.0
PER_STRATUM = 15  # 4 strata x 15 = 60 windows
SEED = 96

AUDIO_SILENT_BELOW = 0.25
AUDIO_LOW_BELOW = 0.50
PAUSE_BRIEF_SEC = 1.0
PAUSE_MEDIUM_SEC = 2.5
PAUSE_LONG_SEC = 5.0


def otsu_speech_dbfs(rms_vals: list[float]) -> float:
    hist = [0] * 61
    for v in rms_vals:
        if -60.0 <= v <= 0.0:
            hist[int(round(v)) + 60] += 1
    total = sum(hist)
    if total == 0:
        return -30.0
    sum_all = sum(i * h for i, h in enumerate(hist))
    w_bg = sum_bg = 0
    best_var = -1.0
    best_bin = 30
    for i, h in enumerate(hist):
        w_bg += h
        if w_bg == 0:
            continue
        w_fg = total - w_bg
        if w_fg == 0:
            break
        sum_bg += i * h
        var = w_bg * w_fg * (sum_bg / w_bg - (sum_all - sum_bg) / w_fg) ** 2
        if var > best_var:
            best_var = var
            best_bin = i
    return float(best_bin - 60)


def bucket_audio(voiced: float) -> str:
    if voiced < AUDIO_SILENT_BELOW:
        return "silent"
    if voiced < AUDIO_LOW_BELOW:
        return "low"
    return "normal"


def bucket_pause(longest_sec: float) -> str:
    if longest_sec < PAUSE_BRIEF_SEC:
        return "none"
    if longest_sec < PAUSE_MEDIUM_SEC:
        return "brief"
    if longest_sec < PAUSE_LONG_SEC:
        return "medium"
    return "long"


def tc(seconds: float) -> str:
    s = int(seconds)
    return f"{s // 3600:d}:{s % 3600 // 60:02d}:{s % 60:02d}"


def extract_audio_rms(video_path: Path) -> list[tuple[float, float]]:
    cmd = [
        "ffmpeg",
        "-nostdin",
        "-hide_banner",
        "-loglevel",
        "error",
        "-i",
        str(video_path),
        "-vn",
        "-af",
        "aresample=8000,pan=mono|c0=0.5*c0+0.5*c1,asetnsamples=n=800:p=0,"
        "astats=metadata=1:reset=1,ametadata=print:key=lavfi.astats.Overall.RMS_level:file=-",
        "-f",
        "null",
        "-",
    ]
    out = subprocess.check_output(cmd, text=True)
    series: list[tuple[float, float]] = []
    t = None
    for line in out.splitlines():
        if "pts_time:" in line:
            t = float(line.split("pts_time:", 1)[1].split()[0])
            continue
        if line.startswith("lavfi.astats.Overall.RMS_level=") and t is not None:
            raw = line.split("=", 1)[1]
            v = float("-inf") if raw in ("-inf", "inf", "nan") else float(raw)
            series.append((t, v))
            t = None
    return series


def pick_spread(pool: list[dict], k: int, rng: random.Random) -> list[dict]:
    pool = sorted(pool, key=lambda w: w["start"])
    if len(pool) <= k:
        return pool
    step = len(pool) / k
    return [pool[int(i * step + rng.random() * step)] for i in range(k)]


def main() -> None:
    audio = extract_audio_rms(DEFAULT_VIDEO)
    speech_dbfs = otsu_speech_dbfs([v for _, v in audio])
    end = audio[-1][0]
    count = int(end // WINDOW)

    bins = [[] for _ in range(count)]
    for t, v in audio:
        i = int(t // WINDOW)
        if i < count:
            bins[i].append(v)

    windows = []
    for i in range(count):
        a = bins[i]
        if not a:
            continue
        voiced = sum(1 for v in a if v > speech_dbfs) / len(a)
        cur_q = max_q = 0
        for v in a:
            if v <= speech_dbfs:
                cur_q += 1
                if cur_q > max_q:
                    max_q = cur_q
            else:
                cur_q = 0
        longest_quiet = round(max_q * 0.1, 1)
        finite = [v for v in a if v != float("-inf")]
        windows.append(
            {
                "index": i,
                "start": round(i * WINDOW, 1),
                "end": round((i + 1) * WINDOW, 1),
                "voicedShare": round(voiced, 3),
                "longestQuietSec": longest_quiet,
                "rmsMedianDbfs": round(statistics.median(finite), 1) if finite else None,
                "audio": bucket_audio(voiced),
                "pause": bucket_pause(longest_quiet),
            }
        )

    rng = random.Random(SEED)
    silent_long = [w for w in windows if w["audio"] == "silent" and w["longestQuietSec"] >= PAUSE_LONG_SEC]
    silent_other = [w for w in windows if w["audio"] == "silent" and w["longestQuietSec"] < PAUSE_LONG_SEC]
    low_long = [w for w in windows if w["audio"] == "low" and w["longestQuietSec"] >= PAUSE_LONG_SEC]
    low_all = [w for w in windows if w["audio"] == "low"]
    normal_all = [w for w in windows if w["audio"] == "normal"]

    picked: list[tuple[str, dict]] = []
    used = set()

    for w in pick_spread(silent_long, PER_STRATUM, rng):
        picked.append(("silent_long_pause", w))
        used.add(w["index"])

    so_chosen = pick_spread(silent_other, PER_STRATUM, rng)
    for w in so_chosen:
        picked.append(("silent_other", w))
        used.add(w["index"])
    if len(so_chosen) < PER_STRATUM:
        need = PER_STRATUM - len(so_chosen)
        top_up_pool = [w for w in low_long if w["index"] not in used]
        for w in pick_spread(top_up_pool, need, rng):
            picked.append(("low_long_pause", w))
            used.add(w["index"])

    for w in pick_spread([w for w in low_all if w["index"] not in used], PER_STRATUM, rng):
        picked.append(("low_audio", w))
        used.add(w["index"])

    for w in pick_spread([w for w in normal_all if w["index"] not in used], PER_STRATUM, rng):
        picked.append(("normal_audio", w))
        used.add(w["index"])

    picked.sort(key=lambda p: p[1]["start"])

    (HERE / "windows-audio.json").write_text(
        json.dumps(
            {
                "source_video": DEFAULT_VIDEO.name,
                "window": WINDOW,
                "speechDbfs": speech_dbfs,
                "windows": windows,
            },
            indent=1,
            ensure_ascii=False,
        )
    )

    sample_meta = [
        {
            "index": w["index"],
            "start": w["start"],
            "end": w["end"],
            "timecode": tc(w["start"]),
            "stratum": name,
            "audio": w["audio"],
            "pause": w["pause"],
            "voicedShare": w["voicedShare"],
            "longestQuietSec": w["longestQuietSec"],
        }
        for name, w in picked
    ]
    (HERE / "sample-meta.json").write_text(json.dumps(sample_meta, indent=1, ensure_ascii=False) + "\n")

    with (HERE / "label-sheet.csv").open("w", newline="") as f:
        out = csv.writer(f)
        out.writerow(
            [
                "index",
                "start",
                "end",
                "timecode",
                "label (idle/explain/demo/mixed)",
                "speed_up_ok (y/n)",
                "note",
            ]
        )
        for _, w in picked:
            out.writerow([w["index"], w["start"], w["end"], tc(w["start"]), "", "", ""])

    summary = {
        "source_video": DEFAULT_VIDEO.name,
        "durationSeconds": round(end, 1),
        "windows": len(windows),
        "speechDbfs": speech_dbfs,
        "poolCounts": {
            "silent_long_pause": len(silent_long),
            "silent_other": len(silent_other),
            "low_long_pause": len(low_long),
            "low_audio": len(low_all),
            "normal_audio": len(normal_all),
        },
        "sampled": {k: sum(1 for n, _ in picked if n == k) for k in ("silent_long_pause", "silent_other", "low_long_pause", "low_audio", "normal_audio")},
        "totalSampled": len(picked),
    }
    (HERE / "summary.json").write_text(json.dumps(summary, indent=1, ensure_ascii=False) + "\n")
    print(json.dumps(summary, indent=1, ensure_ascii=False))


if __name__ == "__main__":
    main()
