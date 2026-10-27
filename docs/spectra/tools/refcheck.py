#!/usr/bin/env python3
"""Check references of the form `<spec>:N[-M]` or `<spec>/spec.md:N[-M]`.

For every such reference in the given files, compare the cited spec lines at
a base revision with the same line numbers in the working tree. A reference
whose text differs either points at an intended edit or has drifted. Digits
are masked before comparing, so an Evidence line whose citations were only
re-anchored counts as the same.

Run it before and after editing specs (a formatter hook can add lines; see
PITFALLS P-83): a reference listed only afterwards has moved. A reference
already renumbered to its new place is listed too, because its new numbers
point elsewhere at the base revision; check those by hand.

usage: refcheck.py <repo> <base-rev> <file> [<file> ...]
e.g.   refcheck.py . HEAD docs/spectra/BOUNDARIES.md .beads/issues.jsonl docs/spectra/specs/*/spec.md
"""

import pathlib
import re
import subprocess
import sys


def spec_lines(repo, rev, spec):
    rel = f"docs/spectra/specs/{spec}/spec.md"
    if rev is None:
        return (repo / rel).read_text(encoding="utf-8").splitlines()
    out = subprocess.run(
        ["git", "-C", str(repo), "show", f"{rev}:{rel}"],
        capture_output=True,
        text=True,
        check=True,
    )
    return out.stdout.splitlines()


def main():
    repo = pathlib.Path(sys.argv[1])
    base = sys.argv[2]
    files = [pathlib.Path(name) for name in sys.argv[3:]]
    specs = sorted(
        p.parent.name for p in (repo / "docs/spectra/specs").glob("*/spec.md")
    )
    pattern = re.compile(
        r"(?:(?<=specs/)|(?<![\w./-]))("
        + "|".join(map(re.escape, specs))
        + r")(?:/spec\.md)?:(\d+)(?:-(\d+))?"
    )
    cache = {}
    seen = set()
    same = drifted = 0
    for path in files:
        text = path.read_text(encoding="utf-8")
        for match in pattern.finditer(text):
            spec, first, last = match.group(1), int(match.group(2)), match.group(3)
            last = int(last) if last else first
            key = (str(path), spec, first, last)
            if key in seen:
                continue
            seen.add(key)
            for rev in (base, None):
                if (rev, spec) not in cache:
                    cache[(rev, spec)] = spec_lines(repo, rev, spec)
            old = cache[(base, spec)][first - 1 : last]
            new = cache[(None, spec)][first - 1 : last]
            # Line numbers inside an Evidence line move with every
            # re-anchor; only a change of words or of place counts.
            digits = re.compile(r"\d+")
            if [digits.sub("#", line) for line in old] == [
                digits.sub("#", line) for line in new
            ]:
                same += 1
                continue
            drifted += 1
            print(f"== {path.name}: {spec}:{first}-{last}")
            for line in old:
                print(f"   {base}: {line[:110]}")
            for line in new:
                print(f"   work: {line[:110]}")
    print(f"same {same}, differ {drifted}")


if __name__ == "__main__":
    main()
