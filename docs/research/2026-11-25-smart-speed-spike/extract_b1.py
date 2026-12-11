#!/usr/bin/env python3
"""concat-egy.9.6 spike, Track B1: offline spatial-temporal video feature extractor.

Reads sampled 10 s windows from sample-meta.json, pipes raw 320x180 grayscale
frames at 2 fps from ffmpeg (zero temporary image files), computes frame-pair
changed area, active quadrants, and bounding-box spread, and writes named
feature buckets to b1-features.json.
"""

from __future__ import annotations

import argparse
from collections import Counter
import concurrent.futures as cf
import json
import math
from pathlib import Path
import statistics
import subprocess
import time

from PIL import Image, ImageChops

HERE = Path(__file__).resolve().parent
DEFAULT_SAMPLE_META = HERE / "sample-meta.json"
DEFAULT_OUT = HERE / "b1-features.json"
DEFAULT_VIDEO = Path("/Users/slc_javi/My Projects/app_develop/video/經理人 AI Agentic工作術.webm")

FPS = 2
WIDTH = 320
HEIGHT = 180
FRAME_BYTES = WIDTH * HEIGHT  # 57,600
PIXEL_DIFF_THRESHOLD = 12

AREA_TINY_BELOW = 0.01
AREA_REGIONAL_BELOW = 0.15
ACTIVE_PAIR_AREA_MIN = 0.005
STEADY_ACTIVE_PAIR_SHARE = 0.35

QUADRANT_ACTIVE_MIN = 0.005
BBOX_MIN_PIXELS = 5

HALF_W = WIDTH // 2
HALF_H = HEIGHT // 2
QUADRANT_PIXELS = HALF_W * HALF_H  # 14,400
QUADRANT_BOXES = (
    (0, 0, HALF_W, HALF_H),          # [0:90, 0:160]
    (HALF_W, 0, WIDTH, HALF_H),      # [0:90, 160:320]
    (0, HALF_H, HALF_W, HEIGHT),     # [90:180, 0:160]
    (HALF_W, HALF_H, WIDTH, HEIGHT), # [90:180, 160:320]
)
DIFF_LUT = [255 if i >= PIXEL_DIFF_THRESHOLD else 0 for i in range(256)]

VALID_CHANGED_AREA = ("none", "tiny", "regional", "global")
VALID_SPATIAL_SPREAD = ("none", "corner_local", "multi_region", "fullscreen")
VALID_TEMPORAL_PATTERN = ("static", "flicker_or_cursor", "single_cut", "steady_change")


def percentile_rank(values: list[float], p: float) -> float:
    """Match windows.py percentile indexing: sorted[min(n - 1, int(p * n))]."""
    s = sorted(values)
    return s[min(len(s) - 1, int(p * len(s)))]


def decode_window_frames(video_path: Path, start: float, duration: float, index: int) -> list[Image.Image]:
    """Decode a window via ffmpeg pipe:1 as 320x180 2 fps grayscale PIL images."""
    cmd = [
        "ffmpeg",
        "-nostdin",
        "-hide_banner",
        "-loglevel",
        "error",
        "-hwaccel",
        "videotoolbox",
        "-ss",
        f"{start:.3f}",
        "-t",
        f"{duration:.3f}",
        "-i",
        str(video_path),
        "-vf",
        f"fps={FPS},scale={WIDTH}:{HEIGHT},format=gray",
        "-an",
        "-sn",
        "-dn",
        "-f",
        "rawvideo",
        "pipe:1",
    ]
    proc = subprocess.run(cmd, capture_output=True, check=False)
    if proc.returncode != 0:
        err = proc.stderr.decode(errors="replace").strip()
        raise RuntimeError(f"ffmpeg failed for window {index} (ss={start}): {err}")
    raw = proc.stdout
    if len(raw) % FRAME_BYTES != 0:
        raise RuntimeError(
            f"unexpected rawvideo byte count {len(raw)} for window {index} (expected multiple of {FRAME_BYTES})"
        )
    frame_count = len(raw) // FRAME_BYTES
    if frame_count < 2:
        raise RuntimeError(f"decoded only {frame_count} frames for window {index} (need >= 2)")
    return [
        Image.frombytes("L", (WIDTH, HEIGHT), raw[i * FRAME_BYTES : (i + 1) * FRAME_BYTES])
        for i in range(frame_count)
    ]


