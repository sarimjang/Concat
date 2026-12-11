#!/usr/bin/env python3
"""concat-egy.9.6 spike harness: offline rule baseline, Jev dry-run, guarded run, and scoring.

    python3 spike.py baseline [--mode {a,ab,both}]
    python3 spike.py dry-run --out /tmp/concat-spike-9.6-dryrun [--mode {a,ab,both}]
    python3 spike.py run --out /tmp/concat-spike-9.6-run [--mode {a,ab}] --cap-usd 0.5 --confirm-send
    python3 spike.py score --out /tmp/concat-spike-9.6-run [--mode {a,ab}]

What leaves the machine during `run`: ONLY named feature buckets (`audio`,
`pause`, `motion`, `scene_jump`, and in `--mode ab` also `changed_area`,
`spatial_spread`, `temporal_pattern` on `current`) plus static `current_intent`
and `legend`. Zero raw numbers, zero video frames, zero speech transcripts, and
zero OCR text leave the machine.
TYPESAFE_API_KEY is read only during `run` with `--confirm-send` and never printed.
"""

import argparse
import concurrent.futures as cf
import csv
import json
import os
import statistics
import threading
import time
import urllib.error
import urllib.request
from collections import Counter
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[3]
WINDOWS_PATH = HERE / "windows.json"
LABELS_PATH = HERE / "label-sheet.csv"
B1_FEATURES_PATH = HERE / "b1-features.json"

ENDPOINT = "https://api.typesafe.ai/v1/systemone"
MODEL = "jev-1.14.0"
USD_PER_INPUT_TOKEN = 0.042 / 1_000_000  # models.md: input tokens only
CONCURRENCY = 6
GATE_F1 = 0.80
GATE_CONTENT_LOSS_FP = 0.05
TRACK_A_RULES = ("ruleIdle", "ruleLowStill", "ruleLongPauseStill")
JEV_THRESHOLDS = (0.4, 0.5, 0.6, 0.7)

CURRENT_INTENT = (
    "Editing a long screen-recorded tutorial/coding video. Speed up dead waiting "
    "or idle stretches without losing narration or silent but meaningful screen demonstrations."
)

LEGEND = {
    "window_duration": "10 seconds per slot (prev2..prev1..current..next1..next2 cover 50 seconds)",
    "audio": "silent (<25% voiced frames), low (25-50%), normal (>=50%)",
    "pause": "longest continuous unvoiced stretch in slot: none (<1s), brief (1-2.5s), medium (2.5-5s), long (>=5s)",
    "motion": "sustained screen change across the slot: static, slow, busy",
    "scene_jump": "abrupt visual cut/scroll peak within the slot: none, minor, major",
}

B1_BUCKET_FIELDS = ("changed_area", "spatial_spread", "temporal_pattern")

B1_ALLOWED_BUCKETS = {
    "changed_area": ("none", "tiny", "regional", "global"),
    "spatial_spread": ("none", "corner_local", "multi_region", "fullscreen"),
    "temporal_pattern": ("static", "flicker_or_cursor", "single_cut", "steady_change"),
}

B1_LEGEND = {
    "changed_area": "fraction of screen pixels changing in current: none (<0.1%), tiny (<1%), regional (1-15%), global (>=15%)",
    "spatial_spread": "spatial footprint of changes in current: none, corner_local (single localized area/corner), multi_region (across multiple regions), fullscreen (full-frame shift)",
    "temporal_pattern": "temporal dynamics in current: static (no change), flicker_or_cursor (intermittent small/cursor changes), single_cut (one abrupt transition), steady_change (sustained change across frame pairs)",
}

QUESTIONS = {
    "waiting_for_output": {
        "type": "noul",
        "instructions": (
            "Is the speaker mostly paused/waiting or idle in `current` (e.g., waiting for "
            "output, loading, or thinking) rather than actively teaching or working?"
        ),
        "criteria": {
            "true": "The current slot is mostly dead waiting/idle time suitable for speeding up.",
            "false": "The current slot contains active narration, meaningful demonstration, or is boundary-unclear.",
        },
    },
    "someone_explaining": {
        "type": "noul",
        "instructions": "Is the speaker actively talking or explaining to the viewer in `current`?",
        "criteria": {
            "true": "Voice activity in `current` (or sustained across adjacent slots) indicates active explanation.",
            "false": "The speaker is quiet or pausing rather than continuously explaining.",
        },
    },
    "on_screen_change_is_meaningful": {
        "type": "noul",
        "instructions": (
            "Do the screen dynamics in `current` (relative to neighbors) suggest meaningful "
            "on-screen work/demonstration rather than an idle static screen?"
        ),
        "criteria": {
            "true": "Screen motion or transitions indicate substantive user/UI demonstration even if quiet.",
            "false": "Screen change is negligible or consistent with an idle wait.",
        },
    },
}


