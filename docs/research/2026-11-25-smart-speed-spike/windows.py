#!/usr/bin/env python3
"""concat-egy.9.6 spike, offline stage: window features, named buckets,
pure-rule baselines, and a blind stratified label sheet.

Inputs (raw/, produced by ffmpeg, numbers only, no picture or speech content):
  audio-rms-100ms.txt   RMS level (dBFS) of every 100 ms of mono 8 kHz audio
  motion-yavg-500ms.txt mean absolute luma difference between consecutive
                        2 fps frames at 320x180 (0-255)

Outputs:
  windows.json      every WINDOW-second window: numbers, buckets, neighbors, rules
  label-sheet.csv   blind 60-window sheet to label (no stratum/rule columns)
  sample-meta.json  hidden stratum & feature metadata for sampled windows
  summary.json      distributions, threshold calibration, and strata counts

No network, no Jev. Audio speech threshold is calibrated unsupervised via Otsu
on 1 dB histogram bins over [-60, 0] dBFS; motion uses robust median + active
frame share so transient page flips do not masquerade as sustained activity.
"""

import csv
import json
import random
import re
import statistics
from pathlib import Path

HERE = Path(__file__).resolve().parent
RAW = HERE / "raw"

WINDOW = 10.0  # seconds, per concat-egy.9.6 (60 x 10 s windows)
PER_STRATUM = 10  # 6 strata x 10 = 60 windows
SEED = 96

# Fixed before labelling (only speech_dbfs is calibrated unsupervised via Otsu).
AUDIO_SILENT_BELOW = 0.25  # voiced share
AUDIO_LOW_BELOW = 0.50
PAUSE_BRIEF_SEC = 1.0
PAUSE_MEDIUM_SEC = 2.5
PAUSE_LONG_SEC = 5.0

MOTION_ACTIVE_YAVG = 0.30
MOTION_STATIC_MED_BELOW = 0.15
MOTION_STATIC_ACTIVE_BELOW = 0.25
MOTION_BUSY_MED_AT_LEAST = 0.50
MOTION_BUSY_ACTIVE_AT_LEAST = 0.50
JUMP_MINOR_AT_LEAST = 2.0
JUMP_MAJOR_AT_LEAST = 15.0


def read_series(path: Path, key: str):
    """(pts_time, value) pairs from an ffmpeg metadata=print file."""
    out, t = [], None
    for line in path.read_text().splitlines():
        m = re.search(r"pts_time:([0-9.]+)", line)
        if m:
            t = float(m.group(1))
            continue
        if line.startswith(key + "=") and t is not None:
            raw = line.split("=", 1)[1]
            v = float("-inf") if raw in ("-inf", "inf", "nan") else float(raw)
            out.append((t, v))
            t = None
    return out


def otsu_speech_dbfs(audio) -> float:
    """Unsupervised Otsu threshold on 1 dB bins in [-60, 0] dBFS."""
    hist = [0] * 61
    for _, v in audio:
        if -60.0 <= v <= 0.0:
            hist[int(round(v)) + 60] += 1
    total = sum(hist)
    if total == 0:
        return -30.0
    sum_all = sum(i * h for i, h in enumerate(hist))
    w_bg = 0
    sum_bg = 0
    best_var = -1.0
    best_bin = 30  # -30 dBFS fallback
    for i, h in enumerate(hist):
        w_bg += h
        if w_bg == 0:
            continue
        w_fg = total - w_bg
        if w_fg == 0:
            break
        sum_bg += i * h
        mean_bg = sum_bg / w_bg
        mean_fg = (sum_all - sum_bg) / w_fg
        var = w_bg * w_fg * (mean_bg - mean_fg) ** 2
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


def bucket_motion(med_diff: float, active_share: float) -> str:
    if med_diff < MOTION_STATIC_MED_BELOW and active_share < MOTION_STATIC_ACTIVE_BELOW:
        return "static"
    if med_diff >= MOTION_BUSY_MED_AT_LEAST or active_share >= MOTION_BUSY_ACTIVE_AT_LEAST:
        return "busy"
    return "slow"