def compute_pair_metrics(prev_img: Image.Image, curr_img: Image.Image) -> tuple[float, int, float]:
    """Compute (pair_area, pair_quads, pair_bbox_area) for two consecutive grayscale frames."""
    diff = ImageChops.difference(curr_img, prev_img)
    mask = diff.point(DIFF_LUT)
    changed_count = mask.histogram()[255]
    pair_area = changed_count / FRAME_BYTES

    pair_quads = 0
    for box in QUADRANT_BOXES:
        if mask.crop(box).histogram()[255] / QUADRANT_PIXELS >= QUADRANT_ACTIVE_MIN:
            pair_quads += 1

    if changed_count < BBOX_MIN_PIXELS:
        pair_bbox_area = 0.0
    else:
        bbox = mask.getbbox()
        if bbox is None:
            pair_bbox_area = 0.0
        else:
            left, upper, right, lower = bbox
            pair_bbox_area = ((right - left) * (lower - upper)) / FRAME_BYTES

    return pair_area, pair_quads, pair_bbox_area


def aggregate_window(index: int, frames: list[Image.Image]) -> dict:
    """Aggregate consecutive frame-pair metrics into window features and buckets."""
    if len(frames) < 2:
        raise ValueError(f"window {index} requires >= 2 frames, got {len(frames)}")

    pair_areas: list[float] = []
    pair_quads_list: list[int] = []
    pair_bbox_areas: list[float] = []
    for t in range(1, len(frames)):
        area, quads, bbox_area = compute_pair_metrics(frames[t - 1], frames[t])
        pair_areas.append(area)
        pair_quads_list.append(quads)
        pair_bbox_areas.append(bbox_area)

    changed_area_med = statistics.median(pair_areas)
    changed_area_p90 = percentile_rank(pair_areas, 0.9)
    changed_area_max = max(pair_areas)
    active_pair_share = sum(1 for a in pair_areas if a >= ACTIVE_PAIR_AREA_MIN) / len(pair_areas)
    active_quads_med = statistics.median(pair_quads_list)
    active_quads_max = max(pair_quads_list)
    bbox_area_med = statistics.median(pair_bbox_areas)

    if changed_area_p90 < 0.001:
        changed_area = "none"
    elif changed_area_p90 < AREA_TINY_BELOW:
        changed_area = "tiny"
    elif changed_area_p90 < AREA_REGIONAL_BELOW:
        changed_area = "regional"
    else:
        changed_area = "global"

    if changed_area == "none":
        spatial_spread = "none"
    elif changed_area_p90 >= AREA_REGIONAL_BELOW or (active_quads_max >= 4 and bbox_area_med >= 0.50):
        spatial_spread = "fullscreen"
    elif active_quads_med <= 1 and bbox_area_med < 0.25:
        spatial_spread = "corner_local"
    else:
        spatial_spread = "multi_region"

    if changed_area == "none":
        temporal_pattern = "static"
    elif changed_area_max >= 0.10 and active_pair_share <= 0.20:
        temporal_pattern = "single_cut"
    elif active_pair_share >= STEADY_ACTIVE_PAIR_SHARE and changed_area_p90 >= AREA_TINY_BELOW:
        temporal_pattern = "steady_change"
    else:
        temporal_pattern = "flicker_or_cursor"

    return {
        "index": index,
        "changedAreaMedian": round(changed_area_med, 6),
        "changedAreaP90": round(changed_area_p90, 6),
        "changedAreaMax": round(changed_area_max, 6),
        "activePairShare": round(active_pair_share, 6),
        "activeQuadrantsMedian": active_quads_med,
        "activeQuadrantsMax": active_quads_max,
        "bboxAreaMedian": round(bbox_area_med, 6),
        "changed_area": changed_area,
        "spatial_spread": spatial_spread,
        "temporal_pattern": temporal_pattern,
    }


def extract_one(video_path: Path, row: dict) -> tuple[dict, int]:
    idx = int(row["index"])
    start = float(row["start"])
    duration = float(row["end"]) - start
    frames = decode_window_frames(video_path, start, duration, idx)
    return aggregate_window(idx, frames), len(frames)