def load_windows():
    data = json.loads(WINDOWS_PATH.read_text())
    return {w["index"]: w for w in data["windows"]}, data


def load_b1_features(required_indices=None):
    """Load only validated B1 spatial/temporal bucket strings from b1-features.json."""
    if not B1_FEATURES_PATH.exists():
        raise SystemExit(
            f"missing {B1_FEATURES_PATH}; run extract_b1.py before using --mode ab/both"
        )
    data = json.loads(B1_FEATURES_PATH.read_text())
    raw_features = data.get("features")
    if not isinstance(raw_features, dict):
        raise SystemExit(f"invalid {B1_FEATURES_PATH}: missing top-level 'features' mapping")

    by_idx = {}
    for k, entry in raw_features.items():
        if not isinstance(entry, dict):
            raise SystemExit(f"invalid {B1_FEATURES_PATH}: entry for {k!r} is not an object")
        idx = int(k)
        buckets = {}
        for field in B1_BUCKET_FIELDS:
            val = entry.get(field)
            if val not in B1_ALLOWED_BUCKETS[field]:
                raise SystemExit(
                    f"invalid B1 bucket in {B1_FEATURES_PATH} for index {idx} {field}: {val!r}"
                )
            buckets[field] = val
        by_idx[idx] = buckets

    if required_indices is not None:
        missing = [idx for idx in required_indices if idx not in by_idx]
        if missing:
            raise SystemExit(
                f"{B1_FEATURES_PATH} is missing {len(missing)} sampled indices: {missing[:10]}"
            )
    return by_idx, data


def parse_bool_yn(raw: str):
    v = raw.strip().lower()
    if not v:
        return None
    if v in ("y", "yes", "1", "true"):
        return True
    if v in ("n", "no", "0", "false"):
        return False
    raise ValueError(f"invalid speed_up_ok value: {raw!r} (expected y/n)")


def load_labels():
    rows = []
    with LABELS_PATH.open(newline="") as f:
        reader = csv.DictReader(f)
        field_label = next(k for k in reader.fieldnames if k.startswith("label"))
        field_ok = next(k for k in reader.fieldnames if k.startswith("speed_up_ok"))
        for raw in reader:
            idx = int(raw["index"])
            lbl = raw[field_label].strip().lower()
            ok = parse_bool_yn(raw[field_ok])
            if ok is None and lbl == "idle":
                ok = True
            elif ok is None and lbl in ("explain", "demo", "mixed"):
                ok = False
            rows.append(
                {
                    "index": idx,
                    "start": float(raw["start"]),
                    "end": float(raw["end"]),
                    "timecode": raw["timecode"],
                    "label": lbl or None,
                    "speed_up_ok": ok,
                    "note": raw.get("note", "").strip(),
                }
            )
    return rows


def slot_summary(w):
    if w == "boundary":
        return "boundary"
    return {
        "audio": w["audio"],
        "pause": w["pause"],
        "motion": w["motion"],
        "scene_jump": w.get("sceneJump", w.get("scene_jump")),
    }


def build_request(w, mode: str = "a", b1=None):
    """Build a Jev request payload containing ONLY named buckets (no raw numbers/images/text)."""
    nb = w["neighbors"]
    current = slot_summary(w)
    legend = dict(LEGEND)
    if mode == "ab":
        if b1 is None:
            raise ValueError(f"B1 buckets required for mode='ab' (window {w['index']})")
        for field in B1_BUCKET_FIELDS:
            val = b1[field]
            if val not in B1_ALLOWED_BUCKETS[field]:
                raise ValueError(f"unexpected B1 bucket {field}={val!r}")
            current[field] = val
        legend.update(B1_LEGEND)
    elif mode != "a":
        raise ValueError(f"unsupported request mode: {mode!r}")

    return {
        "model": MODEL,
        "state": {
            "current_intent": CURRENT_INTENT,
            "legend": legend,
            "current": current,
            "timeline_context": {
                "prev2": slot_summary(nb["prev2"]),
                "prev1": slot_summary(nb["prev1"]),
                "current": slot_summary(w),
                "next1": slot_summary(nb["next1"]),
                "next2": slot_summary(nb["next2"]),
            },
        },
        "questions": QUESTIONS,
    }


def rule_ab_strict(w, b1) -> bool:
    """Combined A+B1 strict idle rule."""
    if w["audio"] != "silent":
        return False
    if w["motion"] == "static":
        return True
    return (
        b1["changed_area"] in ("none", "tiny")
        and b1["spatial_spread"] in ("none", "corner_local")
        and b1["temporal_pattern"] != "steady_change"
    )