def bucket_jump(max_diff: float) -> str:
    if max_diff >= JUMP_MAJOR_AT_LEAST:
        return "major"
    if max_diff >= JUMP_MINOR_AT_LEAST:
        return "minor"
    return "none"


def tc(seconds: float) -> str:
    s = int(seconds)
    return f"{s // 3600:d}:{s % 3600 // 60:02d}:{s % 60:02d}"


def neighbor_brief(w):
    if w is None:
        return "boundary"
    return {
        "audio": w["audio"],
        "motion": w["motion"],
        "pause": w["pause"],
        "sceneJump": w["sceneJump"],
    }


def main() -> None:
    audio = read_series(RAW / "audio-rms-100ms.txt", "lavfi.astats.Overall.RMS_level")
    motion = read_series(RAW / "motion-yavg-500ms.txt", "lavfi.signalstats.YAVG")
    speech_dbfs = otsu_speech_dbfs(audio)
    end = max(audio[-1][0], motion[-1][0])
    count = int(end // WINDOW)

    a_bins = [[] for _ in range(count)]
    for t, v in audio:
        i = int(t // WINDOW)
        if i < count:
            a_bins[i].append(v)
    m_bins = [[] for _ in range(count)]
    for t, v in motion:
        i = int(t // WINDOW)
        if i < count:
            m_bins[i].append(v)

    windows = []
    for i in range(count):
        a, m = a_bins[i], m_bins[i]
        if not a or not m:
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
        longest_quiet_sec = round(max_q * 0.1, 1)

        finite = [v for v in a if v != float("-inf")]
        med_diff = statistics.median(m)
        active_share = sum(1 for v in m if v >= MOTION_ACTIVE_YAVG) / len(m)
        mean_diff = statistics.fmean(m)
        max_diff = max(m)

        a_b = bucket_audio(voiced)
        p_b = bucket_pause(longest_quiet_sec)
        m_b = bucket_motion(med_diff, active_share)
        j_b = bucket_jump(max_diff)

        w = {
            "index": i,
            "start": round(i * WINDOW, 1),
            "end": round((i + 1) * WINDOW, 1),
            "voicedShare": round(voiced, 3),
            "longestQuietSec": longest_quiet_sec,
            "rmsMedianDbfs": round(statistics.median(finite), 1) if finite else None,
            "motionMedian": round(med_diff, 3),
            "motionActiveShare": round(active_share, 3),
            "motionMean": round(mean_diff, 3),
            "motionMax": round(max_diff, 3),
            "audio": a_b,
            "pause": p_b,
            "motion": m_b,
            "sceneJump": j_b,
            "ruleIdle": a_b == "silent" and m_b == "static",
            "ruleLowStill": a_b in ("silent", "low") and m_b == "static",
            "ruleLongPauseStill": longest_quiet_sec >= PAUSE_LONG_SEC and m_b == "static",
        }
        windows.append(w)

    by_idx = {w["index"]: w for w in windows}
    for w in windows:
        idx = w["index"]
        w["neighbors"] = {
            "prev2": neighbor_brief(by_idx.get(idx - 2)),
            "prev1": neighbor_brief(by_idx.get(idx - 1)),
            "next1": neighbor_brief(by_idx.get(idx + 1)),
            "next2": neighbor_brief(by_idx.get(idx + 2)),
        }

    cells = {}
    for w in windows:
        cells.setdefault((w["audio"], w["motion"]), []).append(w)

    strata = {
        "quiet_still": [w for w in windows if w["audio"] == "silent" and w["motion"] == "static"],
        "quiet_active": [w for w in windows if w["audio"] == "silent" and w["motion"] != "static"],
        "low_still": [w for w in windows if w["audio"] == "low" and w["motion"] == "static"],
        "low_active": [w for w in windows if w["audio"] == "low" and w["motion"] != "static"],
        "voiced_still": [w for w in windows if w["audio"] == "normal" and w["motion"] == "static"],
        "voiced_active": [w for w in windows if w["audio"] == "normal" and w["motion"] != "static"],
    }

    rng = random.Random(SEED)
    picked = []
    for name, pool in strata.items():
        pool = sorted(pool, key=lambda w: w["start"])
        if len(pool) <= PER_STRATUM:
            chosen = pool
        else:
            step = len(pool) / PER_STRATUM
            chosen = [pool[int(k * step + rng.random() * step)] for k in range(PER_STRATUM)]
        for w in chosen:
            picked.append((name, w))
    picked.sort(key=lambda p: p[1]["start"])

    (HERE / "windows.json").write_text(
        json.dumps(
            {
                "window": WINDOW,
                "thresholds": {
                    "speechDbfs": speech_dbfs,
                    "speechCalibration": "otsu_1db_-60_to_0",
                    "audioSilentBelow": AUDIO_SILENT_BELOW,
                    "audioLowBelow": AUDIO_LOW_BELOW,
                    "pauseBriefSec": PAUSE_BRIEF_SEC,
                    "pauseMediumSec": PAUSE_MEDIUM_SEC,
                    "pauseLongSec": PAUSE_LONG_SEC,
                    "motionActiveYavg": MOTION_ACTIVE_YAVG,
                    "motionStaticMedBelow": MOTION_STATIC_MED_BELOW,
                    "motionStaticActiveBelow": MOTION_STATIC_ACTIVE_BELOW,
                    "motionBusyMedAtLeast": MOTION_BUSY_MED_AT_LEAST,
                    "motionBusyActiveAtLeast": MOTION_BUSY_ACTIVE_AT_LEAST,
                    "jumpMinorAtLeast": JUMP_MINOR_AT_LEAST,
                    "jumpMajorAtLeast": JUMP_MAJOR_AT_LEAST,
                },
                "windows": windows,
            },
            indent=1,
        )
    )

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

    sample_meta = [
        {
            "index": w["index"],
            "start": w["start"],
            "end": w["end"],
            "timecode": tc(w["start"]),
            "stratum": name,
            "audio": w["audio"],
            "pause": w["pause"],
            "motion": w["motion"],
            "sceneJump": w["sceneJump"],
            "ruleIdle": w["ruleIdle"],
            "ruleLowStill": w["ruleLowStill"],
            "ruleLongPauseStill": w["ruleLongPauseStill"],
        }
        for name, w in picked
    ]
    (HERE / "sample-meta.json").write_text(json.dumps(sample_meta, indent=1, ensure_ascii=False))

    def dist(key):
        vals = sorted(w[key] for w in windows)
        q = lambda p: vals[min(len(vals) - 1, int(p * len(vals)))]
        return {"p10": q(0.1), "p25": q(0.25), "p50": q(0.5), "p75": q(0.75), "p90": q(0.9)}

    summary = {
        "windows": len(windows),
        "durationSeconds": round(end, 1),
        "speechDbfs": speech_dbfs,
        "voicedShare": dist("voicedShare"),
        "longestQuietSec": dist("longestQuietSec"),
        "motionMedian": dist("motionMedian"),
        "motionMean": dist("motionMean"),
        "cells": {f"{a}/{m}": len(v) for (a, m), v in sorted(cells.items())},
        "ruleBaselines": {
            "ruleIdle": sum(1 for w in windows if w["ruleIdle"]),
            "ruleLowStill": sum(1 for w in windows if w["ruleLowStill"]),
            "ruleLongPauseStill": sum(1 for w in windows if w["ruleLongPauseStill"]),
        },
        "strata": {k: len(v) for k, v in strata.items()},
        "sampled": {k: sum(1 for n, _ in picked if n == k) for k in strata},
    }
    (HERE / "summary.json").write_text(json.dumps(summary, indent=1, ensure_ascii=False))
    print(json.dumps(summary, indent=1, ensure_ascii=False))


if __name__ == "__main__":
    main()