def validate_output(payload: dict, expected_indices: list[int]) -> None:
    features = payload["features"]
    expected_keys = [str(i) for i in expected_indices]
    if list(features.keys()) != expected_keys:
        missing = sorted(set(expected_keys) - set(features.keys()))
        extra = sorted(set(features.keys()) - set(expected_keys))
        raise RuntimeError(f"feature key mismatch: missing={missing}, extra={extra}")

    numeric_fields = (
        "index",
        "changedAreaMedian",
        "changedAreaP90",
        "changedAreaMax",
        "activePairShare",
        "activeQuadrantsMedian",
        "activeQuadrantsMax",
        "bboxAreaMedian",
    )
    for k, entry in features.items():
        for field in numeric_fields:
            val = entry.get(field)
            if val is None or isinstance(val, bool) or not isinstance(val, (int, float)) or not math.isfinite(val):
                raise RuntimeError(f"invalid numeric value for {k}.{field}: {val!r}")
        if entry["changed_area"] not in VALID_CHANGED_AREA:
            raise RuntimeError(f"invalid changed_area for {k}: {entry['changed_area']!r}")
        if entry["spatial_spread"] not in VALID_SPATIAL_SPREAD:
            raise RuntimeError(f"invalid spatial_spread for {k}: {entry['spatial_spread']!r}")
        if entry["temporal_pattern"] not in VALID_TEMPORAL_PATTERN:
            raise RuntimeError(f"invalid temporal_pattern for {k}: {entry['temporal_pattern']!r}")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--sample-meta", type=Path, default=DEFAULT_SAMPLE_META)
    parser.add_argument("--video", type=Path, default=DEFAULT_VIDEO)
    parser.add_argument("--out", type=Path, default=DEFAULT_OUT)
    parser.add_argument("--workers", type=int, default=4)
    args = parser.parse_args()

    if not args.sample_meta.is_file():
        raise SystemExit(f"sample-meta not found: {args.sample_meta}")
    if not args.video.is_file():
        raise SystemExit(f"source video not found: {args.video}")
    if args.workers < 1:
        raise SystemExit("--workers must be >= 1")

    t0 = time.monotonic()
    samples = json.loads(args.sample_meta.read_text())

    results_by_idx: dict[int, dict] = {}
    frame_counts: list[int] = []
    if args.workers == 1:
        for row in samples:
            entry, n_frames = extract_one(args.video, row)
            results_by_idx[entry["index"]] = entry
            frame_counts.append(n_frames)
    else:
        with cf.ThreadPoolExecutor(max_workers=args.workers) as pool:
            for entry, n_frames in pool.map(lambda r: extract_one(args.video, r), samples):
                results_by_idx[entry["index"]] = entry
                frame_counts.append(n_frames)

    expected_indices = [int(r["index"]) for r in samples]
    features = {str(idx): results_by_idx[idx] for idx in expected_indices}

    payload = {
        "source_video": args.video.name,
        "sample_count": len(expected_indices),
        "extraction": {
            "fps": FPS,
            "width": WIDTH,
            "height": HEIGHT,
            "pixel_diff_threshold": PIXEL_DIFF_THRESHOLD,
        },
        "thresholds": {
            "area_tiny_below": AREA_TINY_BELOW,
            "area_regional_below": AREA_REGIONAL_BELOW,
            "active_pair_area_min": ACTIVE_PAIR_AREA_MIN,
            "steady_active_pair_share": STEADY_ACTIVE_PAIR_SHARE,
        },
        "features": features,
    }

    validate_output(payload, expected_indices)
    args.out.write_text(json.dumps(payload, indent=1, ensure_ascii=False) + "\n")
    elapsed = time.monotonic() - t0

    dist = {
        "changed_area": dict(Counter(e["changed_area"] for e in features.values())),
        "spatial_spread": dict(Counter(e["spatial_spread"] for e in features.values())),
        "temporal_pattern": dict(Counter(e["temporal_pattern"] for e in features.values())),
    }
    print(
        json.dumps(
            {
                "sample_count": len(features),
                "frames_per_window_min": min(frame_counts),
                "frames_per_window_max": max(frame_counts),
                "elapsed_seconds": round(elapsed, 2),
                "distributions": dist,
                "out": str(args.out),
            },
            indent=2,
            ensure_ascii=False,
        )
    )


if __name__ == "__main__":
    main()