def classify_two_stage(w, b1) -> str:
    """Stage-1 A+B1 gate: skip_keep_1x, skip_idle, or gray_zone (sent to Jev)."""
    if w["audio"] == "normal":
        return "skip_keep_1x"
    if w["audio"] == "silent" and b1["changed_area"] == "none":
        return "skip_idle"
    return "gray_zone"


def estimated_tokens(body):
    return int(len(json.dumps(body, ensure_ascii=False)) / 3.5) + 1


def eval_binary(y_true, y_pred, labels_list):
    tp = sum(1 for t, p in zip(y_true, y_pred) if t and p)
    fp = sum(1 for t, p in zip(y_true, y_pred) if (not t) and p)
    fn = sum(1 for t, p in zip(y_true, y_pred) if t and (not p))
    tn = sum(1 for t, p in zip(y_true, y_pred) if (not t) and (not p))
    prec = tp / (tp + fp) if (tp + fp) else 0.0
    rec = tp / (tp + fn) if (tp + fn) else 0.0
    f1 = (2 * prec * rec / (prec + rec)) if (prec + rec) else 0.0
    content = [
        (t, p, l) for t, p, l in zip(y_true, y_pred, labels_list) if not t
    ]
    content_fp = sum(1 for _, p, _ in content if p)
    demo_total = sum(1 for _, _, l in content if l == "demo")
    demo_fp = sum(1 for _, p, l in content if l == "demo" and p)
    return {
        "tp": tp,
        "fp": fp,
        "fn": fn,
        "tn": tn,
        "precision": round(prec, 3),
        "recall": round(rec, 3),
        "f1": round(f1, 3),
        "content_loss_fp": f"{content_fp}/{len(content)} ({content_fp / len(content):.1%})" if content else "0/0",
        "content_loss_rate": round(content_fp / len(content), 4) if content else 0.0,
        "demo_fp": f"{demo_fp}/{demo_total}" if demo_total else "0/0",
    }


def compute_two_stage_cost_summary(labels, by_idx, b1_by_idx):
    """Compute Stage-1 gate counts and estimated Jev token/USD savings across sampled windows."""
    gate_counts = Counter()
    full_ab_tokens = 0
    gray_ab_tokens = 0
    full_a_tokens = 0

    for row in labels:
        idx = row["index"]
        w = by_idx[idx]
        b1 = b1_by_idx[idx]
        gate = classify_two_stage(w, b1)
        gate_counts[gate] += 1
        tok_a = estimated_tokens(build_request(w, mode="a"))
        tok_ab = estimated_tokens(build_request(w, mode="ab", b1=b1))
        full_a_tokens += tok_a
        full_ab_tokens += tok_ab
        if gate == "gray_zone":
            gray_ab_tokens += tok_ab

    total = len(labels)
    skip_keep_1x = gate_counts["skip_keep_1x"]
    skip_idle = gate_counts["skip_idle"]
    skipped_total = skip_keep_1x + skip_idle
    gray_zone = gate_counts["gray_zone"]

    full_ab_usd = full_ab_tokens * USD_PER_INPUT_TOKEN
    gray_ab_usd = gray_ab_tokens * USD_PER_INPUT_TOKEN
    savings_ab_tokens = full_ab_tokens - gray_ab_tokens
    savings_ab_usd = full_ab_usd - gray_ab_usd
    savings_ab_pct = (savings_ab_tokens / full_ab_tokens * 100.0) if full_ab_tokens else 0.0
    savings_vs_a_tokens = full_a_tokens - gray_ab_tokens
    savings_vs_a_usd = (full_a_tokens - gray_ab_tokens) * USD_PER_INPUT_TOKEN
    savings_vs_a_pct = (savings_vs_a_tokens / full_a_tokens * 100.0) if full_a_tokens else 0.0

    return {
        "total": total,
        "skipKeep1x": skip_keep_1x,
        "skipHighConfidenceIdle": skip_idle,
        "skippedTotal": skipped_total,
        "grayZone": gray_zone,
        "grayZoneShare": round(gray_zone / total, 4) if total else 0.0,
        "estimatedRequestSavingsPct": round(skipped_total / total * 100.0, 1) if total else 0.0,
        "fullBatchAbRequests": total,
        "twoStageRequests": gray_zone,
        "fullBatchAbEstInputTokens": full_ab_tokens,
        "twoStageEstInputTokens": gray_ab_tokens,
        "estimatedTokenSavingsVsAb": savings_ab_tokens,
        "fullBatchAbEstCostUsd": round(full_ab_usd, 6),
        "twoStageEstCostUsd": round(gray_ab_usd, 6),
        "estimatedCostSavingsUsdVsAb": round(savings_ab_usd, 6),
        "estimatedCostSavingsPctVsAb": round(savings_ab_pct, 1),
        "estimatedTokenSavingsVsA": savings_vs_a_tokens,
        "estimatedCostSavingsUsdVsA": round(savings_vs_a_usd, 6),
        "estimatedCostSavingsPctVsA": round(savings_vs_a_pct, 1),
    }


