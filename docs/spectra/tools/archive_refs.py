#!/usr/bin/env python3
"""Re-point spec line references after `spectra archive` moved the spec lines.

Archiving merges a change's delta into the main specs, which shifts the lines
that docs/spectra/BOUNDARIES.md and the specs themselves cite as `<spec>:N-M`.
A change's own reanchor/refcheck runs only see the code and the specs before
archive, so they miss this (concat-2pu, concat-mw6).

For every `<spec>:N[-M]` reference in the given files, the cited lines at BASE
are compared with the same numbers now (digits masked, as refcheck.py does).
When they differ, the reference is looked for again inside the requirement
that held it at BASE: if that requirement's heading is still there and the
same text sits at the same offset under it, the reference is RELOCATED to the
new numbers; otherwise it is listed as LOST for a person to re-point. A
reference whose cited text is the same before and after (even one already
pointing past the end of its spec) was not moved by the archive and is left
to refcheck.py.

usage:
  archive_refs.py [--write] [--bd] [--base REV] [--archive CHANGE] [files...]

  --archive CHANGE  record HEAD, run `spectra archive CHANGE --json`, then
                    check against the recorded commit.
  --base REV        the revision the references were written against
                    (default HEAD); ignored with --archive.
  --write           rewrite RELOCATED references in place.
  --bd              also check bd's issues: `bd export` to .beads/issues.jsonl
                    first and, with --write, `bd import --allow-stale` it back
                    when anything there was rewritten (the jsonl is only an
                    export; see BOUNDARIES g1).
  files             default: docs/spectra/BOUNDARIES.md and
                    docs/spectra/specs/*/spec.md

Run from the repo root. Exit status 1 when any reference is LOST.
"""

import argparse
import pathlib
import re
import subprocess
import sys

SPECS = pathlib.Path("docs/spectra/specs")
HEADING = re.compile(r"^### Requirement: ")


def masked(lines):
    return [re.sub(r"\d+", "#", line) for line in lines]


def spec_at(rev, spec):
    rel = SPECS / spec / "spec.md"
    if rev is None:
        return rel.read_text(encoding="utf-8").splitlines() if rel.exists() else []
    out = subprocess.run(["git", "show", f"{rev}:{rel.as_posix()}"],
                         capture_output=True, text=True, check=False)
    return out.stdout.splitlines() if out.returncode == 0 else []


def owner(lines, index):
    """The requirement heading above line `index` (0-based), and its index."""
    for at in range(min(index, len(lines) - 1), -1, -1):
        if HEADING.match(lines[at]):
            return lines[at], at
    return None, None


def relocate(old, new, first, last):
    """New (first, last) for old lines first..last (1-based), or None."""
    span = masked(old[first - 1:last])
    if not span or len(old) < last:
        return None
    heading, at = owner(old, first - 1)
    if heading is None or new.count(heading) != 1:
        return None
    shift = new.index(heading) - at
    moved = (first + shift, last + shift)
    if moved[0] >= 1 and masked(new[moved[0] - 1:moved[1]]) == span:
        return moved
    return None


def pattern_for(specs):
    return re.compile(r"(?:(?<=specs/)|(?<![\w./-]))(" + "|".join(map(re.escape, specs))
                      + r")(?:/spec\.md)?:(\d+)(?:-(\d+))?")


def check(base, files, write):
    specs = sorted(p.parent.name for p in SPECS.glob("*/spec.md"))
    pattern = pattern_for(specs)
    old_cache, new_cache = {}, {}
    relocated, lost = [], []
    for path in files:
        text = path.read_text(encoding="utf-8")

        def one(match):
            spec, first = match.group(1), int(match.group(2))
            last = int(match.group(3)) if match.group(3) else first
            old = old_cache.setdefault(spec, spec_at(base, spec))
            new = new_cache.setdefault(spec, spec_at(None, spec))
            if masked(old[first - 1:last]) == masked(new[first - 1:last]):
                return match.group(0)
            moved = relocate(old, new, first, last)
            if moved is None:
                lost.append(f"{path}: {match.group(0)}")
                return match.group(0)
            ref = match.group(0)
            colon = ref.rindex(":")
            fresh = ref[:colon + 1] + (f"{moved[0]}-{moved[1]}" if match.group(3) else f"{moved[0]}")
            relocated.append(f"{path}: {ref} -> {fresh}")
            return fresh

        rewritten = pattern.sub(one, text)
        if write and rewritten != text:
            path.write_text(rewritten, encoding="utf-8")
    return relocated, lost


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--write", action="store_true")
    parser.add_argument("--bd", action="store_true")
    parser.add_argument("--base", default="HEAD")
    parser.add_argument("--archive")
    parser.add_argument("files", nargs="*")
    args = parser.parse_args(argv)
    base = args.base
    if args.archive:
        base = subprocess.run(["git", "rev-parse", "HEAD"], capture_output=True, text=True,
                              check=True).stdout.strip()
        done = subprocess.run(["spectra", "archive", args.archive, "--json"])
        if done.returncode != 0:
            print("archive failed; nothing checked", file=sys.stderr)
            return 2
    files = [pathlib.Path(f) for f in args.files] or (
        [pathlib.Path("docs/spectra/BOUNDARIES.md")] + sorted(SPECS.glob("*/spec.md")))
    issues = pathlib.Path(".beads/issues.jsonl")
    if args.bd:
        subprocess.run(["bd", "export", "-o", str(issues)], check=True)
        files.append(issues)
        exported = issues.read_text(encoding="utf-8")
    relocated, lost = check(base, files, args.write)
    if args.bd and args.write and issues.read_text(encoding="utf-8") != exported:
        subprocess.run(["bd", "import", "--allow-stale", str(issues)], check=True)
        print("bd: re-imported .beads/issues.jsonl")
    print(f"base {base}")
    print(f"relocated ({len(relocated)}){' and rewritten' if args.write else ''}:")
    for line in relocated:
        print("  RELOCATED", line)
    print(f"lost ({len(lost)}):")
    for line in lost:
        print("  LOST", line)
    return 1 if lost else 0


if __name__ == "__main__":
    sys.exit(main())
