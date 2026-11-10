"""Score ocr_redaction results against the user's frame-by-frame verdicts and the ground truth.

The verdicts (`user-verdicts-20261110.txt`) were given on the round-2 review page: each line is
one review row (#N, a span of one rule with its red box, `rows` in verdict-targets.json) and one
moment `t`. The user judged the area of that row's red box on the rendered frame:

  不行（不該遮）  no mask may cover the row's box at t, except what another verdict at the same t
                 allows (a 該遮 target's `allow`, or a 可以 row's box).
  該遮但框太大    the masks over the row's box must cover the target's `must` rects
                 (covered >= MUST_COVERED) and keep inside what is allowed at t
                 (outside share <= OUTSIDE_MAX of the masks' area).
  可以           not scored.

`allow` and `must` are hand-marked on the frame (coordinates only, verdict-targets.json).
OUTSIDE_MAX is 0.15: a mask that overshoots a 265 x 700 px sidebar by 15 px on every side
(about half a text row, what the region needs to absorb box jitter) has 14% of its area outside.

The ground-truth check is gt_compare's on a 4 px grid, with rectangle arithmetic instead of
cell sets: every sampled moment of every ground-truth clip whose box is not wholly inside the
masks active then is a miss. The hand-made clips are coarser than the verdicts: they start
before the private window is on screen and their boxes reach past it (a Codex box runs into the
main pane the verdicts say to leave). `--private` (gt-private.json, marked on frames) cuts each
clip, stretch by stretch, to the private content on screen; `exposed` counts the samples where
that part is not wholly masked, and is the privacy check.

  python3 verdicts.py --project ~/Desktop/Concat/on-and-above/concat.json \
      --result r3=<round 2>/result.json --result r4=<run>/result.json [--private gt-private.json] \
      [--json out.json]
"""

import argparse
import itertools
import json
import re
from pathlib import Path

from gt_compare import GRID, truth

HERE = Path(__file__).resolve().parent
MUST_COVERED = 0.98
OUTSIDE_MAX = 0.15
NO_MASK_TOL = 0.01
STEP = 0.5
LINE = re.compile(
    r"#(\d+) (\S+)　\S+ ｜ 圖 (\S+)（([\d.]+) s） → ([^；\n]+)(；備註：(.*))?"
)


def verdicts(path):
    out = []
    for line in Path(path).read_text().splitlines():
        m = LINE.match(line.strip())
        if m:
            word = m[5]
            kind = (
                "no"
                if word.startswith("不行")
                else "big"
                if word.startswith("該遮")
                else "ok"
            )
            out.append(
                {
                    "row": int(m[1]),
                    "t": float(m[4]),
                    "clock": m[3],
                    "verdict": kind,
                    "note": m[7] or "",
                }
            )
    return out


def area(rects):
    """Area of the union of [x0, y0, x1, y1] rects."""
    rects = [r for r in rects if r[2] > r[0] and r[3] > r[1]]
    if not rects:
        return 0.0
    xs = sorted({v for r in rects for v in (r[0], r[2])})
    total = 0.0
    for a, b in itertools.pairwise(xs):
        spans = sorted((r[1], r[3]) for r in rects if r[0] <= a and r[2] >= b)
        covered, top, bottom = 0.0, None, None
        for y0, y1 in spans:
            if top is None or y0 > bottom:
                if top is not None:
                    covered += bottom - top
                top, bottom = y0, y1
            else:
                bottom = max(bottom, y1)
        if top is not None:
            covered += bottom - top
        total += covered * (b - a)
    return total


def clip(r, to):
    return [max(r[0], to[0]), max(r[1], to[1]), min(r[2], to[2]), min(r[3], to[3])]


def inter(a_rects, b_rects):
    """Area of (union a) ∩ (union b)."""
    return area([clip(a, b) for a in a_rects for b in b_rects])


def minus(a_rects, b_rects):
    """Area of (union a) minus (union b)."""
    return area(a_rects) - inter(a_rects, b_rects)


def as_list(r):
    return [r["x0"], r["y0"], r["x1"], r["y1"]] if isinstance(r, dict) else list(r)


def active(spans, t):
    return [
        as_list(s["rect"])
        for s in spans
        if s["sourceStart"] <= t + 1e-9 and t - 1e-9 <= s["sourceEnd"]
    ]