def eval_stage1_skipped(labeled, by_idx, b1_by_idx):
    """Evaluate Stage-1 gate errors on windows skipped before Jev."""
    keep_rows = [r for r in labeled if classify_two_stage(by_idx[r["index"]], b1_by_idx[r["index"]]) == "skip_keep_1x"]
    idle_rows = [r for r in labeled if classify_two_stage(by_idx[r["index"]], b1_by_idx[r["index"]]) == "skip_idle"]
    return {
        "skipKeep1x": {
            "count": len(keep_rows),
            "missedIdleFn": sum(1 for r in keep_rows if r["speed_up_ok"]),
        },
        "skipHighConfidenceIdle": {
            "count": len(idle_rows),
            "contentLossFp": sum(1 for r in idle_rows if not r["speed_up_ok"]),
            "demoFp": sum(1 for r in idle_rows if r["label"] == "demo" and not r["speed_up_ok"]),
        },
        "grayZoneCount": len(labeled) - len(keep_rows) - len(idle_rows),
    }


def rule_predictions_map(rows, by_idx, b1_by_idx=None):
    preds = {
        col: [by_idx[r["index"]][col] for r in rows]
        for col in TRACK_A_RULES
    }
    if b1_by_idx is not None:
        preds["ruleAB_strict"] = [
            rule_ab_strict(by_idx[r["index"]], b1_by_idx[r["index"]]) for r in rows
        ]
    return preds


def cmd_baseline(mode: str):
    by_idx, _ = load_windows()
    labels = load_labels()
    b1_by_idx = None
    if mode in ("ab", "both"):
        b1_by_idx, _ = load_b1_features(required_indices=[r["index"] for r in labels])

    labeled = [r for r in labels if r["speed_up_ok"] is not None]
    unlabeled = len(labels) - len(labeled)
    if not labeled:
        sample_preds = rule_predictions_map(labels, by_idx, b1_by_idx)
        summary = {
            "mode": mode,
            "total": len(labels),
            "labeled": 0,
            "unlabeled": unlabeled,
            "status": "awaiting human labels in label-sheet.csv",
            "rulePositiveCountsOnSample": {
                name: sum(1 for v in vals if v) for name, vals in sample_preds.items()
            },
        }
        if b1_by_idx is not None:
            summary["b1BucketDistributions"] = {
                field: dict(Counter(b1_by_idx[r["index"]][field] for r in labels))
                for field in B1_BUCKET_FIELDS
            }
            summary["twoStageGrayZone"] = compute_two_stage_cost_summary(labels, by_idx, b1_by_idx)
        print(json.dumps(summary, indent=1, ensure_ascii=False))
        return

    y_true = [r["speed_up_ok"] for r in labeled]
    lbls = [r["label"] or ("idle" if r["speed_up_ok"] else "other") for r in labeled]
    preds_map = rule_predictions_map(labeled, by_idx, b1_by_idx)
    out = {
        "mode": mode,
        "total": len(labels),
        "labeled": len(labeled),
        "unlabeled": unlabeled,
        "positives": sum(y_true),
        "negatives": len(y_true) - sum(y_true),
        "rules": {
            name: eval_binary(y_true, vals, lbls) for name, vals in preds_map.items()
        },
    }
    if b1_by_idx is not None:
        two_stage = compute_two_stage_cost_summary(labels, by_idx, b1_by_idx)
        two_stage["labeledStage1Gate"] = eval_stage1_skipped(labeled, by_idx, b1_by_idx)
        out["twoStageGrayZone"] = two_stage
    print(json.dumps(out, indent=1, ensure_ascii=False))


