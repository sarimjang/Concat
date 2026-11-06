"""Check that the moments a coverage run found uncovered are flagged by a report.

Reads the holes of one gt_compare.py output (`--holes`, the earlier run's
coverage.json) and the review entries of an ocr_redaction result
(`--result`), then, for every sampled moment of every hole (every `--step` s),
looks for a review entry whose `at`..`to` reaches it within one `every`. Prints
per hole the moments flagged, the moments not flagged, and the entries that
flag them.

  python3 flags.py --holes <earlier>/coverage.json --result <run>/result.json > flags.json
"""
import argparse
import json
from pathlib import Path


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--holes", required=True)
    parser.add_argument("--result", required=True)
    parser.add_argument("--step", type=float, default=0.5)
    args = parser.parse_args()
    coverage = json.loads(Path(args.holes).read_text())
    result = json.loads(Path(args.result).read_text())
    every = result["report"]["every"]
    review = [r for r in result["report"]["review"] if r.get("at") is not None]
    rows = []
    for gt in coverage["truth"]:
        for hole in gt["holes"]:
            flagged, missed, entries = 0, [], {}
            t = hole["from"]
            while t <= hole["to"] + 1e-6:
                near = [i for i, r in enumerate(review)
                        if r["at"] - every - 1e-6 <= t <= r.get("to", r["at"]) + every + 1e-6]
                if near:
                    flagged += 1
                    for i in near:
                        entries[i] = review[i]
                else:
                    missed.append(round(t, 2))
                t += args.step
            rows.append({"id": gt["id"], "from": hole["from"], "to": hole["to"], "flagged": flagged,
                         "missed": missed, "entries": list(entries.values())})
    print(json.dumps({"reviewTotal": result["report"]["reviewTotal"],
                      "reviewTruncated": result["report"].get("reviewTruncated", False),
                      "holes": rows}, ensure_ascii=False, indent=1))


if __name__ == "__main__":
    main()
