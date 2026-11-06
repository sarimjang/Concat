"""Compare ocr_redaction's spans with the redactions already in a project.

Ground truth: every clip of the project (all timelines) that has a mask and a
picture effect, the external scripts' output. Each is turned back into a
media-source px box (these clips have scale 1, no offset, no crop or flip; any
other is refused) and a source-time span. For each, over its time sampled every
`--step` s and its box on a 4 px grid, the share covered by the union of the
OCR spans active then is measured. Over-redaction is the OCR spans' area-time
outside every ground-truth box active then, split into the share at moments
with no ground truth active (`noTruthShare`) and the share beside a ground-truth
box that is active (`besideTruthShare`); `redactedSeconds` is the sampled time
any span is active, `noTruthSeconds` the part of it with no ground truth active.

  python3 gt_compare.py --project ~/Desktop/Concat/on-and-above/concat.json \
      --result <run>/result.json [--start 6500 --end 7000] [--hold-cap 30] > coverage.json

--hold-cap estimates, from one run with `hold` rules, what a hold limited to
that many seconds from the nearest match would have covered (0: no hold): each
span keeps its matched samples, plus held samples within the cap of one, each
piece padded by one `every` as the merger pads. An estimate: a span that
only a hold joined is split here, where the merger might have bridged it.
"""
import argparse
import json
from pathlib import Path

GRID = 4


def truth(document, start, end):
    width, height = document["video"]["width"], document["video"]["height"]
    short = min(width, height)
    found = []
    for timeline in document["timelines"]:
        for clip in timeline["clips"]:
            if not clip.get("mask") or not clip.get("videoEffects"):
                continue
            placed = (clip["scale"], clip["offsetX"], clip["offsetY"], clip["rotation"])
            if placed != (1.0, 0.0, 0.0, 0.0) or clip.get("crop") or clip.get("flipH") or clip.get("flipV"):
                raise SystemExit(f"{clip['id']} is placed or cropped; this script reads only unplaced clips")
            mask = clip["mask"]
            cx, cy = width / 2 + mask["x"] * width, height / 2 + mask["y"] * height
            w, h = mask["width"] * short, mask["height"] * short
            rect = [max(0, cx - w / 2), max(0, cy - h / 2), min(width, cx + w / 2), min(height, cy + h / 2)]
            s0 = clip["sourceStart"]
            s1 = s0 + clip["duration"] * clip.get("speed", 1.0)
            if end is not None and s0 >= end or start is not None and s1 <= start:
                continue
            if start is not None:
                s0 = max(s0, start)
            if end is not None:
                s1 = min(s1, end)
            found.append({"id": clip["id"], "timeline": timeline["id"], "name": clip["name"],
                          "sourceStart": s0, "sourceEnd": s1, "rect": rect})
    return found


def cells(rect):
    x0, y0, x1, y1 = (int(v // GRID) for v in rect)
    return {(x, y) for x in range(x0, max(x0, int(rect[2] // GRID))) for y in range(y0, max(y0, int(rect[3] // GRID)))}


def capped(spans, cap, every):
    out = []
    for span in spans:
        held = [(h["from"], h["to"]) for h in span.get("held") or []]
        if not held:
            out.append(span)
            continue
        t, end = span["sourceStart"] + every, span["sourceEnd"] - every
        samples = []
        while t <= end + 1e-6:
            samples.append(round(t, 6))
            t += every
        is_held = [any(a - 1e-6 <= x <= b + 1e-6 for a, b in held) for x in samples]
        matched = [x for x, h in zip(samples, is_held) if not h]
        keep = [x for x, h in zip(samples, is_held)
                if not h or any(abs(x - m) <= cap + 1e-6 for m in matched)]
        piece = []
        for x in keep + [None]:
            if piece and (x is None or x - piece[-1] > every * 1.5):
                out.append({**span, "sourceStart": max(span["sourceStart"], piece[0] - every),
                            "sourceEnd": min(span["sourceEnd"], piece[-1] + every)})
                piece = []
            if x is not None:
                piece.append(x)
    return out


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--project", required=True)
    parser.add_argument("--result", required=True)
    parser.add_argument("--start", type=float)
    parser.add_argument("--end", type=float)
    parser.add_argument("--step", type=float, default=0.5)
    parser.add_argument("--hold-cap", type=float)
    args = parser.parse_args()
    document = json.loads(Path(args.project).expanduser().read_text())
    result = json.loads(Path(args.result).read_text())
    spans = list(result["spans"])
    if args.hold_cap is not None:
        spans = capped(spans, args.hold_cap, result["report"]["every"])
    gts = truth(document, args.start, args.end)
    rows = []
    for gt in gts:
        want = cells(gt["rect"])
        samples = full = 0
        share_sum = 0.0
        holes = []
        t = gt["sourceStart"]
        while t < gt["sourceEnd"]:
            active = [s for s in spans if s["sourceStart"] <= t <= s["sourceEnd"]]
            have = set()
            for s in active:
                r = s["rect"]
                have |= cells([r["x0"], r["y0"], r["x1"], r["y1"]])
            share = len(want & have) / max(1, len(want))
            samples += 1
            share_sum += share
            if share >= 0.999:
                full += 1
            elif not holes or t - holes[-1][1] > args.step * 1.5:
                holes.append([t, t, share])
            else:
                holes[-1][1] = t
                holes[-1][2] = min(holes[-1][2], share)
            t += args.step
        rows.append({**gt, "samples": samples, "fullyCovered": round(full / max(1, samples), 4),
                     "meanAreaCovered": round(share_sum / max(1, samples), 4),
                     "holes": [{"from": round(a, 2), "to": round(b, 2), "minShare": round(c, 3)} for a, b, c in holes][:40],
                     "holeCount": len(holes)})
    over = total = idle = beside = 0.0
    moments = {}
    for s in spans:
        r = s["rect"]
        mine = cells([r["x0"], r["y0"], r["x1"], r["y1"]])
        t = s["sourceStart"]
        while t < s["sourceEnd"]:
            gt_cells = set()
            for gt in gts:
                if gt["sourceStart"] <= t <= gt["sourceEnd"]:
                    gt_cells |= cells(gt["rect"])
            outside = len(mine - gt_cells) * GRID * GRID * args.step
            over += outside
            moments[round(t / args.step)] = bool(gt_cells)
            if gt_cells:
                beside += outside
            else:
                idle += outside
            total += len(mine) * GRID * GRID * args.step
            t += args.step
    groups = {}
    for row in rows:
        key = "codex" if "Codex" in row["name"] else "line"
        g = groups.setdefault(key, {"clips": 0, "seconds": 0.0, "fullSeconds": 0.0})
        g["clips"] += 1
        length = row["sourceEnd"] - row["sourceStart"]
        g["seconds"] += length
        g["fullSeconds"] += length * row["fullyCovered"]
    for g in groups.values():
        g["fullyCovered"] = round(g["fullSeconds"] / max(1e-9, g["seconds"]), 4)
    print(json.dumps({"groups": groups, "overRedaction": {"pxSecondsOutsideTruth": round(over),
                      "share": round(over / max(1, total), 4),
                      "noTruthShare": round(idle / max(1, total), 4),
                      "besideTruthShare": round(beside / max(1, total), 4),
                      "redactedSeconds": len(moments) * args.step,
                      "noTruthSeconds": sum(not v for v in moments.values()) * args.step}, "truth": rows},
                     ensure_ascii=False, indent=1))


if __name__ == "__main__":
    main()