def _write_dry_run_mode(labels, by_idx, b1_by_idx, req_dir: Path, rel_prefix: str, mode: str):
    req_dir.mkdir(parents=True, exist_ok=True)
    jobs = []
    total_tokens = 0
    total_bytes = 0
    sample_body = None
    for row in labels:
        idx = row["index"]
        w = by_idx[idx]
        b1 = b1_by_idx[idx] if b1_by_idx is not None else None
        body = build_request(w, mode=mode, b1=b1 if mode == "ab" else None)
        if sample_body is None:
            sample_body = body
        raw_json = json.dumps(body, ensure_ascii=False, indent=1)
        toks = estimated_tokens(body)
        nbytes = len(raw_json.encode())
        total_tokens += toks
        total_bytes += nbytes
        fname = f"w{idx:04d}.json"
        (req_dir / fname).write_text(raw_json)
        job = {
            "index": idx,
            "timecode": row["timecode"],
            "file": f"{rel_prefix}/{fname}",
            "estTokens": toks,
            "bytes": nbytes,
        }
        if b1 is not None:
            gate = classify_two_stage(w, b1)
            job["stage1Gate"] = gate
            job["grayZone"] = gate == "gray_zone"
        jobs.append(job)
    return {
        "jobs": jobs,
        "requests": len(jobs),
        "totalBytes": total_bytes,
        "estimatedInputTokens": total_tokens,
        "estimatedCostUsd": round(total_tokens * USD_PER_INPUT_TOKEN, 6),
        "sampleBody": sample_body,
    }


def _format_comparison_table(rows):
    header = (
        f"{'Variant':<15} {'Requests':>8} {'Est Tokens':>12} "
        f"{'Est Cost (USD)':>15} {'Req Saved':>10} {'Cost Saved':>11}"
    )
    lines = [header, "-" * len(header)]
    for name, r in rows:
        lines.append(
            f"{name:<15} {r['requests']:>8d} {r['estimatedInputTokens']:>12,d} "
            f"${r['estimatedCostUsd']:>14.6f} {r.get('reqSaved', '-'):>10} {r.get('costSaved', '-'):>11}"
        )
    return "\n".join(lines)


def cmd_dry_run(out: Path, mode: str):
    by_idx, _ = load_windows()
    labels = load_labels()
    b1_by_idx = None
    if mode in ("ab", "both"):
        b1_by_idx, _ = load_b1_features(required_indices=[r["index"] for r in labels])
    out.mkdir(parents=True, exist_ok=True)

    if mode in ("a", "ab"):
        res = _write_dry_run_mode(labels, by_idx, b1_by_idx, out / "requests", "requests", mode)
        summary = {
            "mode": mode,
            "endpoint": ENDPOINT,
            "model": MODEL,
            "requests": res["requests"],
            "totalBytes": res["totalBytes"],
            "estimatedInputTokens": res["estimatedInputTokens"],
            "estimatedCostUsd": res["estimatedCostUsd"],
            "outDir": str(out),
            "samplePayloadKeys": list(res["sampleBody"]["state"].keys()),
            "sampleCurrentKeys": list(res["sampleBody"]["state"]["current"].keys()),
            "questions": list(res["sampleBody"]["questions"].keys()),
        }
        if mode == "ab":
            two_stage = compute_two_stage_cost_summary(labels, by_idx, b1_by_idx)
            summary["twoStageGrayZone"] = two_stage
            summary["comparison"] = {
                "ab": {
                    "requests": res["requests"],
                    "estimatedInputTokens": res["estimatedInputTokens"],
                    "estimatedCostUsd": res["estimatedCostUsd"],
                },
                "ab_two_stage": {
                    "requests": two_stage["twoStageRequests"],
                    "estimatedInputTokens": two_stage["twoStageEstInputTokens"],
                    "estimatedCostUsd": two_stage["twoStageEstCostUsd"],
                },
            }
        (out / "manifest.json").write_text(
            json.dumps({"summary": summary, "jobs": res["jobs"]}, indent=1, ensure_ascii=False)
        )
        print(json.dumps(summary, indent=1, ensure_ascii=False))
        print("===SAMPLE_REQUEST===")
        print(json.dumps(res["sampleBody"], indent=1, ensure_ascii=False))
        return

    # mode == "both"
    res_a = _write_dry_run_mode(labels, by_idx, None, out / "a" / "requests", "a/requests", "a")
    res_ab = _write_dry_run_mode(labels, by_idx, b1_by_idx, out / "ab" / "requests", "ab/requests", "ab")
    two_stage = compute_two_stage_cost_summary(labels, by_idx, b1_by_idx)
    gray_bytes = sum(j["bytes"] for j in res_ab["jobs"] if j.get("grayZone"))

    comparison = {
        "a": {
            "requests": res_a["requests"],
            "totalBytes": res_a["totalBytes"],
            "estimatedInputTokens": res_a["estimatedInputTokens"],
            "estimatedCostUsd": res_a["estimatedCostUsd"],
        },
        "ab": {
            "requests": res_ab["requests"],
            "totalBytes": res_ab["totalBytes"],
            "estimatedInputTokens": res_ab["estimatedInputTokens"],
            "estimatedCostUsd": res_ab["estimatedCostUsd"],
        },
        "ab_two_stage": {
            "requests": two_stage["twoStageRequests"],
            "totalBytes": gray_bytes,
            "estimatedInputTokens": two_stage["twoStageEstInputTokens"],
            "estimatedCostUsd": two_stage["twoStageEstCostUsd"],
        },
    }
    summary = {
        "mode": "both",
        "endpoint": ENDPOINT,
        "model": MODEL,
        "outDir": str(out),
        "comparison": comparison,
        "twoStageGrayZone": two_stage,
        "samplePayloadKeys": {
            "a": list(res_a["sampleBody"]["state"].keys()),
            "ab": list(res_ab["sampleBody"]["state"].keys()),
        },
        "sampleCurrentKeys": {
            "a": list(res_a["sampleBody"]["state"]["current"].keys()),
            "ab": list(res_ab["sampleBody"]["state"]["current"].keys()),
        },
        "questions": list(res_ab["sampleBody"]["questions"].keys()),
    }
    (out / "manifest.json").write_text(
        json.dumps(
            {"summary": summary, "jobs": {"a": res_a["jobs"], "ab": res_ab["jobs"]}},
            indent=1,
            ensure_ascii=False,
        )
    )
    print(json.dumps(summary, indent=1, ensure_ascii=False))
    print("\n===SIDE_BY_SIDE_COST_COMPARISON===")
    print(
        _format_comparison_table(
            [
                ("a", comparison["a"]),
                ("ab", comparison["ab"]),
                (
                    "ab_two_stage",
                    {
                        **comparison["ab_two_stage"],
                        "reqSaved": f"{two_stage['skippedTotal']}/{two_stage['total']}",
                        "costSaved": f"{two_stage['estimatedCostSavingsPctVsAb']:.1f}%",
                    },
                ),
            ]
        )
    )
    print(
        f"\nStage-1 gate: skip_keep_1x={two_stage['skipKeep1x']}, "
        f"skip_idle={two_stage['skipHighConfidenceIdle']}, "
        f"gray_zone={two_stage['grayZone']} / {two_stage['total']} "
        f"(saves US${two_stage['estimatedCostSavingsUsdVsAb']:.6f} vs ab, "
        f"US${two_stage['estimatedCostSavingsUsdVsA']:.6f} vs a)"
    )
    print("===SAMPLE_REQUEST_A===")
    print(json.dumps(res_a["sampleBody"], indent=1, ensure_ascii=False))
    print("===SAMPLE_REQUEST_AB===")
    print(json.dumps(res_ab["sampleBody"], indent=1, ensure_ascii=False))


