#!/usr/bin/env python3
"""concat-egy.9.6 spike, B2 stage: local faster-whisper-base ASR derived metrics.

Reads clipped 10 s .mp4 files (or any audio/video files named w<index:04d>_*) and
extracts ONLY non-identifying derived speech counts and waiting-cue flags using
the locally cached CTranslate2 `faster-whisper-base` snapshot (`local_files_only=True`).
Zero transcript text is written to disk or sent off-machine.
"""

import argparse
import csv
import json
import re
import subprocess
import time
from pathlib import Path

import numpy as np

DEFAULT_MODEL_DIR = (
    "/Users/slc_javi/.cache/huggingface/hub/models--Systran--faster-whisper-base/"
    "snapshots/ebe41f70d5b6dfa9166e2c581c45c9c0cfc57b66"
)
WINDOW_SEC = 10.0
NO_SPEECH_MAX = 0.60
WAITING_CUE_RE = re.compile(
    r"(等一下|等它|等他|跑一下|還在跑|跑完|載入|稍等|先等|wait|loading)",
    re.IGNORECASE,
)


def bucket_speech_words(chars: int) -> str:
    if chars == 0:
        return "none"
    if chars <= 12:
        return "few"
    if chars <= 35:
        return "medium"
    return "dense"


def load_indices(sample_meta: Path | None, label_sheet: Path | None) -> list[int]:
    if sample_meta is not None:
        return [int(row["index"]) for row in json.loads(sample_meta.read_text())]
    if label_sheet is not None:
        with label_sheet.open(newline="") as f:
            return [int(row["index"]) for row in csv.DictReader(f)]
    raise SystemExit("one of --sample-meta or --label-sheet is required")


def find_clip(clips_dir: Path, idx: int) -> Path:
    matches = sorted(clips_dir.glob(f"w{idx:04d}_*"))
    if not matches:
        raise FileNotFoundError(f"missing clip for index {idx} in {clips_dir}")
    return matches[0]


def max_silence_gap(intervals: list[tuple[float, float]], duration: float) -> float:
    if not intervals:
        return round(duration, 2)
    merged: list[list[float]] = []
    for s, e in sorted(intervals):
        s_c = max(0.0, min(duration, s))
        e_c = max(0.0, min(duration, e))
        if e_c <= s_c:
            continue
        if merged and s_c <= merged[-1][1]:
            merged[-1][1] = max(merged[-1][1], e_c)
        else:
            merged.append([s_c, e_c])
    if not merged:
        return round(duration, 2)
    gaps = [merged[0][0], duration - merged[-1][1]]
    for prev, nxt in zip(merged, merged[1:]):
        gaps.append(nxt[0] - prev[1])
    return round(max(gaps), 2)


def decode_audio_16k(clip: Path) -> np.ndarray:
    """Decode audio to 16 kHz mono float32 via ffmpeg (avoids PyAV metadata_errors bug)."""
    raw = subprocess.check_output(
        [
            "ffmpeg",
            "-nostdin",
            "-hide_banner",
            "-loglevel",
            "error",
            "-i",
            str(clip),
            "-vn",
            "-ac",
            "1",
            "-ar",
            "16000",
            "-f",
            "f32le",
            "pipe:1",
        ]
    )
    return np.frombuffer(raw, dtype=np.float32)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--clips-dir", type=Path, required=True)
    parser.add_argument("--sample-meta", type=Path, default=None)
    parser.add_argument("--label-sheet", type=Path, default=None)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--model-dir", type=str, default=DEFAULT_MODEL_DIR)
    args = parser.parse_args()

    indices = load_indices(args.sample_meta, args.label_sheet)

    from faster_whisper import WhisperModel  # imported after CLI validation

    t0 = time.monotonic()
    model = WhisperModel(args.model_dir, device="cpu", compute_type="int8", local_files_only=True)

    features = {}
    counts = {"speech_words": {}, "waiting_cue": {True: 0, False: 0}}
    for idx in indices:
        clip = find_clip(args.clips_dir, idx)
        audio_arr = decode_audio_16k(clip)
        segments, _info = model.transcribe(
            audio_arr,
            language="zh",
            vad_filter=True,
            beam_size=1,
        )
        valid_texts = []
        intervals = []
        for seg in segments:
            if getattr(seg, "no_speech_prob", 0.0) < NO_SPEECH_MAX:
                txt = seg.text.strip()
                if txt:
                    valid_texts.append(txt)
                    intervals.append((float(seg.start), float(seg.end)))

        joined = " ".join(valid_texts)
        char_count = sum(1 for ch in joined if not ch.isspace())
        speech_sec = round(
            sum(max(0.0, min(WINDOW_SEC, e) - max(0.0, s)) for s, e in intervals),
            2,
        )
        max_sil = max_silence_gap(intervals, WINDOW_SEC)
        bucket = bucket_speech_words(char_count)
        cue = bool(WAITING_CUE_RE.search(joined))
        counts["speech_words"][bucket] = counts["speech_words"].get(bucket, 0) + 1
        counts["waiting_cue"][cue] += 1

        features[str(idx)] = {
            "index": idx,
            "charCount": char_count,
            "segmentCount": len(valid_texts),
            "speechSec": speech_sec,
            "maxSilenceAsrSec": max_sil,
            "speech_words": bucket,
            "waiting_cue": cue,
        }

    elapsed = round(time.monotonic() - t0, 2)
    payload = {
        "model": "faster-whisper-base",
        "local_files_only": True,
        "no_speech_prob_below": NO_SPEECH_MAX,
        "sample_count": len(features),
        "elapsed_seconds": elapsed,
        "counts": {
            "speech_words": counts["speech_words"],
            "waiting_cue": {"true": counts["waiting_cue"][True], "false": counts["waiting_cue"][False]},
        },
        "features": features,
    }
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(payload, indent=1, ensure_ascii=False) + "\n")
    print(json.dumps({"out": str(args.out), "sample_count": len(features), "elapsed_seconds": elapsed, "counts": payload["counts"]}, indent=1, ensure_ascii=False))


if __name__ == "__main__":
    main()