def snap(r):
    return [
        GRID * (r[0] // GRID),
        GRID * (r[1] // GRID),
        GRID * (r[2] // GRID),
        GRID * (r[3] // GRID),
    ]


def score_verdicts(spans, lines, rows, targets):
    by_time = {}
    for v in lines:
        by_time.setdefault(v["t"], []).append(v)
    target = {(g["row"], g["t"]): g for g in targets}
    out = []
    for v in lines:
        if v["verdict"] == "ok":
            continue
        row = rows[str(v["row"])]
        box = as_list(row["rect"])
        allowed = []
        for other in by_time[v["t"]]:
            if other["verdict"] == "ok":
                allowed.append(as_list(rows[str(other["row"])]["rect"]))
            elif other["verdict"] == "big":
                allowed += target[(other["row"], other["t"])]["allow"]
        masks = active(spans, v["t"])
        rec = {**v, "rule": row["rule"]}
        if v["verdict"] == "no":
            over = minus([clip(m, box) for m in masks], allowed)
            rec["maskedOutsideAllowed"] = round(over / max(1.0, area([box])), 4)
            rec["pass"] = over <= NO_MASK_TOL * area([box])
            rec["why"] = (
                ""
                if rec["pass"]
                else f"{rec['maskedOutsideAllowed']:.0%} of the row's box masked"
            )
        else:
            g = target[(v["row"], v["t"])]
            near = [m for m in masks if inter([m], [box] + g["allow"] + g["must"]) > 0]
            must = area(g["must"])
            covered = inter(near, g["must"]) / must if must else 1.0
            outside = minus(near, allowed) / area(near) if near else 0.0
            rec.update({"covered": round(covered, 4), "outside": round(outside, 4)})
            if not g["must"]:
                rec["pass"] = outside <= OUTSIDE_MAX
            else:
                rec["pass"] = covered >= MUST_COVERED and outside <= OUTSIDE_MAX
            whys = []
            if g["must"] and covered < MUST_COVERED:
                whys.append(
                    f"covers {covered:.0%} of the private rows" if near else "no mask"
                )
            if outside > OUTSIDE_MAX:
                whys.append(f"{outside:.0%} of the mask outside the allowed area")
            rec["why"] = "; ".join(whys)
        out.append(rec)
    return out


def stretch_at(private, clip, t):
    for stretch in (private or {}).get(clip, []):
        if stretch["from"] - 1e-6 <= t <= stretch["to"] + 1e-6:
            return stretch
    return None


def gt_check(spans, gts, private):
    """Every sample of every clip: `missed` when the clip's box is not wholly masked (round 2's
    test); with `private`, `exposed` when the private part of it is not (the box cut down to the
    stretch's `private` rects, nothing when they are empty)."""
    rows = []
    for gt in gts:
        want = snap(gt["rect"])
        missed, exposed, nothing, trimmed = [], [], 0, 0
        n = 0
        t = gt["sourceStart"]
        while t < gt["sourceEnd"]:
            n += 1
            have = [snap(r) for r in active(spans, t)]
            if minus([want], have) > 0:
                missed.append(round(t, 2))
            stretch = stretch_at(private, gt["id"], t)
            need = (
                [want]
                if stretch is None
                else [snap(clip(want, r)) for r in stretch["private"]]
            )
            if stretch is not None:
                nothing += not stretch["private"]
                trimmed += bool(stretch["private"])
            if area(need) > 0 and minus(need, have) > 0:
                exposed.append(round(t, 2))
            t += STEP
        rows.append(
            {
                "id": gt["id"],
                "samples": n,
                "missed": missed,
                "exposed": exposed,
                "nothingPrivate": nothing,
                "trimmed": trimmed,
            }
        )
    return rows


def over_time(spans, gts, end):
    redacted = idle = 0
    out_area = in_area = 0.0
    t = 0.0
    while t < end:
        masks = active(spans, t)
        if masks:
            redacted += 1
            truths = [g["rect"] for g in gts if g["sourceStart"] <= t <= g["sourceEnd"]]
            whole = area(masks)
            in_area += whole
            if truths:
                out_area += minus(masks, truths)
            else:
                idle += 1
                out_area += whole
        t += STEP
    return {
        "redactedSeconds": redacted * STEP,
        "noTruthSeconds": idle * STEP,
        "outsideTruthShare": round(out_area / in_area, 4) if in_area else 0.0,
    }


def runs(times):
    out = []
    for t in times:
        if out and t - out[-1][1] <= STEP * 1.5:
            out[-1][1] = t
        else:
            out.append([t, t])
    return out


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--project", required=True)
    parser.add_argument(
        "--result", action="append", required=True, help="label=path, repeatable"
    )
    parser.add_argument("--verdicts", default=str(HERE / "user-verdicts-20261110.txt"))
    parser.add_argument("--targets", default=str(HERE / "verdict-targets.json"))
    parser.add_argument(
        "--private",
        help="gt-private.json: what of each clip's box is private, stretch by stretch",
    )
    parser.add_argument("--json", help="write every scored line here")
    args = parser.parse_args()
    lines = verdicts(args.verdicts)
    marks = json.loads(Path(args.targets).read_text())
    gts = truth(json.loads(Path(args.project).expanduser().read_text()), None, None)
    private = (
        json.loads(Path(args.private).read_text())["clips"] if args.private else None
    )
    report = {}
    for item in args.result:
        label, path = item.split("=", 1)
        result = json.loads(Path(path).read_text())
        spans, end = result["spans"], result["report"]["end"]
        scored = score_verdicts(spans, lines, marks["rows"], marks["targets"])
        gt = gt_check(spans, gts, private)
        report[label] = {
            "verdicts": scored,
            "gt": gt,
            "over": over_time(spans, gts, end),
        }
    labels = list(report)
    print("| | " + " | ".join(labels) + " |")
    print("| --- |" + " --- |" * len(labels))

    def row(name, f):
        print(f"| {name} | " + " | ".join(str(f(report[k])) for k in labels) + " |")

    def no(r):
        return [v for v in r["verdicts"] if v["verdict"] == "no"]

    def big(r):
        return [v for v in r["verdicts"] if v["verdict"] == "big"]

    row(
        "不行 passed (no mask left)",
        lambda r: f"{sum(v['pass'] for v in no(r))}/{len(no(r))}",
    )
    row(
        "該遮但框太大 passed",
        lambda r: f"{sum(v['pass'] for v in big(r))}/{len(big(r))}",
    )
    row(
        f"該遮 covered ≥ {MUST_COVERED:.0%}",
        lambda r: sum(v["covered"] >= MUST_COVERED for v in big(r)),
    )
    row(
        f"該遮 outside ≤ {OUTSIDE_MAX:.0%}",
        lambda r: sum(v["outside"] <= OUTSIDE_MAX for v in big(r)),
    )
    row(
        "GT samples whose whole box is not masked (round 2 test)",
        lambda r: sum(len(g["missed"]) for g in r["gt"]),
    )
    if private:
        row(
            "GT samples whose private part is not masked",
            lambda r: sum(len(g["exposed"]) for g in r["gt"]),
        )
        row(
            "GT samples with nothing private on screen",
            lambda r: sum(g["nothingPrivate"] for g in r["gt"]),
        )
    row("Time any mask is on (s)", lambda r: r["over"]["redactedSeconds"])
    row("of it, no GT active (s)", lambda r: r["over"]["noTruthSeconds"])
    row("Mask area-time outside GT", lambda r: f"{r['over']['outsideTruthShare']:.1%}")
    for label in labels:
        r = report[label]
        failing = [v for v in r["verdicts"] if not v["pass"]]
        print(f"\n{label}: {len(failing)} verdicts not met")
        for v in failing:
            print(f"  #{v['row']} {v['t']} {v['verdict']} {v['rule']}: {v['why']}")
        for g in r["gt"]:
            if g["missed"]:
                print(
                    f"  GT {g['id']} missed {len(g['missed'])}: {runs(g['missed'])[:6]}"
                )
            if g["exposed"]:
                print(
                    f"  GT {g['id']} PRIVATE PART EXPOSED {len(g['exposed'])}: {runs(g['exposed'])[:6]}"
                )
    if args.json:
        Path(args.json).write_text(json.dumps(report, ensure_ascii=False, indent=1))


if __name__ == "__main__":
    main()