def send(body):
    key = os.environ.get("TYPESAFE_API_KEY")
    if not key:
        raise SystemExit("TYPESAFE_API_KEY is not set")
    data = json.dumps(body, ensure_ascii=False).encode()
    headers = {"Authorization": "Bearer " + key, "Content-Type": "application/json"}
    for attempt in range(4):
        started = time.monotonic()
        req = urllib.request.Request(ENDPOINT, data=data, method="POST", headers=headers)
        try:
            with urllib.request.urlopen(req, timeout=60) as resp:
                return json.loads(resp.read()), time.monotonic() - started
        except urllib.error.HTTPError as err:
            if err.code in (429, 529) and attempt < 3:
                time.sleep(float(err.headers.get("retry-after") or 2**attempt))
                continue
            detail = err.read().decode(errors="replace")[:500]
            raise RuntimeError(f"HTTP {err.code}: {detail}") from None
    raise RuntimeError("rate-limited after 4 attempts")


def cmd_run(out: Path, cap_usd: float, confirm_send: bool, mode: str, two_stage: bool = False):
    if not confirm_send:
        raise SystemExit("refusing live network calls without --confirm-send")
    if not os.environ.get("TYPESAFE_API_KEY"):
        raise SystemExit("TYPESAFE_API_KEY is not set")

    by_idx, _ = load_windows()
    labels = load_labels()
    b1_by_idx = None
    if mode == "ab":
        b1_by_idx, _ = load_b1_features(required_indices=[r["index"] for r in labels])

    jobs = []
    skipped_counts = Counter()
    for r in labels:
        idx = r["index"]
        w = by_idx[idx]
        b1 = b1_by_idx[idx] if b1_by_idx is not None else None
        if two_stage and b1 is not None:
            gate = classify_two_stage(w, b1)
            if gate != "gray_zone":
                skipped_counts[gate] += 1
                continue
        jobs.append((idx, build_request(w, mode=mode, b1=b1)))

    if two_stage:
        print(
            f"two-stage filter: skipped keep_1x={skipped_counts['skip_keep_1x']}, "
            f"idle={skipped_counts['skip_idle']}; queued gray_zone={len(jobs)}"
        )

    est = sum(estimated_tokens(b) for _, b in jobs) * USD_PER_INPUT_TOKEN
    if est > cap_usd:
        raise SystemExit(f"estimated US${est:.4f} exceeds cap US${cap_usd:.4f}")

    raw_dir = out / "raw"
    raw_dir.mkdir(parents=True, exist_ok=True)
    if not jobs:
        print("sent 0; 0 input tokens, US$0.00000")
        return

    spent = {"tokens": 0}
    lock = threading.Lock()
    stop = threading.Event()

    def one(item):
        idx, body = item
        if stop.is_set():
            return idx, "skipped: cap reached"
        resp, sec = send(body)
        tokens = (resp.get("usage") or {}).get("input_tokens") or 0
        with lock:
            spent["tokens"] += tokens
            if spent["tokens"] * USD_PER_INPUT_TOKEN > cap_usd:
                stop.set()
        rec = {"index": idx, "mode": mode, "seconds": round(sec, 3), "response": resp}
        (raw_dir / f"w{idx:04d}.json").write_text(json.dumps(rec, ensure_ascii=False))
        return idx, "ok"

    print(*one(jobs[0]))
    with cf.ThreadPoolExecutor(CONCURRENCY) as ex:
        for idx, status in ex.map(one, jobs[1:]):
            if status != "ok":
                print(f"w{idx:04d}: {status}")
    usd = spent["tokens"] * USD_PER_INPUT_TOKEN
    print(f"sent {len(jobs)} (mode={mode}); {spent['tokens']:,} input tokens, US${usd:.5f}")


def jev_predict(resp, thr: float) -> bool:
    ans = resp["answers"]
    p_wait = ans["waiting_for_output"]["noul"]
    p_exp = ans["someone_explaining"]["noul"]
    p_meaningful = ans["on_screen_change_is_meaningful"]["noul"]
    return p_wait >= thr and p_exp < 0.5 and p_meaningful < 0.5


def cmd_score(out: Path, mode: str):
    by_idx, _ = load_windows()
    all_labels = load_labels()
    labels = [r for r in all_labels if r["speed_up_ok"] is not None]
    if not labels:
        raise SystemExit("no labeled rows in label-sheet.csv")

    b1_by_idx = None
    if mode == "ab":
        b1_by_idx, _ = load_b1_features(required_indices=[r["index"] for r in all_labels])
    elif B1_FEATURES_PATH.exists():
        b1_by_idx, _ = load_b1_features(required_indices=[r["index"] for r in all_labels])

    raw_dir = out / "raw"
    if not raw_dir.exists() and (out / mode / "raw").exists():
        raw_dir = out / mode / "raw"

    responses = {}
    tokens = 0
    seconds = []
    for p in sorted(raw_dir.glob("w*.json")):
        rec = json.loads(p.read_text())
        rec_mode = rec.get("mode")
        if rec_mode is not None and rec_mode != mode:
            raise SystemExit(f"{p} was recorded with --mode {rec_mode}, cannot score as --mode {mode}")
        responses[rec["index"]] = rec["response"]
        tokens += (rec["response"].get("usage") or {}).get("input_tokens") or 0
        seconds.append(rec["seconds"])

    if not responses:
        raise SystemExit(f"no saved responses found under {raw_dir}")

    scored = [r for r in labels if r["index"] in responses]
    has_gray_labeled = b1_by_idx is not None and any(
        classify_two_stage(by_idx[r["index"]], b1_by_idx[r["index"]]) == "gray_zone"
        for r in labels
    )
    if not scored and (mode == "a" or has_gray_labeled):
        raise SystemExit(f"no saved responses matching labeled indices under {raw_dir}")

    if b1_by_idx is not None:
        baseline_rows = [
            r
            for r in labels
            if classify_two_stage(by_idx[r["index"]], b1_by_idx[r["index"]]) != "gray_zone"
            or r["index"] in responses
        ]
    else:
        baseline_rows = scored

    base_y_true = [r["speed_up_ok"] for r in baseline_rows]
    base_lbls = [r["label"] or ("idle" if r["speed_up_ok"] else "other") for r in baseline_rows]
    base_preds = rule_predictions_map(baseline_rows, by_idx, b1_by_idx)

    out_summary = {
        "mode": mode,
        "scored": len(scored),
        "baselineEvaluated": len(baseline_rows),
        "tokens": tokens,
        "usd": round(tokens * USD_PER_INPUT_TOKEN, 5),
        "latencyMedianS": round(statistics.median(seconds), 3) if seconds else None,
        "baselines": {
            name: eval_binary(base_y_true, vals, base_lbls)
            for name, vals in base_preds.items()
        },
        "jevThresholds": {},
    }

    if scored:
        y_true = [r["speed_up_ok"] for r in scored]
        lbls = [r["label"] or ("idle" if r["speed_up_ok"] else "other") for r in scored]
        for thr in JEV_THRESHOLDS:
            preds = [jev_predict(responses[r["index"]], thr) for r in scored]
            res = eval_binary(y_true, preds, lbls)
            res["passedGate"] = res["f1"] >= GATE_F1 and res["content_loss_rate"] <= GATE_CONTENT_LOSS_FP
            out_summary["jevThresholds"][f"wait>={thr}"] = res

    if b1_by_idx is not None:
        two_stage_cost = compute_two_stage_cost_summary(all_labels, by_idx, b1_by_idx)
        evaluable = [
            r
            for r in labels
            if classify_two_stage(by_idx[r["index"]], b1_by_idx[r["index"]]) != "gray_zone"
            or r["index"] in responses
        ]
        missing_gray = [
            r["index"]
            for r in labels
            if classify_two_stage(by_idx[r["index"]], b1_by_idx[r["index"]]) == "gray_zone"
            and r["index"] not in responses
        ]
        gray_tokens = sum(
            (responses[r["index"]].get("usage") or {}).get("input_tokens") or 0
            for r in evaluable
            if classify_two_stage(by_idx[r["index"]], b1_by_idx[r["index"]]) == "gray_zone"
        )
        two_stage_thresholds = {}
        if evaluable and not missing_gray:
            ts_y_true = [r["speed_up_ok"] for r in evaluable]
            ts_lbls = [r["label"] or ("idle" if r["speed_up_ok"] else "other") for r in evaluable]
            for thr in JEV_THRESHOLDS:
                ts_preds = []
                for r in evaluable:
                    w = by_idx[r["index"]]
                    b1 = b1_by_idx[r["index"]]
                    gate = classify_two_stage(w, b1)
                    if gate == "skip_keep_1x":
                        ts_preds.append(False)
                    elif gate == "skip_idle":
                        ts_preds.append(True)
                    else:
                        ts_preds.append(jev_predict(responses[r["index"]], thr))
                res = eval_binary(ts_y_true, ts_preds, ts_lbls)
                res["passedGate"] = res["f1"] >= GATE_F1 and res["content_loss_rate"] <= GATE_CONTENT_LOSS_FP
                two_stage_thresholds[f"wait>={thr}"] = res

        out_summary["twoStageGrayZone"] = {
            **two_stage_cost,
            "labeledStage1Gate": eval_stage1_skipped(labels, by_idx, b1_by_idx),
            "actualGrayZoneTokens": gray_tokens,
            "actualGrayZoneUsd": round(gray_tokens * USD_PER_INPUT_TOKEN, 5),
            "missingGrayZoneIndices": missing_gray,
            "twoStageThresholds": two_stage_thresholds,
        }

    rendered = json.dumps(out_summary, indent=1, ensure_ascii=False) + "\n"
    out.mkdir(parents=True, exist_ok=True)
    (out / "results.json").write_text(rendered)
    (out / f"results-{mode}.json").write_text(rendered)
    if LABELS_PATH == HERE / "label-sheet.csv":
        (HERE / f"results-{mode}.json").write_text(rendered)
        (HERE / "results.json").write_text(rendered)
    print(rendered, end="")


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("command", choices=("baseline", "dry-run", "run", "score"))
    parser.add_argument(
        "--mode",
        choices=("a", "ab", "both"),
        default=None,
        help="feature payload mode (default: both for baseline/dry-run, ab for run/score)",
    )
    parser.add_argument("--out", type=Path, help="scratch directory outside repo")
    parser.add_argument("--cap-usd", type=float, default=0.5, help="spend cap in USD")
    parser.add_argument("--confirm-send", action="store_true", help="required to perform live API calls")
    parser.add_argument(
        "--two-stage",
        action="store_true",
        help="for `run --mode ab`, skip Stage-1 high-confidence slots and send only gray_zone slots",
    )
    args = parser.parse_args()

    if args.mode is None:
        args.mode = "both" if args.command in ("baseline", "dry-run") else "ab"

    if args.command in ("run", "score") and args.mode == "both":
        parser.error("--mode both is only supported for baseline and dry-run")
    if args.two_stage and (args.command != "run" or args.mode != "ab"):
        parser.error("--two-stage is only valid with `run --mode ab`")

    if args.command == "baseline":
        cmd_baseline(args.mode)
        return
    if args.out is None:
        parser.error("--out is required")
    if args.out.resolve().is_relative_to(REPO.resolve()):
        parser.error("--out must be outside the repo")
    if args.command == "dry-run":
        cmd_dry_run(args.out, args.mode)
    elif args.command == "run":
        cmd_run(args.out, args.cap_usd, args.confirm_send, args.mode, two_stage=args.two_stage)
    else:
        cmd_score(args.out, args.mode)


if __name__ == "__main__":
    main()
